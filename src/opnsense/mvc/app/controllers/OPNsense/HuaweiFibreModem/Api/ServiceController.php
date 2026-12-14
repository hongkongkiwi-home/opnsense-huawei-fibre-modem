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

use OPNsense\Base\ApiControllerBase;
use OPNsense\Core\Backend;

class ServiceController extends ApiControllerBase
{
    private function decodeJsonOutput(string $raw): array
    {
        $data = json_decode(trim($raw), true);
        if (!is_array($data)) {
            return [
                'ok' => false,
                'error' => 'Invalid response from Huawei Fibre Modem backend.',
            ];
        }
        return $data;
    }

    public function statusAction()
    {
        $backend = new Backend();
        $force = $this->request->getQuery('force', 'int', 0);
        $action = $force ? 'huaweifibremodem refresh' : 'huaweifibremodem status';
        return $this->decodeJsonOutput((string)$backend->configdRun($action));
    }

    public function healthAction()
    {
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem health'));
    }

    public function testAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $backend = new Backend();
        $backend->configdRun('template reload OPNsense/HuaweiFibreModem');
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem test'));
    }

    public function logsAction()
    {
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem logs'));
    }

    public function historyAction()
    {
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem history'));
    }

    public function clearHistoryAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem clear_history'));
    }

    public function ledAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $state = $this->request->getPost('state', 'string', '');
        if ($state === '') {
            $body = json_decode($this->request->getRawBody(), true);
            $state = is_array($body) ? (string)($body['state'] ?? '') : '';
        }
        if (!in_array($state, ['on', 'off'], true)) {
            return ['ok' => false, 'error' => "Invalid LED state; expected 'on' or 'off'."];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem led', [$state]));
    }

    public function saveConfigAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem save_config'));
    }

    public function autoRebootAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $enabled = !empty($body['enabled']) ? '1' : '0';
        $days = max(1, min(365, (int)($body['running_days'] ?? 15)));
        $startMin = max(0, min(1439, (int)($body['start_minutes'] ?? 120)));
        $endMin = max(0, min(1439, (int)($body['end_minutes'] ?? 330)));
        $traffic = !empty($body['enable_traffic']) ? '1' : '0';
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun(
            'huaweifibremodem set_autoreboot',
            [$enabled, (string)$days, (string)$startMin, (string)$endMin, $traffic]
        ));
    }

    public function rebootAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem reboot'));
    }

    public function metricsAction()
    {
        $backend = new Backend();
        $output = (string)$backend->configdRun('huaweifibremodem metrics');
        $this->response->setContentType('text/plain; version=0.0.4; charset=utf-8');
        $this->response->setContent($output);
        return $this->response;
    }

    public function reconfigureAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'failed'];
        }
        $backend = new Backend();
        $res = trim((string)$backend->configdRun('template reload OPNsense/HuaweiFibreModem'));
        return ['status' => $res === 'OK' ? 'ok' : $res];
    }
}
