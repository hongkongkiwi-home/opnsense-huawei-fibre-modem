#!/usr/local/bin/python3
# Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
# All rights reserved.
# SPDX-License-Identifier: BSD-2-Clause

"""Huawei EchoLife / OptiXstar ONT client for OPNsense (os-huawei-fibre-modem)."""

import argparse
import base64
import fcntl
import http.cookiejar
import json
import os
import re
import ssl
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional, Tuple

DEFAULT_CONFIG_PATH = "/usr/local/etc/huawei-fibre-modem/config.json"
DEFAULT_CACHE_PATH = "/var/run/huawei_fibre_modem_cache.json"
DEFAULT_LOCK_PATH = "/var/run/huawei_fibre_modem.lock"
DEFAULT_HISTORY_PATH = "/var/db/huawei_fibre_modem_history.json"
DEFAULT_ALERT_STATE_PATH = "/var/run/huawei_fibre_modem_alert_state.json"

MAX_HISTORY_ENTRIES = 288
HISTORY_MIN_INTERVAL = 60

SPEED_MAP = {
    "0": ("10 Mbps", 10),
    "1": ("100 Mbps", 100),
    "2": ("1 Gbps", 1000),
    "3": ("2.5 Gbps", 2500),
    "4": ("10 Gbps", 10000),
    "6": ("5 Gbps", 5000),
    "7": ("25 Gbps", 25000),
    "10": ("10 Mbps", 10),
    "100": ("100 Mbps", 100),
    "1000": ("1 Gbps", 1000),
    "2500": ("2.5 Gbps", 2500),
    "5000": ("5 Gbps", 5000),
    "10000": ("10 Gbps", 10000),
}

DUPLEX_MAP = {
    "0": "Half",
    "1": "Full",
    "2": "Auto",
}

UINT32 = 1 << 32


def decode_hw_str(value: str) -> str:
    """Decode Huawei JS \\xNN hex escapes and trim whitespace."""
    if not value:
        return ""
    decoded = re.sub(r"\\x([0-9a-fA-F]{2})", lambda m: chr(int(m.group(1), 16)), value)
    return decoded.replace("\\r\\n", "\n").replace("\\n", "\n").strip()


def parse_js_args(raw_args: str) -> List[str]:
    """Parse comma-separated quoted JS constructor arguments."""
    args: List[str] = []
    for m in re.finditer(r'"((?:\\.|[^"\\])*)"|\'((?:\\.|[^\'\\])*)\'|([^,\s]+)', raw_args):
        if m.group(1) is not None:
            args.append(decode_hw_str(m.group(1)))
        elif m.group(2) is not None:
            args.append(decode_hw_str(m.group(2)))
        else:
            args.append(m.group(3).strip())
    return args


def to_float(val: str) -> Optional[float]:
    try:
        cleaned = val.strip().split()[0]
        if cleaned in ("--", "", "N/A", "null"):
            return None
        return float(cleaned)
    except (ValueError, IndexError, AttributeError):
        return None


def to_int(val: str) -> Optional[int]:
    try:
        cleaned = val.strip().rstrip("%")
        if cleaned in ("--", "", "N/A", "null"):
            return None
        return int(cleaned)
    except (ValueError, AttributeError):
        return None


def format_uptime(seconds: Optional[int]) -> str:
    if seconds is None or seconds < 0:
        return "Unknown"
    days, rem = divmod(seconds, 86400)
    hours, rem = divmod(rem, 3600)
    minutes, secs = divmod(rem, 60)
    parts = []
    if days:
        parts.append(f"{days}d")
    if hours or days:
        parts.append(f"{hours}h")
    if minutes or hours or days:
        parts.append(f"{minutes}m")
    parts.append(f"{secs}s")
    return " ".join(parts)


def parse_range_ref(ref: str) -> Tuple[Optional[float], Optional[float]]:
    """Parse Huawei reference strings like '-28.0 to -9.0dBm' -> (-28.0, -9.0)."""
    nums = re.findall(r"-?\d+(?:\.\d+)?", ref or "")
    if len(nums) >= 2:
        return float(nums[0]), float(nums[1])
    return None, None


def eval_optical_health(value: Optional[float], ref: str) -> str:
    if value is None:
        return "unknown"
    low, high = parse_range_ref(ref)
    if low is None or high is None:
        return "ok"
    if value < low or value > high:
        return "crit"
    margin = (high - low) * 0.1
    if value < low + margin or value > high - margin:
        return "warn"
    return "ok"


def eval_temp_health(temp: Optional[float], warn_c: float = 60.0, crit_c: float = 70.0) -> str:
    if temp is None:
        return "unknown"
    if temp >= crit_c:
        return "crit"
    if temp >= warn_c:
        return "warn"
    return "ok"


def parse_login_page_lockout(html: str) -> Tuple[int, int]:
    """Return (lock_left_seconds, failed_login_times) from Huawei login page."""
    lock_m = re.search(r"var\s+LockLeftTime\s*=\s*['\"]?(\d+)['\"]?", html)
    times_m = re.search(r"var\s+LoginTimes\s*=\s*['\"]?(\d+)['\"]?", html)
    return (int(lock_m.group(1)) if lock_m else 0, int(times_m.group(1)) if times_m else 0)


