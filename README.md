# os-huawei-fibre-modem — Huawei Fibre Modem (ONT) for OPNsense

An [OPNsense](https://opnsense.org) plugin that connects to Huawei EchoLife
and OptiXstar fibre ONT modems (such as the **HX8140Ts**, HN8055Q, HG8040H,
and HG8245H) over their local web interface (`http://192.168.100.1`) and
surfaces optical telemetry, Ethernet port statistics, logs, controls, and
optional Dashboard widgets directly in OPNsense.

Package name: `os-huawei-fibre-modem` (plugin directory
`net/huawei-fibre-modem` inside
[opnsense/plugins](https://github.com/opnsense/plugins)).

![CI](https://github.com/hongkongkiwi-home/opnsense-huawei-fibre-modem/actions/workflows/ci.yml/badge.svg)

## Features

- **Optical / XGS-PON & GPON telemetry**: Rx/Tx optical power (dBm) with
  color-coded health badges against the ONT's reference thresholds,
  transceiver temperature (°C), supply voltage (V), laser bias current (mA),
  wavelengths, module vendor/SN, OLT budget class & Tx power, and PON
  interface byte/packet/error counters.
- **Device & system info**: model, serial number, hardware & firmware
  versions, MAC address, CPU/memory usage, uptime, ONT ID, and PON
  registration state (`O5`).
- **Ethernet ports**: per-port link status, negotiated speed
  (10M / 100M / 1G / 2.5G / 5G / 10G / 25G), duplex, 64-bit Rx/Tx byte and
  packet counters, and bad-byte counts.
- **Four optional Dashboard widgets** (OPNsense 24.7+ / 26.x widget API):
  - **Huawei Fibre Modem** — compact overview (PON state, Rx/Tx power, temp,
    CPU/RAM, active LAN ports, uptime).
  - **Huawei Fibre Modem (Optical)** — detailed optical & OLT telemetry.
  - **Huawei Fibre Modem (Ports)** — per-port Ethernet link status and traffic.
  - **Huawei Fibre Modem (VoIP)** — SIP/H.248 voice line registration & call state.
- **Modem management & diagnostics**: user log viewer with live search
  filter, status LED on/off toggle, ONT reboot with confirmation modal,
  and one-click diagnostics JSON export.
- **Signal history & syslog health alerts**: records a rolling history of
  optical Rx/Tx power and transceiver temperature (rendered as min/avg/max
  stats + SVG sparklines in the GUI) and emits deduplicated OPNsense syslog
  alerts (`huaweifibremodem` facility) when PON leaves `O5`, optical power
  degrades, or transceiver temperature exceeds configurable thresholds.
- **Safe session & credential handling**: credentials are configured in the
  OPNsense GUI (never hardcoded), stored in OPNsense `config.xml`, and
  rendered to `/usr/local/etc/huawei-fibre-modem/config.json`. Includes
  lockout pre-check (`LockLeftTime`), PBKDF2/base64 auth compatibility,
  file-locked polling with configurable cache TTL, and clean login/logout
  per scrape.
- **OPNsense integrations**:
  - **REST API** (`/api/huaweifibremodem/service/status`, `history`, `test`,
    `logs`, `led`, `reboot`, `metrics`) protected by OPNsense ACLs.
  - **Prometheus metrics** at `/api/huaweifibremodem/service/metrics`
    (`text/plain; version=0.0.4`).
  - **Cron integration**: exposes *Refresh Huawei Fibre Modem telemetry* in
    **System → Settings → Cron**.
  - **Syslog & HA XMLRPC Sync** via `etc/inc/plugins.inc.d/huaweifibremodem.inc`.
  - **High Availability**: enable the *Huawei Fibre Modem* checkbox under
    **System → High Availability → Settings** to sync plugin settings to the
    HA backup node. The standard **System → High Availability → Status**
    flows ("Synchronize and reconfigure all", or any per-service restart)
    push the config section and re-render templates (`template reload *`) on
    the backup, so the root-only `config.json` there is kept in sync
    automatically — no daemon or dummy service required.

## Install

### 1. Plugin package

Download `os-huawei-fibre-modem-*.pkg` from a GitHub Release (or install
from the [opnsense-packages](https://github.com/hongkongkiwi-home/opnsense-packages)
repository) and install on OPNsense:

```sh
pkg add os-huawei-fibre-modem-*.pkg
```

Or build the FreeBSD package locally:

```sh
./build.sh   # clones opnsense/plugins, drops net/huawei-fibre-modem in, runs make package
```

### 2. Reaching the modem (`192.168.100.1`)

If your Huawei ONT is in bridge mode on WAN, ensure OPNsense has a route or
Virtual IP (e.g. `192.168.100.2/24`) on the WAN interface so OPNsense can
reach `http://192.168.100.1`.

### 3. Configure

1. Open **Services → Huawei Fibre Modem → Settings**.
2. Check **Enable**, set **Modem URL** (default `http://192.168.100.1`), and
   enter the modem **Username** and **Password** (typically printed on the
   ONT's back label).
3. Click **Save & Test Connection** to verify authentication and optical
   telemetry.
4. Open **Services → Huawei Fibre Modem → Status** to view live telemetry,
   or add any of the four **Huawei Fibre Modem** widgets to your OPNsense
   Dashboard.

## API Endpoints

All endpoints require standard OPNsense API authentication and the
`Services: Huawei Fibre Modem` ACL privilege. A
`Services: Huawei Fibre Modem (Read-Only)` privilege is also available for
monitoring users: it grants the status page, syslog log page and the read-only
endpoints (`status`, `health`, `test`, `metrics`, `history`, `logs`,
`diagnose`, `ping`, `traceroute`, `nslookup`) without LED, reboot, backup,
password or auto-reboot control:

| Method | Endpoint | Description |
| --- | --- | --- |
| `GET` | `/api/huaweifibremodem/service/status` | Cached JSON telemetry (`?force=1` bypasses cache) |
| `GET` | `/api/huaweifibremodem/service/health` | Compact healthcheck summary (`healthy: true\|false`, `issues`) |
| `GET` | `/api/huaweifibremodem/service/history` | Rolling optical power & temperature history + min/avg/max |
| `POST` | `/api/huaweifibremodem/service/clearHistory` | Clear recorded signal history |
| `POST` | `/api/huaweifibremodem/service/test` | Verify login and return summary + latency |
| `GET` | `/api/huaweifibremodem/service/logs` | Fetch ONT user logs (successful login/logout entries from the plugin's own scrapes are hidden; add `?raw=1` to include them) |
| `POST` | `/api/huaweifibremodem/service/led` | Set ONT LED mode (`{"state": "on" \| "off" \| "schedule"}`) |
| `POST` | `/api/huaweifibremodem/service/ledScheduleAdd` | Add LED-off time window (`start_time`, `end_time`) |
| `POST` | `/api/huaweifibremodem/service/ledScheduleDel` | Remove an LED-off schedule rule |
| `GET` | `/api/huaweifibremodem/service/diagnose` | Run Huawei one-click ONT self-diagnosis |
| `POST` | `/api/huaweifibremodem/service/ping` | Run ping diagnostic directly from the ONT |
| `POST` | `/api/huaweifibremodem/service/traceroute` | Run traceroute diagnostic directly from the ONT |
| `POST` | `/api/huaweifibremodem/service/nslookup` | Run DNS NSLookup directly from the ONT |
| `GET` | `/api/huaweifibremodem/service/backupConfig` | Download ONT configuration backup (`hw_ctree.xml`) |
| `POST` | `/api/huaweifibremodem/service/changePassword` | Rotate ONT web password & OPNsense stored credential |
| `POST` | `/api/huaweifibremodem/service/autoReboot` | Update ONT scheduled auto-reboot policy |
| `POST` | `/api/huaweifibremodem/service/saveConfig` | Persist ONT configuration to flash (`DBSave`) |
| `POST` | `/api/huaweifibremodem/service/reboot` | Reboot the ONT |
| `GET` | `/api/huaweifibremodem/service/metrics` | Prometheus metrics exposition |
| `POST` | `/api/huaweifibremodem/service/reconfigure` | Re-render plugin templates (config.json) |

## Development

```
Makefile                                         plugin port makefile (os-huawei-fibre-modem)
cli/                                             Pure-Rust Huawei ONT CLI binary (huawei-fibre-modem)
src/etc/inc/plugins.inc.d/huaweifibremodem.inc   OPNsense syslog & HA XMLRPC sync hooks
src/opnsense/mvc/app/models/.../Settings.xml     OPNsense config.xml model, Menu, ACL
src/opnsense/mvc/app/controllers/...             GUI & REST API controllers + form XML
src/opnsense/mvc/app/views/...                   Status, Provisioning, Diagnostics, Controls & Settings Volt views
src/opnsense/service/conf/actions.d/...          configd actions + Cron hook
src/opnsense/service/templates/...               Jinja2 template -> config.json (0600)
src/opnsense/www/js/widgets/...                  4 optional OPNsense Dashboard widgets
build.sh                                         FreeBSD package builder
```

Run tests locally:

```sh
cargo test --manifest-path cli/Cargo.toml
```

## License

BSD 2-Clause License — see [LICENSE](LICENSE).
