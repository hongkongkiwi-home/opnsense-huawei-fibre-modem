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
        $instance = preg_replace('/[^a-zA-Z0-9._\-]/', '', (string)$this->request->getQuery('instance', 'string', ''));
        if ($force) {
            if ($instance !== '' && $instance !== 'modem') {
                return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem status_one', [$instance]));
            }
            return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem refresh'));
        }
        if ($instance !== '' && $instance !== 'modem') {
            return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem status_one', [$instance]));
        }
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem status'));
    }

    public function healthAction()
    {
        $backend = new Backend();
        $instance = preg_replace('/[^a-zA-Z0-9._\-]/', '', (string)$this->request->getQuery('instance', 'string', ''));
        if ($instance !== '' && $instance !== 'modem') {
            return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem health_one', [$instance]));
        }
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
        if ((string)$this->request->get('raw') === '1') {
            return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem logs_raw'));
        }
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
        if (!in_array($state, ['on', 'off', 'schedule'], true)) {
            return ['ok' => false, 'error' => "Invalid LED state; expected 'on', 'off', or 'schedule'."];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem led', [$state]));
    }

    public function ledScheduleAddAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $start = trim((string)($body['start_time'] ?? ''));
        $end = trim((string)($body['end_time'] ?? ''));
        if (!preg_match('/^\d{2}:\d{2}$/', $start) || !preg_match('/^\d{2}:\d{2}$/', $end)) {
            return ['ok' => false, 'error' => 'Start and end times must be HH:MM.'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem led_schedule_add', [$start, $end]));
    }

    public function ledScheduleDelAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $domain = trim((string)($body['domain'] ?? ''));
        if (!preg_match('/^InternetGatewayDevice\.X_HW_SSMPPDT\.Deviceinfo\.X_HW_LedOffTime\.\d+$/', $domain)) {
            return ['ok' => false, 'error' => 'Invalid LED schedule domain.'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem led_schedule_del', [$domain]));
    }

    public function diagnoseAction()
    {
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem diagnose'));
    }

    public function pingAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $host = trim((string)($body['host'] ?? ''));
        $count = max(1, min(10, (int)($body['count'] ?? 4)));
        if (!preg_match('/^[a-zA-Z0-9._:][a-zA-Z0-9._:\-]{0,127}$/', $host)) {
            return ['ok' => false, 'error' => 'Invalid host or IP address.'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem ping', [$host, (string)$count]));
    }

    public function tracerouteAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $host = trim((string)($body['host'] ?? ''));
        if (!preg_match('/^[a-zA-Z0-9._:][a-zA-Z0-9._:\-]{0,127}$/', $host)) {
            return ['ok' => false, 'error' => 'Invalid host or IP address.'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem traceroute', [$host]));
    }

    public function nslookupAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $host = trim((string)($body['host'] ?? ''));
        $dns = trim((string)($body['dns_server'] ?? ''));
        if (!preg_match('/^[a-zA-Z0-9._:][a-zA-Z0-9._:\-]{0,127}$/', $host)) {
            return ['ok' => false, 'error' => 'Invalid hostname.'];
        }
        if ($dns !== '' && !preg_match('/^[a-zA-Z0-9._:][a-zA-Z0-9._:\-]{0,63}$/', $dns)) {
            return ['ok' => false, 'error' => 'Invalid DNS server address.'];
        }
        $backend = new Backend();
        return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem nslookup', [$host, $dns]));
    }

    public function backupConfigAction()
    {
        $backend = new Backend();
        $res = $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem backup_config'));
        if (empty($res['ok']) || empty($res['content_b64'])) {
            return $res;
        }
        $raw = base64_decode((string)$res['content_b64'], true);
        if ($raw === false) {
            return ['ok' => false, 'error' => 'Failed to decode backup payload.'];
        }
        $filename = preg_replace('/[^a-zA-Z0-9._-]/', '_', (string)($res['filename'] ?? 'hw_ctree.xml'));
        $this->response->setContentType('application/octet-stream');
        $this->response->setHeader('Content-Disposition', 'attachment; filename="' . $filename . '"');
        $this->response->setContent($raw);
        return $this->response;
    }

    public function changePasswordAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $body = json_decode($this->request->getRawBody(), true);
        if (!is_array($body)) {
            $body = $this->request->getPost();
        }
        $newPassword = (string)($body['new_password'] ?? '');
        if (strlen($newPassword) < 4) {
            return ['ok' => false, 'error' => 'New password must be at least 4 characters.'];
        }
        $pwFile = '/var/run/huawei_fibre_modem_pw.tmp';
        $pwStage = tempnam('/var/run', 'hfm_pw_');
        if ($pwStage === false || file_put_contents($pwStage, $newPassword) === false) {
            @unlink((string)$pwStage);
            return ['ok' => false, 'error' => 'Unable to stage password change.'];
        }
        chmod($pwStage, 0600);
        rename($pwStage, $pwFile);
        $backend = new Backend();
        $res = $this->decodeJsonOutput((string)$backend->configdRun('huaweifibremodem change_password'));
        @unlink($pwFile);
        if (!empty($res['ok'])) {
            $mdl = new \OPNsense\HuaweiFibreModem\Settings();
            $mdl->password = $newPassword;
            $mdl->serializeToConfig();
            \OPNsense\Core\Config::getInstance()->save();
            $backend->configdRun('template reload OPNsense/HuaweiFibreModem');
            @chmod('/usr/local/etc/huawei-fibre-modem/config.json', 0600);
            @unlink('/var/run/huawei_fibre_modem_cache.json');
            $res['message'] = 'ONT web password rotated and OPNsense settings updated.';
        }
        return $res;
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
