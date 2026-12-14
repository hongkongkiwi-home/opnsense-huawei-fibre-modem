<script>
$(document).ready(function() {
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

    function renderStatus(data) {
        if (!data || !data.ok) {
            $('#modem_error_text').text((data && data.error) ? data.error : '{{ lang._("Unable to reach modem.") }}');
            $('#modem_error_box').show();
            return;
        }
        $('#modem_error_box').hide();

        const dev = data.device || {};
        const opt = data.optical || {};
        const pon = opt.pon_stats || {};
        const led = data.led || {};

        const ts = data.timestamp ? new Date(data.timestamp * 1000).toLocaleString() : '-';
        $('#last_updated').text(ts + (data.cached ? ' (cached)' : ' (live)'));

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
        const tempBadge = opt.temperature_c !== null
            ? healthBadge(opt.temperature_c > 70 ? 'crit' : (opt.temperature_c > 60 ? 'warn' : 'ok'), opt.temperature_c + ' °C')
            : '-';

        $('#optical_table tbody').html([
            ['{{ lang._("Rx Optical Power") }}', healthBadge(opt.rx_status, rxText) + ' <small class="text-muted">(' + escapeHtml(opt.rx_ref || '-') + ')</small>'],
            ['{{ lang._("Tx Optical Power") }}', healthBadge(opt.tx_status, txText) + ' <small class="text-muted">(' + escapeHtml(opt.tx_ref || '-') + ')</small>'],
            ['{{ lang._("Transceiver Temp") }}', tempBadge],
            ['{{ lang._("Supply Voltage") }}', opt.voltage_v !== null ? escapeHtml(opt.voltage_v + ' V (' + opt.voltage_mv + ' mV)') : '-'],
            ['{{ lang._("Laser Bias Current") }}', opt.bias_ma !== null ? escapeHtml(opt.bias_ma + ' mA') : '-'],
            ['{{ lang._("Wavelengths (Tx / Rx)") }}', (opt.tx_wavelength_nm || '-') + ' nm / ' + (opt.rx_wavelength_nm || '-') + ' nm'],
            ['{{ lang._("Module Vendor / SN") }}', escapeHtml((opt.vendor_name || '-') + ' / ' + (opt.vendor_sn || '-'))],
            ['{{ lang._("OLT Class / Tx Power") }}', escapeHtml((opt.olt_budget_class || '-') + (opt.olt_tx_power_dbm !== null ? ' (' + opt.olt_tx_power_dbm + ' dBm)' : ''))],
            ['{{ lang._("PON Traffic (Rx / Tx)") }}', formatBytes(pon.bytes_received) + ' / ' + formatBytes(pon.bytes_sent)],
            ['{{ lang._("PON Errors (Rx / Tx / Drop)") }}', escapeHtml((pon.errors_received || 0) + ' / ' + (pon.errors_sent || 0) + ' / ' + (pon.discard_packets_received || 0))]
        ].map(r => '<tr><td style="width:40%"><b>' + r[0] + '</b></td><td>' + r[1] + '</td></tr>').join(''));

        const ports = data.ports || [];
        if (ports.length === 0) {
            $('#ports_table tbody').html('<tr><td colspan="7" class="text-muted">{{ lang._("No Ethernet ports reported.") }}</td></tr>');
        } else {
            $('#ports_table tbody').html(ports.map(p => {
                const st = p.up
                    ? '<span class="label label-success">Up</span>'
                    : '<span class="label label-default">Down</span>';
                return '<tr>' +
                    '<td><b>' + escapeHtml(p.name) + '</b></td>' +
                    '<td>' + st + '</td>' +
                    '<td>' + escapeHtml(p.speed) + '</td>' +
                    '<td>' + escapeHtml(p.duplex) + '</td>' +
                    '<td>' + formatBytes(p.rx_bytes) + ' <small class="text-muted">(' + escapeHtml(p.rx_packets) + ' pkts)</small></td>' +
                    '<td>' + formatBytes(p.tx_bytes) + ' <small class="text-muted">(' + escapeHtml(p.tx_packets) + ' pkts)</small></td>' +
                    '<td>' + escapeHtml((p.rx_bad_bytes || 0) + ' / ' + (p.tx_bad_bytes || 0)) + '</td>' +
                '</tr>';
            }).join(''));
        }
    }

    function loadStatus(force) {
        $('#btn_refresh_icon').addClass('fa-spin');
        ajaxGet('/api/huaweifibremodem/service/status' + (force ? '?force=1' : ''), {}, function(data) {
            $('#btn_refresh_icon').removeClass('fa-spin');
            renderStatus(data);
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
        ajaxGet('/api/huaweifibremodem/service/logs', {}, function(data) {
            if (data && data.ok) {
                cachedLogs = data.lines || [];
                renderLogs();
            } else {
                $('#modem_logs_pre').text((data && data.error) ? data.error : '{{ lang._("Failed to load logs.") }}');
            }
        });
    }

    $('#btn_refresh').click(function() { loadStatus(true); });
    $('#btn_load_logs').click(function() { loadLogs(); });
    $('#log_filter').on('input', renderLogs);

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

    $('a[href="#tab_logs"]').on('shown.bs.tab', function() {
        if (cachedLogs.length === 0) {
            loadLogs();
        }
    });

    loadStatus(false);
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
    <li><a data-toggle="tab" href="#tab_logs">{{ lang._('Modem Logs') }}</a></li>
</ul>

<div class="tab-content content-box">
    <div id="tab_overview" class="tab-pane fade in active" style="padding: 15px;">
        <div class="clearfix" style="margin-bottom: 12px;">
            <div class="pull-left text-muted" style="line-height: 30px;">
                {{ lang._('Last updated:') }} <span id="last_updated">-</span>
            </div>
            <div class="pull-right">
                <button id="btn_refresh" class="btn btn-primary btn-sm" type="button">
                    <i id="btn_refresh_icon" class="fa fa-refresh"></i> {{ lang._('Refresh') }}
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
                </tr>
            </thead>
            <tbody><tr><td colspan="7" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
        </table>
    </div>

    <div id="tab_logs" class="tab-pane fade" style="padding: 15px;">
        <div class="form-inline" style="margin-bottom: 10px;">
            <input type="text" id="log_filter" class="form-control input-sm" placeholder="{{ lang._('Filter log lines...') }}" style="width: 280px;"/>
            <button id="btn_load_logs" class="btn btn-primary btn-sm" type="button">
                <i class="fa fa-refresh"></i> {{ lang._('Reload Logs') }}
            </button>
        </div>
        <pre id="modem_logs_pre" style="max-height: 520px; overflow: auto; font-size: 12px;">{{ lang._('Click Reload Logs to fetch user logs from the ONT.') }}</pre>
    </div>
</div>
