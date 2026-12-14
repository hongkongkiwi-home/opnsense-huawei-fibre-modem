// Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
// SPDX-License-Identifier: BSD-2-Clause

use super::*;
use std::net::{Ipv4Addr, UdpSocket};

pub const MAC_PAGE: &str = "/html/bbsp/macfilter/macfilter.asp";
pub const LAN_PAGE: &str = "/html/bbsp/dhcp/dhcp.asp";
const SECURITY: &str = "InternetGatewayDevice.X_HW_Security";
const RULES: &str = "InternetGatewayDevice.X_HW_Security.MacFilter";
const PRIMARY_LAN: &str = "InternetGatewayDevice.LANDevice.1.LANHostConfigManagement.IPInterface.1";
const AUTH_PAGES: [&str; 2] = [
    "/html/amp/ontauth/passwordcommon.asp",
    "/html/amp/ontauth/password.asp",
];

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn direct_interface(ip: Ipv4Addr) -> Option<String> {
    let route = command_output("/sbin/route", &["-n", "get", &ip.to_string()])?;
    let flags = route
        .lines()
        .find_map(|line| line.trim().strip_prefix("flags:"))?;
    if flags.contains("GATEWAY") || flags.contains("REJECT") || flags.contains("BLACKHOLE") {
        return None;
    }
    let iface = route
        .lines()
        .find_map(|line| line.trim().strip_prefix("interface:"))?
        .trim();
    Some(iface.to_owned())
}

fn valid_mac(value: &str) -> bool {
    Regex::new(r"(?i)^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$")
        .unwrap()
        .is_match(value)
        && value != "00:00:00:00:00:00"
        && u8::from_str_radix(&value[..2], 16).is_ok_and(|byte| byte & 1 == 0)
}

fn neighbor_mac(ip: Ipv4Addr, iface: &str) -> Option<String> {
    let output = command_output("/usr/sbin/arp", &["-n", &ip.to_string()])?;
    let fields: Vec<_> = output.split_whitespace().collect();
    let row = fields
        .windows(4)
        .find(|w| w[0] == "at" && w[2] == "on" && w[3] == iface)?;
    valid_mac(row[1]).then(|| row[1].to_ascii_lowercase())
}

fn probe_neighbor(ip: Ipv4Addr) {
    let _ = command_output(
        "/sbin/ping",
        &["-n", "-c", "1", "-W", "500", &ip.to_string()],
    );
}

fn ipv4_url(url: &str) -> Option<(&str, Ipv4Addr, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let (host, suffix) = rest.split_at(rest.find([':', '/']).unwrap_or(rest.len()));
    Some((scheme, host.parse().ok()?, suffix))
}

fn has_rule(state: &MacFilterInfo, address: &str) -> bool {
    state
        .rules
        .iter()
        .any(|rule| rule.mac.eq_ignore_ascii_case(address))
}

fn verify_filter_access(
    enabled: bool,
    mode: &str,
    listed: bool,
    mac: Option<&str>,
) -> Result<(), String> {
    if !enabled {
        return Ok(());
    }
    let mac = mac.ok_or("The modem may lock out OPNsense. Could not identify the MAC of a directly connected OPNsense interface.")?;
    match (mode, listed) {
        ("Whitelist", false) => Err(format!(
            "This would lock out OPNsense. Add {mac} to the whitelist first."
        )),
        ("Blacklist", true) => Err(format!(
            "This would lock out OPNsense. Remove {mac} from the blacklist first."
        )),
        _ => Ok(()),
    }
}

pub fn display_ploam_password(value: String) -> String {
    // Huawei's PON auth form displays printable hexadecimal passwords in ASCII mode.
    let bytes = value.as_bytes();
    if bytes.len() % 2 == 0 && bytes.iter().all(u8::is_ascii_hexdigit) {
        let decoded: Vec<_> = bytes
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        if decoded.iter().all(|b| b.is_ascii_graphic() || *b == b' ') {
            return String::from_utf8(decoded).unwrap();
        }
    }
    value
}

fn validate_lan(ip: Ipv4Addr, mask: Ipv4Addr) -> Result<(), String> {
    let mask = u32::from(mask);
    let host = u32::from(ip) & !mask;
    if mask == 0
        || mask.leading_ones() != mask.count_ones()
        || host == 0
        || host == !mask
        || ip.octets()[0] == 0
        || ip.is_loopback()
        || ip.octets()[0] >= 224
    {
        return Err("Enter a usable IPv4 host address and a contiguous subnet mask.".into());
    }
    Ok(())
}

