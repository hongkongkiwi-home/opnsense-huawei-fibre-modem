/*
 * Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
 * All rights reserved.
 * SPDX-License-Identifier: BSD-2-Clause
 */

export default class HuaweiFibreModemPorts extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
    }

    escapeHtml(val) {
        return $('<div>').text(val === null || val === undefined ? '' : String(val)).html();
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = super.createTable('huawei-modem-ports-table', {
            headerPosition: 'top',
            headers: [
                this.translations.port,
                this.translations.status,
                this.translations.speed,
                this.translations.rx,
                this.translations.tx,
            ],
        });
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
        return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/huaweifibremodem/service/status');
        if (!data || !data.ok) {
            const msg = this.escapeHtml((data && data.error) ? data.error : this.translations.unavailable);
            super.updateTable('huawei-modem-ports-table', [
                ['-', `<span class="label label-warning">${msg}</span>`, '-', '-', '-']
            ]);
            return;
        }

        const ports = data.ports || [];
        const rows = ports.map(p => [
            `<b>${this.escapeHtml(p.name)}</b>`,
            p.up ? '<span class="label label-success">Up</span>' : '<span class="label label-default">Down</span>',
            this.escapeHtml(p.speed || '-'),
            this.formatBytes(p.rx_bytes),
            this.formatBytes(p.tx_bytes),
        ]);
        super.updateTable('huawei-modem-ports-table', rows);
    }
}
