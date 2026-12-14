// Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
// SPDX-License-Identifier: BSD-2-Clause

mod parser;
mod provisioning;

use base64::Engine;
use parser::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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

/// Keep instance file tags filesystem-safe (used in /var/run and /var/db paths).
fn sanitize_tag(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '_' })
        .collect()
}

/// Acquire the global scrape lock, retrying briefly before proceeding with a
/// syslog warning instead of silently racing the modem with concurrent requests.
fn acquire_lock(lock_path: &str) -> Option<FileLock> {
    let mut lock = FileLock::acquire(lock_path).ok();
    if lock.is_none() {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(l) = FileLock::acquire(lock_path) {
                lock = Some(l);
                break;
            }
        }
        if lock.is_none() {
            emit_syslog(
                "warning",
                "Could not acquire lock; proceeding without one, concurrent modem scrapes possible.",
            );
        }
    }
    lock
}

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
    #[serde(default = "default_rx_warn")]
    rx_warn_dbm: f64,
    #[serde(default = "default_rx_crit")]
    rx_crit_dbm: f64,
    #[serde(default = "default_hist_max")]
    history_max_entries: usize,
    #[serde(default = "default_hist_interval")]
    history_min_interval: i64,
    #[serde(default)]
    extra_instances: Vec<InstanceConfig>,
}

/// One modem instance. The primary modem is carried by the flat legacy fields of
/// `Config`; `extra_instances` holds additional modems (multi-ONT support).
#[derive(Debug, Clone, Deserialize, Default)]
struct InstanceConfig {
    #[serde(default)]
    name: String,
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
    #[serde(default = "default_rx_warn")]
    rx_warn_dbm: f64,
    #[serde(default = "default_rx_crit")]
    rx_crit_dbm: f64,
}

impl InstanceConfig {
    fn inst_name(&self) -> &str {
        if self.name.is_empty() {
            "modem"
        } else {
            &self.name
        }
    }

    /// Path tag used to separate per-instance state files. The primary modem
    /// ("modem") keeps the legacy unsuffixed paths so existing history survives.
    fn tag(&self) -> String {
        if self.name.is_empty() || self.name == "modem" {
            String::new()
        } else {
            sanitize_tag(&self.name)
        }
    }

    fn is_primary(&self) -> bool {
        self.tag().is_empty()
    }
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
fn default_rx_warn() -> f64 {
    -25.0
}
fn default_rx_crit() -> f64 {
    -28.0
}
fn default_hist_max() -> usize {
    288
}
fn default_hist_interval() -> i64 {
    60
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
            temp_warn_c: default_temp_warn(),
            temp_crit_c: default_temp_crit(),
            rx_warn_dbm: default_rx_warn(),
            rx_crit_dbm: default_rx_crit(),
            history_max_entries: default_hist_max(),
            history_min_interval: default_hist_interval(),
            extra_instances: Vec::new(),
        }
    }
}

impl Config {
    /// All modem instances: the legacy primary modem first, then extras.
    fn resolve_instances(&self) -> Vec<InstanceConfig> {
        let primary = InstanceConfig {
            name: String::new(),
            enabled: self.enabled,
            modem_url: self.modem_url.clone(),
            username: self.username.clone(),
            password: self.password.clone(),
            timeout: self.timeout,
            cache_ttl: self.cache_ttl,
            verify_ssl: self.verify_ssl,
            syslog_alerts: self.syslog_alerts,
            temp_warn_c: self.temp_warn_c,
            temp_crit_c: self.temp_crit_c,
            rx_warn_dbm: self.rx_warn_dbm,
            rx_crit_dbm: self.rx_crit_dbm,
        };
        let mut v = vec![primary];
        v.extend(self.extra_instances.iter().cloned());
        v
    }
}

/// Per-instance state file locations.
struct Paths {
    cache: String,
    history: String,
    alerts: String,
    session: String,
}