impl HuaweiClient {
    pub fn ont_auth(&mut self) -> (OntAuthInfo, Option<String>) {
        for path in AUTH_PAGES {
            if let Ok(page) = self.get_any(&[path]) {
                let result = parse_ont_auth_page(&page);
                if !result.0.gpon_sn.is_empty() || result.1.is_some() {
                    return result;
                }
            }
        }
        Default::default()
    }

    pub fn opnsense_mac(&self, page: &str) -> Option<String> {
        let (_, ip, _) = ipv4_url(&self.base_url)?;
        let iface = direct_interface(ip)?;
        let output = command_output("/sbin/ifconfig", &[&iface])?;
        let mac = output
            .lines()
            .find_map(|line| line.trim().strip_prefix("ether "))?;
        if !valid_mac(mac) {
            return None;
        }
        if let Some(client) = Regex::new(r#"\bvar\s+localMacAddr\s*=\s*['"]([^'"]*)['"]"#)
            .unwrap()
            .captures(page)
        {
            if !client[1]
                .replace(':', "")
                .eq_ignore_ascii_case(&mac.replace(':', ""))
            {
                return None;
            }
        }
        Some(mac.to_ascii_lowercase())
    }

    fn form_token(&mut self, page: &str) -> Result<String, String> {
        let token = self.get_page_token(page, "hwonttoken")?;
        if token.is_empty() {
            return Err("No modem form token returned.".into());
        }
        Ok(token)
    }

    fn write_mac_filter(
        &mut self,
        page: &str,
        verb: &str,
        domain: &str,
        params: Vec<(&str, &str)>,
    ) -> Result<String, String> {
        let token = self.form_token(page)?;
        let mut form = vec![("x.X_HW_Token", token.as_str())];
        form.extend(params);
        let path = format!(
            "/html/bbsp/macfilter/{verb}.cgi?x={domain}&RequestFile={}",
            &MAC_PAGE[1..]
        );
        let referer = format!("{}{}", self.base_url, MAC_PAGE);
        self.post_form(&path, &form, None, Some(&referer), None)?;
        self.get_any(&[MAC_PAGE])
    }

    fn set_mac_filter(
        &mut self,
        mut page: String,
        mut current: MacFilterInfo,
        enable: bool,
        mode: &str,
    ) -> Result<(), String> {
        if current.enabled && mode != current.mode && enable {
            return Err(
                "Disable filtering before switching modes. Check the rule list before re-enabling."
                    .into(),
            );
        }
        let check_access = |client: &Self, html: &str, state: &MacFilterInfo| {
            let mac = client.opnsense_mac(html);
            let listed = mac.as_deref().is_some_and(|mac| has_rule(state, mac));
            verify_filter_access(enable, mode, listed, mac.as_deref())
        };
        check_access(self, &page, &current)?;
        if current.enabled && !enable {
            page =
                self.write_mac_filter(&page, "set", SECURITY, vec![("x.MacFilterRight", "0")])?;
            current = parse_mac_filter_page(&page);
            if !current.supported || current.enabled {
                return Err("The modem did not confirm disabling MAC filtering.".into());
            }
        }
        if mode != current.mode {
            let policy = if mode == "Whitelist" { "1" } else { "0" };
            let mut params = vec![("x.MacFilterPolicy", policy)];
            let client_mac = if mode == "Whitelist" && page.contains("x.ClientMAC") {
                self.opnsense_mac(&page)
                    .ok_or("The modem requires the OPNsense MAC to select whitelist mode.")?
                    .replace(':', "")
                    .to_ascii_uppercase()
            } else {
                String::new()
            };
            if !client_mac.is_empty() {
                params.push(("x.ClientMAC", &client_mac));
            }
            page = self.write_mac_filter(&page, "set", SECURITY, params)?;
            current = parse_mac_filter_page(&page);
            if !current.supported || current.enabled || current.mode != mode {
                return Err(
                    "The modem did not confirm the new MAC filter mode with filtering disabled."
                        .into(),
                );
            }
        }
        if enable && !current.enabled {
            // Some firmware changes the list when it changes modes.
            check_access(self, &page, &current)?;
            let actual = parse_mac_filter_page(&self.write_mac_filter(
                &page,
                "set",
                SECURITY,
                vec![("x.MacFilterRight", "1")],
            )?);
            if !actual.supported || !actual.enabled || actual.mode != mode {
                return Err("The modem did not confirm enabling MAC filtering.".into());
            }
        }
        Ok(())
    }

    pub fn update_mac_filter(&mut self, args: &[String]) -> Result<serde_json::Value, String> {
        let [action, value, mode] = args else {
            return Err("Expected a MAC filter action, value and mode.".into());
        };
        let page = self.get_any(&[MAC_PAGE])?;
        let current = parse_mac_filter_page(&page);
        if !current.supported {
            return Err("MAC filter settings are unavailable on this firmware or account.".into());
        }
        if action == "set"
            && matches!(value.as_str(), "0" | "1")
            && matches!(mode.as_str(), "Whitelist" | "Blacklist")
        {
            self.set_mac_filter(page, current, value == "1", mode)?;
            return Ok(serde_json::json!({"ok": true}));
        }
        let opnsense_mac = self.opnsense_mac(&page);
        let mut listed = opnsense_mac
            .as_deref()
            .is_some_and(|mac| has_rule(&current, mac));
        let selected_is_opnsense = opnsense_mac
            .as_deref()
            .is_some_and(|mac| value.eq_ignore_ascii_case(mac));
        let mut params: Vec<(&str, &str)> = Vec::new();
        let verb = match action.as_str() {
            "add" if valid_mac(value) => {
                if has_rule(&current, value) {
                    return Ok(serde_json::json!({"ok": true}));
                }
                listed |= selected_is_opnsense;
                params.push(("x.SourceMACAddress", value));
                if page.contains("x.DeviceAlias") {
                    params.push(("x.DeviceAlias", ""));
                }
                "add"
            }
            "remove" if valid_mac(value) => {
                let Some(row) = current
                    .rules
                    .iter()
                    .find(|r| r.mac.eq_ignore_ascii_case(value))
                else {
                    return Ok(serde_json::json!({"ok": true}));
                };
                let row_id = row
                    .domain
                    .strip_prefix(RULES)
                    .and_then(|s| s.strip_prefix('.'));
                if !row_id.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) {
                    return Err("Unrecognized modem MAC filter rule.".into());
                }
                if selected_is_opnsense {
                    listed = current
                        .rules
                        .iter()
                        .any(|r| r.domain != row.domain && r.mac.eq_ignore_ascii_case(value));
                }
                params.push((&row.domain, ""));
                "del"
            }
            _ => return Err("Invalid MAC filter action or value.".into()),
        };
        verify_filter_access(
            current.enabled,
            &current.mode,
            listed,
            opnsense_mac.as_deref(),
        )?;

        let deleted_domain = (action == "remove").then(|| params[0].0);
        let actual = parse_mac_filter_page(&self.write_mac_filter(&page, verb, RULES, params)?);
        if !actual.supported
            || actual.enabled != current.enabled
            || actual.mode != current.mode
            || (action == "add" && !has_rule(&actual, value))
            || deleted_domain.is_some_and(|domain| actual.rules.iter().any(|r| r.domain == domain))
        {
            return Err("The modem did not confirm the MAC filter change.".into());
        }
        Ok(serde_json::json!({"ok": true}))
    }

