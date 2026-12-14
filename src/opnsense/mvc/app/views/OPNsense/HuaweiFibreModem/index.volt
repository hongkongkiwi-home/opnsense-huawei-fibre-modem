<script>
$(document).ready(function() {
    let lastStatusPayload = null;
    let canManageProvisioning = false;
    let provisioningBusy = false;
    let provisioningKey = '';
    let statusRequest = 0;

    function formatBytes(bytes) {
        if (bytes === null || bytes === undefined) return '-';
        const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
        let val = Number(bytes);
        let idx = 0;
        while (val >= 1024 && idx < units.length - 1) {
            val /= 1024;
            idx++;
        }
        return val.toFixed(idx === 0 ? 0 : 2) + ' ' + units[idx];
    }

    function escapeHtml(str) {
        return $('<div>').text(str === null || str === undefined ? '' : String(str)).html();
    }

    function healthBadge(status, text) {
        let cls = 'label-default';
        if (status === 'ok') cls = 'label-success';
        else if (status === 'warn') cls = 'label-warning';
        else if (status === 'crit') cls = 'label-danger';
        return '<span class="label ' + cls + '">' + escapeHtml(text) + '</span>';
    }

    function renderSparkline(values, color, width, height) {
        const nums = values.filter(v => v !== null && v !== undefined && !isNaN(v));
        if (nums.length < 2) {
            return '<span class="text-muted">{{ lang._("Collect at least 2 samples to render trend.") }}</span>';
        }
        const min = Math.min.apply(null, nums);
        const max = Math.max.apply(null, nums);
        const span = (max - min) || 1;
        const pad = 4;
        const pts = nums.map((v, i) => {
            const x = pad + (i / (nums.length - 1)) * (width - pad * 2);
            const y = height - pad - ((v - min) / span) * (height - pad * 2);
            return x.toFixed(1) + ',' + y.toFixed(1);
        }).join(' ');
        return '<svg width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + ' ' + height + '">' +
            '<polyline fill="none" stroke="' + color + '" stroke-width="2" points="' + pts + '"/>' +
            '</svg>';
    }

    function renderBigChart(values, color, width, height) {
        const nums = values.filter(v => v !== null && v !== undefined && !isNaN(v));
        if (nums.length < 2) {
            return '<span class="text-muted">{{ lang._("Collect at least 2 samples to render trend.") }}</span>';
        }
        const min = Math.min.apply(null, nums);
        const max = Math.max.apply(null, nums);
        const span = (max - min) || 1;
        const pad = 10;
        const pts = nums.map((v, i) => {
            const x = pad + (i / (nums.length - 1)) * (width - pad * 2);
            const y = height - pad - ((v - min) / span) * (height - pad * 2);
            return x.toFixed(1) + ',' + y.toFixed(1);
        }).join(' ');
        const area = pad + ',' + (height - pad) + ' ' + pts + ' ' + (width - pad) + ',' + (height - pad);
        return '<svg width="' + width + '" height="' + height + '" viewBox="0 0 ' + width + ' ' + height + '">' +
            '<polygon fill="' + color + '" fill-opacity="0.08" points="' + area + '"/>' +
            '<polyline fill="none" stroke="' + color + '" stroke-width="1.5" points="' + pts + '"/>' +
            '<text x="' + pad + '" y="12" font-size="10" fill="#999">' + max.toFixed(2) + '</text>' +
            '<text x="' + pad + '" y="' + (height - 3) + '" font-size="10" fill="#999">' + min.toFixed(2) + '</text>' +
            '</svg>';
    }

    let lastHistoryData = null;

    function triggerDownload(blob, filename) {
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob);
        a.download = filename;
        document.body.appendChild(a);
        a.click();
        setTimeout(function() { URL.revokeObjectURL(a.href); a.remove(); }, 100);
    }

    function downloadHistory(format) {
        if (!lastHistoryData) return;
        if (format === 'json') {
            triggerDownload(new Blob([JSON.stringify(lastHistoryData, null, 2)], {type: 'application/json'}), 'huawei-fibre-modem-history.json');
            return;
        }
        const entries = lastHistoryData.entries || [];
        const portNames = [...new Set(entries.flatMap(e => Object.keys(e.ports || {})))];
        const header = ['timestamp', 'pon_state', 'rx_power_dbm', 'tx_power_dbm', 'temperature_c', 'voltage_v', 'bias_ma', 'cpu_percent', 'memory_percent',
            ...portNames.flatMap(n => [n + '_rx_bytes', n + '_tx_bytes'])];
        const lines = [header.join(',')];
        entries.forEach(e => {
            const row = [e.timestamp, e.pon_state, e.rx_power_dbm ?? '', e.tx_power_dbm ?? '', e.temperature_c ?? '', e.voltage_v ?? '', e.bias_ma ?? '', e.cpu_percent ?? '', e.memory_percent ?? ''];
            portNames.forEach(n => { const s = (e.ports || {})[n] || {}; row.push(s.rx_bytes ?? '', s.tx_bytes ?? ''); });
            lines.push(row.map(v => { const s = String(v); return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; }).join(','));
        });
        triggerDownload(new Blob([lines.join('\n')], {type: 'text/csv'}), 'huawei-fibre-modem-history.csv');
    }

    function renderStatus(data) {
        lastStatusPayload = data;
        if (!data || !data.ok) {
            $('#modem_error_text').text((data && data.error) ? data.error : '{{ lang._("Unable to reach modem.") }}');
            $('#modem_error_box').show();
            $('#ploam_toggle, #prov_mac_controls, #prov_lan_form').hide();
            $('#prov_mac_rules').empty();
            $('#ploam_value').text('');
            return;
        }
        $('#modem_error_box').hide();

        const dev = data.device || {};
        const opt = data.optical || {};
        const pon = opt.pon_stats || {};
        const led = data.led || {};

        const ts = data.timestamp ? new Date(data.timestamp * 1000).toLocaleString() : '-';
        const instSuffix = data.instance && data.instance !== 'modem' ? ' — ' + data.instance : '';
        $('#last_updated').text(ts + (data.cached ? ' (cached)' : ' (live)') + instSuffix);

        const ponBadge = dev.pon_state === 'O5'
            ? '<span class="label label-success">O5 (Operation)</span>'
            : '<span class="label label-warning">' + escapeHtml(dev.pon_state || 'Unknown') + '</span>';

        $('#device_table tbody').html([
            ['{{ lang._("Model") }}', escapeHtml(dev.model || '-')],
            ['{{ lang._("Description") }}', escapeHtml(dev.description || '-')],
            ['{{ lang._("PON Registration") }}', ponBadge + ' &nbsp; <small class="text-muted">ONT ID: ' + escapeHtml(dev.ont_id || '-') + ' / ' + escapeHtml(dev.pon_mode || opt.pon_mode || '-') + '</small>'],
            ['{{ lang._("Serial Number") }}', '<code>' + escapeHtml(dev.serial_number || '-') + '</code>'],
            ['{{ lang._("Hardware / Firmware") }}', escapeHtml(dev.hardware_version || '-') + ' / ' + escapeHtml(dev.software_version || '-')],
            ['{{ lang._("MAC Address") }}', '<code>' + escapeHtml(dev.mac || '-') + '</code>'],
            ['{{ lang._("CPU / Memory") }}', escapeHtml((dev.cpu_percent !== null ? dev.cpu_percent + '%' : '-') + ' / ' + (dev.memory_percent !== null ? dev.memory_percent + '%' : '-'))],
            ['{{ lang._("Uptime") }}', escapeHtml(dev.uptime_human || '-')],
            ['{{ lang._("Modem Time") }}', escapeHtml(dev.system_time || '-')],
            ['{{ lang._("Status LEDs") }}', escapeHtml(led.mode_text || 'unknown')]
        ].map(r => '<tr><td style="width:35%"><b>' + r[0] + '</b></td><td>' + r[1] + '</td></tr>').join(''));

        const rxText = opt.rx_power_dbm !== null ? opt.rx_power_dbm + ' dBm' : '-';
        const txText = opt.tx_power_dbm !== null ? opt.tx_power_dbm + ' dBm' : '-';
        const tempStatus = opt.temp_status || (opt.temperature_c >= opt.temp_crit_c ? 'crit' : (opt.temperature_c >= opt.temp_warn_c ? 'warn' : 'ok'));
        const tempBadge = opt.temperature_c !== null
            ? healthBadge(tempStatus, opt.temperature_c + ' °C')
            : '-';
        const losBadge = opt.los_status === 1
            ? '<span class="label label-danger">LOS alarm</span>'
            : (opt.los_status === 0 ? '<span class="label label-success">OK</span>' : '-');

        $('#optical_table tbody').html([
            ['{{ lang._("Rx Optical Power") }}', healthBadge(opt.rx_status, rxText) + ' <small class="text-muted">(' + escapeHtml(opt.rx_ref || '-') + ')</small>'],
            ['{{ lang._("Tx Optical Power") }}', healthBadge(opt.tx_status, txText) + ' <small class="text-muted">(' + escapeHtml(opt.tx_ref || '-') + ')</small>'],
            ['{{ lang._("Transceiver Temp") }}', tempBadge],
            ['{{ lang._("Supply Voltage") }}', opt.voltage_v !== null ? escapeHtml(opt.voltage_v + ' V (' + opt.voltage_mv + ' mV)') : '-'],
            ['{{ lang._("Laser Bias Current") }}', opt.bias_ma !== null ? escapeHtml(opt.bias_ma + ' mA') : '-'],
            ['{{ lang._("Signal Loss (LOS)") }}', losBadge + (opt.max_distance_km !== null && opt.max_distance_km !== undefined ? ' <small class="text-muted">' + escapeHtml(opt.max_distance_km + ' km max') + '</small>' : '')],
            ['{{ lang._("Wavelengths (Tx / Rx)") }}', escapeHtml((opt.tx_wavelength_nm || '-') + ' nm / ' + (opt.rx_wavelength_nm || '-') + ' nm')],
            ['{{ lang._("Module Vendor / SN") }}', escapeHtml((opt.vendor_name || '-') + ' / ' + (opt.vendor_sn || '-'))],
            ['{{ lang._("OLT Class / Tx Power") }}', escapeHtml((opt.olt_budget_class || '-') + (opt.olt_tx_power_dbm !== null ? ' (' + opt.olt_tx_power_dbm + ' dBm)' : ''))],
            ['{{ lang._("PON Traffic (Rx / Tx)") }}', formatBytes(pon.bytes_received) + ' / ' + formatBytes(pon.bytes_sent)],
            ['{{ lang._("PON Errors (Rx / Tx / Drop)") }}', escapeHtml((pon.errors_received || 0) + ' / ' + (pon.errors_sent || 0) + ' / ' + (pon.discard_packets_received || 0))]
        ].map(r => '<tr><td style="width:40%"><b>' + r[0] + '</b></td><td>' + r[1] + '</td></tr>').join(''));

        const ports = data.ports || [];
        let portRates = {};
        try { portRates = (lastHistoryData && lastHistoryData.summary && lastHistoryData.summary.port_rates) || {}; } catch (e) { portRates = {}; }
        const fmtRate = r => (r !== undefined && r !== null && !isNaN(r)) ? r.toFixed(2) + ' Mbps' : '-';
        if (ports.length === 0) {
            $('#ports_table tbody').html('<tr><td colspan="8" class="text-muted">{{ lang._("No Ethernet ports reported.") }}</td></tr>');
        } else {
            $('#ports_table tbody').html(ports.map(p => {
                const st = p.up
                    ? '<span class="label label-success">Up</span>'
                    : '<span class="label label-default">Down</span>';
                const pr = portRates[p.name] || {};
                return '<tr>' +
                    '<td><b>' + escapeHtml(p.name) + '</b></td>' +
                    '<td>' + st + '</td>' +
                    '<td>' + escapeHtml(p.speed) + '</td>' +
                    '<td>' + escapeHtml(p.duplex) + '</td>' +
                    '<td>' + formatBytes(p.rx_bytes) + ' <small class="text-muted">(' + escapeHtml(p.rx_packets) + ' pkts)</small></td>' +
                    '<td>' + formatBytes(p.tx_bytes) + ' <small class="text-muted">(' + escapeHtml(p.tx_packets) + ' pkts)</small></td>' +
                    '<td>' + escapeHtml((p.rx_bad_bytes || 0) + ' / ' + (p.tx_bad_bytes || 0)) + '</td>' +
                    '<td>' + fmtRate(pr.rx_mbps ? pr.rx_mbps.avg : undefined) + ' / ' + fmtRate(pr.tx_mbps ? pr.tx_mbps.avg : undefined) + '</td>' +
                '</tr>';
            }).join(''));
        }

        const ar = data.auto_reboot || {};
        if (ar.supported) {
            $('#ar_enabled').prop('checked', !!ar.enabled);
            $('#ar_days').val(ar.running_days || 15);
            $('#ar_start').val(ar.start_time || '02:00');
            $('#ar_end').val(ar.end_time || '05:30');
            $('#ar_traffic').prop('checked', !!ar.enable_traffic);
            $('#autoreboot_panel').show();
        }

        const ledSchedules = (led && led.schedules) ? led.schedules : [];
        if (ledSchedules.length === 0) {
            $('#led_sched_table tbody').html('<tr><td colspan="3" class="text-muted">{{ lang._("No LED-off schedules configured.") }}</td></tr>');
        } else {
            $('#led_sched_table tbody').html(ledSchedules.map(s =>
                '<tr><td>' + escapeHtml(s.start_time) + '</td><td>' + escapeHtml(s.end_time) + '</td>' +
                '<td><button class="btn btn-xs btn-danger btn-del-led-sched" data-domain="' + escapeHtml(s.domain) + '" type="button"><i class="fa fa-trash"></i></button></td></tr>'
            ).join(''));
        }

        const prov = data.provisioning || {};
        const oa = prov.ont_auth || {};
        $('#prov_auth_table tbody').html([
            ['{{ lang._("PON Mode") }}', escapeHtml(oa.pon_mode || '-')],
            ['{{ lang._("GPON / ONT Serial") }}', '<code>' + escapeHtml(oa.gpon_sn || '-') + '</code>'],
            ['{{ lang._("PLOAM Password") }}', oa.ploam_password_set
                ? '<code id="ploam_value">' + escapeHtml(oa.ploam_password_masked) + '</code>' +
                  (canManageProvisioning ? ' <button type="button" id="ploam_toggle" class="btn btn-default btn-xs" aria-label="{{ lang._("Show PLOAM password") }}" aria-controls="ploam_value" aria-pressed="false"><i class="fa fa-eye" aria-hidden="true"></i></button>' : '')
                : '<span class="text-muted">{{ lang._("Not set") }}</span>'],
            ['{{ lang._("LOID Auth") }}', oa.loid_enabled ? 'Enabled (' + escapeHtml(oa.loid || '-') + ')' : 'Disabled']
        ].map(r => '<tr><td style="width:40%"><b>' + r[0] + '</b></td><td>' + r[1] + '</td></tr>').join(''));

        const lanIfs = (prov.lan_dhcp && prov.lan_dhcp.interfaces) ? prov.lan_dhcp.interfaces : [];
        $('#prov_lan_table tbody').html(lanIfs.length
            ? lanIfs.map(i => '<tr><td>' + escapeHtml(i.ip_address) + '</td><td>' + escapeHtml(i.subnet_mask) + '</td><td>' + (i.enabled ? '<span class="label label-success">Enabled</span>' : '<span class="label label-default">Disabled</span>') + '</td></tr>').join('')
            : '<tr><td colspan="3" class="text-muted">-</td></tr>');

        const mf = prov.mac_filter || {};
        const mfRules = mf.rules || [];
        $('#prov_mac_summary').text(mf.supported
            ? (mf.enabled ? '{{ lang._("Enabled") }}' : '{{ lang._("Disabled") }}') + ' / ' + mf.mode
            : '{{ lang._("Unavailable") }}');
        const $rules = $('#prov_mac_rules').empty();
        mfRules.forEach(rule => {
            const $item = $('<li>').append($('<code>').text(rule.mac));
            if (canManageProvisioning && mf.supported) {
                $item.append(' ', $('<button>', {
                    type: 'button', class: 'btn btn-default btn-xs',
                    text: '{{ lang._("Remove") }}', disabled: provisioningBusy
                }).on('click', () => updateProvisioning('macFilter', {action: 'remove', value: rule.mac})));
            }
            $rules.append($item);
        });
        $('#prov_mac_controls').toggle(canManageProvisioning && Boolean(mf.supported));
        $('#prov_opnsense_mac').text(mf.opnsense_mac || '{{ lang._("Could not verify the OPNsense MAC for this modem.") }}');
        $('#prov_mac_use_local').toggle(Boolean(mf.opnsense_mac));

        const primary = lanIfs.find(i => i.enabled &&
            i.domain === 'InternetGatewayDevice.LANDevice.1.LANHostConfigManagement.IPInterface.1');
        $('#prov_lan_form').toggle(canManageProvisioning && Boolean(primary));
        const key = JSON.stringify([data.instance, data.modem_url, primary, mf.enabled, mf.mode]);
        if (provisioningKey !== key) {
            provisioningKey = key;
            $('#prov_mac_enabled').prop('checked', Boolean(mf.enabled));
            $('#prov_mac_mode').val(mf.mode || 'Blacklist');
            $('#prov_lan_ip').val(primary ? primary.ip_address : '');
            $('#prov_lan_mask').val(primary ? primary.subnet_mask : '');
        }

        const voip = prov.voip || {};
        const vLines = voip.lines || [];
        $('#prov_voip_proto').text(voip.protocol || '-');
        $('#prov_voip_table tbody').html(vLines.length
            ? vLines.map(l => '<tr><td>TEL' + escapeHtml(l.phy_port || '1') + '</td><td><code>' + escapeHtml(l.directory_number || '-') + '</code></td><td>' + (l.up ? '<span class="label label-success">' + escapeHtml(l.status) + '</span>' : '<span class="label label-warning">' + escapeHtml(l.status || 'Down') + '</span>') + '</td><td>' + escapeHtml(l.call_state || '-') + '</td><td>' + escapeHtml(l.register_error || '-') + '</td></tr>').join('')
            : '<tr><td colspan="5" class="text-muted">{{ lang._("No VoIP lines provisioned.") }}</td></tr>');

        const wans = prov.wan_connections || [];
        $('#prov_wan_table tbody').html(wans.length
            ? wans.map(w => {
                const v6 = (w.ipv6_address || '-') + (w.ipv6_prefix ? ' <small class="text-muted">(' + escapeHtml(w.ipv6_prefix) + ')</small>' : '');
                return '<tr><td>' + escapeHtml(w.conn_type) + '</td><td>' + escapeHtml(w.mode || '-') + '</td><td>' + escapeHtml(w.status || '-') + '</td><td><code>' + escapeHtml(w.ip_address || '-') + '</code></td><td><code>' + v6 + '</code></td><td>' + escapeHtml(w.vlan_id || '-') + '</td><td>' + escapeHtml(w.service_list || '-') + '</td></tr>';
            }).join('')
            : '<tr><td colspan="7" class="text-muted">{{ lang._("Transparent L2 bridge mode (no L3 WAN connections configured on ONT).") }}</td></tr>');

        const wf = data.wifi || {};
        if (wf.supported) {
            $('#prov_wifi_heading, #prov_wifi_summary, #prov_wifi_table').show();
            const nClients = wf.client_count !== null && wf.client_count !== undefined ? wf.client_count : '-';
            $('#prov_wifi_summary').html('{{ lang._("Associated WLAN clients:") }} <b>' + escapeHtml(String(nClients)) + '</b>');
            $('#prov_wifi_table tbody').html((wf.networks || []).map(n =>
                '<tr><td>' + escapeHtml(n.ssid) + '</td><td>' + escapeHtml(n.channel || '-') + '</td><td>' + escapeHtml(n.auth_mode || '-') + '</td><td>' + (n.enabled ? '<span class="label label-success">Up</span>' : '<span class="label label-default">Disabled</span>') + '</td></tr>'
            ).join(''));
        } else {
            $('#prov_wifi_heading, #prov_wifi_summary, #prov_wifi_table').hide();
        }

        const clients = prov.lan_clients || [];
        $('#prov_clients_table tbody').html(clients.length
            ? clients.map(c => '<tr><td>' + escapeHtml(c.hostname || '-') + '</td><td><code>' + escapeHtml(c.ip_address || '-') + '</code></td><td><code>' + escapeHtml(c.mac_address || '-') + '</code></td><td>' + escapeHtml(c.port || '-') + '</td><td>' + escapeHtml(c.status || '-') + '</td></tr>').join('')
            : '<tr><td colspan="5" class="text-muted">{{ lang._("No LAN clients reported (expected in transparent bridge mode).") }}</td></tr>');
    }

    let selectedInstance = '';
    function loadStatus(force) {
        const request = ++statusRequest;
        $('#btn_refresh_icon').addClass('fa-spin');
        const q = [];
        if (force) q.push('force=1');
        if (selectedInstance && selectedInstance !== 'modem') q.push('instance=' + encodeURIComponent(selectedInstance));
        ajaxGet('/api/huaweifibremodem/service/status' + (q.length ? '?' + q.join('&') : ''), {}, function(data) {
            if (request !== statusRequest) return;
            $('#btn_refresh_icon').removeClass('fa-spin');
            renderStatus(data);
        });
    }

    function loadInstanceList() {
        ajaxGet('/api/huaweifibremodem/settings/get', {}, function(data) {
            canManageProvisioning = Boolean(data && data.settings);
            if (lastStatusPayload && lastStatusPayload.ok) renderStatus(lastStatusPayload);
            const modemMap = data && data.settings && data.settings.modems && data.settings.modems.modem ? data.settings.modems.modem : {};
            const modems = Object.values(modemMap || {});
            if (!modems.length) return;
            const $sel = $('#instance_select');
            $sel.empty().append('<option value="modem">' + escapeHtml('{{ lang._("Primary modem") }}') + '</option>');
            modems.forEach(m => $sel.append($('<option>').val(m.name || '').text(m.name || 'modem')));
            $sel.show();
        });
    }

    $('#instance_select').change(function() {
        selectedInstance = $(this).val() || '';
        lastStatusPayload = null;
        provisioningKey = '';
        $('#prov_mac_controls, #prov_lan_form, #ploam_toggle').hide();
        $('#prov_mac_rules, #ploam_value').empty();
        loadStatus(false);
    });

    function updateProvisioning(endpoint, payload) {
        if (provisioningBusy || !lastStatusPayload || !lastStatusPayload.ok) return;
        provisioningBusy = true;
        payload.instance = lastStatusPayload.instance || 'modem';
        const $controls = $('#prov_mac_controls :input, #prov_mac_rules :button, #prov_lan_form :input');
        $controls.prop('disabled', true);
        ajaxCall('/api/huaweifibremodem/service/' + endpoint, payload, function(data) {
            if (!data || !data.ok) {
                BootstrapDialog.alert($('<div>').text((data && data.error) || '{{ lang._("The modem change could not be confirmed.") }}'));
            } else if (endpoint === 'setLan') {
                BootstrapDialog.alert($('<div>').text('{{ lang._("Plugin Modem URL updated to") }} ' + data.modem_url));
            }
            provisioningBusy = false;
            $controls.add('#prov_mac_rules :button').prop('disabled', false);
            provisioningKey = '';
            loadStatus(true);
        });
    }

    $(document).on('click', '#ploam_toggle', function() {
        const $button = $(this);
        const $value = $('#ploam_value');
        const status = lastStatusPayload;
        if (!status || !status.ok) return;
        if ($button.attr('aria-pressed') === 'true') {
            $value.text(status.provisioning.ont_auth.ploam_password_masked);
            $button.attr({'aria-label': '{{ lang._("Show PLOAM password") }}', 'aria-pressed': 'false'})
                .find('i').attr('class', 'fa fa-eye');
            return;
        }
        $button.prop('disabled', true);
        ajaxCall('/api/huaweifibremodem/service/ploamPassword', {instance: status.instance || 'modem'}, function(data) {
            if (!$.contains(document, $button[0]) || !$button.is(':visible')) return;
            if (data && data.ok) {
                $value.text(data.password);
                $button.attr({'aria-label': '{{ lang._("Hide PLOAM password") }}', 'aria-pressed': 'true'})
                    .find('i').attr('class', 'fa fa-eye-slash');
            } else {
                BootstrapDialog.alert($('<div>').text((data && data.error) || '{{ lang._("Could not read the PLOAM password.") }}'));
            }
        }).always(() => $button.prop('disabled', false));
    });
    $('a[href="#tab_provisioning"]').on('hide.bs.tab', function() {
        const $button = $('#ploam_toggle[aria-pressed="true"]');
        if ($button.length) $button.trigger('click');
    });

    $('#prov_mac_policy').on('submit', function(event) {
        event.preventDefault();
        const enabled = $('#prov_mac_enabled').prop('checked');
        const mode = $('#prov_mac_mode').val();
        const mf = lastStatusPayload?.provisioning?.mac_filter;
        if (!mf) return;
        const mac = mf.opnsense_mac;
        const listed = mac && mf.rules.some(r => r.mac.toLowerCase() === mac.toLowerCase());
        if (enabled && (!mac || (mode === 'Whitelist' ? !listed : listed))) {
            const warning = !mac ? '{{ lang._("Filtering could lock out OPNsense. Its modem-facing MAC could not be detected.") }}'
                : (mode === 'Whitelist' ? '{{ lang._("Add the OPNsense MAC to the whitelist before enabling it.") }}'
                    : '{{ lang._("Remove the OPNsense MAC from the blacklist before enabling it.") }}') + ' ' + mac;
            BootstrapDialog.alert($('<div>').text(warning));
            return;
        }
        updateProvisioning('macFilter', {action: 'set', value: enabled ? '1' : '0', mode});
    });
    $('#prov_mac_use_local').on('click', function() {
        const mac = lastStatusPayload?.provisioning?.mac_filter?.opnsense_mac;
        if (mac) $('#prov_mac_address').val(mac).trigger('focus');
    });
    $('#prov_mac_add').on('submit', function(event) {
        event.preventDefault();
        updateProvisioning('macFilter', {action: 'add', value: $('#prov_mac_address').val().trim()});
    });
    $('#prov_lan_form').on('submit', function(event) {
        event.preventDefault();
        const status = lastStatusPayload;
        if (!status || !status.ok) return;
        const payload = {
            ip_address: $('#prov_lan_ip').val().trim(),
            subnet_mask: $('#prov_lan_mask').val().trim(),
            modem_url: status.modem_url
        };
        BootstrapDialog.confirm({
            message: '{{ lang._("Moving the modem can interrupt management access and affect DHCP clients. Continue with the new address and subnet?") }}',
            callback: confirmed => {
                if (confirmed && lastStatusPayload?.instance === status.instance) updateProvisioning('setLan', payload);
            }
        });
    });

    function loadHistory() {
        ajaxGet('/api/huaweifibremodem/service/history', {}, function(data) {
            if (!data || !data.ok) return;
            lastHistoryData = data;
            const entries = data.entries || [];
            const sum = data.summary || {};
            const fmtStat = (s, unit) => s && s.min !== null ? (s.min + ' / ' + s.avg + ' / ' + s.max + ' ' + unit) : '-';
            $('#hist_rx_stat').text(fmtStat(sum.rx_power_dbm, 'dBm'));
            $('#hist_tx_stat').text(fmtStat(sum.tx_power_dbm, 'dBm'));
            $('#hist_temp_stat').text(fmtStat(sum.temperature_c, '°C'));
            const thr = sum.throughput_mbps || {};
            $('#hist_rxrate_stat').text(fmtStat(thr.rx, 'Mbps'));
            $('#hist_txrate_stat').text(fmtStat(thr.tx, 'Mbps'));
            $('#hist_rx_spark').html(renderSparkline(entries.map(e => e.rx_power_dbm), '#337ab7', 260, 42));
            $('#hist_temp_spark').html(renderSparkline(entries.map(e => e.temperature_c), '#d9534f', 260, 42));
            $('#hist_rx_chart').html(renderBigChart(entries.map(e => e.rx_power_dbm), '#337ab7', 520, 140));

            // Client-side aggregate throughput series (rate between recorded
            // counter samples, summed across all ports).
            const te = entries.filter(e => e.ports && Object.keys(e.ports).length);
            const rateSeries = [];
            for (let i = 1; i < te.length; i++) {
                const dt = te[i].timestamp - te[i - 1].timestamp;
                if (dt < 1) continue;
                let dr = 0, dtb = 0, seen = false;
                Object.keys(te[i].ports).forEach(n => {
                    const prev = (te[i - 1].ports || {})[n];
                    if (prev && te[i].ports[n].rx_bytes >= prev.rx_bytes) {
                        dr += te[i].ports[n].rx_bytes - prev.rx_bytes;
                        dtb += Math.max(0, te[i].ports[n].tx_bytes - prev.tx_bytes);
                        seen = true;
                    }
                });
                if (seen) rateSeries.push({rx: dr * 8 / dt / 1e6, tx: dtb * 8 / dt / 1e6});
            }
            $('#hist_thru_chart').html(renderBigChart(rateSeries.map(r => r.rx), '#5cb85c', 520, 140));

            if (entries.length === 0) {
                $('#history_table tbody').html('<tr><td colspan="7" class="text-muted">{{ lang._("No history samples recorded yet. Add a Cron job or refresh periodically.") }}</td></tr>');
                return;
            }
            const recent = entries.slice().reverse().slice(0, 50);
            $('#history_table tbody').html(recent.map(e => {
                const t = e.timestamp ? new Date(e.timestamp * 1000).toLocaleString() : '-';
                return '<tr>' +
                    '<td>' + escapeHtml(t) + '</td>' +
                    '<td>' + escapeHtml(e.pon_state || '-') + '</td>' +
                    '<td>' + escapeHtml(e.rx_power_dbm !== null ? e.rx_power_dbm + ' dBm' : '-') + '</td>' +
                    '<td>' + escapeHtml(e.tx_power_dbm !== null ? e.tx_power_dbm + ' dBm' : '-') + '</td>' +
                    '<td>' + escapeHtml(e.temperature_c !== null ? e.temperature_c + ' °C' : '-') + '</td>' +
                    '<td>' + escapeHtml(e.voltage_v !== null ? e.voltage_v + ' V' : '-') + '</td>' +
                    '<td>' + escapeHtml((e.cpu_percent ?? '-') + '% / ' + (e.memory_percent ?? '-') + '%') + '</td>' +
                '</tr>';
            }).join(''));
        });
    }

    let cachedLogs = [];
    function renderLogs() {
        const q = ($('#log_filter').val() || '').toLowerCase();
        const filtered = q ? cachedLogs.filter(l => l.toLowerCase().indexOf(q) !== -1) : cachedLogs;
        $('#modem_logs_pre').text(filtered.length ? filtered.join('\n') : '{{ lang._("No matching log entries.") }}');
    }

    function loadLogs() {
        $('#modem_logs_pre').text('{{ lang._("Loading logs from modem...") }}');
        const url = $('#logs_show_login').prop('checked')
            ? '/api/huaweifibremodem/service/logs?raw=1'
            : '/api/huaweifibremodem/service/logs';
        ajaxGet(url, {}, function(data) {
            if (data && data.ok) {
                cachedLogs = data.lines || [];
                renderLogs();
                const hidden = data.hidden_login_entries || 0;
                const $note = $('#log_hidden_note');
                if (hidden > 0) {
                    $note.text('{{ lang._("%s login or session entries from periodic modem logins by this plugin are hidden. Tick Show login entries and reload to see them.") }}'.replace('%s', hidden)).show();
                } else {
                    $note.text('').hide();
                }
            } else {
                $('#modem_logs_pre').text((data && data.error) ? data.error : '{{ lang._("Failed to load logs.") }}');
            }
        });
    }

    let autoRefreshTimer = null;
    $('#auto_refresh_select').change(function() {
        if (autoRefreshTimer) {
            clearInterval(autoRefreshTimer);
            autoRefreshTimer = null;
        }
        const secs = parseInt($(this).val(), 10);
        if (secs > 0) {
            autoRefreshTimer = setInterval(function() { loadStatus(false); }, secs * 1000);
        }
    });

    let logsAutoRefreshTimer = null;
    $('#logs_auto_refresh_select').change(function() {
        if (logsAutoRefreshTimer) {
            clearInterval(logsAutoRefreshTimer);
            logsAutoRefreshTimer = null;
        }
        const secs = parseInt($(this).val(), 10);
        if (secs > 0) {
            logsAutoRefreshTimer = setInterval(function() { loadLogs(); }, secs * 1000);
        }
    });

    $('#btn_refresh').click(function() { loadStatus(true); });
    $('#btn_load_logs').click(function() { loadLogs(); });
    $('#btn_load_history').click(function() { loadHistory(); });
    $('#btn_clear_history').click(function() {
        BootstrapDialog.confirm({
            title: '{{ lang._("Clear Signal History") }}',
            message: '{{ lang._("Delete all recorded optical signal history samples?") }}',
            type: BootstrapDialog.TYPE_WARNING,
            callback: function(confirmed) {
                if (confirmed) {
                    ajaxCall('/api/huaweifibremodem/service/clearHistory', {}, function() {
                        loadHistory();
                    });
                }
            }
        });
    });
    $('#btn_download_csv').click(function() { downloadHistory('csv'); });
    $('#btn_download_json').click(function() { downloadHistory('json'); });
    $('#log_filter').on('input', renderLogs);
    $('#logs_show_login').change(function() { loadLogs(); });

    $('#btn_export_diag').click(function() {
        if (!lastStatusPayload) return;
        const blob = new Blob([JSON.stringify(lastStatusPayload, null, 2)], {type: 'application/json'});
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = 'huawei-fibre-modem-diagnostics.json';
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
    });

    $('.btn-led').click(function() {
        const state = $(this).data('state');
        ajaxCall('/api/huaweifibremodem/service/led', {state: state}, function(data) {
            if (data && data.ok) {
                loadStatus(true);
            } else {
                BootstrapDialog.alert((data && data.error) ? data.error : '{{ lang._("Failed to change LED state.") }}');
            }
        });
    });

    $(window).on('beforeunload', function() {
        if (autoRefreshTimer) clearInterval(autoRefreshTimer);
        if (logsAutoRefreshTimer) clearInterval(logsAutoRefreshTimer);
    });

    function hhmmToMinutes(val) {
        const parts = String(val || '02:00').split(':');
        return (parseInt(parts[0], 10) || 0) * 60 + (parseInt(parts[1], 10) || 0);
    }

    $('#btn_save_autoreboot').click(function() {
        const payload = {
            enabled: $('#ar_enabled').is(':checked'),
            running_days: parseInt($('#ar_days').val(), 10) || 15,
            start_minutes: hhmmToMinutes($('#ar_start').val()),
            end_minutes: hhmmToMinutes($('#ar_end').val()),
            enable_traffic: $('#ar_traffic').is(':checked')
        };
        ajaxCall('/api/huaweifibremodem/service/autoReboot', payload, function(data) {
            if (data && data.ok) {
                $('#controls_msg').removeClass('alert-danger').addClass('alert-success').text('{{ lang._("ONT scheduled auto-reboot settings updated.") }}').show();
                loadStatus(true);
            } else {
                $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text((data && data.error) || '{{ lang._("Failed to update auto-reboot settings.") }}').show();
            }
        });
    });

    $('#btn_save_flash').click(function() {
        ajaxCall('/api/huaweifibremodem/service/saveConfig', {}, function(data) {
            if (data && data.ok) {
                $('#controls_msg').removeClass('alert-danger').addClass('alert-success').text(data.message || '{{ lang._("Saved to ONT flash.") }}').show();
            } else {
                $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text((data && data.error) || '{{ lang._("Failed to save ONT config.") }}').show();
            }
        });
    });

    $('#btn_add_led_sched').click(function() {
        const start_time = $('#led_sched_start').val();
        const end_time = $('#led_sched_end').val();
        ajaxCall('/api/huaweifibremodem/service/ledScheduleAdd', {start_time: start_time, end_time: end_time}, function(data) {
            if (data && data.ok) {
                $('#controls_msg').removeClass('alert-danger').addClass('alert-success').text('{{ lang._("LED-off schedule added.") }}').show();
                loadStatus(true);
            } else {
                $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text((data && data.error) || '{{ lang._("Failed to add LED schedule.") }}').show();
            }
        });
    });

    $(document).on('click', '.btn-del-led-sched', function() {
        const domain = $(this).data('domain');
        ajaxCall('/api/huaweifibremodem/service/ledScheduleDel', {domain: domain}, function(data) {
            if (data && data.ok) {
                $('#controls_msg').removeClass('alert-danger').addClass('alert-success').text('{{ lang._("LED-off schedule removed.") }}').show();
                loadStatus(true);
            } else {
                $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text((data && data.error) || '{{ lang._("Failed to remove LED schedule.") }}').show();
            }
        });
    });

    $('#btn_rotate_pw').click(function() {
        const pw1 = $('#new_ont_pw').val();
        const pw2 = $('#new_ont_pw_confirm').val();
        if (!pw1 || pw1.length < 4) {
            $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text('{{ lang._("Password must be at least 4 characters.") }}').show();
            return;
        }
        if (pw1 !== pw2) {
            $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text('{{ lang._("Passwords do not match.") }}').show();
            return;
        }
        BootstrapDialog.confirm({
            title: '{{ lang._("Rotate ONT Web Password") }}',
            message: '{{ lang._("Change the Huawei ONT web login password and update OPNsense settings in lockstep?") }}',
            type: BootstrapDialog.TYPE_WARNING,
            callback: function(confirmed) {
                if (confirmed) {
                    ajaxCall('/api/huaweifibremodem/service/changePassword', {new_password: pw1}, function(data) {
                        $('#new_ont_pw, #new_ont_pw_confirm').val('');
                        if (data && data.ok) {
                            $('#controls_msg').removeClass('alert-danger').addClass('alert-success').text(data.message || '{{ lang._("Password updated.") }}').show();
                        } else {
                            $('#controls_msg').removeClass('alert-success').addClass('alert-danger').text((data && data.error) || '{{ lang._("Password rotation failed.") }}').show();
                        }
                    });
                }
            }
        });
    });

    $('#btn_run_diagnose').click(function() {
        $('#diag_self_table tbody').html('<tr><td colspan="2" class="text-muted">{{ lang._("Running ONT self-diagnosis...") }}</td></tr>');
        ajaxGet('/api/huaweifibremodem/service/diagnose', {}, function(data) {
            if (!data || !data.ok) {
                $('#diag_self_table tbody').html('<tr><td colspan="2" class="text-danger">' + escapeHtml((data && data.error) || '{{ lang._("Diagnosis failed.") }}') + '</td></tr>');
                return;
            }
            const checks = data.checks || {};
            $('#diag_self_table tbody').html(Object.keys(checks).map(k => {
                const v = checks[k];
                const ok = String(v).toUpperCase() === 'OK';
                return '<tr><td><b>' + escapeHtml(k) + '</b></td><td><span class="label ' + (ok ? 'label-success' : 'label-danger') + '">' + escapeHtml(v) + '</span></td></tr>';
            }).join(''));
        });
    });

    $('#btn_run_ping').click(function() {
        const host = ($('#ping_host').val() || '').trim();
        const count = parseInt($('#ping_count').val(), 10) || 4;
        if (!host) return;
        $('#ping_output').text('{{ lang._("Running ping from ONT...") }}');
        ajaxCall('/api/huaweifibremodem/service/ping', {host: host, count: count}, function(data) {
            if (!data || !data.ok) {
                $('#ping_output').text((data && data.error) || '{{ lang._("Ping failed.") }}');
                return;
            }
            const p = data.ping || {};
            $('#ping_output').text(
                'State: ' + (p.state || '-') + '\n' +
                'Host:  ' + (p.host || host) + '\n' +
                'Sent:  ' + (p.repetitions || count) + '  Received: ' + (p.success_count || 0) + '  Lost: ' + (p.failure_count || 0) + '\n' +
                'RTT:   min ' + (p.min_ms || 0) + ' ms / avg ' + (p.avg_ms || 0) + ' ms / max ' + (p.max_ms || 0) + ' ms'
            );
        });
    });

    $('#btn_run_traceroute').click(function() {
        const host = ($('#trace_host').val() || '').trim();
        if (!host) return;
        $('#trace_output').text('{{ lang._("Running traceroute from ONT (may take up to 20s)...") }}');
        ajaxCall('/api/huaweifibremodem/service/traceroute', {host: host}, function(data) {
            if (!data || !data.ok) {
                $('#trace_output').text((data && data.error) || '{{ lang._("Traceroute failed.") }}');
                return;
            }
            const t = data.traceroute || {};
            const hops = t.hops || [];
            const lines = ['State: ' + (t.state || '-') + '  Host: ' + (data.host || host)];
            if (hops.length === 0) {
                lines.push('(No hops returned — ONT may be in L2 bridge mode without a default gateway)');
            } else {
                hops.forEach((h, i) => lines.push((i + 1) + '. ' + (h.address || h.host || '*') + '  ' + (h.rtt_ms || '-') + ' ms'));
            }
            $('#trace_output').text(lines.join('\n'));
        });
    });

    $('#btn_run_nslookup').click(function() {
        const host = ($('#ns_host').val() || '').trim();
        const dns_server = ($('#ns_server').val() || '').trim();
        if (!host) return;
        $('#ns_output').text('{{ lang._("Running NSLookup from ONT...") }}');
        ajaxCall('/api/huaweifibremodem/service/nslookup', {host: host, dns_server: dns_server}, function(data) {
            if (!data || !data.ok) {
                $('#ns_output').text((data && data.error) || '{{ lang._("NSLookup failed.") }}');
                return;
            }
            const ns = data.nslookup || {};
            const ans = ns.answers || [];
            if (ans.length === 0) {
                $('#ns_output').text('No DNS answers returned (ONT may be in L2 bridge mode without DNS).');
                return;
            }
            $('#ns_output').text(ans.map(a => (a.host || host) + ' -> ' + (a.ips || '-') + ' (' + (a.status || '-') + ')').join('\n'));
        });
    });

    $('#btn_reboot').click(function() {
        BootstrapDialog.confirm({
            title: '{{ lang._("Reboot Huawei Fibre Modem") }}',
            message: '{{ lang._("Are you sure you want to reboot the fibre ONT? Internet connectivity will drop for 1–2 minutes.") }}',
            type: BootstrapDialog.TYPE_DANGER,
            btnOKLabel: '{{ lang._("Reboot ONT") }}',
            callback: function(confirmed) {
                if (confirmed) {
                    ajaxCall('/api/huaweifibremodem/service/reboot', {}, function(data) {
                        BootstrapDialog.alert((data && data.message) ? data.message : ((data && data.error) || '{{ lang._("Reboot command sent.") }}'));
                    });
                }
            }
        });
    });

    $('a[href="#tab_history"]').on('shown.bs.tab', function() { loadHistory(); });
    $('a[href="#tab_ports"]').on('shown.bs.tab', function() { loadHistory(); });
    $('a[href="#tab_logs"]').on('shown.bs.tab', function() {
        if (cachedLogs.length === 0) loadLogs();
    });

    loadStatus(false);
    loadInstanceList();
});
</script>

