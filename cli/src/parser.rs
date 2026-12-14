// Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
// SPDX-License-Identifier: BSD-2-Clause

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const UINT32: u64 = 1u64 << 32;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PonStats {
    pub errors_sent: u64,
    pub errors_received: u64,
    pub discard_packets_received: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OpticalInfo {
    pub link_status: String,
    pub optic_power: String,
    pub pon_mode: String,
    pub tx_power_dbm: Option<f64>,
    pub rx_power_dbm: Option<f64>,
    pub tx_ref: String,
    pub rx_ref: String,
    pub tx_status: String,
    pub rx_status: String,
    pub voltage_mv: Option<i64>,
    pub voltage_v: Option<f64>,
    pub temperature_c: Option<f64>,
    pub temp_warn_c: f64,
    pub temp_crit_c: f64,
    pub temp_status: String,
    pub bias_ma: Option<f64>,
    pub vendor_name: String,
    pub vendor_sn: String,
    pub date_code: String,
    pub tx_wavelength_nm: Option<i64>,
    pub rx_wavelength_nm: Option<i64>,
    pub max_distance_km: Option<i64>,
    pub los_status: Option<i64>,
    pub olt_budget_class: String,
    pub olt_tx_power_dbm: Option<f64>,
    pub olt_pon_id: String,
    pub pon_stats: PonStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DeviceInfo {
    pub model: String,
    pub vendor_id: String,
    pub serial_number: String,
    pub hardware_version: String,
    pub software_version: String,
    pub release_time: String,
    pub mac: String,
    pub description: String,
    pub cpu_percent: Option<i64>,
    pub memory_percent: Option<i64>,
    pub uptime_seconds: Option<i64>,
    pub uptime_human: String,
    pub system_time: String,
    pub ont_id: String,
    pub pon_state: String,
    pub pon_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EthPort {
    pub port: u32,
    pub name: String,
    pub up: bool,
    pub status: String,
    pub duplex: String,
    pub speed: String,
    pub speed_mbps: u32,
    pub tx_packets: u64,
    pub tx_bytes: u64,
    pub tx_bad_bytes: u64,
    pub rx_packets: u64,
    pub rx_bytes: u64,
    pub rx_bad_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LedSchedule {
    pub domain: String,
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LedInfo {
    pub switch_mode: Option<i64>,
    pub mode_text: String,
    pub enabled: Option<bool>,
    pub schedules: Vec<LedSchedule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AutoRebootInfo {
    pub supported: bool,
    pub enabled: bool,
    pub running_days: i64,
    pub start_minutes: i64,
    pub end_minutes: i64,
    pub start_time: String,
    pub end_time: String,
    pub traffic_keep_time: i64,
    pub traffic_limit: i64,
    pub enable_traffic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OntAuthInfo {
    pub pon_mode: String,
    pub gpon_sn: String,
    pub loid_supported: bool,
    pub loid_enabled: bool,
    pub loid: String,
    pub ploam_password_set: bool,
    pub ploam_password_masked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LanInterfaceInfo {
    pub domain: String,
    pub enabled: bool,
    pub ip_address: String,
    pub subnet_mask: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LanDhcpInfo {
    pub interfaces: Vec<LanInterfaceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MacFilterRule {
    pub domain: String,
    pub mac: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MacFilterInfo {
    #[serde(default)]
    pub supported: bool,
    #[serde(default)]
    pub opnsense_mac: Option<String>,
    pub enabled: bool,
    pub mode: String,
    pub rules: Vec<MacFilterRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VoipLineInfo {
    pub domain: String,
    pub directory_number: String,
    pub phy_port: String,
    pub status: String,
    pub up: bool,
    pub call_state: String,
    pub register_error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VoipInfo {
    pub protocol: String,
    pub lines: Vec<VoipLineInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WanConnectionInfo {
    pub domain: String,
    pub conn_type: String,
    pub status: String,
    pub mode: String,
    pub ip_address: String,
    pub vlan_id: String,
    pub service_list: String,
    #[serde(default)]
    pub ipv6_address: String,
    #[serde(default)]
    pub ipv6_prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WifiNetworkInfo {
    pub ssid: String,
    pub enabled: bool,
    pub channel: String,
    pub auth_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WifiInfo {
    pub supported: bool,
    pub client_count: Option<i64>,
    pub networks: Vec<WifiNetworkInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LanClientInfo {
    pub ip_address: String,
    pub mac_address: String,
    pub port: String,
    pub status: String,
    pub hostname: String,
    pub port_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProvisioningInfo {
    pub ont_auth: OntAuthInfo,
    pub lan_dhcp: LanDhcpInfo,
    pub mac_filter: MacFilterInfo,
    pub voip: VoipInfo,
    pub wan_connections: Vec<WanConnectionInfo>,
    pub lan_clients: Vec<LanClientInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusPayload {
    pub ok: bool,
    pub timestamp: i64,
    pub cached: bool,
    pub modem_url: String,
    pub device: DeviceInfo,
    pub optical: OpticalInfo,
    pub ports: Vec<EthPort>,
    pub led: LedInfo,
    pub auto_reboot: AutoRebootInfo,
    pub provisioning: ProvisioningInfo,
    /// Name of the modem instance this payload came from ("" for legacy single-modem payloads).
    #[serde(default)]
    pub instance: String,
    /// Wireless status (router-mode ONTs only; empty when unsupported).
    #[serde(default)]
    pub wifi: WifiInfo,
}

pub fn decode_hw_str(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let re = Regex::new(r"\\x([0-9a-fA-F]{2})").unwrap();
    let decoded = re.replace_all(value, |caps: &regex::Captures| {
        let byte = u8::from_str_radix(&caps[1], 16).unwrap_or(b' ');
        (byte as char).to_string()
    });
    decoded
        .replace("\\r\\n", "\n")
        .replace("\\n", "\n")
        .trim()
        .to_string()
}

pub fn parse_js_args(raw: &str) -> Vec<String> {
    let re = Regex::new(r#""((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|([^,\s]+)"#).unwrap();
    let mut out = Vec::new();
    for cap in re.captures_iter(raw) {
        if let Some(m) = cap.get(1) {
            out.push(decode_hw_str(m.as_str()));
        } else if let Some(m) = cap.get(2) {
            out.push(decode_hw_str(m.as_str()));
        } else if let Some(m) = cap.get(3) {
            out.push(m.as_str().trim().to_string());
        }
    }
    out
}

pub fn to_f64(val: &str) -> Option<f64> {
    let cleaned = val.split_whitespace().next().unwrap_or("");
    if cleaned.is_empty() || matches!(cleaned, "--" | "N/A" | "null") {
        return None;
    }
    cleaned.parse::<f64>().ok()
}

pub fn to_i64(val: &str) -> Option<i64> {
    let cleaned = val.trim().trim_end_matches('%');
    if cleaned.is_empty() || matches!(cleaned, "--" | "N/A" | "null") {
        return None;
    }
    cleaned.parse::<i64>().ok()
}

pub fn format_uptime(seconds: Option<i64>) -> String {
    let s = match seconds {
        Some(v) if v >= 0 => v,
        _ => return "Unknown".to_string(),
    };
    let days = s / 86400;
    let rem = s % 86400;
    let hours = rem / 3600;
    let rem = rem % 3600;
    let minutes = rem / 60;
    let secs = rem % 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 || days > 0 {
        parts.push(format!("{hours}h"));
    }
    if minutes > 0 || hours > 0 || days > 0 {
        parts.push(format!("{minutes}m"));
    }
    parts.push(format!("{secs}s"));
    parts.join(" ")
}

pub fn minutes_to_hhmm(mins: i64) -> String {
    if mins < 0 {
        return "00:00".to_string();
    }
    let m = mins % 1440;
    format!("{:02}:{:02}", m / 60, m % 60)
}

pub fn mask_secret(val: &str) -> String {
    if val.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = val.chars().collect();
    if chars.len() <= 4 {
        return "*".repeat(chars.len());
    }
    format!(
        "{}{}",
        "*".repeat(chars.len() - 2),
        chars[chars.len() - 2..].iter().collect::<String>()
    )
}

pub fn eval_optical_health(value: Option<f64>, ref_str: &str) -> String {
    let v = match value {
        Some(v) => v,
        None => return "unknown".to_string(),
    };
    let re = Regex::new(r"-?\d+(?:\.\d+)?").unwrap();
    let nums: Vec<f64> = re
        .find_iter(ref_str)
        .filter_map(|m| m.as_str().parse::<f64>().ok())
        .collect();
    if nums.len() < 2 {
        return "ok".to_string();
    }
    let (low, high) = (nums[0], nums[1]);
    if v < low || v > high {
        return "crit".to_string();
    }
    let margin = (high - low) * 0.1;
    if v < low + margin || v > high - margin {
        return "warn".to_string();
    }
    "ok".to_string()
}

pub fn eval_temp_health(temp: Option<f64>, warn_c: f64, crit_c: f64) -> String {
    match temp {
        None => "unknown".to_string(),
        Some(t) if t >= crit_c => "crit".to_string(),
        Some(t) if t >= warn_c => "warn".to_string(),
        Some(_) => "ok".to_string(),
    }
}

pub fn parse_login_page_lockout(html: &str) -> (i64, i64) {
    let lock_re = Regex::new(r#"var\s+LockLeftTime\s*=\s*['"]?(\d+)['"]?"#).unwrap();
    let times_re = Regex::new(r#"var\s+LoginTimes\s*=\s*['"]?(\d+)['"]?"#).unwrap();
    let lock = lock_re
        .captures(html)
        .and_then(|c| c[1].parse::<i64>().ok())
        .unwrap_or(0);
    let times = times_re
        .captures(html)
        .and_then(|c| c[1].parse::<i64>().ok())
        .unwrap_or(0);
    (lock, times)
}

pub fn parse_optic_page(html: &str, temp_warn_c: f64, temp_crit_c: f64) -> OpticalInfo {
    let mut out = OpticalInfo {
        link_status: "unknown".into(),
        optic_power: "unknown".into(),
        pon_mode: "unknown".into(),
        tx_status: "unknown".into(),
        rx_status: "unknown".into(),
        temp_warn_c,
        temp_crit_c,
        temp_status: "unknown".into(),
        ..Default::default()
    };

    if let Some(c) = Regex::new(r#"var\s+ontPonMode\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.pon_mode = c[1].to_uppercase();
    }
    if let Some(c) = Regex::new(r#"var\s+opticPower\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.optic_power = c[1].to_string();
    }
    if let Some(c) = Regex::new(r#"var\s+opticTxRxRef\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        let parts: Vec<&str> = c[1].split(':').collect();
        if parts.len() >= 2 {
            out.tx_ref = parts[0].trim().to_string();
            out.rx_ref = parts[1].trim().to_string();
        }
    }
    if let Some(c) = Regex::new(r"new\s+stOpticInfo\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 7 {
            out.link_status = args[1].clone();
            out.tx_power_dbm = to_f64(&args[2]);
            out.rx_power_dbm = to_f64(&args[3]);
            out.voltage_mv = to_i64(&args[4]);
            if let Some(mv) = out.voltage_mv {
                out.voltage_v = Some((mv as f64 / 1000.0 * 1000.0).round() / 1000.0);
            }
            out.temperature_c = to_f64(&args[5]);
            out.bias_ma = to_f64(&args[6]);
        }
        if args.len() >= 11 {
            out.vendor_name = args[9].clone();
            out.vendor_sn = args[10].clone();
        }
        if args.len() >= 16 {
            out.date_code = args[11].clone();
            out.tx_wavelength_nm = to_i64(&args[12]);
            out.rx_wavelength_nm = to_i64(&args[13]);
            out.max_distance_km = to_i64(&args[14]);
            out.los_status = to_i64(&args[15]);
        }
    }
    out.tx_status = eval_optical_health(out.tx_power_dbm, &out.tx_ref);
    out.rx_status = eval_optical_health(out.rx_power_dbm, &out.rx_ref);
    out.temp_status = eval_temp_health(out.temperature_c, temp_warn_c, temp_crit_c);

    if let Some(c) = Regex::new(r"new\s+stOLTOpticInfo\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 4 {
            out.olt_budget_class = args[1].clone();
            out.olt_tx_power_dbm = to_f64(&args[2]);
            out.olt_pon_id = args[3].clone();
        }
    }
    if let Some(c) = Regex::new(r"new\s+stStats\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 8 {
            out.pon_stats = PonStats {
                errors_sent: to_i64(&args[1]).unwrap_or(0).max(0) as u64,
                errors_received: to_i64(&args[2]).unwrap_or(0).max(0) as u64,
                discard_packets_received: to_i64(&args[3]).unwrap_or(0).max(0) as u64,
                bytes_sent: to_i64(&args[4]).unwrap_or(0).max(0) as u64,
                bytes_received: to_i64(&args[5]).unwrap_or(0).max(0) as u64,
                packets_sent: to_i64(&args[6]).unwrap_or(0).max(0) as u64,
                packets_received: to_i64(&args[7]).unwrap_or(0).max(0) as u64,
            };
        }
    }
    out
}

pub fn parse_device_page(html: &str) -> DeviceInfo {
    let mut out = DeviceInfo {
        uptime_human: "Unknown".into(),
        pon_state: "Unknown".into(),
        ..Default::default()
    };
    if let Some(c) = Regex::new(r"new\s+stDeviceInfo\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 9 {
            out.serial_number = args[1].clone();
            out.hardware_version = args[2].clone();
            out.software_version = args[3].clone();
            out.model = args[4].clone();
            out.vendor_id = args[5].clone();
            out.release_time = args[6].clone();
            out.mac = args[7].clone();
            out.description = args[8].clone();
        }
    }
    if let Some(c) = Regex::new(r"new\s+ONTInfo\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 3 {
            out.ont_id = args[1].clone();
            out.pon_state = args[2].clone();
        }
    }
    if let Some(c) = Regex::new(r#"var\s+cpuUsed\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.cpu_percent = to_i64(&c[1]);
    }
    if let Some(c) = Regex::new(r#"var\s+memUsed\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.memory_percent = to_i64(&c[1]);
    }
    if let Some(c) = Regex::new(r#"var\s+dev_uptime\s*=\s*['"](\d+)['"]"#).unwrap().captures(html) {
        out.uptime_seconds = c[1].parse::<i64>().ok();
        out.uptime_human = format_uptime(out.uptime_seconds);
    }
    if let Some(c) = Regex::new(r#"var\s+systemdsttime\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.system_time = c[1].to_string();
    }
    if let Some(c) = Regex::new(r#"var\s+ontPonMode\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.pon_mode = c[1].to_uppercase();
    }
    out
}

fn map_speed(code: &str, is_up: bool) -> (String, u32) {
    if !is_up {
        return ("Down".into(), 0);
    }
    match code {
        "0" | "10" => ("10 Mbps".into(), 10),
        "1" | "100" => ("100 Mbps".into(), 100),
        "2" | "1000" => ("1 Gbps".into(), 1000),
        "3" | "2500" => ("2.5 Gbps".into(), 2500),
        "4" | "10000" => ("10 Gbps".into(), 10000),
        "6" | "5000" => ("5 Gbps".into(), 5000),
        "7" => ("25 Gbps".into(), 25000),
        other => (other.to_string(), 0),
    }
}

pub fn parse_eth_page(html: &str) -> Vec<EthPort> {
    let mut ports: BTreeMap<u32, EthPort> = BTreeMap::new();
    let port_re = Regex::new(r"LANPort\.(\d+)").unwrap();

    for cap in Regex::new(r"new\s+GEInfo\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() < 4 {
            continue;
        }
        let Some(pnum) = port_re.captures(&args[0]).and_then(|c| c[1].parse::<u32>().ok()) else {
            continue;
        };
        let is_up = args[3] == "1";
        let (speed, speed_mbps) = map_speed(&args[2], is_up);
        let duplex = if !is_up {
            "-".to_string()
        } else {
            match args[1].as_str() {
                "0" => "Half".into(),
                "1" => "Full".into(),
                "2" => "Auto".into(),
                _ => "Unknown".into(),
            }
        };
        ports.insert(
            pnum,
            EthPort {
                port: pnum,
                name: format!("LAN{pnum}"),
                up: is_up,
                status: if is_up { "Up".into() } else { "Down".into() },
                duplex,
                speed,
                speed_mbps,
                ..Default::default()
            },
        );
    }

    for cap in Regex::new(r"new\s+LANStats\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() < 13 {
            continue;
        }
        let Some(pnum) = port_re.captures(&args[0]).and_then(|c| c[1].parse::<u32>().ok()) else {
            continue;
        };
        let entry = ports.entry(pnum).or_insert_with(|| EthPort {
            port: pnum,
            name: format!("LAN{pnum}"),
            status: "Down".into(),
            duplex: "-".into(),
            speed: "Down".into(),
            ..Default::default()
        });
        let u64_pair = |lo: &str, hi: &str| -> u64 {
            let l = to_i64(lo).unwrap_or(0).max(0) as u64;
            let h = to_i64(hi).unwrap_or(0).max(0) as u64;
            h * UINT32 + l
        };
        entry.tx_packets = u64_pair(&args[1], &args[2]);
        entry.tx_bad_bytes = u64_pair(&args[5], &args[6]);
        entry.tx_bytes = u64_pair(&args[3], &args[4]) + entry.tx_bad_bytes;
        entry.rx_packets = u64_pair(&args[7], &args[8]);
        entry.rx_bad_bytes = u64_pair(&args[11], &args[12]);
        entry.rx_bytes = u64_pair(&args[9], &args[10]) + entry.rx_bad_bytes;
    }

    ports.into_values().collect()
}

pub fn parse_led_page(html: &str) -> LedInfo {
    let mode = Regex::new(r#"var\s+EnableLedSwitch\s*=\s*['"](\d+)['"]"#)
        .unwrap()
        .captures(html)
        .and_then(|c| c[1].parse::<i64>().ok());
    let mode_text = match mode {
        Some(0) => "enabled",
        Some(1) => "disabled",
        Some(2) => "scheduled",
        _ => "unknown",
    }
    .to_string();
    let mut schedules = Vec::new();
    let sched_re = Regex::new(r"new\s+(?:stLedOffConfig|stLedInfo)\(([^)]+)\)").unwrap();
    for cap in sched_re.captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() >= 3 && !args[0].is_empty() {
            schedules.push(LedSchedule {
                domain: args[0].clone(),
                start_time: args[1].clone(),
                end_time: args[2].clone(),
            });
        }
    }
    LedInfo {
        switch_mode: mode,
        mode_text,
        enabled: mode.map(|m| m == 0),
        schedules,
    }
}

pub fn parse_autoreboot_page(html: &str) -> AutoRebootInfo {
    let mut out = AutoRebootInfo {
        running_days: 15,
        start_minutes: 120,
        end_minutes: 330,
        start_time: "02:00".into(),
        end_time: "05:30".into(),
        traffic_keep_time: 30,
        traffic_limit: 1000,
        enable_traffic: true,
        ..Default::default()
    };
    if let Some(c) = Regex::new(r"new\s+stEnableReboot\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 8 {
            out.supported = true;
            out.enabled = args[1] == "1";
            out.running_days = to_i64(&args[2]).unwrap_or(15);
            out.start_minutes = to_i64(&args[3]).unwrap_or(120);
            out.end_minutes = to_i64(&args[4]).unwrap_or(330);
            out.start_time = minutes_to_hhmm(out.start_minutes);
            out.end_time = minutes_to_hhmm(out.end_minutes);
            out.traffic_keep_time = to_i64(&args[5]).unwrap_or(30);
            out.traffic_limit = to_i64(&args[6]).unwrap_or(1000);
            out.enable_traffic = args[7] == "1";
        }
    }
    out
}

pub fn parse_ont_auth_page(html: &str) -> (OntAuthInfo, Option<String>) {
    let mut password = None;
    let mut out = OntAuthInfo::default();
    if let Some(c) = Regex::new(r#"var\s+ontPonMode\s*=\s*['"]([^'"]+)['"]"#).unwrap().captures(html) {
        out.pon_mode = c[1].to_uppercase();
    }
    if let Some(c) = Regex::new(r#"var\s+IsSupportLoid\s*=\s*['"](\d+)['"]"#).unwrap().captures(html) {
        out.loid_supported = &c[1] == "1";
    }
    if let Some(c) = Regex::new(r#"var\s+LoidEnable\s*=\s*['"](\d+)['"]"#).unwrap().captures(html) {
        out.loid_enabled = &c[1] == "1";
    }
    if let Some(c) = Regex::new(r"new\s+stDevInfo\(([^)]+)\)").unwrap().captures(html) {
        let args = parse_js_args(&c[1]);
        if args.len() >= 2 {
            out.gpon_sn = args[1].clone();
        }
        if args.len() >= 4 && !args[3].is_empty() {
            out.loid = mask_secret(&args[3]);
        }
        if args.len() >= 6 && !args[5].is_empty() {
            out.ploam_password_set = true;
            out.ploam_password_masked = mask_secret(&args[5]);
            password = Some(args[5].clone());
        }
    }
    (out, password)
}

pub fn parse_lan_dhcp_page(html: &str) -> LanDhcpInfo {
    let mut interfaces = Vec::new();
    for cap in Regex::new(r"new\s+stLanHostInfo\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() >= 4 && !args[0].is_empty() {
            interfaces.push(LanInterfaceInfo {
                domain: args[0].clone(),
                enabled: args[1] == "1",
                ip_address: args[2].clone(),
                subnet_mask: args[3].clone(),
            });
        }
    }
    LanDhcpInfo { interfaces }
}

pub fn parse_mac_filter_page(html: &str) -> MacFilterInfo {
    let filter_flag = |name| {
        let pattern = format!(r#"\bvar\s+{name}\s*=\s*['"]([01])['"]"#);
        Regex::new(&pattern).unwrap().captures(html).map(|c| &c[1] == "1")
    };
    let enabled = filter_flag("enableFilter");
    let whitelist = filter_flag("Mode");
    let mut rules = Vec::new();
    let mut recognized = true;
    let mac_colon = Regex::new(r"(?i)^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$").unwrap();
    let mac_plain = Regex::new(r"(?i)^[0-9a-f]{12}$").unwrap();
    for cap in Regex::new(r"new\s+stMacFilter\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() < 2 || !args[0].starts_with("InternetGatewayDevice.X_HW_Security.MacFilter.") {
            continue;
        }
        let mac = args[1].to_ascii_lowercase();
        let mac = if mac_colon.is_match(&mac) {
            mac
        } else if mac_plain.is_match(&mac) {
            (0..12).step_by(2).map(|i| &mac[i..i+2]).collect::<Vec<_>>().join(":")
        } else {
            recognized = false;
            continue;
        };
        rules.push(MacFilterRule { domain: args[0].clone(), mac });
    }
    MacFilterInfo {
        supported: recognized && enabled.is_some() && whitelist.is_some(),
        enabled: enabled.unwrap_or(false),
        mode: if whitelist == Some(true) { "Whitelist".into() } else { "Blacklist".into() },
        rules,
        opnsense_mac: None,
    }
}

pub fn parse_voip_protocol(html: &str) -> String {
    Regex::new(r#"var\s+SigProtol\s*=\s*['"]([^'"]+)['"]"#)
        .unwrap()
        .captures(html)
        .map(|c| c[1].to_uppercase())
        .unwrap_or_else(|| "SIP".to_string())
}

pub fn parse_voip_page(html: &str, protocol: &str) -> VoipInfo {
    let mut lines = Vec::new();
    for cap in Regex::new(r"new\s+stLine\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() >= 6 && !args[0].is_empty() {
            let up = args[3].eq_ignore_ascii_case("Up") || args[3].eq_ignore_ascii_case("Registered");
            lines.push(VoipLineInfo {
                domain: args[0].clone(),
                directory_number: args[1].clone(),
                phy_port: args[2].clone(),
                status: args[3].clone(),
                up,
                call_state: args[4].clone(),
                register_error: args[5].clone(),
            });
        }
    }
    VoipInfo {
        protocol: protocol.to_string(),
        lines,
    }
}

fn is_ipv6_addr(addr: &str) -> bool {
    if !addr.contains(':') {
        return false;
    }
    if addr.parse::<std::net::Ipv6Addr>().is_ok() {
        return true;
    }
    // Not a strict parse (Huawei sometimes emits non-canonical strings): accept
    // only compressed "::" forms that carry at least one hex letter, which
    // rejects clock-like digit groups (HH:MM:SS) and other colon noise.
    if !addr.contains("::") {
        return false;
    }
    addr.chars().any(|c| c.is_ascii_alphabetic() && c.is_ascii_hexdigit())
}

fn looks_like_ipv6(s: &str) -> bool {
    let s = s.trim();
    if s.len() < 6 || !s.contains(':') {
        return false;
    }
    if let Some((addr, prefix)) = s.split_once('/') {
        return !prefix.is_empty()
            && prefix.chars().all(|c| c.is_ascii_digit())
            && prefix.parse::<u8>().map(|p| p <= 128).unwrap_or(false)
            && is_ipv6_addr(addr);
    }
    is_ipv6_addr(s)
}

pub fn parse_wan_list_page(html: &str) -> Vec<WanConnectionInfo> {
    let mut out = Vec::new();
    let re = Regex::new(r"new\s+(WanIP|WanPPP)\(([^)]+)\)").unwrap();
    for cap in re.captures_iter(html) {
        let conn_type = if &cap[1] == "WanPPP" { "PPPoE" } else { "IPoE/Bridge" }.to_string();
        let args = parse_js_args(&cap[2]);
        if args.len() >= 12 && !args[0].is_empty() {
            // Best-effort IPv6 extraction: scan non-domain args for IPv6-looking tokens
            // (Huawei wan_list_info.asp exposes v6 addresses/prefixes in the same record).
            let mut ipv6_address = String::new();
            let mut ipv6_prefix = String::new();
            for a in args.iter().skip(1) {
                if !looks_like_ipv6(a) {
                    continue;
                }
                if a.contains('/') {
                    if ipv6_prefix.is_empty() {
                        ipv6_prefix = a.clone();
                    }
                } else if ipv6_address.is_empty() {
                    ipv6_address = a.clone();
                }
            }
            out.push(WanConnectionInfo {
                domain: args[0].clone(),
                conn_type,
                status: args.get(1).cloned().unwrap_or_default(),
                mode: args.get(2).cloned().unwrap_or_default(),
                ip_address: args.get(3).cloned().unwrap_or_default(),
                vlan_id: args.get(10).cloned().unwrap_or_default(),
                service_list: args.get(11).cloned().unwrap_or_default(),
                ipv6_address,
                ipv6_prefix,
            });
        }
    }
    out
}

pub fn parse_lan_clients_page(html: &str) -> Vec<LanClientInfo> {
    let mut clients: Vec<LanClientInfo> = Vec::new();
    let mut by_connection = std::collections::HashMap::<_, usize>::new();
    for cap in Regex::new(r"new\s+USERDevice\(([^)]+)\)").unwrap().captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() < 10 || args[0].is_empty() || (args[1].is_empty() && args[2].is_empty()) {
            continue;
        }
        let key = (args[1].clone(), args[2].to_ascii_lowercase(), args[3].clone());
        if let Some(&index) = by_connection.get(&key) {
            let client = &mut clients[index];
            if args[6].eq_ignore_ascii_case("online") || client.status.is_empty() {
                client.status.clone_from(&args[6]);
            }
            if client.hostname.is_empty() || client.hostname == "-" {
                client.hostname.clone_from(&args[9]);
            }
            continue;
        }
        by_connection.insert(key, clients.len());
        clients.push(LanClientInfo {
            ip_address: args[1].clone(),
            mac_address: args[2].clone(),
            port: args[3].clone(),
            status: args[6].clone(),
            port_type: args[7].clone(),
            hostname: args[9].clone(),
        });
    }
    clients
}

/// Best-effort WLAN parse from the Huawei WLAN basic-settings pages. Only the
/// standard Huawei layout (domain, enable flag, SSID, ...) is accepted: if the
/// second argument is not an enable flag the record is skipped rather than
/// guessed at, so unsupported firmware shows nothing instead of garbage.
pub fn parse_wlan_page(html: &str) -> WifiInfo {
    let mut out = WifiInfo::default();
    let re = Regex::new(r"new\s+stSSID(?:Info)?\(([^)]+)\)").unwrap();
    for cap in re.captures_iter(html) {
        let args = parse_js_args(&cap[1]);
        if args.len() < 3 || args[0].is_empty() {
            continue;
        }
        // Huawei pages carry the enable flag right after the domain.
        let enabled = match args[1].as_str() {
            "1" => true,
            "0" => false,
            _ => continue, // unknown layout: fail closed
        };
        let mut ssid = String::new();
        let mut channel = String::new();
        let mut auth = String::new();
        for a in args.iter().skip(2) {
            if a.is_empty() {
                continue;
            }
            let looks_numeric = a.chars().all(|c| c.is_ascii_digit());
            let looks_channel = a.parse::<i64>().map(|v| (1..=196).contains(&v)).unwrap_or(false);
            let known_auth = is_known_auth_mode(a);
            // Band strings like 11b/g/n are not auth modes.
            let looks_band = a.starts_with("11") || a.eq_ignore_ascii_case("auto");
            if ssid.is_empty() && !looks_numeric && !known_auth && !looks_band {
                ssid = a.clone();
            } else if channel.is_empty() && looks_channel {
                channel = a.clone();
            } else if auth.is_empty() && known_auth {
                auth = a.clone();
            }
        }
        // SSID sanity: printable, bounded length, not a TR-069 path or raw hex blob.
        let ssid_ok = !ssid.is_empty()
            && ssid.len() <= 32
            && ssid.chars().all(|c| !c.is_control())
            && !ssid.contains("InternetGatewayDevice")
            && !ssid.contains("WLANConfiguration")
            && !(ssid.len() >= 8 && ssid.chars().all(|c| c.is_ascii_hexdigit()));
        if !ssid_ok {
            continue;
        }
        out.networks.push(WifiNetworkInfo {
            ssid,
            enabled,
            channel,
            auth_mode: auth,
        });
    }
    out.supported = !out.networks.is_empty();
    out
}

fn is_known_auth_mode(s: &str) -> bool {
    const MODES: &[&str] = &[
        "OPEN",
        "SHARED",
        "WEP",
        "WPA",
        "WPA2",
        "WPA3",
        "WPAPSK",
        "WPA2PSK",
        "WPA3PSK",
        "WPA2WPA3",
        "NONE",
        "SAE",
        "NOTPROTECTED",
    ];
    MODES.iter().any(|m| m.eq_ignore_ascii_case(s))
}

/// Count associated WLAN clients from the wlanhostinfo page (None when the page
/// is missing or has no host records).
pub fn parse_wlan_hostinfo_page(html: &str) -> Option<i64> {
    let n = Regex::new(r"new\s+stWlanHost\(")
        .unwrap()
        .find_iter(html)
        .count();
    if n > 0 {
        Some(n as i64)
    } else {
        None
    }
}

pub fn parse_traceroute_result_page(html: &str) -> serde_json::Value {
    let state = Regex::new(r"new\s+TracertResultClass\(([^)]+)\)")
        .unwrap()
        .captures(html)
        .and_then(|c| parse_js_args(&c[1]).get(1).cloned())
        .unwrap_or_else(|| "Unknown".to_string());
    let mut hops = Vec::new();
    for cap in Regex::new(r"new\s+(?:HopResultClass|RouteHopsClass|stRouteHops)\(([^)]+)\)")
        .unwrap()
        .captures_iter(html)
    {
        let args = parse_js_args(&cap[1]);
        if args.len() >= 4 && !args[0].is_empty() {
            hops.push(serde_json::json!({
                "host": args[1],
                "address": args[2],
                "rtt_ms": args[3],
            }));
        }
    }
    serde_json::json!({
        "state": state,
        "hops": hops,
    })
}

pub fn parse_nslookup_result_page(html: &str) -> serde_json::Value {
    let mut answers = Vec::new();
    for cap in Regex::new(r"new\s+(?:NslookupResultClass|stNslookupResult|ResultClass)\(([^)]+)\)")
        .unwrap()
        .captures_iter(html)
    {
        let args = parse_js_args(&cap[1]);
        if args.len() >= 5 && !args[0].is_empty() {
            answers.push(serde_json::json!({
                "status": args[1],
                "answer_type": args[2],
                "host": args[3],
                "ips": args[4],
            }));
        }
    }
    let state = answers
        .first()
        .and_then(|a| a["status"].as_str())
        .unwrap_or("Unknown")
        .to_string();
    serde_json::json!({
        "state": state,
        "count": answers.len(),
        "answers": answers,
    })
}

pub fn parse_userlog_page(html: &str) -> Vec<String> {
    let re = Regex::new(r#"getElementById\(["']logarea["']\)\.value\s*=\s*['"]([^'"]*)['"]"#).unwrap();
    let Some(c) = re.captures(html) else {
        return Vec::new();
    };
    decode_hw_str(&c[1])
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// True for ONT log entries caused by this plugin's own periodic web login
/// (successful login/logout/session notices). Failed, denied or locked-out
/// login attempts are never filtered so brute-force noise stays visible.
pub fn is_login_session_entry(line: &str) -> bool {
    let l = line.to_lowercase();
    let session = l.contains("login")
        || l.contains("log in")
        || l.contains("logged in")
        || l.contains("logined")
        || l.contains("logout")
        || l.contains("log out")
        || l.contains("logged out");
    let failure = l.contains("fail")
        || l.contains("error")
        || l.contains("lock")
        || l.contains("deny")
        || l.contains("denied")
        || l.contains("invalid")
        || l.contains("wrong")
        || l.contains("incorrect");
    session && !failure
}

pub fn parse_self_test_page(html: &str) -> serde_json::Value {
    let Some(c) = Regex::new(r"new\s+SelfTestResultClass\(([^)]+)\)").unwrap().captures(html) else {
        return serde_json::json!({"ok": false, "checks": {}});
    };
    let args = parse_js_args(&c[1]);
    let fields = [
        ("chipset", 1usize),
        ("wifi", 2),
        ("ext_switch", 3),
        ("voice_codec", 4),
        ("optical_module", 5),
        ("lan1", 6),
        ("lan2", 7),
        ("lan3", 8),
        ("lan4", 9),
    ];
    let mut checks: BTreeMap<String, String> = BTreeMap::new();
    for (name, idx) in fields {
        if let Some(val) = args.get(idx) {
            if !val.is_empty() && val != "NoCheck" {
                checks.insert(name.to_string(), val.clone());
            }
        }
    }
    let all_passed = !checks.is_empty() && checks.values().all(|v| v.eq_ignore_ascii_case("OK"));
    serde_json::json!({
        "ok": true,
        "checks": checks,
        "all_passed": all_passed,
    })
}

pub fn parse_ping_result_page(html: &str) -> serde_json::Value {
    let Some(c) = Regex::new(r"new\s+PingResultClass\(([^)]+)\)").unwrap().captures(html) else {
        return serde_json::json!({"state": "Unknown"});
    };
    let args = parse_js_args(&c[1]);
    if args.len() < 13 {
        return serde_json::json!({"state": "Unknown"});
    }
    serde_json::json!({
        "state": args[1],
        "interface": args[2],
        "host": args[3],
        "repetitions": to_i64(&args[4]).unwrap_or(0),
        "timeout_ms": to_i64(&args[5]).unwrap_or(0),
        "block_size": to_i64(&args[6]).unwrap_or(56),
        "failure_count": to_i64(&args[8]).unwrap_or(0),
        "success_count": to_i64(&args[9]).unwrap_or(0),
        "avg_ms": to_i64(&args[10]).unwrap_or(0),
        "min_ms": to_i64(&args[11]).unwrap_or(0),
        "max_ms": to_i64(&args[12]).unwrap_or(0),
    })
}

pub fn build_health_summary(status: &StatusPayload) -> serde_json::Value {
    let mut issues = Vec::new();
    if status.device.pon_state != "O5" {
        issues.push(format!("PON state is {} (expected O5)", status.device.pon_state));
    }
    if matches!(status.optical.rx_status.as_str(), "warn" | "crit") {
        issues.push(format!(
            "Rx power {:?} dBm ({})",
            status.optical.rx_power_dbm, status.optical.rx_status
        ));
    }
    if matches!(status.optical.tx_status.as_str(), "warn" | "crit") {
        issues.push(format!(
            "Tx power {:?} dBm ({})",
            status.optical.tx_power_dbm, status.optical.tx_status
        ));
    }
    if matches!(status.optical.temp_status.as_str(), "warn" | "crit") {
        issues.push(format!(
            "Temperature {:?} C ({})",
            status.optical.temperature_c, status.optical.temp_status
        ));
    }
    if status.optical.los_status == Some(1) {
        issues.push("LOS (Loss of Signal) alarm active".to_string());
    }
    serde_json::json!({
        "ok": true,
        "healthy": issues.is_empty(),
        "timestamp": status.timestamp,
        "model": status.device.model,
        "pon_state": status.device.pon_state,
        "rx_status": status.optical.rx_status,
        "tx_status": status.optical.tx_status,
        "temp_status": status.optical.temp_status,
        "issues": issues,
    })
}

pub fn format_prometheus_metrics(status: Option<&StatusPayload>, instance: Option<&str>) -> String {
    // ont="<instance>" separates metrics from multiple modems; absent for the
    // legacy single-modem disabled/error output.
    let ont_prefix = instance
        .filter(|i| !i.is_empty())
        .map(|i| format!("ont=\"{}\",", i.replace('"', "")))
        .unwrap_or_default();
    let Some(st) = status else {
        let lbl = if ont_prefix.is_empty() {
            String::new()
        } else {
            format!("{{{}}}", ont_prefix.trim_end_matches(','))
        };
        return format!(
            "# HELP huawei_ont_up Whether the Huawei ONT scrape succeeded\n# TYPE huawei_ont_up gauge\nhuawei_ont_up{lbl} 0\n"
        );
    };
    let model = st.device.model.replace('"', "");
    let sn = st.device.serial_number.replace('"', "");
    let labels = format!("{ont_prefix}model=\"{model}\",serial=\"{sn}\"");
    let mut lines = Vec::new();
    let mut metric = |typ: &str, name: &str, help: &str, val: f64, extra: Option<&str>| {
        let lbl = match extra {
            Some(e) => format!("{labels},{e}"),
            None => labels.clone(),
        };
        lines.push(format!("# HELP {name} {help}"));
        lines.push(format!("# TYPE {name} {typ}"));
        lines.push(format!("{name}{{{lbl}}} {val}"));
    };

    metric("gauge", "huawei_ont_up", "Whether the Huawei ONT scrape succeeded", 1.0, None);
    metric("gauge",
        "huawei_ont_pon_registered",
        "Whether ONT is in O5 registered state",
        if st.device.pon_state == "O5" { 1.0 } else { 0.0 },
        None,
    );
    if let Some(v) = st.device.uptime_seconds {
        metric("gauge", "huawei_ont_uptime_seconds", "ONT uptime in seconds", v as f64, None);
    }
    if let Some(v) = st.device.cpu_percent {
        metric("gauge", "huawei_ont_cpu_percent", "ONT CPU utilization percent", v as f64, None);
    }
    if let Some(v) = st.device.memory_percent {
        metric("gauge", "huawei_ont_memory_percent", "ONT memory utilization percent", v as f64, None);
    }
    if let Some(v) = st.optical.tx_power_dbm {
        metric("gauge", "huawei_ont_optical_tx_power_dbm", "Optical transmit power in dBm", v, None);
    }
    if let Some(v) = st.optical.rx_power_dbm {
        metric("gauge", "huawei_ont_optical_rx_power_dbm", "Optical receive power in dBm", v, None);
    }
    if let Some(v) = st.optical.temperature_c {
        metric("gauge", "huawei_ont_optical_temperature_celsius", "Optical transceiver temperature in C", v, None);
    }
    if let Some(v) = st.optical.voltage_v {
        metric("gauge", "huawei_ont_optical_voltage_volts", "Optical transceiver voltage in V", v, None);
    }
    if let Some(v) = st.optical.bias_ma {
        metric("gauge", "huawei_ont_optical_bias_ma", "Optical laser bias current in mA", v, None);
    }
    if let Some(v) = st.optical.max_distance_km {
        metric("gauge", "huawei_ont_optical_max_distance_km", "Optical maximum transmit distance in km", v as f64, None);
    }
    if let Some(v) = st.optical.los_status {
        metric("gauge",
            "huawei_ont_los_active",
            "LOS (Loss of Signal) alarm active on the optical transceiver (1 = alarm, 0 = OK)",
            v as f64,
            None,
        );
    }

    let ps = &st.optical.pon_stats;
    for (k, v) in [
        ("bytes_sent", ps.bytes_sent),
        ("bytes_received", ps.bytes_received),
        ("packets_sent", ps.packets_sent),
        ("packets_received", ps.packets_received),
        ("errors_sent", ps.errors_sent),
        ("errors_received", ps.errors_received),
    ] {
        metric("counter", &format!("huawei_ont_pon_{k}"), &format!("PON interface {k}"), v as f64, None);
    }

    for p in &st.ports {
        let plbl = format!("port=\"{}\"", p.name);
        metric("gauge", "huawei_ont_eth_up", "Ethernet port link status", if p.up { 1.0 } else { 0.0 }, Some(&plbl));
        metric("gauge", "huawei_ont_eth_speed_mbps", "Ethernet port negotiated speed in Mbps", p.speed_mbps as f64, Some(&plbl));
        metric("counter", "huawei_ont_eth_rx_bytes", "Ethernet port received bytes", p.rx_bytes as f64, Some(&plbl));
        metric("counter", "huawei_ont_eth_tx_bytes", "Ethernet port transmitted bytes", p.tx_bytes as f64, Some(&plbl));
    }

    for (idx, line) in st.provisioning.voip.lines.iter().enumerate() {
        let vlbl = format!("line=\"{}\",port=\"{}\"", idx + 1, line.phy_port);
        metric("gauge", "huawei_ont_voip_line_up", "VoIP line registration status", if line.up { 1.0 } else { 0.0 }, Some(&vlbl));
    }

    let _unused: HashMap<String, String> = HashMap::new();
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_optic_and_device_and_eth_parsing() {
        let optic_html = r#"
var ontPonMode = 'gpon';
var opticPower = 'ON';
var opticTxRxRef = '4.0 to 9.0dBm:-28.0 to -9.0dBm';
var OltOptics = new Array(new stOLTOpticInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.OltOptic","Class\x20C\x2b","\x207\x2e0","36000000"),null);
var Stats = new Array(new stStats("InternetGatewayDevice.WANDevice.1.X_GponInterafceConfig.Stats","0","1","2","15471611379","15742867541","22338785","15220454"),null);
var opticInfos = new Array(new stOpticInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.Optic","ok","7\x2e23\x20","\x2d19\x2e43","3314","47","18","\x2d\x2d","\x2d\x2d","HUAWEI\x20\x20","SN12345\x20","260930","1310","1490","20","0"),null);
"#;
        let opt = parse_optic_page(optic_html, 60.0, 70.0);
        assert_eq!(opt.link_status, "ok");
        assert_eq!(opt.tx_power_dbm, Some(7.23));
        assert_eq!(opt.rx_power_dbm, Some(-19.43));
        assert_eq!(opt.rx_status, "ok");
        assert_eq!(opt.temp_status, "ok");
        assert_eq!(opt.olt_budget_class, "Class C+");
        assert_eq!(opt.pon_stats.bytes_received, 15742867541);

        let dev_html = r#"
var ontPonMode = 'gpon';
var cpuUsed = '3%';
var memUsed = '45%';
var dev_uptime = '16157';
var systemdsttime = '2026-12-14 23:26:44+08:00';
var deviceInfos = new Array(new stDeviceInfo("InternetGatewayDevice.DeviceInfo","4857544300000001","588A\x2eA","V5R026C00S150","HX8140Ts","HWTC","2026\x2d05\x2d21\x5f18\x3a16\x3a37\x20","00\x3a11\x3a22\x3a33\x3a44\x3a55","OptiXstar\x20HX8140Ts","2150080",""),null);
var ontInfos = new Array(new ONTInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.ONT","13","O5"),null);
"#;
        let dev = parse_device_page(dev_html);
        assert_eq!(dev.model, "HX8140Ts");
        assert_eq!(dev.pon_state, "O5");
        assert_eq!(dev.uptime_human, "4h 29m 17s");

        let eth_html = r#"
new GEInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.1.CommonConfig","1","3","1","1")
new LANStats("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.1.Statistics","100","0","200","1","0","0","300","0","400","2","5","0")
"#;
        let ports = parse_eth_page(eth_html);
        assert_eq!(ports.len(), 1);
        assert_eq!(ports[0].speed, "2.5 Gbps");
        assert_eq!(ports[0].tx_bytes, (1u64 << 32) + 200);
        assert_eq!(ports[0].rx_bytes, (2u64 << 32) + 405);
    }

    #[test]
    fn test_provisioning_autoreboot_and_diagnostics() {
        let (auth, password) = parse_ont_auth_page(
            r#"var ontPonMode = 'gpon'; new stDevInfo("d","4857544300000001","15","","","53796e746865746963")"#,
        );
        assert!(auth.ploam_password_set);
        assert!(auth.ploam_password_masked.ends_with("63"));
        assert_eq!(password.as_deref(), Some("53796e746865746963"));
        assert!(!serde_json::to_string(&auth).unwrap().contains(password.as_deref().unwrap()));

        let filter = parse_mac_filter_page(r#"var enableFilter = '1'; var Mode = '1';
            new stMacFilter("InternetGatewayDevice.X_HW_Security.MacFilter.1","001122334455","")"#);
        assert!(filter.supported && filter.enabled);
        assert_eq!(filter.mode, "Whitelist");
        assert_eq!(filter.rules[0].mac, "00:11:22:33:44:55");
        assert!(!parse_mac_filter_page("var enableFilter = '0';").supported);

        let ar = parse_autoreboot_page(
            r#"new stEnableReboot("InternetGatewayDevice.X_HW_AutoReboot","1","15","120","330","30","1000","1")"#,
        );
        assert!(ar.supported && ar.enabled);
        assert_eq!(ar.start_time, "02:00");
        assert_eq!(ar.end_time, "05:30");

        let diag = parse_self_test_page(
            r#"new SelfTestResultClass("d","OK","NoCheck","NoCheck","OK","OK","OK","OK","OK","OK","NoCheck","NoCheck","NoCheck","NoCheck")"#,
        );
        assert_eq!(diag["all_passed"], true);

        let proto = parse_voip_protocol("var SigProtol = 'SIP';");
        assert_eq!(proto, "SIP");
        let voip = parse_voip_page(
            r#"new stLine("InternetGatewayDevice.Services.VoiceService.1.VoiceProfile.1.Line.1","12345678","1","Up","Idle","\x2d")"#,
            &proto,
        );
        assert_eq!(voip.lines.len(), 1);
        assert!(voip.lines[0].up);
        assert_eq!(voip.lines[0].call_state, "Idle");
        assert_eq!(voip.lines[0].register_error, "-");

        let clients = parse_lan_clients_page(
            r#"
            new USERDevice("d.1","192.168.100.2","aa:bb:cc:dd:ee:ff","LAN1","Static","PC","Offline","ETH","100","-")
            new USERDevice("d.2","192.168.100.2","AA:BB:CC:DD:EE:FF","LAN1","Static","PC","Online","ETH","100","opnsense")
            new USERDevice("d.3","192.168.100.3","aa:bb:cc:dd:ee:ff","LAN1","Static","PC","ONLINE","ETH","100","opnsense")
            "#,
        );
        assert_eq!(clients.len(), 2);
        assert_eq!(clients[0].hostname, "opnsense");
        assert_eq!(clients[0].status, "Online");
        assert_eq!(clients[0].ip_address, "192.168.100.2");
    }

    #[test]
    fn test_wlan_wan6_and_prometheus_labels() {
        let wlan = parse_wlan_page(
            r#"var SSIDInfos = new Array(new stSSIDInfo("InternetGatewayDevice.LANDevice.1.WLANConfiguration.1","1","HKT-WiFi","WPA2PSK","6"),null);"#,
        );
        assert!(wlan.supported);
        assert_eq!(wlan.networks.len(), 1);
        assert_eq!(wlan.networks[0].ssid, "HKT-WiFi");
        assert!(wlan.networks[0].enabled);
        assert_eq!(wlan.networks[0].channel, "6");
        assert_eq!(wlan.networks[0].auth_mode, "WPA2PSK");

        assert_eq!(parse_wlan_page("no wlan data here").supported, false);
        assert_eq!(parse_wlan_hostinfo_page("new stWlanHost(\"d\",\"aa\",\"bb\")"), Some(1));
        assert_eq!(parse_wlan_hostinfo_page("empty"), None);

        let wan = parse_wan_list_page(
            r#"new WanIP("InternetGatewayDevice.WANDevice.1.WANConnectionDevice.2.WIPPort.1","Connected","Route","2001:db8::1","2001:db8::/64","0","INTERNET,INTERNET6","0","0","0","100","INTERNET",null);"#,
        );
        assert_eq!(wan.len(), 1);
        assert_eq!(wan[0].ipv6_address, "2001:db8::1");
        assert_eq!(wan[0].ipv6_prefix, "2001:db8::/64");

        // Full-form address parses; clock-like and 2-group strings are rejected.
        assert!(looks_like_ipv6("2408:8207:18c8:a0e0:1234:5678:9abc:def0"));
        assert!(!looks_like_ipv6("01:00:00"));
        assert!(!looks_like_ipv6("2001:db8:1"));
        assert!(looks_like_ipv6("fe80::1"));

        // Non-standard layout (no enable flag) must be rejected, not guessed.
        let wlan_bad = parse_wlan_page(
            r#"var SSIDInfos = new Array(new stSSIDInfo("InternetGatewayDevice.LANDevice.1.WLANConfiguration.1","HKT-WiFi","WPA2PSK"),null);"#,
        );
        assert_eq!(wlan_bad.supported, false);

        let out = format_prometheus_metrics(None, Some("lab"));
        assert!(out.contains("huawei_ont_up{ont=\"lab\"} 0"));

        let st = StatusPayload {
            ok: true,
            timestamp: 1,
            cached: false,
            modem_url: String::new(),
            instance: "modem".into(),
            device: DeviceInfo { pon_state: "O5".into(), ..Default::default() },
            optical: OpticalInfo { los_status: Some(1), ..Default::default() },
            ports: Vec::new(),
            led: LedInfo::default(),
            auto_reboot: AutoRebootInfo::default(),
            provisioning: ProvisioningInfo::default(),
            wifi: WifiInfo::default(),
        };
        let m = format_prometheus_metrics(Some(&st), Some("modem"));
        assert!(m.contains("huawei_ont_los_active{"));
        assert!(m.contains("# TYPE huawei_ont_pon_bytes_sent counter"));
        assert!(m.contains("ont=\"modem\",model="));
    }

    #[test]
    fn test_login_session_filtering() {
        // Successful session entries from our own periodic scrapes: filtered.
        assert!(is_login_session_entry(
            "2026-12-15 01:00:00 User huaweiadmin has logged in from 192.168.1.1 successfully"
        ));
        assert!(is_login_session_entry(
            "2026-12-15 01:00:31 User huaweiadmin logout from 192.168.1.1"
        ));
        assert!(is_login_session_entry("Web user login success, IP: 192.168.1.1"));
        // Real events and auth failures: kept.
        assert!(!is_login_session_entry(
            "User login password error, 2 attempts remaining"
        ));
        assert!(!is_login_session_entry(
            "User account locked after 5 failed login attempts"
        ));
        assert!(!is_login_session_entry(
            "PON LOS alarm, received optical power is too low"
        ));
        assert!(!is_login_session_entry(
            "Configuration saved by user huaweiadmin"
        ));
    }
}
