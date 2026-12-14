// Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
// SPDX-License-Identifier: BSD-2-Clause

mod parser;

use base64::Engine;
use parser::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_CONFIG_PATH: &str = "/usr/local/etc/huawei-fibre-modem/config.json";
const DEFAULT_CACHE_PATH: &str = "/var/run/huawei_fibre_modem_cache.json";
const DEFAULT_LOCK_PATH: &str = "/var/run/huawei_fibre_modem.lock";
const DEFAULT_HISTORY_PATH: &str = "/var/db/huawei_fibre_modem_history.json";
const DEFAULT_ALERT_STATE_PATH: &str = "/var/run/huawei_fibre_modem_alert_state.json";
const PW_STAGE_FILE: &str = "/var/run/huawei_fibre_modem_pw.tmp";
const MAX_HISTORY_ENTRIES: usize = 288;
const HISTORY_MIN_INTERVAL: i64 = 60;

#[derive(Debug, Clone, Deserialize)]
struct Config {
    #[serde(default)]
    enabled: bool,
    #[serde(default = "default_modem_url")]
    modem_url: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default = "default_timeout")]
    timeout: u64,
    #[serde(default = "default_cache_ttl")]
    cache_ttl: i64,
    #[serde(default)]
    verify_ssl: bool,
    #[serde(default = "default_true")]
    syslog_alerts: bool,
    #[serde(default = "default_temp_warn")]
    temp_warn_c: f64,
    #[serde(default = "default_temp_crit")]
    temp_crit_c: f64,
}

