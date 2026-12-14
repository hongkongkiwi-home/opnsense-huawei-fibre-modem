/*
 * Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
 * All rights reserved.
 * SPDX-License-Identifier: BSD-2-Clause
 */

export default class HuaweiFibreModem extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
    }

    escapeHtml(val) {
        return $('<div>').text(val === null || val === undefined ? '' : String(val)).html();
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = super.createTable('huawei-modem-overview-table', { headerPosition: 'left' });
        $container.append($table);
        return $container;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/huaweifibremodem/service/status');
        if (!data || !data.ok) {
            const msg = this.escapeHtml((data && data.error) ? data.error : this.translations.unavailable);
            super.updateTable('huawei-modem-overview-table', [
                [`<b>${this.translations.status}</b>`, `<span class="label label-warning">${msg}</span>`]
            ]);
            return;
        }

        const dev = data.device || {};
        const opt = data.optical || {};
        const activePorts = (data.ports || []).filter(p => p.up);
        const portSummary = activePorts.length
            ? activePorts.map(p => `${this.escapeHtml(p.name)} (${this.escapeHtml(p.speed)})`).join(', ')
            : this.escapeHtml(this.translations.none);

        const badge = (status, text) => {
            const cls = status === 'ok' ? 'label-success' : (status === 'warn' ? 'label-warning' : (status === 'crit' ? 'label-danger' : 'label-default'));
            return `<span class="label ${cls}">${this.escapeHtml(text)}</span>`;
        };

        const ponHtml = dev.pon_state === 'O5'
            ? `<span class="label label-success">O5</span> <small>${this.escapeHtml(dev.pon_mode || opt.pon_mode || '')}</small>`
            : `<span class="label label-warning">${this.escapeHtml(dev.pon_state || '-')}</span>`;

        const rxHtml = opt.rx_power_dbm !== null && opt.rx_power_dbm !== undefined
            ? badge(opt.rx_status, `${opt.rx_power_dbm} dBm`)
            : '-';
        const txHtml = opt.tx_power_dbm !== null && opt.tx_power_dbm !== undefined
            ? badge(opt.tx_status, `${opt.tx_power_dbm} dBm`)
            : '-';
        const tempStatus = opt.temp_status || (opt.temperature_c >= opt.temp_crit_c ? 'crit' : (opt.temperature_c >= opt.temp_warn_c ? 'warn' : 'ok'));
        const tempHtml = opt.temperature_c !== null && opt.temperature_c !== undefined
            ? badge(tempStatus, `${opt.temperature_c} °C`)
            : '-';

        super.updateTable('huawei-modem-overview-table', [
            [`<b>${this.translations.model}</b>`, this.escapeHtml(dev.model || '-')],
            [`<b>${this.translations.pon}</b>`, ponHtml],
            [`<b>${this.translations.optical}</b>`, `Rx ${rxHtml} &nbsp; Tx ${txHtml}`],
            [`<b>${this.translations.temperature}</b>`, tempHtml],
            [`<b>${this.translations.resources}</b>`, this.escapeHtml(`CPU ${dev.cpu_percent ?? '-'}% / RAM ${dev.memory_percent ?? '-'}%`)],
            [`<b>${this.translations.active_ports}</b>`, portSummary],
            [`<b>${this.translations.uptime}</b>`, this.escapeHtml(dev.uptime_human || '-')],
        ]);
    }
}
