<script>
$(document).ready(function() {
    let lastStatusPayload = null;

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

    function renderStatus(data) {
        lastStatusPayload = data;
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
        const tempStatus = opt.temp_status || (opt.temperature_c > 70 ? 'crit' : (opt.temperature_c > 60 ? 'warn' : 'ok'));
        const tempBadge = opt.temperature_c !== null
            ? healthBadge(tempStatus, opt.temperature_c + ' °C')
            : '-';

        $('#optical_table tbody').html([
            ['{{ lang._("Rx Optical Power") }}', healthBadge(opt.rx_status, rxText) + ' <small class="text-muted">(' + escapeHtml(opt.rx_ref || '-') + ')</small>'],
            ['{{ lang._("Tx Optical Power") }}', healthBadge(opt.tx_status, txText) + ' <small class="text-muted">(' + escapeHtml(opt.tx_ref || '-') + ')</small>'],
            ['{{ lang._("Transceiver Temp") }}', tempBadge],
            ['{{ lang._("Supply Voltage") }}', opt.voltage_v !== null ? escapeHtml(opt.voltage_v + ' V (' + opt.voltage_mv + ' mV)') : '-'],
            ['{{ lang._("Laser Bias Current") }}', opt.bias_ma !== null ? escapeHtml(opt.bias_ma + ' mA') : '-'],
            ['{{ lang._("Wavelengths (Tx / Rx)") }}', escapeHtml((opt.tx_wavelength_nm || '-') + ' nm / ' + (opt.rx_wavelength_nm || '-') + ' nm')],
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

        const ar = data.auto_reboot || {};
        if (ar.supported) {
            $('#ar_enabled').prop('checked', !!ar.enabled);
            $('#ar_days').val(ar.running_days || 15);
            $('#ar_start').val(ar.start_time || '02:00');
            $('#ar_end').val(ar.end_time || '05:30');
            $('#ar_traffic').prop('checked', !!ar.enable_traffic);
            $('#autoreboot_panel').show();
        }
    }

    function loadStatus(force) {
        $('#btn_refresh_icon').addClass('fa-spin');
        ajaxGet('/api/huaweifibremodem/service/status' + (force ? '?force=1' : ''), {}, function(data) {
            $('#btn_refresh_icon').removeClass('fa-spin');
            renderStatus(data);
        });
    }

    function loadHistory() {
        ajaxGet('/api/huaweifibremodem/service/history', {}, function(data) {
            if (!data || !data.ok) return;
            const entries = data.entries || [];
            const sum = data.summary || {};
            const fmtStat = (s, unit) => s && s.min !== null ? (s.min + ' / ' + s.avg + ' / ' + s.max + ' ' + unit) : '-';
            $('#hist_rx_stat').text(fmtStat(sum.rx_power_dbm, 'dBm'));
            $('#hist_tx_stat').text(fmtStat(sum.tx_power_dbm, 'dBm'));
            $('#hist_temp_stat').text(fmtStat(sum.temperature_c, '°C'));
            $('#hist_rx_spark').html(renderSparkline(entries.map(e => e.rx_power_dbm), '#337ab7', 260, 42));
            $('#hist_temp_spark').html(renderSparkline(entries.map(e => e.temperature_c), '#d9534f', 260, 42));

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
        ajaxGet('/api/huaweifibremodem/service/logs', {}, function(data) {
            if (data && data.ok) {
                cachedLogs = data.lines || [];
                renderLogs();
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
    $('#log_filter').on('input', renderLogs);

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
    $('a[href="#tab_logs"]').on('shown.bs.tab', function() {
        if (cachedLogs.length === 0) loadLogs();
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
    <li><a data-toggle="tab" href="#tab_history">{{ lang._('Signal History') }}</a></li>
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
                </tr>
            </thead>
            <tbody><tr><td colspan="7" class="text-muted">{{ lang._('Loading...') }}</td></tr></tbody>
        </table>
    </div>

    <div id="tab_history" class="tab-pane fade" style="padding: 15px;">
        <div class="clearfix" style="margin-bottom: 12px;">
            <div class="pull-left text-muted" style="line-height: 30px;">
                {{ lang._('Min / Avg / Max — Rx:') }} <b id="hist_rx_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Tx:') }} <b id="hist_tx_stat">-</b> &nbsp;|&nbsp;
                {{ lang._('Temp:') }} <b id="hist_temp_stat">-</b>
            </div>
            <div class="pull-right">
                <button id="btn_load_history" class="btn btn-primary btn-sm" type="button">
                    <i class="fa fa-refresh"></i> {{ lang._('Reload History') }}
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
            <div class="panel-heading"><strong>{{ lang._('ONT Maintenance') }}</strong></div>
            <div class="panel-body">
                <button class="btn btn-default btn-sm btn-led" data-state="on" type="button">
                    <i class="fa fa-lightbulb-o"></i> {{ lang._('LEDs On') }}
                </button>
                <button class="btn btn-default btn-sm btn-led" data-state="off" type="button">
                    <i class="fa fa-moon-o"></i> {{ lang._('LEDs Off') }}
                </button>
                <button id="btn_save_flash" class="btn btn-default btn-sm" type="button">
                    <i class="fa fa-hdd-o"></i> {{ lang._('Save ONT Config to Flash') }}
                </button>
            </div>
        </div>
    </div>

    <div id="tab_logs" class="tab-pane fade" style="padding: 15px;">
        <div class="form-inline" style="margin-bottom: 10px;">
            <input type="text" id="log_filter" class="form-control input-sm" placeholder="{{ lang._('Filter log lines...') }}" style="width: 280px;"/>
            <button id="btn_load_logs" class="btn btn-primary btn-sm" type="button">
                <i class="fa fa-refresh"></i> {{ lang._('Reload Logs') }}
            </button>
            <a href="/ui/diagnostics/log/huaweifibremodem/latest" class="btn btn-default btn-sm">
                <i class="fa fa-file-text-o"></i> {{ lang._('OPNsense Syslog Alerts') }}
            </a>
        </div>
        <pre id="modem_logs_pre" style="max-height: 520px; overflow: auto; font-size: 12px;">{{ lang._('Click Reload Logs to fetch user logs from the ONT.') }}</pre>
    </div>
</div>