fn default_modem_url() -> String {
    "http://192.168.100.1".into()
}
fn default_timeout() -> u64 {
    8
}
fn default_cache_ttl() -> i64 {
    30
}
fn default_true() -> bool {
    true
}
fn default_temp_warn() -> f64 {
    60.0
}
fn default_temp_crit() -> f64 {
    70.0
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            modem_url: default_modem_url(),
            username: String::new(),
            password: String::new(),
            timeout: default_timeout(),
            cache_ttl: default_cache_ttl(),
            verify_ssl: false,
            syslog_alerts: true,
            temp_warn_c: 60.0,
            temp_crit_c: 70.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryEntry {
    timestamp: i64,
    pon_state: String,
    rx_power_dbm: Option<f64>,
    tx_power_dbm: Option<f64>,
    temperature_c: Option<f64>,
    voltage_v: Option<f64>,
    bias_ma: Option<f64>,
    cpu_percent: Option<i64>,
    memory_percent: Option<i64>,
}

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn load_config(path: &str) -> Config {
    let Ok(raw) = fs::read_to_string(path) else {
        return Config::default();
    };
    if let Ok(meta) = fs::metadata(path) {
        if meta.permissions().mode() & 0o077 != 0 {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
    }
    serde_json::from_str(&raw).unwrap_or_default()
}

fn read_cache(path: &str, ttl: i64) -> Option<StatusPayload> {
    if ttl <= 0 {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let mut data: StatusPayload = serde_json::from_str(&raw).ok()?;
    if data.ok && (now_ts() - data.timestamp) < ttl {
        data.cached = true;
        return Some(data);
    }
    None
}

fn write_cache(path: &str, data: &StatusPayload) {
    let tmp = format!("{path}.tmp.{}", std::process::id());
    if let Ok(s) = serde_json::to_string(data) {
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            let _ = fs::rename(&tmp, path);
        }
    }
}

fn emit_syslog(priority: &str, msg: &str) {
    let _ = Command::new("/usr/bin/logger")
        .args(["-t", "huaweifibremodem", "-p", &format!("daemon.{priority}"), msg])
        .output();
}

fn check_and_emit_alerts(status: &StatusPayload, cfg: &Config) {
    if !cfg.syslog_alerts || !status.ok {
        return;
    }
    let mut active: HashMap<String, (&str, String)> = HashMap::new();
    if status.device.pon_state != "O5" {
        active.insert(
            "pon_state".into(),
            ("warning", format!("PON registration state is {} (expected O5)", status.device.pon_state)),
        );
    }
    if matches!(status.optical.rx_status.as_str(), "warn" | "crit") {
        let prio = if status.optical.rx_status == "crit" { "err" } else { "warning" };
        active.insert(
            "rx_power".into(),
            (
                prio,
                format!(
                    "Optical Rx power {:?} dBm ({}, ref {})",
                    status.optical.rx_power_dbm, status.optical.rx_status, status.optical.rx_ref
                ),
            ),
        );
    }
    if matches!(status.optical.tx_status.as_str(), "warn" | "crit") {
        let prio = if status.optical.tx_status == "crit" { "err" } else { "warning" };
        active.insert(
            "tx_power".into(),
            (
                prio,
                format!(
                    "Optical Tx power {:?} dBm ({}, ref {})",
                    status.optical.tx_power_dbm, status.optical.tx_status, status.optical.tx_ref
                ),
            ),
        );
    }
    if let Some(t) = status.optical.temperature_c {
        if t >= cfg.temp_crit_c {
            active.insert("temp".into(), ("err", format!("Optical transceiver temperature critical: {t} C")));
        } else if t >= cfg.temp_warn_c {
            active.insert("temp".into(), ("warning", format!("Optical transceiver temperature elevated: {t} C")));
        }
    }
    if status.optical.los_status == Some(1) {
        active.insert(
            "los".into(),
            ("err", "LOS (Loss of Signal) alarm active on the optical transceiver".into()),
        );
    }

    let prev: HashMap<String, String> = fs::read_to_string(DEFAULT_ALERT_STATE_PATH)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    for (k, (prio, msg)) in &active {
        if prev.get(k) != Some(msg) {
            emit_syslog(prio, msg);
        }
    }
    for k in prev.keys() {
        if !active.contains_key(k) {
            emit_syslog("notice", &format!("Alert cleared: {k}"));
        }
    }
    let next: HashMap<String, String> = active.into_iter().map(|(k, (_, m))| (k, m)).collect();
    if let Ok(s) = serde_json::to_string(&next) {
        let _ = fs::write(DEFAULT_ALERT_STATE_PATH, s);
    }
}

fn append_history(status: &StatusPayload, path: &str) {
    if !status.ok {
        return;
    }
    let mut entries: Vec<HistoryEntry> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Some(last) = entries.last() {
        if (status.timestamp - last.timestamp) < HISTORY_MIN_INTERVAL {
            return;
        }
    }
    entries.push(HistoryEntry {
        timestamp: status.timestamp,
        pon_state: status.device.pon_state.clone(),
        rx_power_dbm: status.optical.rx_power_dbm,
        tx_power_dbm: status.optical.tx_power_dbm,
        temperature_c: status.optical.temperature_c,
        voltage_v: status.optical.voltage_v,
        bias_ma: status.optical.bias_ma,
        cpu_percent: status.device.cpu_percent,
        memory_percent: status.device.memory_percent,
    });
    if entries.len() > MAX_HISTORY_ENTRIES {
        entries.drain(0..entries.len() - MAX_HISTORY_ENTRIES);
    }
    if let Some(parent) = Path::new(path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = format!("{path}.tmp.{}", std::process::id());
    if let Ok(s) = serde_json::to_string(&entries) {
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}

fn read_history(path: &str) -> serde_json::Value {
    let entries: Vec<HistoryEntry> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let stats = |vals: Vec<f64>| -> serde_json::Value {
        if vals.is_empty() {
            return serde_json::json!({"min": null, "max": null, "avg": null});
        }
        let min = vals.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let avg = vals.iter().sum::<f64>() / vals.len() as f64;
        serde_json::json!({
            "min": (min * 100.0).round() / 100.0,
            "max": (max * 100.0).round() / 100.0,
            "avg": (avg * 100.0).round() / 100.0,
        })
    };

    let rx_vals: Vec<f64> = entries.iter().filter_map(|e| e.rx_power_dbm).collect();
    let tx_vals: Vec<f64> = entries.iter().filter_map(|e| e.tx_power_dbm).collect();
    let temp_vals: Vec<f64> = entries.iter().filter_map(|e| e.temperature_c).collect();

    serde_json::json!({
        "ok": true,
        "count": entries.len(),
        "summary": {
            "rx_power_dbm": stats(rx_vals),
            "tx_power_dbm": stats(tx_vals),
            "temperature_c": stats(temp_vals),
        },
        "entries": entries,
    })
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn encode_form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[derive(Debug)]
struct AcceptAnyServerCert;

impl ureq::rustls::client::danger::ServerCertVerifier for AcceptAnyServerCert {
    fn verify_server_cert(
        &self,
        _end_entity: &ureq::rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[ureq::rustls::pki_types::CertificateDer<'_>],
        _server_name: &ureq::rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: ureq::rustls::pki_types::UnixTime,
    ) -> Result<ureq::rustls::client::danger::ServerCertVerified, ureq::rustls::Error> {
        Ok(ureq::rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &ureq::rustls::pki_types::CertificateDer<'_>,
        _dss: &ureq::rustls::DigitallySignedStruct,
    ) -> Result<ureq::rustls::client::danger::HandshakeSignatureValid, ureq::rustls::Error> {
        Ok(ureq::rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &ureq::rustls::pki_types::CertificateDer<'_>,
        _dss: &ureq::rustls::DigitallySignedStruct,
    ) -> Result<ureq::rustls::client::danger::HandshakeSignatureValid, ureq::rustls::Error> {
        Ok(ureq::rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<ureq::rustls::SignatureScheme> {
        Vec::from([
            ureq::rustls::SignatureScheme::RSA_PKCS1_SHA256,
            ureq::rustls::SignatureScheme::RSA_PKCS1_SHA384,
            ureq::rustls::SignatureScheme::RSA_PKCS1_SHA512,
            ureq::rustls::SignatureScheme::RSA_PSS_SHA256,
            ureq::rustls::SignatureScheme::RSA_PSS_SHA384,
            ureq::rustls::SignatureScheme::RSA_PSS_SHA512,
            ureq::rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            ureq::rustls::SignatureScheme::ECDSA_NISTP384_SHA384,
            ureq::rustls::SignatureScheme::ED25519,
        ])
    }
}

fn insecure_tls_config() -> ureq::rustls::ClientConfig {
    #[allow(deprecated)] // same provider ureq itself uses for its default TLS config
    ureq::rustls::ClientConfig::builder_with_provider(
        ureq::rustls::crypto::ring::default_provider().into(),
    )
    .with_protocol_versions(&[&ureq::rustls::version::TLS12, &ureq::rustls::version::TLS13])
    .expect("ring provider supports TLS 1.2 and 1.3")
    .dangerous()
    .with_custom_certificate_verifier(Arc::new(AcceptAnyServerCert))
    .with_no_client_auth()
}

struct HuaweiClient {
    base_url: String,
    username: String,
    password: String,
    agent: ureq::Agent,
    cookie_sid: Option<String>,
    timeout_secs: u64,
    verify_ssl: bool,
}

impl HuaweiClient {
    fn new(base_url: &str, username: &str, password: &str, timeout_secs: u64, verify_ssl: bool) -> Self {
        let timeout = Duration::from_secs(timeout_secs.clamp(2, 30));
        let mut builder = ureq::AgentBuilder::new()
            .timeout(timeout)
            .user_agent(concat!("OPNsense-HuaweiFibreModem/", env!("CARGO_PKG_VERSION")));
        if !verify_ssl {
            // ureq 2.x has no public "disable verification" switch; install a
            // rustls client config that accepts any server certificate.
            builder = builder.tls_connector(Arc::new(Arc::new(insecure_tls_config())));
        }
        let agent = builder.build();
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            username: username.to_string(),
            password: password.to_string(),
            agent,
            cookie_sid: None,
            timeout_secs: timeout_secs.clamp(2, 30),
            verify_ssl,
        }
    }

    fn capture_cookie(&mut self, resp: &ureq::Response) {
        for hdr in resp.all("set-cookie") {
            if let Some(pair) = hdr.split(';').next() {
                if pair.starts_with("CookieHttp=") && pair.contains("sid=") {
                    self.cookie_sid = Some(pair.to_string());
                }
            }
        }
    }

    fn get(&mut self, path: &str) -> Result<String, String> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.agent.get(&url);
        if let Some(c) = &self.cookie_sid {
            req = req.set("Cookie", c);
        }
        let resp = req.call().map_err(|e| e.to_string())?;
        self.capture_cookie(&resp);
        let mut bytes = Vec::new();
        resp.into_reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
    }

    fn post_form(
        &mut self,
        path: &str,
        pairs: &[(&str, &str)],
        extra_cookie: Option<&str>,
        referer: Option<&str>,
        timeout_override: Option<u64>,
    ) -> Result<Vec<u8>, String> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.agent.post(&url).set("Content-Type", "application/x-www-form-urlencoded");
        if let Some(t) = timeout_override {
            req = req.timeout(Duration::from_secs(t));
        }
        if let Some(c) = extra_cookie.or(self.cookie_sid.as_deref()) {
            req = req.set("Cookie", c);
        }
        if let Some(r) = referer {
            req = req.set("Referer", r);
        }
        let body = encode_form(pairs);
        let resp = req.send_string(&body).map_err(|e| e.to_string())?;
        self.capture_cookie(&resp);
        let mut bytes = Vec::new();
        resp.into_reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    fn post_text(&mut self, path: &str, pairs: &[(&str, &str)], extra_cookie: Option<&str>) -> Result<String, String> {
        let bytes = self.post_form(path, pairs, extra_cookie, None, None)?;
        Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
    }

    fn login(&mut self) -> Result<(), String> {
        if self.username.is_empty() || self.password.is_empty() {
            return Err("Modem username and password must be configured in Settings.".into());
        }
        let login_html = self.get("/")?;
        let (lock_left, _) = parse_login_page_lockout(&login_html);
        if lock_left > 0 {
            return Err(format!("Modem login is temporarily locked out ({lock_left}s remaining)."));
        }

        let token = self.post_text("/asp/GetRandCount.asp", &[], None)?.trim().to_string();
        if token.is_empty() {
            return Err("Failed to retrieve X_HW_Token from modem.".into());
        }

        let username = self.username.clone();
        let password = self.password.clone();
        let use_pbkdf2 = login_html.contains("cfgMode = 'DVODACOM2WIFI'");
        let encoded_pw = if use_pbkdf2 {
            let pbkdf2 = self.post_text(
                "/getPbkdf2Str.cgi",
                &[
                    ("userName", username.as_str()),
                    ("passWord", password.as_str()),
                    ("x.X_HW_Token", token.as_str()),
                ],
                None,
            )?;
            base64::engine::general_purpose::STANDARD.encode(pbkdf2.trim().as_bytes())
        } else {
            base64::engine::general_purpose::STANDARD.encode(password.as_bytes())
        };

        let body = self.post_text(
            "/login.cgi",
            &[
                ("UserName", username.as_str()),
                ("PassWord", encoded_pw.as_str()),
                ("Language", "english"),
                ("x.X_HW_Token", token.as_str()),
            ],
            Some("Cookie=body:Language:english:id=-1"),
        )?;

        if self.cookie_sid.is_none() || body.to_lowercase().contains("login.asp") {
            return Err("Authentication failed (invalid credentials or modem session limit reached).".into());
        }
        Ok(())
    }

    fn logout(&mut self) {
        if self.cookie_sid.is_none() {
            return;
        }
        if let Ok(tok) = self.get("/html/ssmp/common/GetRandToken.asp") {
            let _ = self.post_text(
                "/logout.cgi?RequestFile=html/logout.html",
                &[("x.X_HW_Token", tok.trim())],
                None,
            );
        }
        self.cookie_sid = None;
    }

    fn get_page_token(&mut self, html: &str, token_id: &str) -> Result<String, String> {
        let pat = format!(
            r#"(?:id|name)=["']{}["'][^>]*value=["']([^"']+)["']|value=["']([^"']+)["'][^>]*(?:id|name)=["']{}["']"#,
            regex::escape(token_id),
            regex::escape(token_id)
        );
        if let Some(c) = Regex::new(&pat).unwrap().captures(html) {
            if let Some(m) = c.get(1).or_else(|| c.get(2)) {
                return Ok(m.as_str().to_string());
            }
        }
        Ok(self.get("/html/ssmp/common/GetRandToken.asp")?.trim().to_string())
    }

    fn get_any(&mut self, paths: &[&str]) -> Result<String, String> {
        let mut last_err = String::from("No endpoints specified");
        for path in paths {
            match self.get(path) {
                Ok(body) if !body.is_empty() => return Ok(body),
                Ok(_) => last_err = format!("Empty response from {path}"),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    fn fetch_status(&mut self, temp_warn: f64, temp_crit: f64) -> Result<StatusPayload, String> {
        let optic_res = self.get_any(&[
            "/html/amp/opticinfo/opticinfo.asp",
            "/html/amp/opticinfo/opticinfo_gpon.asp",
        ]);
        let device_res = self.get_any(&[
            "/html/ssmp/deviceinfo/deviceinfo.asp",
            "/html/ssmp/deviceinfo/deviceinfo_ap.asp",
        ]);
        let eth_res = self.get_any(&[
            "/html/amp/ethinfo/ethinfo.asp",
            "/html/amp/ethinfo/ethinfo_ap.asp",
        ]);
        if optic_res.is_err() && device_res.is_err() && eth_res.is_err() {
            return Err(device_res.unwrap_err());
        }
        let optical = optic_res
            .map(|h| parse_optic_page(&h, temp_warn, temp_crit))
            .unwrap_or_else(|_| OpticalInfo {
                link_status: "unsupported".into(),
                temp_warn_c: temp_warn,
                temp_crit_c: temp_crit,
                temp_status: "unknown".into(),
                ..Default::default()
            });
        let device = device_res
            .map(|h| parse_device_page(&h))
            .unwrap_or_else(|_| DeviceInfo {
                uptime_human: "Unknown".into(),
                pon_state: "Unknown".into(),
                ..Default::default()
            });
        let ports = eth_res.map(|h| parse_eth_page(&h)).unwrap_or_default();

        let led = self
            .get("/html/ssmp/ledcfg/ledcfg.asp")
            .map(|h| parse_led_page(&h))
            .unwrap_or_else(|_| LedInfo {
                mode_text: "unsupported".into(),
                ..Default::default()
            });
        let auto_reboot = self
            .get("/html/ssmp/reboot/reboot.asp")
            .map(|h| parse_autoreboot_page(&h))
            .unwrap_or_default();
        let ont_auth = self
            .get_any(&[
                "/html/amp/ontauth/passwordcommon.asp",
                "/html/amp/ontauth/password.asp",
            ])
            .map(|h| parse_ont_auth_page(&h))
            .unwrap_or_default();
        let lan_dhcp = self
            .get("/html/bbsp/dhcp/dhcp.asp")
            .map(|h| parse_lan_dhcp_page(&h))
            .unwrap_or_default();
        let mac_filter = self
            .get("/html/bbsp/macfilter/macfilter.asp")
            .map(|h| parse_mac_filter_page(&h))
            .unwrap_or_else(|_| MacFilterInfo {
                mode: "Blacklist".into(),
                ..Default::default()
            });
        let voip = match self.get("/html/voip/status/voipmaintain.asp") {
            Ok(vh) => {
                let proto = parse_voip_protocol(&vh);
                let sub = if proto == "H248" || proto == "H.248" {
                    "/html/voip/status/h248voipmaintain.asp"
                } else {
                    "/html/voip/status/sipvoipmaintain.asp"
                };
                self.get(sub)
                    .map(|sh| parse_voip_page(&sh, &proto))
                    .unwrap_or(VoipInfo { protocol: proto, lines: Vec::new() })
            }
            Err(_) => VoipInfo::default(),
        };
        let wan_connections = self
            .get("/html/bbsp/common/wan_list_info.asp")
            .map(|h| parse_wan_list_page(&h))
            .unwrap_or_default();
        let lan_clients = self
            .get_any(&[
                "/html/bbsp/common/GetLanUserDevInfo.asp",
                "/html/bbsp/userdevinfo/getuserdevinfo.asp",
            ])
            .map(|h| parse_lan_clients_page(&h))
            .unwrap_or_default();

        Ok(StatusPayload {
            ok: true,
            timestamp: now_ts(),
            cached: false,
            modem_url: self.base_url.clone(),
            device,
            optical,
            ports,
            led,
            auto_reboot,
            provisioning: ProvisioningInfo {
                ont_auth,
                lan_dhcp,
                mac_filter,
                voip,
                wan_connections,
                lan_clients,
            },
        })
    }

    fn fetch_logs(&mut self) -> Result<serde_json::Value, String> {
        let html = self.get_any(&[
            "/html/ssmp/userlog/normallogview.asp",
            "/html/ssmp/userlog/logview.asp",
        ])?;
        let lines = parse_userlog_page(&html);
        Ok(serde_json::json!({
            "ok": true,
            "timestamp": now_ts(),
            "count": lines.len(),
            "lines": lines,
        }))
    }

    fn set_led(&mut self, mode: &str) -> Result<serde_json::Value, String> {
        let val = match mode {
            "on" => "0",
            "off" => "1",
            "schedule" => "2",
            _ => return Err("Expected 'on', 'off', or 'schedule'.".into()),
        };
        let html = self.get("/html/ssmp/ledcfg/ledcfg.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/ssmp/ledcfg/set.cgi?x=InternetGatewayDevice.X_HW_SSMPPDT.Deviceinfo&RequestFile=html/ssmp/ledcfg/ledcfg.asp",
            &[("x.X_HW_LedSwitch", val), ("x.X_HW_Token", &tok)],
            None,
        )?;
        Ok(serde_json::json!({"ok": true, "led_mode": mode, "led_enabled": mode == "on"}))
    }

    fn add_led_schedule(&mut self, start: &str, end: &str) -> Result<serde_json::Value, String> {
        let re = Regex::new(r"^\d{2}:\d{2}$").unwrap();
        if !re.is_match(start) || !re.is_match(end) {
            return Err("Start and end times must be HH:MM.".into());
        }
        let html = self.get("/html/ssmp/ledcfg/ledcfg.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/ssmp/ledcfg/add.cgi?x=InternetGatewayDevice.X_HW_SSMPPDT.Deviceinfo.X_HW_LedOffTime&RequestFile=html/ssmp/ledcfg/ledcfg.asp",
            &[("x.StartTime", start), ("x.EndTime", end), ("x.X_HW_Token", &tok)],
            None,
        )?;
        Ok(serde_json::json!({"ok": true, "start_time": start, "end_time": end}))
    }

    fn del_led_schedule(&mut self, domain: &str) -> Result<serde_json::Value, String> {
        let re = Regex::new(r"^InternetGatewayDevice\.X_HW_SSMPPDT\.Deviceinfo\.X_HW_LedOffTime\.\d+$").unwrap();
        if !re.is_match(domain) {
            return Err("Invalid LED schedule domain.".into());
        }
        let html = self.get("/html/ssmp/ledcfg/ledcfg.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/ssmp/ledcfg/del.cgi?RequestFile=html/ssmp/ledcfg/ledcfg.asp",
            &[(domain, ""), ("x.X_HW_Token", &tok)],
            None,
        )?;
        Ok(serde_json::json!({"ok": true, "deleted": domain}))
    }

    fn run_self_diagnosis(&mut self) -> Result<serde_json::Value, String> {
        let html = self.get("/html/bbsp/maintenance/getEquipTestResultsmart.asp")?;
        Ok(parse_self_test_page(&html))
    }

    fn run_ping(&mut self, host: &str, count: i64) -> Result<serde_json::Value, String> {
        let re = Regex::new(r"^[a-zA-Z0-9._:\-]{1,128}$").unwrap();
        if !re.is_match(host) {
            return Err("Invalid host or IP address.".into());
        }
        let reps = count.clamp(1, 10).to_string();
        let html = self.get("/html/bbsp/maintenance/diagnosecommon.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/bbsp/maintenance/complex.cgi?x=InternetGatewayDevice.IPPingDiagnostics&RequestFile=html/bbsp/maintenance/diagnosecommon.asp",
            &[
                ("x.Host", host),
                ("x.DiagnosticsState", "Requested"),
                ("x.NumberOfRepetitions", &reps),
                ("x.DataBlockSize", "56"),
                ("x.Timeout", "4000"),
                ("x.X_HW_Token", &tok),
            ],
            None,
        )?;
        let mut res = serde_json::json!({"state": "Requested", "host": host});
        for _ in 0..15 {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(poll_html) = self.get("/html/bbsp/maintenance/diagnosecommon.asp") {
                res = parse_ping_result_page(&poll_html);
                let st = res["state"].as_str().unwrap_or("");
                if !matches!(st, "Requested" | "None" | "") {
                    break;
                }
            }
        }
        Ok(serde_json::json!({"ok": true, "ping": res}))
    }

    fn run_traceroute(&mut self, host: &str) -> Result<serde_json::Value, String> {
        let re = Regex::new(r"^[a-zA-Z0-9._:\-]{1,128}$").unwrap();
        if !re.is_match(host) {
            return Err("Invalid host or IP address.".into());
        }
        let html = self.get("/html/bbsp/maintenance/diagnosecommon.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/bbsp/maintenance/complex.cgi?x=InternetGatewayDevice.TraceRouteDiagnostics&RequestFile=html/bbsp/maintenance/diagnosecommon.asp",
            &[
                ("x.DiagnosticsState", "Requested"),
                ("x.Host", host),
                ("x.DataBlockSize", "38"),
                ("x.X_HW_Token", &tok),
            ],
            None,
        )?;
        let mut res = serde_json::json!({"state": "Requested", "hops": []});
        for _ in 0..20 {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(poll_html) = self.get("/html/bbsp/maintenance/diagnosecommon.asp") {
                res = parse_traceroute_result_page(&poll_html);
                let st = res["state"].as_str().unwrap_or("");
                if !matches!(st, "Requested" | "NONE" | "None" | "") {
                    break;
                }
            }
        }
        Ok(serde_json::json!({"ok": true, "host": host, "traceroute": res}))
    }

    fn run_nslookup(&mut self, host: &str, dns_server: Option<&str>) -> Result<serde_json::Value, String> {
        let re = Regex::new(r"^[a-zA-Z0-9._:\-]{1,128}$").unwrap();
        if !re.is_match(host) {
            return Err("Invalid hostname.".into());
        }
        let html = self.get("/html/bbsp/maintenance/diagnosecommon.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        let mut params = vec![
            ("x.DiagnosticsState", "Requested"),
            ("x.HostName", host),
            ("x.X_HW_Token", tok.as_str()),
        ];
        if let Some(dns) = dns_server {
            if !dns.is_empty() && re.is_match(dns) {
                params.push(("x.DNSServer", dns));
            }
        }
        self.post_text(
            "/html/bbsp/maintenance/complex.cgi?x=InternetGatewayDevice.DNS.Diagnostics.NSLookupDiagnostics&RequestFile=html/bbsp/maintenance/diagnosecommon.asp",
            &params,
            None,
        )?;
        let mut res = serde_json::json!({"state": "Requested", "count": 0, "answers": []});
        for _ in 0..20 {
            std::thread::sleep(Duration::from_secs(1));
            if let Ok(poll_html) = self.get("/html/bbsp/maintenance/diagnosecommon.asp") {
                res = parse_nslookup_result_page(&poll_html);
                let st = res["state"].as_str().unwrap_or("");
                if !matches!(st, "Requested" | "NONE" | "None" | "Unknown" | "") {
                    break;
                }
            }
        }
        Ok(serde_json::json!({"ok": true, "host": host, "nslookup": res}))
    }

    fn download_config_backup(&mut self) -> Result<serde_json::Value, String> {
        let html = self.get("/html/ssmp/cfgfile/cfgfileroot.asp")?;
        let tok = self.get_page_token(&html, "onttokenBackup")?;
        let ref_url = format!("{}/html/ssmp/cfgfile/cfgfileroot.asp", self.base_url);
        let raw = self
            .post_form(
                "/html/ssmp/cfgfile/cfgfiledown.cgi?&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
                &[("x.X_HW_Token", &tok)],
                None,
                Some(&ref_url),
                Some(12),
            )
            .map_err(|e| format!("ONT did not return a config backup (some ISP firmwares restrict cfgfiledown.cgi for this account): {e}"))?;
        let head = String::from_utf8_lossy(&raw[..raw.len().min(200)]).to_lowercase();
        if raw.is_empty() || head.contains("<html") {
            return Err("ONT did not return a configuration backup file.".into());
        }
        Ok(serde_json::json!({
            "ok": true,
            "filename": "hw_ctree.xml",
            "size": raw.len(),
            "content_b64": base64::engine::general_purpose::STANDARD.encode(&raw),
        }))
    }

    fn save_config(&mut self) -> Result<serde_json::Value, String> {
        let html = self.get("/html/ssmp/cfgfile/cfgfileroot.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        self.post_text(
            "/html/ssmp/cfgfile/set.cgi?x=InternetGatewayDevice.X_HW_DEBUG.SSP.DBSave&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
            &[("x.X_HW_Token", &tok)],
            None,
        )?;
        Ok(serde_json::json!({"ok": true, "message": "Modem configuration saved to flash."}))
    }

    fn set_autoreboot(
        &mut self,
        enabled: bool,
        days: i64,
        start_min: i64,
        end_min: i64,
        enable_traffic: bool,
    ) -> Result<serde_json::Value, String> {
        let html = self.get("/html/ssmp/reboot/reboot.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        let d = days.clamp(1, 365).to_string();
        let sm = start_min.clamp(0, 1439);
        let em = end_min.clamp(0, 1439);
        let sm_s = sm.to_string();
        let em_s = em.to_string();
        self.post_text(
            "/html/ssmp/reboot/set.cgi?x=InternetGatewayDevice.X_HW_AutoReboot&RequestFile=html/ssmp/reboot/reboot.asp",
            &[
                ("x.Enable", if enabled { "1" } else { "0" }),
                ("x.DelayMode", "none"),
                ("x.RunningDays", &d),
                ("x.RebootStartTime", &sm_s),
                ("x.RebootEndTime", &em_s),
                ("x.EnableTraffic", if enable_traffic { "1" } else { "0" }),
                ("x.X_HW_Token", &tok),
            ],
            None,
        )?;
        Ok(serde_json::json!({
            "ok": true,
            "auto_reboot": {
                "enabled": enabled,
                "running_days": days.clamp(1, 365),
                "start_minutes": sm,
                "end_minutes": em,
                "start_time": minutes_to_hhmm(sm),
                "end_time": minutes_to_hhmm(em),
                "enable_traffic": enable_traffic,
            }
        }))
    }

    fn change_password(&mut self, new_pw: &str) -> Result<serde_json::Value, String> {
        if new_pw.len() < 4 {
            return Err("New password must be at least 4 characters.".into());
        }
        let html = self.get("/html/ssmp/accoutcfg/account.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        let idx = Regex::new(r"X_HW_WebUserInfo\.(\d+)")
            .unwrap()
            .captures(&html)
            .map(|c| c[1].to_string())
            .unwrap_or_else(|| "1".into());
        let old_pw = self.password.clone();
        let resp = self.post_text(
            &format!("/html/ssmp/accoutcfg/setajax.cgi?x=InternetGatewayDevice.UserInterface.X_HW_WebUserInfo.{idx}&RequestFile=html/ssmp/accoutcfg/account.asp"),
            &[("x.OldPassword", old_pw.as_str()), ("x.Password", new_pw), ("x.X_HW_Token", tok.as_str())],
            None,
        )?;
        let compact = resp.replace(' ', "");
        if compact.contains("\"result\":0") || compact.contains("result:0") {
            return Ok(serde_json::json!({"ok": true, "message": "ONT web password updated."}));
        }
        if resp.to_lowercase().contains("error") || compact.contains("\"result\":") || compact.contains("result:") {
            return Err(format!("ONT rejected password change: {}", &resp[..resp.len().min(160)]));
        }
        // Ambiguous response: only accept if the modem accepts a fresh login
        // with the new password, so we never report success on garbage output.
        let mut verify = HuaweiClient::new(
            &self.base_url,
            &self.username,
            new_pw,
            self.timeout_secs,
            self.verify_ssl,
        );
        if let Err(e) = verify.login() {
            return Err(format!("ONT password change response was unclear and login with the new password failed ({e}); the old password is still in force."));
        }
        verify.logout();
        Ok(serde_json::json!({"ok": true, "message": "ONT web password updated (confirmed by re-login with the new password)."}))
    }

    fn reboot(&mut self) -> Result<serde_json::Value, String> {
        let html = self.get("/html/ssmp/cfgfile/cfgfileroot.asp")?;
        let tok = self.get_page_token(&html, "onttoken")?;
        let _ = self.post_text(
            "/html/ssmp/cfgfile/set.cgi?x=InternetGatewayDevice.X_HW_DEBUG.SSP.DBSave&y=InternetGatewayDevice.X_HW_DEBUG.SMP.DM.ResetBoard&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
            &[("x.X_HW_Token", &tok)],
            None,
        );
        self.cookie_sid = None;
        Ok(serde_json::json!({"ok": true, "message": "Reboot command sent to modem."}))
    }
}

struct FileLock {
    _file: File,
}

impl FileLock {
    fn acquire(path: &str) -> Result<Self, String> {
        if let Some(parent) = Path::new(path).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(|e| e.to_string())?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            return Err("Lock is held by another process".into());
        }
        Ok(Self { _file: file })
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self._file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut config_path = DEFAULT_CONFIG_PATH.to_string();
    let mut cache_path = DEFAULT_CACHE_PATH.to_string();
    let mut lock_path = DEFAULT_LOCK_PATH.to_string();
    let mut history_path = DEFAULT_HISTORY_PATH.to_string();
    let mut force = false;
    let mut pos: Vec<String> = Vec::new();

    let mut i = 0;
    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--config" if i + 1 < raw_args.len() => {
                config_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--cache" if i + 1 < raw_args.len() => {
                cache_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--lock" if i + 1 < raw_args.len() => {
                lock_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--history" if i + 1 < raw_args.len() => {
                history_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--force" => {
                force = true;
                i += 1;
            }
            other => {
                pos.push(other.to_string());
                i += 1;
            }
        }
    }

    let cmd = pos.first().map(|s| s.as_str()).unwrap_or("");
    let args = if pos.len() > 1 { &pos[1..] } else { &[] };

    if cmd == "history" {
        println!("{}", read_history(&history_path));
        return;
    }
    if cmd == "clear-history" {
        let _ = fs::remove_file(&history_path);
        println!("{}", serde_json::json!({"ok": true, "message": "Signal history cleared."}));
        return;
    }

    let cfg = load_config(&config_path);
    if !cfg.enabled && cmd != "test" {
        if cmd == "metrics" {
            print!("{}", format_prometheus_metrics(None));
        } else {
            println!("{}", serde_json::json!({"ok": false, "error": "Huawei Fibre Modem plugin is disabled in Settings."}));
        }
        return;
    }
    if cfg.username.is_empty() || cfg.password.is_empty() {
        if cmd == "metrics" {
            print!("{}", format_prometheus_metrics(None));
        } else {
            println!("{}", serde_json::json!({"ok": false, "error": "Modem credentials are not configured. Set Username and Password in Settings."}));
        }
        return;
    }

    let mut _lock = FileLock::acquire(&lock_path).ok();
    if _lock.is_none() {
        // Another scrape is likely in progress; retry briefly instead of
        // silently racing the modem with concurrent requests.
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(l) = FileLock::acquire(&lock_path) {
                _lock = Some(l);
                break;
            }
        }
        if _lock.is_none() {
            emit_syslog("warning", "Could not acquire lock; proceeding without one, concurrent modem scrapes possible.");
        }
    }

    if matches!(cmd, "status" | "metrics" | "health") && !force {
        if let Some(cached) = read_cache(&cache_path, cfg.cache_ttl) {
            match cmd {
                "metrics" => print!("{}", format_prometheus_metrics(Some(&cached))),
                "health" => println!("{}", build_health_summary(&cached)),
                _ => println!("{}", serde_json::to_string(&cached).unwrap()),
            }
            return;
        }
    }

    let mut client = HuaweiClient::new(&cfg.modem_url, &cfg.username, &cfg.password, cfg.timeout, cfg.verify_ssl);
    let t0 = Instant::now();

    let run = (|| -> Result<String, String> {
        client.login()?;
        match cmd {
            "status" => {
                let st = client.fetch_status(cfg.temp_warn_c, cfg.temp_crit_c)?;
                write_cache(&cache_path, &st);
                append_history(&st, &history_path);
                check_and_emit_alerts(&st, &cfg);
                Ok(serde_json::to_string(&st).unwrap())
            }
            "metrics" => {
                let st = client.fetch_status(cfg.temp_warn_c, cfg.temp_crit_c)?;
                write_cache(&cache_path, &st);
                append_history(&st, &history_path);
                check_and_emit_alerts(&st, &cfg);
                Ok(format_prometheus_metrics(Some(&st)))
            }
            "health" => {
                let st = client.fetch_status(cfg.temp_warn_c, cfg.temp_crit_c)?;
                write_cache(&cache_path, &st);
                append_history(&st, &history_path);
                check_and_emit_alerts(&st, &cfg);
                Ok(build_health_summary(&st).to_string())
            }
            "test" => {
                let st = client.fetch_status(cfg.temp_warn_c, cfg.temp_crit_c)?;
                write_cache(&cache_path, &st);
                append_history(&st, &history_path);
                Ok(serde_json::json!({
                    "ok": true,
                    "latency_ms": t0.elapsed().as_millis() as u64,
                    "model": st.device.model,
                    "serial_number": st.device.serial_number,
                    "pon_state": st.device.pon_state,
                    "rx_power_dbm": st.optical.rx_power_dbm,
                    "tx_power_dbm": st.optical.tx_power_dbm,
                })
                .to_string())
            }
            "logs" => Ok(client.fetch_logs()?.to_string()),
            "led" => {
                let state = args.first().map(|s| s.as_str()).unwrap_or("");
                let res = client.set_led(state)?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            "led-schedule-add" => {
                if args.len() < 2 {
                    return Err("Expected: <HH:MM> <HH:MM>".into());
                }
                let res = client.add_led_schedule(&args[0], &args[1])?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            "led-schedule-del" => {
                if args.is_empty() {
                    return Err("Expected LED schedule domain.".into());
                }
                let res = client.del_led_schedule(&args[0])?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            "diagnose" => Ok(client.run_self_diagnosis()?.to_string()),
            "ping" => {
                if args.is_empty() {
                    return Err("Expected target host/IP.".into());
                }
                let count = args.get(1).and_then(|s| s.parse::<i64>().ok()).unwrap_or(4);
                Ok(client.run_ping(&args[0], count)?.to_string())
            }
            "traceroute" => {
                if args.is_empty() {
                    return Err("Expected target host/IP.".into());
                }
                Ok(client.run_traceroute(&args[0])?.to_string())
            }
            "nslookup" => {
                if args.is_empty() {
                    return Err("Expected hostname.".into());
                }
                let dns = args.get(1).map(|s| s.as_str());
                Ok(client.run_nslookup(&args[0], dns)?.to_string())
            }
            "backup-config" => Ok(client.download_config_backup()?.to_string()),
            "save-config" => Ok(client.save_config()?.to_string()),
            "set-autoreboot" => {
                if args.len() < 5 {
                    return Err("Expected: <0|1> <days> <start_min> <end_min> <enable_traffic 0|1>".into());
                }
                let res = client.set_autoreboot(
                    args[0] == "1",
                    args[1].parse().unwrap_or(15),
                    args[2].parse().unwrap_or(120),
                    args[3].parse().unwrap_or(330),
                    args[4] == "1",
                )?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            "change-password" => {
                let new_pw = if Path::new(PW_STAGE_FILE).exists() {
                    let pw = fs::read_to_string(PW_STAGE_FILE).unwrap_or_default();
                    let _ = fs::remove_file(PW_STAGE_FILE);
                    pw.trim().to_string()
                } else {
                    let mut buf = String::new();
                    let _ = std::io::stdin().read_to_string(&mut buf);
                    buf.trim().to_string()
                };
                let res = client.change_password(&new_pw)?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            "reboot" => {
                let res = client.reboot()?;
                let _ = fs::remove_file(&cache_path);
                Ok(res.to_string())
            }
            _ => Err(format!("Unknown command: {cmd}")),
        }
    })();

    client.logout();

    match run {
        Ok(out) => {
            if cmd == "metrics" {
                let _ = std::io::stdout().write_all(out.as_bytes());
            } else {
                println!("{out}");
            }
        }
        Err(err) => {
            if cmd == "metrics" {
                print!("{}", format_prometheus_metrics(None));
            } else if cmd == "health" {
                println!("{}", serde_json::json!({"ok": false, "healthy": false, "issues": [err]}));
            } else {
                println!("{}", serde_json::json!({"ok": false, "error": err, "timestamp": now_ts()}));
            }
        }
    }
}
