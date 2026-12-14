import importlib.util
import json
import os
import unittest

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT_PATH = os.path.join(
    REPO_ROOT,
    "src/opnsense/scripts/OPNsense/HuaweiFibreModem/huawei_ont.py",
)
TEMPLATE_PATH = os.path.join(
    REPO_ROOT,
    "src/opnsense/service/templates/OPNsense/HuaweiFibreModem/config.json",
)

spec = importlib.util.spec_from_file_location("huawei_ont", SCRIPT_PATH)
huawei_ont = importlib.util.module_from_spec(spec)
spec.loader.exec_module(huawei_ont)


SAMPLE_OPTIC_HTML = r"""
var ontPonMode = 'gpon';
var opticPower = 'ON';
var opticTxRxRef = '4.0 to 9.0dBm:-28.0 to -9.0dBm';
var OltOptics = new Array(new stOLTOpticInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.OltOptic","Class\x20C\x2b","\x207\x2e0","36000000"),null);
var Stats = new Array(new stStats("InternetGatewayDevice.WANDevice.1.X_GponInterafceConfig.Stats","0","1","2","15471611379","15742867541","22338785","15220454"),null);
var opticInfos = new Array(new stOpticInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.Optic","ok","7\x2e23\x20","\x2d19\x2e43","3314","47","18","\x2d\x2d","\x2d\x2d","HUAWEI\x20\x20","SN12345\x20","260930","1310","1490","20","0"),null);
"""

SAMPLE_DEVICE_HTML = r"""
var ontPonMode = 'gpon';
var cpuUsed = '3%';
var memUsed = '45%';
var dev_uptime = '16157';
var systemdsttime = '2026-12-14 23:26:44+08:00';
var deviceInfos = new Array(new stDeviceInfo("InternetGatewayDevice.DeviceInfo","4857544300000001","588A\x2eA","V5R026C00S150","HX8140Ts","HWTC","2026\x2d05\x2d21\x5f18\x3a16\x3a37\x20","00\x3a11\x3a22\x3a33\x3a44\x3a55","OptiXstar\x20HX8140Ts","2150080",""),null);
var ontInfos = new Array(new ONTInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.ONT","13","O5"),null);
"""

SAMPLE_ETH_HTML = r"""
var geInfos = new Array(
  new GEInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.1.CommonConfig","1","3","1","1"),
  new GEInfo("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.2.CommonConfig","0","0","0","1"),
  null
);
var userEthInfos = new Array(
  new LANStats("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.1.Statistics","100","0","200","1","0","0","300","0","400","2","5","0"),
  new LANStats("InternetGatewayDevice.X_HW_DEBUG.AMP.LANPort.2.Statistics","0","0","0","0","0","0","0","0","0","0","0","0"),
  null
);
"""

SAMPLE_LED_HTML = "var EnableLedSwitch = '0';"
SAMPLE_LOG_HTML = r"""document.getElementById("logarea").value='Line\x201\x0d\x0aLine\x202';"""