    pub fn update_lan(&mut self, ip: &str, mask: &str) -> Result<serde_json::Value, String> {
        let new_ip: Ipv4Addr = ip.parse().map_err(|_| "Invalid IPv4 address.")?;
        let new_mask: Ipv4Addr = mask.parse().map_err(|_| "Invalid subnet mask.")?;
        validate_lan(new_ip, new_mask)?;
        let (scheme, old_ip, suffix) = ipv4_url(&self.base_url)
            .ok_or("Configure the modem URL with its LAN IPv4 address before changing it.")?;
        let new_url = format!("{scheme}://{new_ip}{suffix}");
        let page = self.get_any(&[LAN_PAGE])?;
        let lan = parse_lan_dhcp_page(&page);
        let old = lan
            .interfaces
            .iter()
            .find(|i| i.domain == PRIMARY_LAN && i.enabled && i.ip_address.parse() == Ok(old_ip))
            .ok_or("The modem URL must use the active primary management LAN address.")?;
        if old.ip_address == ip && old.subnet_mask == mask {
            return Ok(serde_json::json!({"ok": true, "modem_url": new_url}));
        }
        if !page.contains("x.IPInterfaceIPAddress")
            || !page.contains("x.IPInterfaceSubnetMask")
            || !page.contains("set.cgi?")
        {
            return Err(
                "LAN address configuration is unavailable on this firmware or account.".into(),
            );
        }
        let iface = direct_interface(old_ip)
            .ok_or("The current modem needs a directly connected IPv4 route.")?;
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
        socket.connect((new_ip, 80)).map_err(|e| e.to_string())?;
        let source = socket.local_addr().map_err(|e| e.to_string())?;
        let mask_bits = u32::from(new_mask);
        let source_in_subnet = match source.ip() {
            std::net::IpAddr::V4(src) => {
                src != new_ip
                    && validate_lan(src, new_mask).is_ok()
                    && u32::from(src) & mask_bits == u32::from(new_ip) & mask_bits
            }
            _ => false,
        };
        if direct_interface(new_ip).as_deref() != Some(&iface) || !source_in_subnet {
            return Err(format!("Add an OPNsense IP or Virtual IP in the new subnet on {iface} before moving the modem."));
        }

        let peer = neighbor_mac(old_ip, &iface)
            .ok_or("Could not verify the modem's current Ethernet address.")?;
        if new_ip != old_ip {
            probe_neighbor(new_ip);
            if neighbor_mac(new_ip, &iface).is_some() {
                return Err(
                    "The requested address already has an ARP entry on the modem interface.".into(),
                );
            }
        }

        let token = self.form_token(&page)?;
        let path = format!(
            "/html/bbsp/dhcp/set.cgi?x={PRIMARY_LAN}&RequestFile={}",
            &LAN_PAGE[1..]
        );
        let referer = format!("{}{}", self.base_url, LAN_PAGE);
        // Moving the address can interrupt the HTTP response. Verify actual LAN settings on the new address.
        let _ = self.post_form(
            &path,
            &[
                ("x.IPInterfaceIPAddress", ip),
                ("x.IPInterfaceSubnetMask", mask),
                ("x.X_HW_Token", &token),
            ],
            None,
            Some(&referer),
            Some(4),
        );

        let old_url = std::mem::replace(&mut self.base_url, new_url.clone());
        let mut retried_login = false;
        for _ in 0..4 {
            probe_neighbor(new_ip);
            if neighbor_mac(new_ip, &iface).as_deref() == Some(&peer) {
                if let Ok(page) = self.get_any(&[LAN_PAGE]) {
                    if parse_lan_dhcp_page(&page).interfaces.iter().any(|i| {
                        i.domain == PRIMARY_LAN
                            && i.enabled
                            && i.ip_address == ip
                            && i.subnet_mask == mask
                    }) {
                        return Ok(serde_json::json!({"ok": true, "modem_url": new_url}));
                    }
                } else if !retried_login {
                    retried_login = true;
                    self.cookie_sid = None;
                    let _ = self.login();
                    continue;
                }
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        self.base_url = old_url;
        Err(format!("Could not confirm the LAN change. Check the modem at {new_url} and update Modem URL in Settings if it moved."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_protects_opnsense_in_both_modes() {
        let mac = Some("00:11:22:33:44:55");
        assert!(verify_filter_access(true, "Whitelist", false, mac).is_err());
        assert!(verify_filter_access(true, "Blacklist", true, mac).is_err());
        assert!(verify_filter_access(true, "Whitelist", true, mac).is_ok());
        assert!(verify_filter_access(true, "Blacklist", false, mac).is_ok());
        assert!(verify_filter_access(true, "Blacklist", false, None).is_err());
        assert!(verify_filter_access(false, "Whitelist", false, None).is_ok());
    }

    #[test]
    fn ploam_display_preserves_binary_passwords() {
        assert_eq!(
            display_ploam_password("53796E746865746963".into()),
            "Synthetic"
        );
        assert_eq!(display_ploam_password("00fE".into()), "00fE");
    }

    #[test]
    fn validate_management_subnet() {
        let ip = "192.168.100.1".parse().unwrap();
        for mask in ["255.255.255.0", "255.255.255.252"] {
            assert!(validate_lan(ip, mask.parse().unwrap()).is_ok());
        }
        for mask in [
            "0.0.0.0",
            "255.0.255.0",
            "255.255.255.255",
            "255.255.255.254",
        ] {
            assert!(validate_lan(ip, mask.parse().unwrap()).is_err());
        }
        assert!(validate_lan(
            "192.168.100.255".parse().unwrap(),
            "255.255.255.0".parse().unwrap()
        )
        .is_err());
    }
}
