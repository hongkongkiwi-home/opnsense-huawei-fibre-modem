<script>
$(document).ready(function() {
    mapDataToFormUI({'frm_settings': '/api/huaweifibremodem/settings/get'}).done(function() {
        formatTokenizersUI();
        $('.selectpicker').selectpicker('refresh');
    });

    $('#saveAct').click(function() {
        $('#saveAct_progress').addClass('fa fa-spinner fa-pulse');
        saveFormToEndpoint('/api/huaweifibremodem/settings/set', 'frm_settings', function() {
            $('#saveAct_progress').removeClass('fa fa-spinner fa-pulse');
            $('#test_result_box')
                .removeClass('alert-danger alert-warning')
                .addClass('alert-info')
                .text('{{ lang._("Settings saved and applied.") }}')
                .show();
        }, true, function() {
            $('#saveAct_progress').removeClass('fa fa-spinner fa-pulse');
        });
    });

    $('#testAct').click(function() {
        $('#testAct_progress').addClass('fa fa-spinner fa-pulse');
        saveFormToEndpoint('/api/huaweifibremodem/settings/set', 'frm_settings', function() {
            ajaxCall('/api/huaweifibremodem/service/test', {}, function(data) {
                $('#testAct_progress').removeClass('fa fa-spinner fa-pulse');
                if (data && data.ok) {
                    const msg = '{{ lang._("Connected to %s (SN: %s, PON: %s, Rx: %s dBm, Tx: %s dBm, %s ms)") }}';
                    $('#test_result_box')
                        .removeClass('alert-danger alert-info alert-warning')
                        .addClass('alert-success')
                        .text(msg
                            .replace('%s', data.model || 'Huawei ONT')
                            .replace('%s', data.serial_number || '-')
                            .replace('%s', data.pon_state || '-')
                            .replace('%s', data.rx_power_dbm)
                            .replace('%s', data.tx_power_dbm)
                            .replace('%s', data.latency_ms))
                        .show();
                } else {
                    const msg = '{{ lang._("Connection failed: %s") }}'.replace('%s', (data && data.error) ? data.error : '{{ lang._("Unknown error") }}');
                    $('#test_result_box')
                        .removeClass('alert-success alert-info alert-warning')
                        .addClass('alert-danger')
                        .text(msg)
                        .show();
                }
            });
        }, true, function() {
            $('#testAct_progress').removeClass('fa fa-spinner fa-pulse');
        });
    });
});
</script>

<div id="test_result_box" class="alert" style="display:none; margin-bottom: 12px;"></div>

<div class="content-box" style="padding-bottom: 1.5em;">
    {{ partial("layout_partials/base_form", ['fields': settingsForm, 'id': 'frm_settings']) }}
    <div class="col-md-12">
        <hr/>
        <button class="btn btn-primary" id="saveAct" type="button">
            <b>{{ lang._('Save') }}</b> <i id="saveAct_progress" class=""></i>
        </button>
        <button class="btn btn-default" id="testAct" type="button">
            <i class="fa fa-plug"></i> {{ lang._('Save & Test Connection') }} <i id="testAct_progress" class=""></i>
        </button>
    </div>
</div>