class HuaweiOntParserTests(unittest.TestCase):
    def test_parse_optic_page(self):
        opt = huawei_ont.parse_optic_page(SAMPLE_OPTIC_HTML)
        self.assertEqual(opt["link_status"], "ok")
        self.assertAlmostEqual(opt["tx_power_dbm"], 7.23)
        self.assertAlmostEqual(opt["rx_power_dbm"], -19.43)
        self.assertEqual(opt["tx_status"], "ok")
        self.assertEqual(opt["rx_status"], "ok")
        self.assertEqual(opt["voltage_mv"], 3314)
        self.assertAlmostEqual(opt["voltage_v"], 3.314)
        self.assertEqual(opt["temperature_c"], 47.0)
        self.assertEqual(opt["bias_ma"], 18.0)
        self.assertEqual(opt["olt_budget_class"], "Class C+")
        self.assertEqual(opt["olt_tx_power_dbm"], 7.0)
        self.assertEqual(opt["pon_stats"]["errors_received"], 1)
        self.assertEqual(opt["pon_stats"]["bytes_received"], 15742867541)

    def test_parse_device_page(self):
        dev = huawei_ont.parse_device_page(SAMPLE_DEVICE_HTML)
        self.assertEqual(dev["model"], "HX8140Ts")
        self.assertEqual(dev["hardware_version"], "588A.A")
        self.assertEqual(dev["software_version"], "V5R026C00S150")
        self.assertEqual(dev["mac"], "00:11:22:33:44:55")
        self.assertEqual(dev["pon_state"], "O5")
        self.assertEqual(dev["ont_id"], "13")
        self.assertEqual(dev["cpu_percent"], 3)
        self.assertEqual(dev["memory_percent"], 45)
        self.assertEqual(dev["uptime_seconds"], 16157)
        self.assertEqual(dev["uptime_human"], "4h 29m 17s")

    def test_parse_eth_page(self):
        ports = huawei_ont.parse_eth_page(SAMPLE_ETH_HTML)
        self.assertEqual(len(ports), 2)
        p1, p2 = ports
        self.assertTrue(p1["up"])
        self.assertEqual(p1["speed"], "2.5 Gbps")
        self.assertEqual(p1["speed_mbps"], 2500)
        self.assertEqual(p1["duplex"], "Full")
        self.assertEqual(p1["tx_bytes"], (1 << 32) + 200)
        self.assertEqual(p1["rx_bytes"], (2 << 32) + 405)
        self.assertFalse(p2["up"])
        self.assertEqual(p2["speed"], "Down")

    def test_parse_led_and_logs(self):
        led = huawei_ont.parse_led_page(SAMPLE_LED_HTML)
        self.assertTrue(led["enabled"])
        self.assertEqual(led["mode_text"], "enabled")
        logs = huawei_ont.parse_userlog_page(SAMPLE_LOG_HTML)
        self.assertEqual(logs, ["Line 1", "Line 2"])

    def test_optical_health_thresholds(self):
        self.assertEqual(huawei_ont.eval_optical_health(-19.0, "-28.0 to -9.0dBm"), "ok")
        self.assertEqual(huawei_ont.eval_optical_health(-27.0, "-28.0 to -9.0dBm"), "warn")
        self.assertEqual(huawei_ont.eval_optical_health(-30.0, "-28.0 to -9.0dBm"), "crit")

    def test_lockout_parser(self):
        self.assertEqual(
            huawei_ont.parse_login_page_lockout("var LockLeftTime = '45'; var LoginTimes = '3';"),
            (45, 3),
        )
        self.assertEqual(huawei_ont.parse_login_page_lockout("<html></html>"), (0, 0))

    def test_history_ring_buffer(self):
        import tempfile
        with tempfile.NamedTemporaryFile(delete=False) as tf:
            hist_path = tf.name
        os.unlink(hist_path)
        try:
            huawei_ont.append_history(
                {
                    "ok": True,
                    "timestamp": 1000,
                    "device": {"pon_state": "O5", "cpu_percent": 3, "memory_percent": 40},
                    "optical": {"rx_power_dbm": -19.5, "tx_power_dbm": 7.2, "temperature_c": 46.0, "voltage_v": 3.3, "bias_ma": 18.0},
                },
                hist_path,
            )
            huawei_ont.append_history(
                {
                    "ok": True,
                    "timestamp": 1120,
                    "device": {"pon_state": "O5", "cpu_percent": 5, "memory_percent": 42},
                    "optical": {"rx_power_dbm": -20.5, "tx_power_dbm": 7.4, "temperature_c": 48.0, "voltage_v": 3.3, "bias_ma": 19.0},
                },
                hist_path,
            )
            hist = huawei_ont.read_history(hist_path)
            self.assertEqual(hist["count"], 2)
            self.assertEqual(hist["summary"]["rx_power_dbm"]["min"], -20.5)
            self.assertEqual(hist["summary"]["rx_power_dbm"]["max"], -19.5)
            self.assertEqual(hist["summary"]["temperature_c"]["avg"], 47.0)
            cleared = huawei_ont.clear_history(hist_path)
            self.assertTrue(cleared["ok"])
            self.assertEqual(huawei_ont.read_history(hist_path)["count"], 0)
        finally:
            if os.path.exists(hist_path):
                os.unlink(hist_path)

    def test_temp_health_and_alert_dedup(self):
        import tempfile
        from unittest import mock

        self.assertEqual(huawei_ont.eval_temp_health(50.0, 60, 70), "ok")
        self.assertEqual(huawei_ont.eval_temp_health(62.0, 60, 70), "warn")
        self.assertEqual(huawei_ont.eval_temp_health(75.0, 60, 70), "crit")

        with tempfile.NamedTemporaryFile(delete=False) as tf:
            state_path = tf.name
        os.unlink(state_path)
        try:
            cfg = {"syslog_alerts": True, "temp_warn_c": 60, "temp_crit_c": 70}
            bad_status = {
                "ok": True,
                "device": {"pon_state": "O3"},
                "optical": {"rx_status": "ok", "tx_status": "ok", "temperature_c": 72.0},
            }
            ok_status = {
                "ok": True,
                "device": {"pon_state": "O5"},
                "optical": {"rx_status": "ok", "tx_status": "ok", "temperature_c": 45.0},
            }
            with mock.patch.object(huawei_ont, "emit_syslog") as m_log:
                huawei_ont.check_and_emit_alerts(bad_status, cfg, state_path)
                self.assertEqual(m_log.call_count, 2)
                # Repeating identical state should emit zero duplicate alerts
                huawei_ont.check_and_emit_alerts(bad_status, cfg, state_path)
                self.assertEqual(m_log.call_count, 2)
                # Recovery should emit 2 clear notices
                huawei_ont.check_and_emit_alerts(ok_status, cfg, state_path)
                self.assertEqual(m_log.call_count, 4)
        finally:
            if os.path.exists(state_path):
                os.unlink(state_path)

    def test_autoreboot_and_health_summary(self):
        html = 'new stEnableReboot("InternetGatewayDevice.X_HW_AutoReboot","1","15","120","330","30","1000","1")'
        ar = huawei_ont.parse_autoreboot_page(html)
        self.assertTrue(ar["supported"])
        self.assertTrue(ar["enabled"])
        self.assertEqual(ar["running_days"], 15)
        self.assertEqual(ar["start_time"], "02:00")
        self.assertEqual(ar["end_time"], "05:30")
        self.assertTrue(ar["enable_traffic"])

        healthy = huawei_ont.build_health_summary({
            "ok": True,
            "timestamp": 1234,
            "device": {"model": "HX8140Ts", "pon_state": "O5"},
            "optical": {"rx_status": "ok", "tx_status": "ok", "temp_status": "ok"},
        })
        self.assertTrue(healthy["healthy"])
        self.assertEqual(healthy["issues"], [])

        unhealthy = huawei_ont.build_health_summary({
            "ok": True,
            "timestamp": 1234,
            "device": {"model": "HX8140Ts", "pon_state": "O3"},
            "optical": {"rx_status": "crit", "rx_power_dbm": -31.0, "tx_status": "ok", "temp_status": "ok"},
        })
        self.assertFalse(unhealthy["healthy"])
        self.assertEqual(len(unhealthy["issues"]), 2)

    def test_provisioning_and_diagnostics_parsers(self):
        auth = huawei_ont.parse_ont_auth_page(
            'var ontPonMode = "gpon"; var IsSupportLoid = "0"; var LoidEnable = "0"; '
            'new stDevInfo("InternetGatewayDevice.DeviceInfo","4857544300000001","15","","","3830343937373531")'
        )
        self.assertEqual(auth["gpon_sn"], "4857544300000001")
        self.assertTrue(auth["ploam_password_set"])
        self.assertTrue(auth["ploam_password_masked"].startswith("****"))
        self.assertTrue(auth["ploam_password_masked"].endswith("31"))

        lan = huawei_ont.parse_lan_dhcp_page(
            r'new stLanHostInfo("InternetGatewayDevice.LANDevice.1.LANHostConfigManagement.IPInterface.1","1","192\x2e168\x2e100\x2e1","255\x2e255\x2e255\x2e0","0")'
        )
        self.assertEqual(lan["interfaces"][0]["ip_address"], "192.168.100.1")

        mf = huawei_ont.parse_mac_filter_page("var enableFilter = '0'; var Mode = '0';")
        self.assertFalse(mf["enabled"])
        self.assertEqual(mf["mode"], "Blacklist")

        diag = huawei_ont.parse_self_test_page(
            'new SelfTestResultClass("InternetGatewayDevice.X_HW_DEBUG.AMP.GetSelfTest","OK","NoCheck","NoCheck","OK","OK","OK","OK","OK","OK","NoCheck","NoCheck","NoCheck","NoCheck")'
        )
        self.assertTrue(diag["ok"])
        self.assertTrue(diag["all_passed"])
        self.assertEqual(diag["checks"]["optical_module"], "OK")

        ping = huawei_ont.parse_ping_result_page(
            'new PingResultClass("InternetGatewayDevice.IPPingDiagnostics","Complete","","1.1.1.1","4","4000","56","0","0","4","3","2","5")'
        )
        self.assertEqual(ping["state"], "Complete")
        self.assertEqual(ping["success_count"], 4)
        self.assertEqual(ping["avg_ms"], 3)

    def test_prometheus_metrics(self):
        status = {
            "ok": True,
            "device": huawei_ont.parse_device_page(SAMPLE_DEVICE_HTML),
            "optical": huawei_ont.parse_optic_page(SAMPLE_OPTIC_HTML),
            "ports": huawei_ont.parse_eth_page(SAMPLE_ETH_HTML),
        }
        metrics = huawei_ont.format_prometheus_metrics(status)
        self.assertIn('huawei_ont_up{model="HX8140Ts",serial="4857544300000001"} 1', metrics)
        self.assertIn("huawei_ont_optical_rx_power_dbm", metrics)
        self.assertIn('port="LAN1"', metrics)

    def test_config_template_renders_valid_json(self):
        try:
            import jinja2
        except ImportError:
            self.skipTest("jinja2 not installed")

        class Helpers:
            def exists(self, _):
                return True

        with open(TEMPLATE_PATH, "r", encoding="utf-8") as fh:
            tmpl = jinja2.Template(fh.read())

        rendered = tmpl.render(
            helpers=Helpers(),
            OPNsense={
                "HuaweiFibreModem": {
                    "settings": {
                        "enabled": "1",
                        "modem_url": "http://192.168.100.1",
                        "username": "user",
                        "password": 'p"w\\d',
                        "timeout": "10",
                        "cache_ttl": "45",
                        "verify_ssl": "0",
                    }
                }
            },
        )
        parsed = json.loads(rendered)
        self.assertTrue(parsed["enabled"])
        self.assertEqual(parsed["password"], 'p"w\\d')
        self.assertEqual(parsed["timeout"], 10)
        self.assertEqual(parsed["cache_ttl"], 45)


if __name__ == "__main__":
    unittest.main()