fn paths_for(tag: &str) -> Paths {
    if tag.is_empty() {
        Paths {
            cache: DEFAULT_CACHE_PATH.to_string(),
            history: DEFAULT_HISTORY_PATH.to_string(),
            alerts: DEFAULT_ALERT_STATE_PATH.to_string(),
            session: "/var/run/huawei_fibre_modem_session.json".to_string(),
        }
    } else {
        Paths {
            cache: format!("/var/run/huawei_fibre_modem_{tag}_cache.json"),
            history: format!("/var/db/huawei_fibre_modem_{tag}_history.json"),
            alerts: format!("/var/run/huawei_fibre_modem_{tag}_alert_state.json"),
            session: format!("/var/run/huawei_fibre_modem_{tag}_session.json"),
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
    /// Per-Ethernet-port counters at sample time (throughput rates are derived
    /// between consecutive samples). Defaults keep pre-0.7 history files loadable.
    #[serde(default)]
    ports: BTreeMap<String, PortSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PortSample {
    rx_bytes: u64,
    tx_bytes: u64,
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

/// Reused web-session state (item: keep the ONT session alive between polls to
/// halve login/logout churn). Stored in its own 0600 file, never serialized to
/// API consumers.
const SESSION_TTL: i64 = 240;

#[derive(Deserialize)]
struct SessionState {
    cookie: String,
    ts: i64,
}

fn read_session(path: &str) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let st: SessionState = serde_json::from_str(&raw).ok()?;
    if st.cookie.is_empty() || (now_ts() - st.ts) >= SESSION_TTL {
        return None;
    }
    Some(st.cookie)
}

fn write_session(path: &str, cookie: &str) {
    let tmp = format!("{path}.tmp.{}", std::process::id());
    if let Ok(s) = serde_json::to_string(&serde_json::json!({"cookie": cookie, "ts": now_ts()})) {
        if fs::write(&tmp, s).is_ok() {
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            let _ = fs::rename(&tmp, path);
        }
    }
}

/// Full telemetry scrape for one modem instance: tries the cached session first
/// (fresh-login retry on expiry), then records cache/history/alerts. Polling
/// commands keep the ONT session alive for reuse; only failures log out.
fn scrape_instance(
    client: &mut HuaweiClient,
    inst: &InstanceConfig,
    cfg: &Config,
    paths: &Paths,
) -> Result<StatusPayload, String> {
    let scrape = |client: &mut HuaweiClient| -> Result<StatusPayload, String> {
        let st = client.fetch_status(inst)?;
        write_cache(&paths.cache, &st);
        append_history(&st, &paths.history, cfg.history_max_entries, cfg.history_min_interval);
        check_and_emit_alerts(&st, inst, &paths.alerts);
        Ok(st)
    };

    if let Some(cookie) = read_session(&paths.session) {
        client.cookie_sid = Some(cookie);
        if let Ok(st) = scrape(client) {
            if let Some(c) = &client.cookie_sid {
                write_session(&paths.session, c);
            }
            return Ok(st);
        }
        // Stale/expired session: drop it and fall through to a fresh login.
        client.cookie_sid = None;
        let _ = fs::remove_file(&paths.session);
    }

    client.login()?;
    let st = scrape(client)?;
    if let Some(c) = &client.cookie_sid {
        write_session(&paths.session, c);
    }
    Ok(st)
}

fn emit_syslog(priority: &str, msg: &str) {
    let _ = Command::new("/usr/bin/logger")
        .args(["-t", "huaweifibremodem", "-p", &format!("daemon.{priority}"), msg])
        .output();
}

fn check_and_emit_alerts(status: &StatusPayload, inst: &InstanceConfig, alert_state_path: &str) {
    if !inst.syslog_alerts || !status.ok {
        return;
    }
    let mut active: HashMap<String, (&str, String)> = HashMap::new();
    let who = if inst.is_primary() {
        String::new()
    } else {
        format!(" [{}]", inst.inst_name())
    };
    if status.device.pon_state != "O5" {
        active.insert(
            "pon_state".into(),
            ("warning", format!("PON registration state is {} (expected O5){who}", status.device.pon_state)),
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
        if t >= inst.temp_crit_c {
            active.insert("temp".into(), ("err", format!("Optical transceiver temperature critical: {t} C{who}")));
        } else if t >= inst.temp_warn_c {
            active.insert("temp".into(), ("warning", format!("Optical transceiver temperature elevated: {t} C{who}")));
        }
    }
    if status.optical.los_status == Some(1) {
        active.insert(
            "los".into(),
            ("err", format!("LOS (Loss of Signal) alarm active on the optical transceiver{who}")),
        );
    }

    let prev: HashMap<String, String> = fs::read_to_string(&alert_state_path)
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
        let _ = fs::write(&alert_state_path, s);
    }
}

fn append_history(status: &StatusPayload, path: &str, max_entries: usize, min_interval: i64) {
    if !status.ok {
        return;
    }
    let mut entries: Vec<HistoryEntry> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Some(last) = entries.last() {
        if (status.timestamp - last.timestamp) < min_interval {
            return;
        }
    }
    let mut port_samples = BTreeMap::new();
    for p in &status.ports {
        port_samples.insert(
            p.name.clone(),
            PortSample { rx_bytes: p.rx_bytes, tx_bytes: p.tx_bytes },
        );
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
        ports: port_samples,
    });
    if entries.len() > max_entries {
        entries.drain(0..entries.len() - max_entries);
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

    // Throughput rates derived between consecutive samples (aggregate and per
    // port). Samples without port data (pre-0.7 history) simply contribute none.
    let mut total_rx_rates: Vec<f64> = Vec::new();
    let mut total_tx_rates: Vec<f64> = Vec::new();
    let mut port_rx: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut port_tx: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for pair in entries.windows(2) {
        let dt = pair[1].timestamp - pair[0].timestamp;
        if dt < 1 {
            continue;
        }
        let mut sum_rx = 0u64;
        let mut sum_tx = 0u64;
        let mut seen = false;
        for (name, cur) in &pair[1].ports {
            if let Some(prev) = pair[0].ports.get(name) {
                if cur.rx_bytes >= prev.rx_bytes {
                    let rx_mbps = (cur.rx_bytes - prev.rx_bytes) as f64 * 8.0 / dt as f64 / 1_000_000.0;
                    let tx_mbps = (cur.tx_bytes.saturating_sub(prev.tx_bytes)) as f64 * 8.0 / dt as f64 / 1_000_000.0;
                    port_rx.entry(name.clone()).or_default().push(rx_mbps);
                    port_tx.entry(name.clone()).or_default().push(tx_mbps);
                    sum_rx += cur.rx_bytes - prev.rx_bytes;
                    sum_tx += cur.tx_bytes.saturating_sub(prev.tx_bytes);
                    seen = true;
                }
            }
        }
        if seen {
            total_rx_rates.push(sum_rx as f64 * 8.0 / dt as f64 / 1_000_000.0);
            total_tx_rates.push(sum_tx as f64 * 8.0 / dt as f64 / 1_000_000.0);
        }
    }
    let port_rates: serde_json::Map<String, serde_json::Value> = port_rx
        .keys()
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .map(|name| {
            let rx = port_rx.get(&name).cloned().unwrap_or_default();
            let tx = port_tx.get(&name).cloned().unwrap_or_default();
            (
                name,
                serde_json::json!({"rx_mbps": stats(rx), "tx_mbps": stats(tx)}),
            )
        })
        .collect();

    serde_json::json!({
        "ok": true,
        "count": entries.len(),
        "summary": {
            "rx_power_dbm": stats(rx_vals),
            "tx_power_dbm": stats(tx_vals),
            "temperature_c": stats(temp_vals),
            "throughput_mbps": {
                "rx": stats(total_rx_rates),
                "tx": stats(total_tx_rates),
            },
            "port_rates": port_rates,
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

    /// True when the body is the login page (session expired / not authenticated).
    fn looks_like_login(body: &str) -> bool {
        let b = body.to_lowercase();
        b.contains("login.cgi") || b.contains("/asp/getrandcount") || b.contains("locklefttime")
    }

    fn get_any(&mut self, paths: &[&str]) -> Result<String, String> {
        let mut last_err = String::from("No endpoints specified");
        for path in paths {
            match self.get(path) {
                // A login page is a 200 response, so treat it as an auth failure
                // rather than telemetry; this keeps reused-session scrapes honest.
                Ok(body) if !body.is_empty() && !Self::looks_like_login(&body) => return Ok(body),
                Ok(_) => last_err = format!("Empty or unauthenticated response from {path}"),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    /// Override the modem-reference Rx health with user-configured dBm thresholds
    /// when they are stricter (Rx power *below* warn/crit is bad).
    fn apply_rx_thresholds(opt: &mut OpticalInfo, rx_warn_dbm: f64, rx_crit_dbm: f64) {
        let Some(rx) = opt.rx_power_dbm else {
            return;
        };
        let threshold_status = if rx <= rx_crit_dbm {
            "crit"
        } else if rx <= rx_warn_dbm {
            "warn"
        } else {
            return;
        };
        let sev = |s: &str| match s {
            "crit" => 3,
            "warn" => 2,
            "ok" => 1,
            _ => 0,
        };
        if sev(threshold_status) > sev(&opt.rx_status) {
            opt.rx_status = threshold_status.to_string();
        }
    }

    fn fetch_status(&mut self, inst: &InstanceConfig) -> Result<StatusPayload, String> {
        let temp_warn = inst.temp_warn_c;
        let temp_crit = inst.temp_crit_c;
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
        let (ont_auth, _) = self.ont_auth();
        let lan_dhcp = self
            .get(provisioning::LAN_PAGE)
            .map(|h| parse_lan_dhcp_page(&h))
            .unwrap_or_default();
        let mac_filter = self
            .get(provisioning::MAC_PAGE)
            .map(|page| {
                let mut filter = parse_mac_filter_page(&page);
                if filter.supported {
                    filter.opnsense_mac = self.opnsense_mac(&page);
                }
                filter
            })
            .unwrap_or_default();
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

        // WLAN status (router-mode models only; bridge ONTs simply won't serve
        // these pages and WifiInfo stays unsupported).
        let mut wifi = self
            .get_any(&[
                "/html/wlan/basicsettings/wlanbasicsettings.asp",
                "/html/ssmp/wlan/wlanbasicsettings.asp",
            ])
            .map(|h| parse_wlan_page(&h))
            .unwrap_or_default();
        if wifi.supported {
            if let Some(n) = self
                .get("/html/wlan/hostinfo/wlanhostinfo.asp")
                .ok()
                .and_then(|h| parse_wlan_hostinfo_page(&h))
            {
                wifi.client_count = Some(n);
            }
        }

        let mut optical = optical;
        Self::apply_rx_thresholds(&mut optical, inst.rx_warn_dbm, inst.rx_crit_dbm);

        Ok(StatusPayload {
            ok: true,
            timestamp: now_ts(),
            cached: false,
            modem_url: self.base_url.clone(),
            instance: inst.inst_name().to_string(),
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
            wifi,
        })
    }

    fn fetch_logs(&mut self, include_login_entries: bool) -> Result<serde_json::Value, String> {
        let html = self.get_any(&[
            "/html/ssmp/userlog/normallogview.asp",
            "/html/ssmp/userlog/logview.asp",
        ])?;
        let all = parse_userlog_page(&html);
        let (lines, hidden) = if include_login_entries {
            (all, 0)
        } else {
            // Hide the login/logout entries our own periodic scrapes produce.
            let kept: Vec<String> = all
                .iter()
                .filter(|l| !is_login_session_entry(l))
                .cloned()
                .collect();
            let hidden = all.len() - kept.len();
            (kept, hidden)
        };
        Ok(serde_json::json!({
            "ok": true,
            "timestamp": now_ts(),
            "count": lines.len(),
            "hidden_login_entries": hidden,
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
    let mut cache_override: Option<String> = None;
    let mut lock_path = DEFAULT_LOCK_PATH.to_string();
    let mut history_override: Option<String> = None;
    let mut instance_sel = String::new();
    let mut force = false;
    let mut exit_code_on_unhealthy = false;
    let mut pos: Vec<String> = Vec::new();

    let mut i = 0;
    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--config" if i + 1 < raw_args.len() => {
                config_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--cache" if i + 1 < raw_args.len() => {
                cache_override = Some(raw_args[i + 1].clone());
                i += 2;
            }
            "--lock" if i + 1 < raw_args.len() => {
                lock_path = raw_args[i + 1].clone();
                i += 2;
            }
            "--history" if i + 1 < raw_args.len() => {
                history_override = Some(raw_args[i + 1].clone());
                i += 2;
            }
            "--instance" if i + 1 < raw_args.len() => {
                instance_sel = raw_args[i + 1].clone();
                i += 2;
            }
            "--force" => {
                force = true;
                i += 1;
            }
            "--exit-code" => {
                exit_code_on_unhealthy = true;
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

    let sel_tag = sanitize_tag(if instance_sel.is_empty() || instance_sel.eq_ignore_ascii_case("modem") {
        ""
    } else {
        &instance_sel
    });
    let mut hist_paths = paths_for(&sel_tag);
    if let Some(h) = &history_override {
        hist_paths.history = h.clone();
    }

    if cmd == "history" {
        println!("{}", read_history(&hist_paths.history));
        return;
    }
    if cmd == "clear-history" {
        let _ = fs::remove_file(&hist_paths.history);
        println!("{}", serde_json::json!({"ok": true, "message": "Signal history cleared."}));
        return;
    }

    let cfg = load_config(&config_path);
    let insts = cfg.resolve_instances();

    // Prometheus metrics aggregate every enabled modem instance (each labeled
    // with ont="<instance>").
    if cmd == "metrics" {
        let enabled: Vec<&InstanceConfig> = insts.iter().filter(|i| i.enabled).collect();
        if enabled.is_empty() {
            print!("{}", format_prometheus_metrics(None, None));
            return;
        }
        let mut out = String::new();
        for inst in &enabled {
            let paths = paths_for(&inst.tag());
            if !force {
                if let Some(cached) = read_cache(&paths.cache, inst.cache_ttl)
                    .filter(|data| data.modem_url == inst.modem_url.trim_end_matches('/'))
                {
                    out.push_str(&format_prometheus_metrics(Some(&cached), Some(inst.inst_name())));
                    continue;
                }
            }
            let _lock = acquire_lock(&lock_path);
            let mut client =
                HuaweiClient::new(&inst.modem_url, &inst.username, &inst.password, inst.timeout, inst.verify_ssl);
            match scrape_instance(&mut client, inst, &cfg, &paths) {
                Ok(st) => out.push_str(&format_prometheus_metrics(Some(&st), Some(inst.inst_name()))),
                Err(_) => out.push_str(&format_prometheus_metrics(None, Some(inst.inst_name()))),
            }
        }
        let _ = std::io::stdout().write_all(out.as_bytes());
        return;
    }

    // Everything else targets one modem instance (primary by default).
    let inst = if instance_sel.is_empty() {
        match insts.iter().find(|i| i.enabled).or_else(|| insts.first()) {
            Some(i) => i.clone(),
            None => {
                println!("{}", serde_json::json!({"ok": false, "error": "No modem instances configured."}));
                return;
            }
        }
    } else {
        match insts.iter().find(|i| i.inst_name().eq_ignore_ascii_case(&instance_sel)) {
            Some(i) => i.clone(),
            None => {
                println!(
                    "{}",
                    serde_json::json!({"ok": false, "error": format!("Unknown modem instance: {instance_sel}")})
                );
                return;
            }
        }
    };
    if !inst.enabled && cmd != "test" {
        println!("{}", serde_json::json!({"ok": false, "error": "Huawei Fibre Modem plugin is disabled in Settings."}));
        return;
    }
    if (inst.username.is_empty() || inst.password.is_empty()) && cmd != "test" {
        println!(
            "{}",
            serde_json::json!({"ok": false, "error": "Modem credentials are not configured. Set Username and Password in Settings."})
        );
        return;
    }

    let mut paths = paths_for(&inst.tag());
    if let Some(h) = &history_override {
        paths.history = h.clone();
    }
    let cache_path = cache_override.unwrap_or_else(|| paths.cache.clone());
    paths.cache = cache_path.clone();

    if matches!(cmd, "status" | "health") && !force {
        if let Some(cached) = read_cache(&paths.cache, inst.cache_ttl)
            .filter(|data| data.modem_url == inst.modem_url.trim_end_matches('/'))
        {
            if cmd == "health" {
                let summary = build_health_summary(&cached);
                let healthy = summary["healthy"].as_bool().unwrap_or(false);
                println!("{summary}");
                if exit_code_on_unhealthy && !healthy {
                    std::process::exit(1);
                }
            } else {
                println!("{}", serde_json::to_string(&cached).unwrap());
            }
            return;
        }
    }

    // Polling commands go through the session-reusing scrape path and never
    // log out, so the ONT session stays warm for the next poll.
    if matches!(cmd, "status" | "health") {
        let _lock = acquire_lock(&lock_path);
        let mut client =
            HuaweiClient::new(&inst.modem_url, &inst.username, &inst.password, inst.timeout, inst.verify_ssl);
        let t0 = Instant::now();
        match scrape_instance(&mut client, &inst, &cfg, &paths) {
            Ok(st) => {
                if cmd == "health" {
                    let mut summary = build_health_summary(&st);
                    summary["latency_ms"] = serde_json::json!(t0.elapsed().as_millis() as u64);
                    let healthy = summary["healthy"].as_bool().unwrap_or(false);
                    println!("{summary}");
                    if exit_code_on_unhealthy && !healthy {
                        std::process::exit(1);
                    }
                } else {
                    println!("{}", serde_json::to_string(&st).unwrap());
                }
            }
            Err(err) => {
                if cmd == "health" {
                    println!("{}", serde_json::json!({"ok": false, "healthy": false, "issues": [err]}));
                    if exit_code_on_unhealthy {
                        std::process::exit(1);
                    }
                } else {
                    println!("{}", serde_json::json!({"ok": false, "error": err, "timestamp": now_ts()}));
                }
            }
        }
        return;
    }

    let lock = acquire_lock(&lock_path);
    if lock.is_none() && matches!(cmd, "mac-filter" | "set-lan" | "ploam-password") {
        println!("{}", serde_json::json!({"ok": false, "error": "Modem is busy. Try again shortly."}));
        return;
    }
    let mut client = HuaweiClient::new(&inst.modem_url, &inst.username, &inst.password, inst.timeout, inst.verify_ssl);
    let t0 = Instant::now();

    let run = (|| -> Result<String, String> {
        client.login()?;
        match cmd {
            "test" => {
                let st = client.fetch_status(&inst)?;
                write_cache(&cache_path, &st);
                append_history(&st, &paths.history, cfg.history_max_entries, cfg.history_min_interval);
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
            "logs" => {
                let raw = args.iter().any(|a| a == "raw");
                Ok(client.fetch_logs(raw)?.to_string())
            }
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
            "ploam-password" => {
                let (_, password) = client.ont_auth();
                let password = password.ok_or("The modem did not provide a PLOAM password.")?;
                Ok(serde_json::json!({"ok": true, "password": provisioning::display_ploam_password(password)}).to_string())
            }
            "mac-filter" | "set-lan" => {
                let result = if cmd == "mac-filter" {
                    client.update_mac_filter(args)
                } else if let [expected_url, ip, mask] = args {
                    if expected_url != &client.base_url {
                        return Err("The plugin connection settings changed. Refresh and try again.".into());
                    }
                    client.update_lan(ip, mask)
                } else {
                    return Err("Expected the current modem URL, LAN address and subnet mask.".into());
                };
                let _ = fs::remove_file(&cache_path);
                let _ = fs::remove_file(&paths.session);
                Ok(result?.to_string())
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
        Ok(out) => println!("{out}"),
        Err(err) => {
            println!("{}", serde_json::json!({"ok": false, "error": err, "timestamp": now_ts()}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_history_throughput_rates() {
        let mut e0 = HistoryEntry {
            timestamp: 1000,
            pon_state: "O5".into(),
            rx_power_dbm: Some(-18.0),
            tx_power_dbm: Some(2.0),
            temperature_c: Some(41.0),
            voltage_v: Some(3.3),
            bias_ma: Some(20.0),
            cpu_percent: Some(3),
            memory_percent: Some(45),
            ports: BTreeMap::new(),
        };
        e0.ports.insert("LAN1".into(), PortSample { rx_bytes: 0, tx_bytes: 0 });
        let mut e1 = e0.clone();
        e1.timestamp = 1060; // 60s later
        e1.ports.insert(
            "LAN1".into(),
            PortSample { rx_bytes: 750_000, tx_bytes: 150_000 }, // deltas -> 0.1 Mbps rx / 0.02 Mbps tx
        );
        let dir = std::env::temp_dir().join("hfm_hist_test");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("history.json");
        let _ = fs::write(&path, serde_json::to_string(&vec![e0, e1]).unwrap());

        let out = read_history(path.to_str().unwrap());
        assert_eq!(out["count"], 2);
        let rx = out["summary"]["throughput_mbps"]["rx"]["avg"].as_f64().unwrap();
        let tx = out["summary"]["throughput_mbps"]["tx"]["avg"].as_f64().unwrap();
        assert!((rx - 0.1).abs() < 0.001, "rx rate {rx}");
        assert!((tx - 0.02).abs() < 0.001, "tx rate {tx}");
        let pr = out["summary"]["port_rates"]["LAN1"]["rx_mbps"]["avg"].as_f64().unwrap();
        assert!((pr - 0.1).abs() < 0.001);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_rx_threshold_override() {
        let mut opt = OpticalInfo {
            rx_power_dbm: Some(-29.5),
            rx_status: "ok".into(),
            ..Default::default()
        };
        HuaweiClient::apply_rx_thresholds(&mut opt, -25.0, -28.0);
        assert_eq!(opt.rx_status, "crit");

        let mut opt2 = OpticalInfo { rx_power_dbm: Some(-26.0), rx_status: "ok".into(), ..Default::default() };
        HuaweiClient::apply_rx_thresholds(&mut opt2, -25.0, -28.0);
        assert_eq!(opt2.rx_status, "warn");

        // Modem-ref severity wins if already worse.
        let mut opt3 = OpticalInfo { rx_power_dbm: Some(-26.0), rx_status: "crit".into(), ..Default::default() };
        HuaweiClient::apply_rx_thresholds(&mut opt3, -25.0, -28.0);
        assert_eq!(opt3.rx_status, "crit");
    }
}
