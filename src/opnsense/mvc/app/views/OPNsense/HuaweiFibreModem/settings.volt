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

    $("#grid_modems").UIBootgrid({
        search: '/api/huaweifibremodem/settings/searchModem',
        get: '/api/huaweifibremodem/settings/getModem/',
        set: '/api/huaweifibremodem/settings/setModem/',
        add: '/api/huaweifibremodem/settings/addModem',
        del: '/api/huaweifibremodem/settings/delModem/',
        toggle: '/api/huaweifibremodem/settings/toggleModem/'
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

<div class="content-box" style="padding-bottom: 1.5em;">
    <h4>{{ lang._('Additional Modems') }}</h4>
    <p class="text-muted">{{ lang._('Poll more than one Huawei ONT (for example a second line or a lab unit). The modem configured above is the primary instance and always uses the standard status endpoints; additional instances appear in the Status page instance selector and in Prometheus metrics with an ont="name" label.') }}</p>
    <div class="btn-group" role="group">
        <button class="btn btn-primary" data-action="add" type="button">
            <i class="fa fa-plus"></i> {{ lang._('Add modem') }}
        </button>
        <button class="btn btn-secondary" data-action="deleteSelected" type="button">
            <i class="fa fa-trash-o"></i> {{ lang._('Delete') }}
        </button>
    </div>
    <table id="grid_modems" class="table table-condensed table-hover" data-editDialog="DialogModem">
        <thead>
            <tr>
                <th data-column-id="name" data-type="string" data-visible="true">{{ lang._('Name') }}</th>
                <th data-column-id="modem_url" data-type="string" data-visible="true">{{ lang._('Modem URL') }}</th>
                <th data-column-id="username" data-type="string" data-visible="true">{{ lang._('Username') }}</th>
                <th data-column-id="enabled" data-type="bool" data-formatter="booleanlabel" data-visible="true">{{ lang._('Enabled') }}</th>
                <th data-column-id="commands" data-formatter="commands" data-sortable="false">{{ lang._('Commands') }}</th>
            </tr>
        </thead>
        <tbody></tbody>
    </table>
</div>

<div class="modal fade" id="DialogModem" tabindex="-1" role="dialog" aria-hidden="true">
    <div class="modal-dialog modal-lg" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <h4 class="modal-title">{{ lang._('Modem Instance') }}</h4>
                <button type="button" class="close" data-dismiss="modal" aria-label="Close"><span aria-hidden="true">&times;</span></button>
            </div>
            <div class="modal-body">
                {{ partial("layout_partials/base_form", ['fields': modemForm, 'id': 'frm_modem']) }}
            </div>
            <div class="modal-footer">
                <button type="button" class="btn btn-default" data-dismiss="modal">{{ lang._('Cancel') }}</button>
                <button type="button" class="btn btn-primary" id="btn_DialogModem_save">{{ lang._('Save') }}</button>
            </div>
        </div>
    </div>
</div>

