<div align="center">

# os-huawei-fibre-modem — Huawei Fibre Modem (ONT) for OPNsense

**Huawei EchoLife & OptiXstar fibre ONT optical telemetry, Ethernet stats, controls, and dashboard widgets for OPNsense.**

<p>
  <a href="https://github.com/hongkongkiwi-selfhosted/opnsense-os-huawei-fibre-modem/actions/workflows/release.yml"><img src="https://github.com/hongkongkiwi-selfhosted/opnsense-os-huawei-fibre-modem/actions/workflows/release.yml/badge.svg" alt="CI Status" /></a>
  <a href="https://github.com/hongkongkiwi-selfhosted/opnsense-os-huawei-fibre-modem/releases/latest"><img src="https://img.shields.io/github/v/release/hongkongkiwi-selfhosted/opnsense-os-huawei-fibre-modem?label=release" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-BSD--2--Clause-blue.svg" alt="License: BSD-2-Clause" /></a>
  <img src="https://img.shields.io/badge/OPNsense-24%20%2F%2025%20%2F%2026-D94F00.svg" alt="OPNsense 24 / 25 / 26" />
  <img src="https://img.shields.io/badge/FreeBSD-14%20amd64-AB2B28.svg" alt="FreeBSD 14 amd64" />
</p>

<p>
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#3-configure">Configure</a> ·
  <a href="#api-endpoints">API</a> ·
  <a href="#development">Development</a> ·
  <a href="#related-opnsense-plugins">Related</a>
</p>

</div>

---

