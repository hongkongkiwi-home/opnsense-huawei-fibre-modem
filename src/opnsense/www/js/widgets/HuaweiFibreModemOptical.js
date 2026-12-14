/*
 * Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
 * All rights reserved.
 * SPDX-License-Identifier: BSD-2-Clause
 */

export default class HuaweiFibreModemOptical extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
    }

    escapeHtml(val) {
        return $('<div>').text(val === null || val === undefined ? '' : String(val)).html();
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = super.createTable('huawei-modem-optical-table', { headerPosition: 'left' });
        $container.append($table);
        return $container;
    }

    formatBytes(bytes) {
        if (bytes === null || bytes === undefined) return '-';
        const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
        let val = Number(bytes);
        let idx = 0;
        while (val >= 1024 && idx < units.length - 1) {
            val /= 1024;
            idx++;
        }
        return `${val.toFixed(idx === 0 ? 0 : 2)} ${units[idx]}`;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/huaweifibremodem/service/status');
        if (!data || !data.ok) {
            const msg = this.escapeHtml((data && data.error) ? data.error : this.translations.unavailable);
            super.updateTable('huawei-modem-optical-table', [
                [`<b>${this.translations.status}</b>`, `<span class="label label-warning">${msg}</span>`]
            ]);
            return;
        }

        const opt = data.optical || {};
        const pon = opt.pon_stats || {};
        const badge = (status, text) => {
            const cls = status === 'ok' ? 'label-success' : (status === 'warn' ? 'label-warning' : (status === 'crit' ? 'label-danger' : 'label-default'));
            return `<span class="label ${cls}">${this.escapeHtml(text)}</span>`;
        };

        super.updateTable('huawei-modem-optical-table', [
            [`<b>${this.translations.rx_power}</b>`, `${badge(opt.rx_status, opt.rx_power_dbm !== null ? `${opt.rx_power_dbm} dBm` : '-')} <small>${this.escapeHtml(opt.rx_ref || '')}</small>`],
            [`<b>${this.translations.tx_power}</b>`, `${badge(opt.tx_status, opt.tx_power_dbm !== null ? `${opt.tx_power_dbm} dBm` : '-')} <small>${this.escapeHtml(opt.tx_ref || '')}</small>`],
            [`<b>${this.translations.olt}</b>`, this.escapeHtml(`${opt.olt_budget_class || '-'}${opt.olt_tx_power_dbm !== null && opt.olt_tx_power_dbm !== undefined ? ` (${opt.olt_tx_power_dbm} dBm)` : ''}`)],
            [`<b>${this.translations.temperature}</b>`, opt.temperature_c !== null ? this.escapeHtml(`${opt.temperature_c} °C`) : '-'],
            [`<b>${this.translations.voltage}</b>`, opt.voltage_v !== null ? this.escapeHtml(`${opt.voltage_v} V`) : '-'],
            [`<b>${this.translations.bias}</b>`, opt.bias_ma !== null ? this.escapeHtml(`${opt.bias_ma} mA`) : '-'],
            [`<b>${this.translations.los}</b>`, (opt.los_status === 1
                ? '<span class="label label-danger">LOS alarm</span>'
                : (opt.los_status === 0 ? '<span class="label label-success">OK</span>' : '-'))
                    + (opt.max_distance_km !== null && opt.max_distance_km !== undefined ? ` <small>${this.escapeHtml(`${opt.max_distance_km} km max`)}</small>` : '')],
            [`<b>${this.translations.wavelength}</b>`, this.escapeHtml(`${opt.tx_wavelength_nm || '-'} / ${opt.rx_wavelength_nm || '-'} nm`)],
            [`<b>${this.translations.traffic}</b>`, `Rx ${this.formatBytes(pon.bytes_received)} / Tx ${this.formatBytes(pon.bytes_sent)}`],
        ]);
    }
}