<div id="modem_error_box" class="alert alert-warning" style="display:none; margin-bottom: 12px;">
    <strong>{{ lang._('Modem Telemetry Unavailable:') }}</strong>
    <span id="modem_error_text"></span>
    &nbsp;<a href="/ui/huaweifibremodem/index/settings" class="alert-link">{{ lang._('Open Settings') }}</a>
</div>

<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab_overview">{{ lang._('Overview & Optical') }}</a></li>
    <li><a data-toggle="tab" href="#tab_ports">{{ lang._('Ethernet Ports') }}</a></li>
    <li><a data-toggle="tab" href="#tab_history">{{ lang._('Signal History') }}</a></li>
    <li><a data-toggle="tab" href="#tab_provisioning">{{ lang._('Provisioning') }}</a></li>
    <li><a data-toggle="tab" href="#tab_diagnostics">{{ lang._('Diagnostics') }}</a></li>
    <li><a data-toggle="tab" href="#tab_controls">{{ lang._('Modem Controls') }}</a></li>
    <li><a data-toggle="tab" href="#tab_logs">{{ lang._('Modem Logs') }}</a></li>
</ul>

<div class="tab-content content-box">
    <div id="tab_overview" class="tab-pane fade in active" style="padding: 15px;">
        <div class="clearfix" style="margin-bottom: 12px;">
            <div class="pull-left text-muted" style="line-height: 30px;">
                {{ lang._('Last updated:') }} <span id="last_updated">-</span>
            </div>
            <div class="pull-right">
                <select id="instance_select" class="form-control input-sm" style="display:none; width:auto; vertical-align:middle; margin-right:4px;" title="{{ lang._('Modem instance') }}"></select>
                <select id="auto_refresh_select" class="form-control input-sm" style="display:inline-block; width:auto; vertical-align:middle; margin-right:4px;" title="{{ lang._('Auto-refresh interval') }}">
                    <option value="0">{{ lang._('Auto: Off') }}</option>
                    <option value="15">{{ lang._('Auto: 15s') }}</option>
                    <option value="30">{{ lang._('Auto: 30s') }}</option>
                    <option value="60">{{ lang._('Auto: 60s') }}</option>
                </select>
                <button id="btn_refresh" class="btn btn-primary btn-sm" type="button">
                    <i id="btn_refresh_icon" class="fa fa-refresh"></i> {{ lang._('Refresh') }}
                </button>
                <button id="btn_export_diag" class="btn btn-default btn-sm" type="button">
                    <i class="fa fa-download"></i> {{ lang._('Export JSON') }}
                </button>
                <button class="btn btn-default btn-sm btn-led" data-state="on" type="button">
                    <i class="fa fa-lightbulb-o"></i> {{ lang._('LEDs On') }}
                </button>
                <button class="btn btn-default btn-sm btn-led" data-state="off" type="button">
                    <i class="fa fa-moon-o"></i> {{ lang._('LEDs Off') }}
                </button>
                <button id="btn_reboot" class="btn btn-danger btn-sm" type="button">
                    <i class="fa fa-power-off"></i> {{ lang._('Reboot ONT') }}
                </button>
            </div>
        </div>

        <div class="row">
            <div class="col-md-6">
                <h4>{{ lang._('Device Information') }}</h4>
                <table id="device_table" class="table table-striped table-condensed">
                    <tbody><tr><td class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
            </div>
            <div class="col-md-6">
                <h4>{{ lang._('Optical / PON Telemetry') }}</h4>
                <table id="optical_table" class="table table-striped table-condensed">
                    <tbody><tr><td class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
            </div>
        </div>
    </div>

    <div id="tab_ports" class="tab-pane fade" style="padding: 15px;">
        <table id="ports_table" class="table table-striped table-condensed">
            <thead>
                <tr>
                    <th>{{ lang._('Port') }}</th>
                    <th>{{ lang._('Status') }}</th>
                    <th>{{ lang._('Speed') }}</th>
                    <th>{{ lang._('Duplex') }}</th>
                    <th>{{ lang._('Rx Traffic') }}</th>
                    <th>{{ lang._('Tx Traffic') }}</th>
                    <th>{{ lang._('Bad Bytes (Rx / Tx)') }}</th>
                    <th>{{ lang._('Avg Rate (Rx / Tx)') }}</th>
                </tr>
            </thead>
            <tbody><tr><td colspan="8" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
        </table>
        <p class="text-muted"><small>{{ lang._('Avg rate is computed from recorded signal-history counters (see Signal History tab).') }}</small></p>
    </div>

    <div id="tab_history" class="tab-pane fade" style="padding: 15px;">
        <div class="clearfix" style="margin-bottom: 12px;">
            <div class="pull-left text-muted" style="line-height: 30px;">
                {{ lang._('Min / Avg / Max — Rx:') }} <b id="hist_rx_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Tx:') }} <b id="hist_tx_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Temp:') }} <b id="hist_temp_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Rx Rate:') }} <b id="hist_rxrate_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Tx Rate:') }} <b id="hist_txrate_stat">-</b>
            </div>
            <div class="pull-right">
                <button id="btn_load_history" class="btn btn-primary btn-sm" type="button">
                    <i class="fa fa-refresh"></i> {{ lang._('Reload History') }}
                </button>
                <button id="btn_download_csv" class="btn btn-default btn-sm" type="button">
                    <i class="fa fa-file-text-o"></i> {{ lang._('CSV') }}
                </button>
                <button id="btn_download_json" class="btn btn-default btn-sm" type="button">
                    <i class="fa fa-file-code-o"></i> {{ lang._('JSON') }}
                </button>
                <button id="btn_clear_history" class="btn btn-default btn-sm" type="button">
                    <i class="fa fa-trash"></i> {{ lang._('Clear History') }}
                </button>
            </div>
        </div>
        <div class="row" style="margin-bottom: 12px;">
            <div class="col-md-6">
                <small class="text-muted">{{ lang._('Rx Optical Power Trend (dBm)') }}</small>
                <div id="hist_rx_spark"></div>
            </div>
            <div class="col-md-6">
                <small class="text-muted">{{ lang._('Transceiver Temperature Trend (°C)') }}</small>
                <div id="hist_temp_spark"></div>
            </div>
        </div>
        <div class="row" style="margin-bottom: 12px;">
            <div class="col-md-6">
                <small class="text-muted">{{ lang._('Rx Optical Power (dBm)') }}</small>
                <div id="hist_rx_chart"></div>
            </div>
            <div class="col-md-6">
                <small class="text-muted">{{ lang._('Aggregate Ethernet Throughput Rx (Mbps)') }}</small>
                <div id="hist_thru_chart"></div>
            </div>
        </div>
        <table id="history_table" class="table table-striped table-condensed">
            <thead>
                <tr>
                    <th>{{ lang._('Timestamp') }}</th>
                    <th>{{ lang._('PON') }}</th>
                    <th>{{ lang._('Rx Power') }}</th>
                    <th>{{ lang._('Tx Power') }}</th>
                    <th>{{ lang._('Temp') }}</th>
                    <th>{{ lang._('Voltage') }}</th>
                    <th>{{ lang._('CPU / RAM') }}</th>
                </tr>
            </thead>
            <tbody><tr><td colspan="7" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
        </table>
    </div>

    <div id="tab_provisioning" class="tab-pane fade" style="padding: 15px;">
        <div class="row">
            <div class="col-md-6">
                <h4>{{ lang._('ONT Authentication') }}</h4>
                <table id="prov_auth_table" class="table table-striped table-condensed">
                    <tbody><tr><td class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
            </div>
            <div class="col-md-6">
                <h4>{{ lang._('Management LAN Interface') }}</h4>
                <table id="prov_lan_table" class="table table-striped table-condensed">
                    <thead><tr><th>{{ lang._('IP Address') }}</th><th>{{ lang._('Subnet Mask') }}</th><th>{{ lang._('Status') }}</th></tr></thead>
                    <tbody><tr><td colspan="3" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
                <form id="prov_lan_form" class="form-inline" style="display:none; margin-bottom: 18px;">
                    <label for="prov_lan_ip">{{ lang._('IPv4 address') }}</label>
                    <input id="prov_lan_ip" class="form-control input-sm" type="text" inputmode="decimal" maxlength="15" required>
                    <label for="prov_lan_mask">{{ lang._('Subnet mask') }}</label>
                    <input id="prov_lan_mask" class="form-control input-sm" type="text" inputmode="decimal" maxlength="15" required>
                    <button type="submit" class="btn btn-default btn-sm">{{ lang._('Apply LAN settings') }}</button>
                    <p class="help-block">{{ lang._('For a new subnet, first add an OPNsense address or Virtual IP on the modem-facing interface. Check the modem DHCP pool if you use it.') }}</p>
                </form>
                <h4>{{ lang._('MAC Filtering') }}</h4>
                <div id="prov_mac_summary" style="padding: 6px 0;">-</div>
                <ul id="prov_mac_rules"></ul>
                <div id="prov_mac_controls" style="display:none;">
                    <div class="alert alert-warning">
                        {{ lang._('MAC filtering can lock out OPNsense. Include its MAC in whitelist mode and keep it off the list in blacklist mode.') }}
                        <br>{{ lang._('OPNsense modem-facing MAC') }} <code id="prov_opnsense_mac"></code>
                    </div>
                    <form id="prov_mac_policy" class="form-inline">
                        <label><input type="checkbox" id="prov_mac_enabled"> {{ lang._('Enable filtering') }}</label>
                        <select id="prov_mac_mode" class="form-control input-sm" aria-label="{{ lang._('MAC filter mode') }}">
                            <option value="Blacklist">{{ lang._('Blacklist') }}</option>
                            <option value="Whitelist">{{ lang._('Whitelist') }}</option>
                        </select>
                        <button type="submit" class="btn btn-default btn-sm">{{ lang._('Apply filter settings') }}</button>
                    </form>
                    <form id="prov_mac_add" class="form-inline" style="margin-top: 8px;">
                        <label for="prov_mac_address">{{ lang._('MAC address') }}</label>
                        <input id="prov_mac_address" class="form-control input-sm" type="text" placeholder="00:11:22:33:44:55" pattern="([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}" maxlength="17" required>
                        <button type="button" id="prov_mac_use_local" class="btn btn-default btn-sm">{{ lang._('Use OPNsense MAC') }}</button>
                        <button type="submit" class="btn btn-default btn-sm">{{ lang._('Add MAC') }}</button>
                    </form>
                </div>
            </div>
        </div>
        <div class="row" style="margin-top: 10px;">
            <div class="col-md-12">
                <h4>{{ lang._('VoIP / POTS Lines') }} <small class="text-muted">(<span id="prov_voip_proto">-</span>)</small></h4>
                <table id="prov_voip_table" class="table table-striped table-condensed">
                    <thead><tr><th>{{ lang._('Port') }}</th><th>{{ lang._('Number') }}</th><th>{{ lang._('Status') }}</th><th>{{ lang._('Call State') }}</th><th>{{ lang._('Register Error') }}</th></tr></thead>
                    <tbody><tr><td colspan="5" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
                <h4>{{ lang._('WAN Connections (Router / Bridge Mode)') }}</h4>
                <table id="prov_wan_table" class="table table-striped table-condensed">
                    <thead><tr><th>{{ lang._('Type') }}</th><th>{{ lang._('Mode') }}</th><th>{{ lang._('Status') }}</th><th>{{ lang._('IP Address') }}</th><th>{{ lang._('IPv6') }}</th><th>{{ lang._('VLAN') }}</th><th>{{ lang._('Service') }}</th></tr></thead>
                    <tbody><tr><td colspan="7" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
                <h4>{{ lang._('Connected LAN Clients (Router Mode)') }}</h4>
                <table id="prov_clients_table" class="table table-striped table-condensed">
                    <thead><tr><th>{{ lang._('Hostname') }}</th><th>{{ lang._('IP Address') }}</th><th>{{ lang._('MAC Address') }}</th><th>{{ lang._('Port') }}</th><th>{{ lang._('Status') }}</th></tr></thead>
                    <tbody><tr><td colspan="5" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
                <h4 id="prov_wifi_heading" style="display:none;">{{ lang._('Wireless (Router-Mode Models)') }}</h4>
                <div id="prov_wifi_summary" style="display:none; padding: 6px 0;">-</div>
                <table id="prov_wifi_table" class="table table-striped table-condensed" style="display:none;">
                    <thead><tr><th>{{ lang._('SSID') }}</th><th>{{ lang._('Channel') }}</th><th>{{ lang._('Auth') }}</th><th>{{ lang._('Status') }}</th></tr></thead>
                    <tbody></tbody>
                </table>
            </div>
        </div>
    </div>

    <div id="tab_diagnostics" class="tab-pane fade" style="padding: 15px;">
        <div class="row">
            <div class="col-md-6">
                <h4>{{ lang._('One-Click ONT Self-Diagnosis') }}</h4>
                <p><button id="btn_run_diagnose" class="btn btn-primary btn-sm" type="button"><i class="fa fa-stethoscope"></i> {{ lang._('Run Self-Diagnosis') }}</button></p>
                <table id="diag_self_table" class="table table-striped table-condensed">
                    <thead><tr><th>{{ lang._('Subsystem') }}</th><th>{{ lang._('Result') }}</th></tr></thead>
                    <tbody><tr><td colspan="2" class="text-muted">{{ lang._('Click Run Self-Diagnosis to query the ONT.') }}</td></tr></tbody>
                </table>
            </div>
            <div class="col-md-6">
                <h4>{{ lang._('ONT Ping Diagnostic') }}</h4>
                <div class="form-inline" style="margin-bottom:10px;">
                    <input type="text" id="ping_host" class="form-control input-sm" placeholder="1.1.1.1 or 192.168.100.2" style="width:200px;"/>
                    <input type="number" id="ping_count" class="form-control input-sm" min="1" max="10" value="4" style="width:65px;"/>
                    <button id="btn_run_ping" class="btn btn-primary btn-sm" type="button"><i class="fa fa-exchange"></i> {{ lang._('Ping from ONT') }}</button>
                </div>
                <pre id="ping_output" style="min-height:95px; font-size:12px;">{{ lang._('Enter a host or IP and click Ping from ONT.') }}</pre>
            </div>
        </div>
        <div class="row" style="margin-top: 12px;">
            <div class="col-md-6">
                <h4>{{ lang._('ONT Traceroute') }}</h4>
                <div class="form-inline" style="margin-bottom:10px;">
                    <input type="text" id="trace_host" class="form-control input-sm" placeholder="1.1.1.1" style="width:200px;"/>
                    <button id="btn_run_traceroute" class="btn btn-primary btn-sm" type="button"><i class="fa fa-sitemap"></i> {{ lang._('Traceroute') }}</button>
                </div>
                <pre id="trace_output" style="min-height:85px; font-size:12px;">{{ lang._('Enter a host or IP and click Traceroute.') }}</pre>
            </div>
            <div class="col-md-6">
                <h4>{{ lang._('ONT NSLookup') }}</h4>
                <div class="form-inline" style="margin-bottom:10px;">
                    <input type="text" id="ns_host" class="form-control input-sm" placeholder="example.com" style="width:160px;"/>
                    <input type="text" id="ns_server" class="form-control input-sm" placeholder="DNS (optional)" style="width:130px;"/>
                    <button id="btn_run_nslookup" class="btn btn-primary btn-sm" type="button"><i class="fa fa-search"></i> {{ lang._('Lookup') }}</button>
                </div>
                <pre id="ns_output" style="min-height:85px; font-size:12px;">{{ lang._('Enter a hostname and click Lookup.') }}</pre>
            </div>
        </div>
    </div>

    <div id="tab_controls" class="tab-pane fade" style="padding: 15px;">
        <div id="controls_msg" class="alert" style="display:none; margin-bottom:12px;"></div>
        <div id="autoreboot_panel" class="panel panel-default" style="display:none;">
            <div class="panel-heading"><strong>{{ lang._('ONT Scheduled Auto-Reboot') }}</strong></div>
            <div class="panel-body">
                <div class="form-horizontal">
                    <div class="form-group">
                        <label class="col-sm-3 control-label">{{ lang._('Enable Scheduled Reboot') }}</label>
                        <div class="col-sm-6"><input type="checkbox" id="ar_enabled"/></div>
                    </div>
                    <div class="form-group">
                        <label class="col-sm-3 control-label">{{ lang._('Running Days') }}</label>
                        <div class="col-sm-3"><input type="number" min="1" max="365" id="ar_days" class="form-control input-sm" value="15"/></div>
                    </div>
                    <div class="form-group">
                        <label class="col-sm-3 control-label">{{ lang._('Reboot Window (Start – End)') }}</label>
                        <div class="col-sm-6 form-inline">
                            <input type="time" id="ar_start" class="form-control input-sm" value="02:00"/>
                            &nbsp;–&nbsp;
                            <input type="time" id="ar_end" class="form-control input-sm" value="05:30"/>
                        </div>
                    </div>
                    <div class="form-group">
                        <label class="col-sm-3 control-label">{{ lang._('Only Reboot When Traffic Idle') }}</label>
                        <div class="col-sm-6"><input type="checkbox" id="ar_traffic"/></div>
                    </div>
                    <div class="form-group">
                        <div class="col-sm-offset-3 col-sm-6">
                            <button id="btn_save_autoreboot" class="btn btn-primary btn-sm" type="button">
                                <i class="fa fa-save"></i> {{ lang._('Apply Auto-Reboot to ONT') }}
                            </button>
                        </div>
                    </div>
                </div>
            </div>
        </div>
        <div class="panel panel-default">
            <div class="panel-heading"><strong>{{ lang._('Scheduled LED Off & Maintenance') }}</strong></div>
            <div class="panel-body">
                <div style="margin-bottom: 12px;">
                    <button class="btn btn-default btn-sm btn-led" data-state="on" type="button">
                        <i class="fa fa-lightbulb-o"></i> {{ lang._('LEDs On') }}
                    </button>
                    <button class="btn btn-default btn-sm btn-led" data-state="off" type="button">
                        <i class="fa fa-moon-o"></i> {{ lang._('LEDs Off') }}
                    </button>
                    <button class="btn btn-default btn-sm btn-led" data-state="schedule" type="button">
                        <i class="fa fa-clock-o"></i> {{ lang._('LEDs Scheduled') }}
                    </button>
                    <button id="btn_save_flash" class="btn btn-default btn-sm" type="button">
                        <i class="fa fa-hdd-o"></i> {{ lang._('Save ONT Config to Flash') }}
                    </button>
                    <a href="/api/huaweifibremodem/service/backupConfig" class="btn btn-default btn-sm">
                        <i class="fa fa-download"></i> {{ lang._('Download ONT Config Backup') }}
                    </a>
                </div>
                <div class="form-inline" style="margin-bottom: 10px;">
                    <label>{{ lang._('Add LED-Off Window:') }}</label>
                    <input type="time" id="led_sched_start" class="form-control input-sm" value="23:00"/>
                    &nbsp;–&nbsp;
                    <input type="time" id="led_sched_end" class="form-control input-sm" value="07:00"/>
                    <button id="btn_add_led_sched" class="btn btn-primary btn-sm" type="button">
                        <i class="fa fa-plus"></i> {{ lang._('Add Schedule') }}
                    </button>
                </div>
                <table id="led_sched_table" class="table table-striped table-condensed" style="max-width:420px;">
                    <thead><tr><th>{{ lang._('Start') }}</th><th>{{ lang._('End') }}</th><th></th></tr></thead>
                    <tbody><tr><td colspan="3" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
                </table>
            </div>
        </div>
        <div class="panel panel-default">
            <div class="panel-heading"><strong>{{ lang._('Rotate ONT Web Password') }}</strong></div>
            <div class="panel-body">
                <div class="form-inline">
                    <input type="password" id="new_ont_pw" class="form-control input-sm" placeholder="{{ lang._('New ONT password') }}" style="width:190px;"/>
                    <input type="password" id="new_ont_pw_confirm" class="form-control input-sm" placeholder="{{ lang._('Confirm password') }}" style="width:190px;"/>
                    <button id="btn_rotate_pw" class="btn btn-warning btn-sm" type="button">
                        <i class="fa fa-key"></i> {{ lang._('Rotate ONT & OPNsense Password') }}
                    </button>
                </div>
            </div>
        </div>
    </div>

    <div id="tab_logs" class="tab-pane fade" style="padding: 15px;">
        <div class="form-inline" style="margin-bottom: 10px;">
            <input type="text" id="log_filter" class="form-control input-sm" placeholder="{{ lang._('Filter log lines...') }}" style="width: 280px;"/>
            <select id="logs_auto_refresh_select" class="form-control input-sm" title="{{ lang._('Auto-refresh ONT logs') }}">
                <option value="0">{{ lang._('Auto: Off') }}</option>
                <option value="15">{{ lang._('Auto: 15s') }}</option>
                <option value="30">{{ lang._('Auto: 30s') }}</option>
                <option value="60">{{ lang._('Auto: 60s') }}</option>
            </select>
            <label class="checkbox-inline" style="margin-left: 10px;">
                <input type="checkbox" id="logs_show_login" value="option1"/> {{ lang._('Show login entries') }}
            </label>
            <button id="btn_load_logs" class="btn btn-primary btn-sm" type="button">
                <i class="fa fa-refresh"></i> {{ lang._('Reload Logs') }}
            </button>
            <a href="/ui/diagnostics/log/huaweifibremodem/latest" class="btn btn-default btn-sm">
                <i class="fa fa-file-text-o"></i> {{ lang._('OPNsense Syslog Alerts') }}
            </a>
        </div>
        <div id="log_hidden_note" class="text-muted" style="margin-bottom: 6px; font-size: 12px; display: none;"></div>
        <pre id="modem_logs_pre" style="max-height: 520px; overflow: auto; font-size: 12px;">{{ lang._('Click Reload Logs to fetch user logs from the ONT.') }}</pre>
    </div>
</div>