An [OPNsense](https://opnsense.org) plugin that connects to Huawei EchoLife
and OptiXstar fibre ONT modems (such as the **HX8140Ts**, HN8055Q, HG8040H,
and HG8245H) over their local web interface (`http://192.168.100.1`) and
surfaces optical telemetry, Ethernet port statistics, logs, controls, and
optional Dashboard widgets directly in OPNsense.

Package name: `os-huawei-fibre-modem` (plugin directory
`net/huawei-fibre-modem` inside
[opnsense/plugins](https://github.com/opnsense/plugins)). Part of the
[hongkongkiwi-selfhosted](https://github.com/hongkongkiwi-selfhosted) OPNsense plugin
collection (unified package repo:
[hongkongkiwi-selfhosted/opnsense-packages](https://github.com/hongkongkiwi-selfhosted/opnsense-packages)).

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
  stats + SVG sparklines and full-size trend charts in the GUI) plus per-port
  byte counters (from which per-port and aggregate **throughput rates** are
  derived and charted), with CSV/JSON export of the whole series. Emits
  deduplicated OPNsense syslog alerts (`huaweifibremodem` facility) when PON
  leaves `O5`, **LOS (loss of signal) alarms**, optical Rx power crosses the
  configurable warn/critical dBm thresholds, or transceiver temperature
  exceeds configurable thresholds. History retention (sample count) and
  minimum sample interval are configurable per plugin settings.
- **Multiple ONT instances**: the modem configured on the main Settings form
  is the primary instance; add more modems (second line, lab unit) under
  *Additional Modems*. Each has its own credentials, thresholds and alerting.
  The Status page gets an instance selector; Prometheus metrics carry an
  `ont="<name>"` label per instance; syslog alerts are tagged with the
  instance name; per-instance cache/history/alert-state files live alongside
  the primary ones.
- **Router-mode extras**: read-only WiFi status (SSID / channel / auth /
  associated client count) and IPv6 addresses & prefixes in the WAN
  connection table for router-mode models.
- **Warm ONT sessions**: telemetry polls reuse the ONT web session between
  runs (240 s) instead of a full login/logout cycle per scrape, halving
  session churn. If the ONT expires the session sooner than that, the plugin
  simply falls back to a fresh login on the next poll — no failure mode, at
  worst one extra round-trip.
- **Safe session & credential handling**: credentials are configured in the
  OPNsense GUI (never hardcoded), stored in OPNsense `config.xml`, and
  rendered to `/usr/local/etc/huawei-fibre-modem/config.json` (`0600`).
  Includes lockout pre-check (`LockLeftTime`), PBKDF2/base64 auth
  compatibility, file-locked polling with configurable cache TTL, and clean
  logout on errors and one-off management commands.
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

## Installation

### 1. Plugin package

#### Build locally on FreeBSD (current method)

Build the Rust CLI and FreeBSD plugin package on a FreeBSD host with `rust`
and `git` installed:

```sh
./build.sh   # builds cli/, clones opnsense/plugins, drops net/huawei-fibre-modem in, runs make package
```

Then install the generated `.pkg` file on OPNsense:

```sh
pkg add os-huawei-fibre-modem-*.pkg
```

#### GitHub Releases

The [`v0.7.0` release](https://github.com/hongkongkiwi-selfhosted/opnsense-os-huawei-fibre-modem/releases/latest)
publishes FreeBSD 14 `amd64` and `arm64` packages
(`os-huawei-fibre-modem-0.7.0-amd64.pkg`,
`os-huawei-fibre-modem-0.7.0-arm64.pkg`), standalone CLI binaries
(`huawei-fibre-modem-freebsd14-{amd64,arm64}`), and matching `.sha256`
checksums. Install the `amd64` package on OPNsense:

```sh
pkg add -f os-huawei-fibre-modem-0.7.0-amd64.pkg
```

If installing or updating only the standalone CLI binary from a release,
place it at `/usr/local/bin/huawei-fibre-modem` (`chmod 0755`).

#### Unified `opnsense-packages` repository

`os-huawei-fibre-modem` is listed in the
[hongkongkiwi-selfhosted/opnsense-packages](https://github.com/hongkongkiwi-selfhosted/opnsense-packages)
catalog manifest, and its `v0.7.0` release carries the `.pkg` archives the
catalog workflow collects. Bootstrap the repository on OPNsense (catalog
rebuilds run on plugin releases and weekly):

```sh
fetch -o /tmp/bootstrap.sh https://github.com/hongkongkiwi-selfhosted/opnsense-packages/releases/latest/download/bootstrap.sh && sh /tmp/bootstrap.sh
pkg install os-huawei-fibre-modem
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

## Modem provisioning

Users with the full Huawei Fibre Modem privilege can reveal the PLOAM password,
manage MAC filtering, and edit the modem's primary management IPv4 address and
subnet mask on the **Provisioning** tab. The password stays masked in status
and diagnostics.

Use **Use OPNsense MAC** to fill in the detected modem-facing MAC. Include it
when enabling a whitelist and keep it off the list when enabling a blacklist.
Disable filtering before switching between active filter modes.

For a subnet change, first configure an OPNsense IP or Virtual IP in the new
subnet on the modem-facing interface. Use the modem's directly connected IPv4
address in Modem URL. Once the plugin confirms the change, it updates that
instance's Modem URL. Check the modem's DHCP pool separately if you use its
DHCP server.

## Alerts & Notifications

Health alerts are always emitted to the OPNsense **system log** with facility
`huaweifibremodem` (visible under **Reporting → Log Files → Huawei Fibre Modem**
or via the plugin's *Log File* menu). They fire on PON leaving `O5`, LOS
(loss-of-signal) alarms, optical Rx power crossing the configurable
`Rx Power Warning / Critical (dBm)` thresholds, and transceiver temperature
crossing the configured °C thresholds. Each alert is deduplicated (only state
changes are logged) and tagged with the modem instance name when more than one
modem is configured.

To turn alerts into **email / UI notifications** without external log tooling,
use OPNsense's built-in **Monit** (System → Monit). The recommended check
points at the plugin's `health` command with `--exit-code`, which exits
non-zero (`1`) when the modem is unhealthy or unreachable (without
`--exit-code`, `health` always exits `0` so OPNsense `configd` can return its
JSON payload) — this has no logging prerequisites:

```
check program huaweifibremodem-health with path
    "/usr/local/bin/huawei-fibre-modem health --exit-code"
    every 3 cycles
    if status != 0 then alert
```

The log-based alternative watches the facility file directly and additionally
requires the facility to be enabled for local logging first: under
**System → Settings → Logging** add/enable the *huaweifibremodem* facility so
syslog-ng writes `/var/log/huaweifibremodem/latest` (the same file the plugin's
*Log File* menu page shows). Only then does this rule fire:

```
check file huaweifibremodem-log with path "/var/log/huaweifibremodem/latest"
    if match "LOS|critical|Optical" then alert
```

Configure the alert recipient under **System → Monit → Notifications**
(Monit alerts go through the standard mail setup). Prometheus users can alert
on `huawei_ont_pon_registered`, `huawei_ont_los_active` and the power/temperature
gauges instead.

## Scheduled Self-Diagnosis

The one-click ONT self-diagnosis is exposed to cron: create a job in
**System → Settings → Cron** and pick *Run Huawei Fibre Modem one-click
self-diagnosis* as the command. A nightly run records the result in the
system log (facility `huaweifibremodem`), where the Monit `check file` rule
above (or the Log File page) will surface any failing check. The JSON result
is also always available via `/api/huaweifibremodem/service/diagnose`.

## API Endpoints

All endpoints require standard OPNsense API authentication and the
`Services: Huawei Fibre Modem` ACL privilege. A
`Services: Huawei Fibre Modem (Read-Only)` privilege is also available for
monitoring users: it grants the status page, syslog log page and the read-only
endpoints (`status`, `health`, `test`, `metrics`, `history`, `logs`,
`diagnose`, `ping`, `traceroute`, `nslookup`) without LED, reboot, backup,
password, LAN address, MAC filtering or auto-reboot control:

| Method | Endpoint | Description |
| --- | --- | --- |
| `GET` | `/api/huaweifibremodem/service/status` | Cached JSON telemetry (`?force=1` bypasses cache; `?instance=<name>` targets an additional modem) |
| `GET` | `/api/huaweifibremodem/service/health` | Compact healthcheck summary (`healthy: true\|false`, `issues`; `?instance=<name>`) |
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
| `POST` | `/api/huaweifibremodem/service/ploamPassword` | Reveal the ONT PLOAM password (`{"instance": "<name>"}`) |
| `POST` | `/api/huaweifibremodem/service/macFilter` | Toggle MAC filtering or add/remove MAC rules (`instance`, `action`, `value`, `mode`) |
| `POST` | `/api/huaweifibremodem/service/setLan` | Update ONT primary management IPv4/subnet mask and saved Modem URL (`instance`, `modem_url`, `ip_address`, `subnet_mask`) |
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
cargo test --locked --manifest-path cli/Cargo.toml
```

## Related OPNsense Plugins

Part of the [`hongkongkiwi-selfhosted`](https://github.com/hongkongkiwi-selfhosted) OPNsense plugin collection:

- **[`opnsense-packages`](https://github.com/hongkongkiwi-selfhosted/opnsense-packages)** — Unified signed FreeBSD/OPNsense `pkg` repository.
- **[`os-authmonkey`](https://github.com/hongkongkiwi-selfhosted/opnsense-os-authmonkey)** — Self-hosted identity provider, forward-auth SSO and OAuth 2.1 server for MCP clients.
- **[`os-turn`](https://github.com/hongkongkiwi-selfhosted/opnsense-os-turn)** — Authenticated STUN/TURN server for WebRTC signalling.

## License

BSD 2-Clause License — see [LICENSE](LICENSE).
