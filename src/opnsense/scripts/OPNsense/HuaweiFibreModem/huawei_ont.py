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
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional, Tuple

DEFAULT_CONFIG_PATH = "/usr/local/etc/huawei-fibre-modem/config.json"
DEFAULT_CACHE_PATH = "/var/run/huawei_fibre_modem_cache.json"
DEFAULT_LOCK_PATH = "/var/run/huawei_fibre_modem.lock"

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
        req.add_header("User-Agent", "OPNsense-HuaweiFibreModem/0.1")
        if headers:
            for k, v in headers.items():
                req.add_header(k, v)
        with self.opener.open(req, timeout=self.timeout) as resp:
            return resp.read().decode("utf-8-sig", errors="replace")

    def login(self) -> None:
        if not self.username or not self.password:
            raise ValueError("Modem username and password must be configured in Settings.")
        token = self._request("/asp/GetRandCount.asp", data={}).strip()
        if not token:
            raise RuntimeError("Failed to retrieve X_HW_Token from modem.")

        body = self._request(
            "/login.cgi",
            data={
                "UserName": self.username,
                "PassWord": base64.b64encode(self.password.encode("utf-8")).decode("ascii"),
                "Language": "english",
                "x.X_HW_Token": token,
            },
            headers={"Cookie": "Cookie=body:Language:english:id=-1"},
        )
        has_sid = any(c.name == "CookieHttp" and "sid=" in c.value for c in self.cj)
        if not has_sid or "login.asp" in body.lower():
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

    def fetch_status(self) -> Dict[str, Any]:
        optic_html = self._request("/html/amp/opticinfo/opticinfo.asp")
        device_html = self._request("/html/ssmp/deviceinfo/deviceinfo.asp")
        eth_html = self._request("/html/amp/ethinfo/ethinfo.asp")
        try:
            led_html = self._request("/html/ssmp/ledcfg/ledcfg.asp")
            led = parse_led_page(led_html)
        except Exception:
            led = {"switch_mode": None, "mode_text": "unknown", "enabled": None}

        return {
            "ok": True,
            "timestamp": int(time.time()),
            "cached": False,
            "modem_url": self.base_url,
            "device": parse_device_page(device_html),
            "optical": parse_optic_page(optic_html),
            "ports": parse_eth_page(eth_html),
            "led": led,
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

    def reboot(self) -> Dict[str, Any]:
        html = self._request("/html/ssmp/cfgfile/cfgfileroot.asp")
        tok = self._get_page_token(html)
        try:
            self._request(
                "/html/ssmp/cfgfile/set.cgi?x=InternetGatewayDevice.X_HW_DEBUG.SSP.DBSave&y=InternetGatewayDevice.X_HW_DEBUG.SMP.DM.ResetBoard&RequestFile=html/ssmp/cfgfile/cfgfileroot.asp",
                data={"x.X_HW_Token": tok},
            )
        except Exception:
            # Modem may reset connection immediately upon reboot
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
    parser.add_argument("command", choices=["status", "test", "logs", "led", "reboot", "metrics"])
    parser.add_argument("arg", nargs="?", help="Optional argument (e.g. on|off for led)")
    parser.add_argument("--config", default=DEFAULT_CONFIG_PATH)
    parser.add_argument("--cache", default=DEFAULT_CACHE_PATH)
    parser.add_argument("--lock", default=DEFAULT_LOCK_PATH)
    parser.add_argument("--force", action="store_true", help="Bypass cache")
    args = parser.parse_args()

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
        if args.command in ("status", "metrics") and not args.force:
            cached = read_cache(args.cache, ttl)
            if cached is not None:
                return cached

        client = HuaweiONTClient(
            base_url=cfg.get("modem_url", "http://192.168.100.1"),
            username=cfg.get("username", ""),
            password=cfg.get("password", ""),
            timeout=int(cfg.get("timeout", 8)),
            verify_ssl=bool(cfg.get("verify_ssl", False)),
        )
        t0 = time.monotonic()
        try:
            client.login()
            if args.command in ("status", "metrics"):
                res = client.fetch_status()
                write_cache(args.cache, res)
                return res
            if args.command == "test":
                st = client.fetch_status()
                write_cache(args.cache, st)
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
                if args.arg not in ("on", "off"):
                    return {"ok": False, "error": "Expected 'on' or 'off' for led command."}
                res = client.set_led(args.arg == "on")
                if os.path.exists(args.cache):
                    os.unlink(args.cache)
                return res
            if args.command == "reboot":
                res = client.reboot()
                if os.path.exists(args.cache):
                    os.unlink(args.cache)
                return res
        except Exception as exc:
            return {"ok": False, "error": str(exc), "timestamp": int(time.time())}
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
