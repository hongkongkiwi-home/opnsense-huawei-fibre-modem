<?php

/*
 * Copyright (C) 2026 hongkongkiwi <andy@hongkongkiwi.com>
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions are met:
 *
 * 1. Redistributions of source code must retain the above copyright notice,
 *    this list of conditions and the following disclaimer.
 *
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES,
 * INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY
 * AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 * AUTHOR BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY,
 * OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */

namespace OPNsense\HuaweiFibreModem\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;

class SettingsController extends ApiMutableModelControllerBase
{
    protected static $internalModelClass = '\OPNsense\HuaweiFibreModem\Settings';
    protected static $internalModelName = 'settings';

    public function setAction()
    {
        $result = parent::setAction();
        if (($result['result'] ?? '') === 'saved') {
            $this->applyConfig();
        }
        return $result;
    }

    /* Additional modem instances (multi-ONT support) */

    public function searchModemAction()
    {
        return $this->searchBase('modems.modem', null, 'name');
    }

    public function getModemAction($uuid = null)
    {
        return $this->getBase('modem', 'modems.modem', $uuid);
    }

    public function addModemAction()
    {
        $result = $this->addBase('modem', 'modems.modem');
        if (($result['result'] ?? '') === 'saved') {
            $this->applyConfig();
        }
        return $result;
    }

    public function setModemAction($uuid)
    {
        $result = $this->setBase('modem', 'modems.modem', $uuid);
        if (($result['result'] ?? '') === 'saved') {
            $this->applyConfig();
        }
        return $result;
    }

    public function delModemAction($uuid)
    {
        $result = $this->delBase('modems.modem', $uuid);
        if (($result['result'] ?? '') === 'deleted') {
            $this->applyConfig();
        }
        return $result;
    }

    public function toggleModemAction($uuid, $enabled = null)
    {
        $result = $this->toggleBase('modems.modem', $uuid, $enabled);
        if (!empty($result['changed'])) {
            $this->applyConfig();
        }
        return $result;
    }

    /**
     * Re-render config.json and drop every per-instance telemetry cache so
     * polls pick up new URLs/credentials immediately.
     */
    private function applyConfig()
    {
        $backend = new Backend();
        $backend->configdRun('template reload OPNsense/HuaweiFibreModem');
        @chmod('/usr/local/etc/huawei-fibre-modem/config.json', 0600);
        foreach (glob('/var/run/huawei_fibre_modem_*_cache.json') ?: [] as $f) {
            @unlink($f);
        }
        @unlink('/var/run/huawei_fibre_modem_cache.json');
    }
}