def parse_optic_page(html: str) -> Dict[str, Any]:
    out: Dict[str, Any] = {
        "link_status": "unknown",
        "optic_power": "unknown",
        "pon_mode": "unknown",
        "tx_power_dbm": None,
        "rx_power_dbm": None,
        "tx_ref": "",
        "rx_ref": "",
        "tx_status": "unknown",
        "rx_status": "unknown",
        "voltage_mv": None,
        "voltage_v": None,
        "temperature_c": None,
        "bias_ma": None,
        "vendor_name": "",
        "vendor_sn": "",
        "date_code": "",
        "tx_wavelength_nm": None,
        "rx_wavelength_nm": None,
        "max_distance_km": None,
        "los_status": None,
        "olt_budget_class": "",
        "olt_tx_power_dbm": None,
        "olt_pon_id": "",
        "pon_stats": {},
    }

    m = re.search(r"var\s+ontPonMode\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["pon_mode"] = m.group(1).upper()

    m = re.search(r"var\s+opticPower\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["optic_power"] = m.group(1)

    m = re.search(r"var\s+opticTxRxRef\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        parts = m.group(1).split(":")
        if len(parts) >= 2:
            out["tx_ref"] = parts[0].strip()
            out["rx_ref"] = parts[1].strip()

    m = re.search(r"new\s+stOpticInfo\(([^\)]+)\)", html)
    if m:
        args = parse_js_args(m.group(1))
        if len(args) >= 7:
            out["link_status"] = args[1]
            out["tx_power_dbm"] = to_float(args[2])
            out["rx_power_dbm"] = to_float(args[3])
            out["voltage_mv"] = to_int(args[4])
            if out["voltage_mv"] is not None:
                out["voltage_v"] = round(out["voltage_mv"] / 1000.0, 3)
            out["temperature_c"] = to_float(args[5])
            out["bias_ma"] = to_float(args[6])
        if len(args) >= 11:
            out["vendor_name"] = args[9]
            out["vendor_sn"] = args[10]
        if len(args) >= 16:
            out["date_code"] = args[11]
            out["tx_wavelength_nm"] = to_int(args[12])
            out["rx_wavelength_nm"] = to_int(args[13])
            out["max_distance_km"] = to_int(args[14])
            out["los_status"] = to_int(args[15])

    out["tx_status"] = eval_optical_health(out["tx_power_dbm"], out["tx_ref"])
    out["rx_status"] = eval_optical_health(out["rx_power_dbm"], out["rx_ref"])

    m = re.search(r"new\s+stOLTOpticInfo\(([^\)]+)\)", html)
    if m:
        args = parse_js_args(m.group(1))
        if len(args) >= 4:
            out["olt_budget_class"] = args[1]
            out["olt_tx_power_dbm"] = to_float(args[2])
            out["olt_pon_id"] = args[3]

    m = re.search(r"new\s+stStats\(([^\)]+)\)", html)
    if m:
        args = parse_js_args(m.group(1))
        if len(args) >= 8:
            out["pon_stats"] = {
                "errors_sent": to_int(args[1]) or 0,
                "errors_received": to_int(args[2]) or 0,
                "discard_packets_received": to_int(args[3]) or 0,
                "bytes_sent": to_int(args[4]) or 0,
                "bytes_received": to_int(args[5]) or 0,
                "packets_sent": to_int(args[6]) or 0,
                "packets_received": to_int(args[7]) or 0,
            }

    return out


def parse_device_page(html: str) -> Dict[str, Any]:
    out: Dict[str, Any] = {
        "model": "",
        "vendor_id": "",
        "serial_number": "",
        "hardware_version": "",
        "software_version": "",
        "release_time": "",
        "mac": "",
        "description": "",
        "cpu_percent": None,
        "memory_percent": None,
        "uptime_seconds": None,
        "uptime_human": "Unknown",
        "system_time": "",
        "ont_id": "",
        "pon_state": "Unknown",
        "pon_mode": "",
    }

    m = re.search(r"new\s+stDeviceInfo\(([^\)]+)\)", html)
    if m:
        args = parse_js_args(m.group(1))
        if len(args) >= 9:
            out["serial_number"] = args[1]
            out["hardware_version"] = args[2]
            out["software_version"] = args[3]
            out["model"] = args[4]
            out["vendor_id"] = args[5]
            out["release_time"] = args[6]
            out["mac"] = args[7]
            out["description"] = args[8]

    m = re.search(r"new\s+ONTInfo\(([^\)]+)\)", html)
    if m:
        args = parse_js_args(m.group(1))
        if len(args) >= 3:
            out["ont_id"] = args[1]
            out["pon_state"] = args[2]

    m = re.search(r"var\s+cpuUsed\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["cpu_percent"] = to_int(m.group(1))

    m = re.search(r"var\s+memUsed\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["memory_percent"] = to_int(m.group(1))

    m = re.search(r"var\s+dev_uptime\s*=\s*['\"](\d+)['\"]", html)
    if m:
        out["uptime_seconds"] = int(m.group(1))
        out["uptime_human"] = format_uptime(out["uptime_seconds"])

    m = re.search(r"var\s+systemdsttime\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["system_time"] = m.group(1)

    m = re.search(r"var\s+ontPonMode\s*=\s*['\"]([^'\"]+)['\"]", html)
    if m:
        out["pon_mode"] = m.group(1).upper()

    return out


def parse_eth_page(html: str) -> List[Dict[str, Any]]:
    ports: Dict[int, Dict[str, Any]] = {}

    for m in re.finditer(r"new\s+GEInfo\(([^\)]+)\)", html):
        args = parse_js_args(m.group(1))
        if len(args) < 4:
            continue
        pm = re.search(r"LANPort\.(\d+)", args[0])
        if not pm:
            continue
        port_num = int(pm.group(1))
        mode_raw, speed_raw, status_raw = args[1], args[2], args[3]
        is_up = status_raw == "1"
        speed_label, speed_mbps = SPEED_MAP.get(speed_raw, ("Down" if not is_up else speed_raw, 0))
        if not is_up:
            speed_label, speed_mbps = "Down", 0
        ports[port_num] = {
            "port": port_num,
            "name": f"LAN{port_num}",
            "up": is_up,
            "status": "Up" if is_up else "Down",
            "duplex": DUPLEX_MAP.get(mode_raw, "Unknown") if is_up else "-",
            "speed": speed_label,
            "speed_mbps": speed_mbps,
            "tx_packets": 0,
            "tx_bytes": 0,
            "tx_bad_bytes": 0,
            "rx_packets": 0,
            "rx_bytes": 0,
            "rx_bad_bytes": 0,
        }

    for m in re.finditer(r"new\s+LANStats\(([^\)]+)\)", html):
        args = parse_js_args(m.group(1))
        if len(args) < 13:
            continue
        pm = re.search(r"LANPort\.(\d+)", args[0])
        if not pm:
            continue
        port_num = int(pm.group(1))
        if port_num not in ports:
            ports[port_num] = {
                "port": port_num,
                "name": f"LAN{port_num}",
                "up": False,
                "status": "Down",
                "duplex": "-",
                "speed": "Down",
                "speed_mbps": 0,
            }

        def u64(lo: str, hi: str) -> int:
            return (to_int(hi) or 0) * UINT32 + (to_int(lo) or 0)

        ports[port_num]["tx_packets"] = u64(args[1], args[2])
        ports[port_num]["tx_bytes"] = u64(args[3], args[4]) + u64(args[5], args[6])
        ports[port_num]["tx_bad_bytes"] = u64(args[5], args[6])
        ports[port_num]["rx_packets"] = u64(args[7], args[8])
        ports[port_num]["rx_bytes"] = u64(args[9], args[10]) + u64(args[11], args[12])
        ports[port_num]["rx_bad_bytes"] = u64(args[11], args[12])

    return [ports[k] for k in sorted(ports.keys())]


def parse_led_page(html: str) -> Dict[str, Any]:
    m = re.search(r"var\s+EnableLedSwitch\s*=\s*['\"](\d+)['\"]", html)
    mode = int(m.group(1)) if m else None
    mode_map = {0: "enabled", 1: "disabled", 2: "scheduled"}
    return {
        "switch_mode": mode,
        "mode_text": mode_map.get(mode, "unknown") if mode is not None else "unknown",
        "enabled": mode == 0 if mode is not None else None,
    }


def parse_userlog_page(html: str) -> List[str]:
    m = re.search(r'getElementById\(["\']logarea["\']\)\.value\s*=\s*[\'"]([^\'"]*)[\'"]', html)
    if not m:
        return []
    raw = decode_hw_str(m.group(1))
    return [line for line in raw.splitlines() if line.strip()]


def minutes_to_hhmm(mins: Optional[int]) -> str:
    if mins is None or mins < 0:
        return "00:00"
    h, m = divmod(int(mins) % 1440, 60)
    return f"{h:02d}:{m:02d}"


def parse_autoreboot_page(html: str) -> Dict[str, Any]:
    out: Dict[str, Any] = {
        "supported": False,
        "enabled": False,
        "running_days": 15,
        "start_minutes": 120,
        "end_minutes": 330,
        "start_time": "02:00",
        "end_time": "05:30",
        "traffic_keep_time": 30,
        "traffic_limit": 1000,
        "enable_traffic": True,
    }
    m = re.search(r"new\s+stEnableReboot\(([^\)]+)\)", html)
    if not m:
        return out
    args = parse_js_args(m.group(1))
    if len(args) >= 8:
        out["supported"] = True
        out["enabled"] = args[1] == "1"
        out["running_days"] = to_int(args[2]) or 15
        out["start_minutes"] = to_int(args[3]) if to_int(args[3]) is not None else 120
        out["end_minutes"] = to_int(args[4]) if to_int(args[4]) is not None else 330
        out["start_time"] = minutes_to_hhmm(out["start_minutes"])
        out["end_time"] = minutes_to_hhmm(out["end_minutes"])
        out["traffic_keep_time"] = to_int(args[5]) or 30
        out["traffic_limit"] = to_int(args[6]) or 1000
        out["enable_traffic"] = args[7] == "1"
    return out


def build_health_summary(status: Dict[str, Any]) -> Dict[str, Any]:
    if not status.get("ok"):
        return {
            "ok": False,
            "healthy": False,
            "issues": [status.get("error", "Modem unreachable")],
        }
    dev = status.get("device", {})
    opt = status.get("optical", {})
    issues: List[str] = []
    if dev.get("pon_state") != "O5":
        issues.append(f"PON state is {dev.get('pon_state')} (expected O5)")
    if opt.get("rx_status") in ("warn", "crit"):
        issues.append(f"Rx power {opt.get('rx_power_dbm')} dBm ({opt.get('rx_status')})")
    if opt.get("tx_status") in ("warn", "crit"):
        issues.append(f"Tx power {opt.get('tx_power_dbm')} dBm ({opt.get('tx_status')})")
    if opt.get("temp_status") in ("warn", "crit"):
        issues.append(f"Temperature {opt.get('temperature_c')} C ({opt.get('temp_status')})")
    return {
        "ok": True,
        "healthy": len(issues) == 0,
        "timestamp": status.get("timestamp"),
        "model": dev.get("model"),
        "pon_state": dev.get("pon_state"),
        "rx_status": opt.get("rx_status"),
        "tx_status": opt.get("tx_status"),
        "temp_status": opt.get("temp_status"),
        "issues": issues,
    }


def emit_syslog(priority: str, message: str) -> None:
    """Log alert to OPNsense syslog under tag huaweifibremodem."""
    try:
        subprocess.run(
            ["/usr/bin/logger", "-t", "huaweifibremodem", "-p", f"daemon.{priority}", message],
            check=False,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            timeout=3,
        )
    except Exception:
        pass


def check_and_emit_alerts(status: Dict[str, Any], cfg: Dict[str, Any], state_path: str = DEFAULT_ALERT_STATE_PATH) -> None:
    if not cfg.get("syslog_alerts", True) or not status.get("ok"):
        return

    dev = status.get("device", {})
    opt = status.get("optical", {})
    temp_warn = float(cfg.get("temp_warn_c", 60))
    temp_crit = float(cfg.get("temp_crit_c", 70))

    active_alerts: Dict[str, Tuple[str, str]] = {}
    pon_state = dev.get("pon_state", "Unknown")
    if pon_state != "O5":
        active_alerts["pon_state"] = ("warning", f"PON registration state is {pon_state} (expected O5)")

    if opt.get("rx_status") in ("warn", "crit"):
        prio = "err" if opt["rx_status"] == "crit" else "warning"
        active_alerts["rx_power"] = (prio, f"Optical Rx power {opt.get('rx_power_dbm')} dBm ({opt['rx_status']}, ref {opt.get('rx_ref')})")

    if opt.get("tx_status") in ("warn", "crit"):
        prio = "err" if opt["tx_status"] == "crit" else "warning"
        active_alerts["tx_power"] = (prio, f"Optical Tx power {opt.get('tx_power_dbm')} dBm ({opt['tx_status']}, ref {opt.get('tx_ref')})")

    temp = opt.get("temperature_c")
    if temp is not None:
        if temp >= temp_crit:
            active_alerts["temp"] = ("err", f"Optical transceiver temperature critical: {temp} C (>= {temp_crit} C)")
        elif temp >= temp_warn:
            active_alerts["temp"] = ("warning", f"Optical transceiver temperature elevated: {temp} C (>= {temp_warn} C)")

    prev: Dict[str, str] = {}
    try:
        if os.path.exists(state_path):
            with open(state_path, "r", encoding="utf-8") as fh:
                prev = json.load(fh)
    except Exception:
        prev = {}

    for key, (prio, msg) in active_alerts.items():
        if prev.get(key) != msg:
            emit_syslog(prio, msg)

    for key in list(prev.keys()):
        if key not in active_alerts:
            emit_syslog("notice", f"Alert cleared: {key}")

    try:
        new_state = {k: v[1] for k, v in active_alerts.items()}
        with open(state_path, "w", encoding="utf-8") as fh:
            json.dump(new_state, fh)
    except Exception:
        pass


def append_history(status: Dict[str, Any], history_path: str = DEFAULT_HISTORY_PATH) -> None:
    if not status.get("ok"):
        return
    dev = status.get("device", {})
    opt = status.get("optical", {})
    ts = int(status.get("timestamp", time.time()))
    entry = {
        "timestamp": ts,
        "pon_state": dev.get("pon_state"),
        "rx_power_dbm": opt.get("rx_power_dbm"),
        "tx_power_dbm": opt.get("tx_power_dbm"),
        "temperature_c": opt.get("temperature_c"),
        "voltage_v": opt.get("voltage_v"),
        "bias_ma": opt.get("bias_ma"),
        "cpu_percent": dev.get("cpu_percent"),
        "memory_percent": dev.get("memory_percent"),
    }
    try:
        entries: List[Dict[str, Any]] = []
        if os.path.exists(history_path):
            with open(history_path, "r", encoding="utf-8") as fh:
                loaded = json.load(fh)
                if isinstance(loaded, list):
                    entries = loaded
        if entries and (ts - int(entries[-1].get("timestamp", 0))) < HISTORY_MIN_INTERVAL:
            return
        entries.append(entry)
        entries = entries[-MAX_HISTORY_ENTRIES:]
        os.makedirs(os.path.dirname(history_path) or "/tmp", exist_ok=True)
        tmp = f"{history_path}.tmp.{os.getpid()}"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump(entries, fh)
        os.replace(tmp, history_path)
    except Exception:
        pass


def read_history(history_path: str = DEFAULT_HISTORY_PATH) -> Dict[str, Any]:
    entries: List[Dict[str, Any]] = []
    try:
        if os.path.exists(history_path):
            with open(history_path, "r", encoding="utf-8") as fh:
                loaded = json.load(fh)
                if isinstance(loaded, list):
                    entries = loaded
    except Exception:
        entries = []

    def stats(key: str) -> Dict[str, Optional[float]]:
        vals = [e[key] for e in entries if e.get(key) is not None]
        if not vals:
            return {"min": None, "max": None, "avg": None}
        return {
            "min": round(min(vals), 2),
            "max": round(max(vals), 2),
            "avg": round(sum(vals) / len(vals), 2),
        }

    return {
        "ok": True,
        "count": len(entries),
        "summary": {
            "rx_power_dbm": stats("rx_power_dbm"),
            "tx_power_dbm": stats("tx_power_dbm"),
            "temperature_c": stats("temperature_c"),
        },
        "entries": entries,
    }


def clear_history(history_path: str = DEFAULT_HISTORY_PATH) -> Dict[str, Any]:
    try:
        if os.path.exists(history_path):
            os.unlink(history_path)
        return {"ok": True, "message": "Signal history cleared."}
    except Exception as exc:
        return {"ok": False, "error": str(exc)}


class HuaweiONTClient:
    def __init__(self, base_url: str, username: str, password: str, timeout: int = 8, verify_ssl: bool = False):
        self.base_url = base_url.rstrip("/")
        self.username = username
        self.password = password
        self.timeout = max(2, min(int(timeout), 30))
        self.cj = http.cookiejar.CookieJar()
        handlers: List[Any] = [urllib.request.HTTPCookieProcessor(self.cj)]
        if self.base_url.startswith("https://") and not verify_ssl:
            ctx = ssl.create_default_context()
            ctx.check_hostname = False
            ctx.verify_mode = ssl.CERT_NONE
            handlers.append(urllib.request.HTTPSHandler(context=ctx))
        self.opener = urllib.request.build_opener(*handlers)
        self._logged_in = False

    def _request(self, path: str, data: Optional[Dict[str, str]] = None, headers: Optional[Dict[str, str]] = None) -> str:
        url = f"{self.base_url}{path}"
        encoded = urllib.parse.urlencode(data).encode("utf-8") if data is not None else None
        method = "POST" if data is not None else "GET"
        req = urllib.request.Request(url, data=encoded, method=method)
        req.add_header("User-Agent", "OPNsense-HuaweiFibreModem/0.2")
        if headers:
            for k, v in headers.items():
                req.add_header(k, v)
        with self.opener.open(req, timeout=self.timeout) as resp:
            return resp.read().decode("utf-8-sig", errors="replace")

    def _submit_login(self, encoded_password: str) -> bool:
        token = self._request("/asp/GetRandCount.asp", data={}).strip()
        if not token:
            raise RuntimeError("Failed to retrieve X_HW_Token from modem.")
        body = self._request(
            "/login.cgi",
            data={
                "UserName": self.username,
                "PassWord": encoded_password,
                "Language": "english",
                "x.X_HW_Token": token,
            },
            headers={"Cookie": "Cookie=body:Language:english:id=-1"},
        )
        has_sid = any(c.name == "CookieHttp" and "sid=" in c.value for c in self.cj)
        return has_sid and "login.asp" not in body.lower()

    def login(self) -> None:
        if not self.username or not self.password:
            raise ValueError("Modem username and password must be configured in Settings.")

        # Pre-check login page for active lockout and PBKDF2 requirement
        login_html = self._request("/")
        lock_left, _ = parse_login_page_lockout(login_html)
        if lock_left > 0:
            raise RuntimeError(f"Modem login is temporarily locked out ({lock_left}s remaining).")

        use_pbkdf2 = "DVODACOM2WIFI" in login_html and "cfgMode = 'DVODACOM2WIFI'" in login_html
        if use_pbkdf2:
            tok = self._request("/asp/GetRandCount.asp", data={}).strip()
            pbkdf2_raw = self._request(
                "/getPbkdf2Str.cgi",
                data={"userName": self.username, "passWord": self.password, "x.X_HW_Token": tok},
            ).strip()
            encoded_pw = base64.b64encode(pbkdf2_raw.encode("utf-8")).decode("ascii")
        else:
            encoded_pw = base64.b64encode(self.password.encode("utf-8")).decode("ascii")

        if not self._submit_login(encoded_pw):
            raise RuntimeError("Authentication failed (invalid credentials or modem session limit reached).")
        self._logged_in = True

    def logout(self) -> None:
        if not self._logged_in:
            return
        try:
            tok = self._request("/html/ssmp/common/GetRandToken.asp").strip()
            self._request(
                "/logout.cgi?RequestFile=html/logout.html",
                data={"x.X_HW_Token": tok},
            )
        except Exception:
            pass
        finally:
            self._logged_in = False

    def _get_page_token(self, html: str) -> str:
        m = re.search(r'id=["\']onttoken["\'][^>]*value=["\']([^"\']+)["\']', html)
        if m:
            return m.group(1)
        return self._request("/html/ssmp/common/GetRandToken.asp").strip()

    def fetch_status(self, temp_warn_c: float = 60.0, temp_crit_c: float = 70.0) -> Dict[str, Any]:
        optic_html = self._request("/html/amp/opticinfo/opticinfo.asp")
        device_html = self._request("/html/ssmp/deviceinfo/deviceinfo.asp")
        eth_html = self._request("/html/amp/ethinfo/ethinfo.asp")
        try:
            led_html = self._request("/html/ssmp/ledcfg/ledcfg.asp")
            led = parse_led_page(led_html)
        except Exception:
            led = {"switch_mode": None, "mode_text": "unknown", "enabled": None}

        try:
            reb_html = self._request("/html/ssmp/reboot/reboot.asp")
            auto_reboot = parse_autoreboot_page(reb_html)
        except Exception:
            auto_reboot = {"supported": False}

        optical = parse_optic_page(optic_html)
        optical["temp_warn_c"] = temp_warn_c
        optical["temp_crit_c"] = temp_crit_c
        optical["temp_status"] = eval_temp_health(optical.get("temperature_c"), temp_warn_c, temp_crit_c)

        return {
            "ok": True,
            "timestamp": int(time.time()),
            "cached": False,
            "modem_url": self.base_url,
            "device": parse_device_page(device_html),
            "optical": optical,
            "ports": parse_eth_page(eth_html),
            "led": led,
            "auto_reboot": auto_reboot,
        }

    def fetch_logs(self) -> Dict[str, Any]:
        html = self._request("/html/ssmp/userlog/normallogview.asp")
        lines = parse_userlog_page(html)
        return {
            "ok": True,
            "timestamp": int(time.time()),
            "count": len(lines),
            "lines": lines,
        }

    def set_led(self, enable: bool) -> Dict[str, Any]:
        html = self._request("/html/ssmp/ledcfg/ledcfg.asp")
        tok = self._get_page_token(html)
        val = "0" if enable else "1"
        self._request(
            "/html/ssmp/ledcfg/set.cgi?x=InternetGatewayDevice.X_HW_SSMPPDT.Deviceinfo&RequestFile=html/ssmp/ledcfg/ledcfg.asp",
            data={"x.X_HW_LedSwitch": val, "x.X_HW_Token": tok},
        )
        return {"ok": True, "led_enabled": enable}

    def save_config(self) -> Dict[str, Any]:
        html = self._request("/html/ssmp/cfgfile/cfgfileroot.asp")
        tok = self._get_page_token(html)
        self._request(
            "/html/ssmp/cfgfile/set.cgi?x=InternetGatewayDevice.X_HW_DEBUG.SSP.DBSave&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
            data={"x.X_HW_Token": tok},
        )
        return {"ok": True, "message": "Modem configuration saved to flash."}

    def set_autoreboot(self, enabled: bool, running_days: int, start_min: int, end_min: int, enable_traffic: bool) -> Dict[str, Any]:
        html = self._request("/html/ssmp/reboot/reboot.asp")
        tok = self._get_page_token(html)
        days = max(1, min(int(running_days), 365))
        smin = max(0, min(int(start_min), 1439))
        emin = max(0, min(int(end_min), 1439))
        payload = {
            "x.Enable": "1" if enabled else "0",
            "x.DelayMode": "none",
            "x.RunningDays": str(days),
            "x.RebootStartTime": str(smin),
            "x.RebootEndTime": str(emin),
            "x.EnableTraffic": "1" if enable_traffic else "0",
            "x.X_HW_Token": tok,
        }
        self._request(
            "/html/ssmp/reboot/set.cgi?x=InternetGatewayDevice.X_HW_AutoReboot&RequestFile=html/ssmp/reboot/reboot.asp",
            data=payload,
        )
        return {
            "ok": True,
            "auto_reboot": {
                "enabled": enabled,
                "running_days": days,
                "start_minutes": smin,
                "end_minutes": emin,
                "start_time": minutes_to_hhmm(smin),
                "end_time": minutes_to_hhmm(emin),
                "enable_traffic": enable_traffic,
            },
        }

    def reboot(self) -> Dict[str, Any]:
        html = self._request("/html/ssmp/cfgfile/cfgfileroot.asp")
        tok = self._get_page_token(html)
        try:
            self._request(
                "/html/ssmp/cfgfile/set.cgi?x=InternetGatewayDevice.X_HW_DEBUG.SSP.DBSave&y=InternetGatewayDevice.X_HW_DEBUG.SMP.DM.ResetBoard&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
                data={"x.X_HW_Token": tok},
            )
        except Exception:
            pass
        self._logged_in = False
        return {"ok": True, "message": "Reboot command sent to modem."}


def load_config(path: str) -> Dict[str, Any]:
    if not os.path.exists(path):
        return {
            "enabled": False,
            "modem_url": "http://192.168.100.1",
            "username": "",
            "password": "",
            "timeout": 8,
            "cache_ttl": 30,
            "verify_ssl": False,
            "syslog_alerts": True,
            "temp_warn_c": 60,
            "temp_crit_c": 70,
        }
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def read_cache(path: str, ttl: int) -> Optional[Dict[str, Any]]:
    if ttl <= 0 or not os.path.exists(path):
        return None
    try:
        with open(path, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        if data.get("ok") and (time.time() - data.get("timestamp", 0)) < ttl:
            data["cached"] = True
            return data
    except Exception:
        return None
    return None


def write_cache(path: str, data: Dict[str, Any]) -> None:
    try:
        tmp = f"{path}.tmp.{os.getpid()}"
        with open(tmp, "w", encoding="utf-8") as fh:
            json.dump(data, fh)
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    except Exception:
        pass


def format_prometheus_metrics(status: Dict[str, Any]) -> str:
    lines: List[str] = []
    if not status.get("ok"):
        lines.append("# HELP huawei_ont_up Whether the Huawei ONT scrape succeeded")
        lines.append("# TYPE huawei_ont_up gauge")
        lines.append("huawei_ont_up 0")
        return "\n".join(lines) + "\n"

    dev = status.get("device", {})
    opt = status.get("optical", {})
    ports = status.get("ports", [])
    model = dev.get("model", "unknown").replace('"', "")
    sn = dev.get("serial_number", "unknown").replace('"', "")
    labels = f'model="{model}",serial="{sn}"'

    def gauge(name: str, help_txt: str, value: Optional[float], extra: str = "") -> None:
        if value is None:
            return
        lbl = f"{labels},{extra}" if extra else labels
        lines.append(f"# HELP {name} {help_txt}")
        lines.append(f"# TYPE {name} gauge")
        lines.append(f"{name}{{{lbl}}} {value}")

    gauge("huawei_ont_up", "Whether the Huawei ONT scrape succeeded", 1)
    gauge("huawei_ont_pon_registered", "Whether ONT is in O5 registered state", 1 if dev.get("pon_state") == "O5" else 0)
    gauge("huawei_ont_uptime_seconds", "ONT uptime in seconds", dev.get("uptime_seconds"))
    gauge("huawei_ont_cpu_percent", "ONT CPU utilization percent", dev.get("cpu_percent"))
    gauge("huawei_ont_memory_percent", "ONT memory utilization percent", dev.get("memory_percent"))
    gauge("huawei_ont_optical_tx_power_dbm", "Optical transmit power in dBm", opt.get("tx_power_dbm"))
    gauge("huawei_ont_optical_rx_power_dbm", "Optical receive power in dBm", opt.get("rx_power_dbm"))
    gauge("huawei_ont_optical_temperature_celsius", "Optical transceiver temperature in C", opt.get("temperature_c"))
    gauge("huawei_ont_optical_voltage_volts", "Optical transceiver voltage in V", opt.get("voltage_v"))
    gauge("huawei_ont_optical_bias_ma", "Optical laser bias current in mA", opt.get("bias_ma"))

    pon_stats = opt.get("pon_stats") or {}
    for k in ("bytes_sent", "bytes_received", "packets_sent", "packets_received", "errors_sent", "errors_received"):
        if k in pon_stats:
            gauge(f"huawei_ont_pon_{k}", f"PON interface {k}", pon_stats[k])

    for p in ports:
        plbl = f'port="{p["name"]}"'
        gauge("huawei_ont_eth_up", "Ethernet port link status", 1 if p.get("up") else 0, plbl)
        gauge("huawei_ont_eth_speed_mbps", "Ethernet port negotiated speed in Mbps", p.get("speed_mbps"), plbl)
        gauge("huawei_ont_eth_rx_bytes", "Ethernet port received bytes", p.get("rx_bytes"), plbl)
        gauge("huawei_ont_eth_tx_bytes", "Ethernet port transmitted bytes", p.get("tx_bytes"), plbl)

    return "\n".join(lines) + "\n"


def run_with_lock(lock_path: str, fn):
    os.makedirs(os.path.dirname(lock_path) or "/tmp", exist_ok=True)
    with open(lock_path, "w", encoding="utf-8") as lock_fh:
        fcntl.flock(lock_fh.fileno(), fcntl.LOCK_EX)
        try:
            return fn()
        finally:
            fcntl.flock(lock_fh.fileno(), fcntl.LOCK_UN)


def main() -> int:
    parser = argparse.ArgumentParser(description="Huawei ONT client for OPNsense")
    parser.add_argument(
        "command",
        choices=["status", "health", "test", "logs", "led", "save-config", "set-autoreboot", "reboot", "metrics", "history", "clear-history"],
    )
    parser.add_argument("args", nargs="*", help="Optional positional arguments")
    parser.add_argument("--config", default=DEFAULT_CONFIG_PATH)
    parser.add_argument("--cache", default=DEFAULT_CACHE_PATH)
    parser.add_argument("--lock", default=DEFAULT_LOCK_PATH)
    parser.add_argument("--history", default=DEFAULT_HISTORY_PATH)
    parser.add_argument("--force", action="store_true", help="Bypass cache")
    args = parser.parse_args()

    if args.command == "history":
        print(json.dumps(read_history(args.history)))
        return 0

    if args.command == "clear-history":
        print(json.dumps(clear_history(args.history)))
        return 0

    try:
        if os.path.exists(args.config) and (os.stat(args.config).st_mode & 0o077):
            os.chmod(args.config, 0o600)
    except OSError:
        pass

    cfg = load_config(args.config)
    if not cfg.get("enabled") and args.command != "test":
        out = {"ok": False, "error": "Huawei Fibre Modem plugin is disabled in Settings."}
        print(format_prometheus_metrics(out) if args.command == "metrics" else json.dumps(out))
        return 0

    if not cfg.get("username") or not cfg.get("password"):
        out = {"ok": False, "error": "Modem credentials are not configured. Set Username and Password in Settings."}
        print(format_prometheus_metrics(out) if args.command == "metrics" else json.dumps(out))
        return 0

    def execute() -> Any:
        ttl = int(cfg.get("cache_ttl", 30))
        if args.command in ("status", "metrics", "health") and not args.force:
            cached = read_cache(args.cache, ttl)
            if cached is not None:
                return build_health_summary(cached) if args.command == "health" else cached

        client = HuaweiONTClient(
            base_url=cfg.get("modem_url", "http://192.168.100.1"),
            username=cfg.get("username", ""),
            password=cfg.get("password", ""),
            timeout=int(cfg.get("timeout", 8)),
            verify_ssl=bool(cfg.get("verify_ssl", False)),
        )
        t0 = time.monotonic()
        temp_warn = float(cfg.get("temp_warn_c", 60))
        temp_crit = float(cfg.get("temp_crit_c", 70))
        try:
            client.login()
            if args.command in ("status", "metrics", "health"):
                res = client.fetch_status(temp_warn, temp_crit)
                write_cache(args.cache, res)
                append_history(res, args.history)
                check_and_emit_alerts(res, cfg)
                return build_health_summary(res) if args.command == "health" else res
            if args.command == "test":
                st = client.fetch_status(temp_warn, temp_crit)
                write_cache(args.cache, st)
                append_history(st, args.history)
                return {
                    "ok": True,
                    "latency_ms": int((time.monotonic() - t0) * 1000),
                    "model": st["device"].get("model"),
                    "serial_number": st["device"].get("serial_number"),
                    "pon_state": st["device"].get("pon_state"),
                    "rx_power_dbm": st["optical"].get("rx_power_dbm"),
                    "tx_power_dbm": st["optical"].get("tx_power_dbm"),
                }
            if args.command == "logs":
                return client.fetch_logs()
            if args.command == "led":
                state = args.args[0] if args.args else ""
                if state not in ("on", "off"):
                    return {"ok": False, "error": "Expected 'on' or 'off' for led command."}
                res = client.set_led(state == "on")
                if os.path.exists(args.cache):
                    os.unlink(args.cache)
                return res
            if args.command == "save-config":
                return client.save_config()
            if args.command == "set-autoreboot":
                if len(args.args) < 5:
                    return {"ok": False, "error": "Expected: <0|1> <days> <start_min> <end_min> <enable_traffic 0|1>"}
                res = client.set_autoreboot(
                    enabled=args.args[0] == "1",
                    running_days=int(args.args[1]),
                    start_min=int(args.args[2]),
                    end_min=int(args.args[3]),
                    enable_traffic=args.args[4] == "1",
                )
                if os.path.exists(args.cache):
                    os.unlink(args.cache)
                return res
            if args.command == "reboot":
                res = client.reboot()
                if os.path.exists(args.cache):
                    os.unlink(args.cache)
                return res
        except Exception as exc:
            err = {"ok": False, "error": str(exc), "timestamp": int(time.time())}
            return build_health_summary(err) if args.command == "health" else err
        finally:
            client.logout()

    result = run_with_lock(args.lock, execute)
    if args.command == "metrics":
        sys.stdout.write(format_prometheus_metrics(result))
    else:
        print(json.dumps(result))
    return 0


if __name__ == "__main__":
    sys.exit(main())
