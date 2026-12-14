/*
 * Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
 * All rights reserved.
 * SPDX-License-Identifier: BSD-2-Clause
 */

export default class HuaweiFibreModemVoip extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
    }

    escapeHtml(val) {
        return $('<div>').text(val === null || val === undefined ? '' : String(val)).html();
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = super.createTable('huawei-modem-voip-table', {
            headerPosition: 'top',
            headers: [
                this.translations.port,
                this.translations.number,
                this.translations.status,
                this.translations.call_state,
            ],
        });
        $container.append($table);
        return $container;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/huaweifibremodem/service/status');
        if (!data || !data.ok) {
            const msg = this.escapeHtml((data && data.error) ? data.error : this.translations.unavailable);
            super.updateTable('huawei-modem-voip-table', [
                ['-', `<span class="label label-warning">${msg}</span>`, '-', '-']
            ]);
            return;
        }

        const lines = (data.provisioning && data.provisioning.voip && data.provisioning.voip.lines) ? data.provisioning.voip.lines : [];
        if (lines.length === 0) {
            super.updateTable('huawei-modem-voip-table', [
                ['-', this.escapeHtml(this.translations.none), '-', '-']
            ]);
            return;
        }

        const rows = lines.map(l => [
            `<b>TEL${this.escapeHtml(l.phy_port || '1')}</b>`,
            `<code>${this.escapeHtml(l.directory_number || '-')}</code>`,
            l.up ? `<span class="label label-success">${this.escapeHtml(l.status)}</span>` : `<span class="label label-warning">${this.escapeHtml(l.status || 'Down')}</span>`,
            this.escapeHtml(l.call_state || '-'),
        ]);
        super.updateTable('huawei-modem-voip-table', rows);
    }
}
