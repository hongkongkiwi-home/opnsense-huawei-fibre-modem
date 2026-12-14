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
use OPNsense\Core\Config;
use OPNsense\HuaweiFibreModem\Settings;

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

    private function provisionRequest(): ?array
    {
        if (!$this->request->isPost()) {
            return null;
        }
        $body = json_decode($this->request->getRawBody(), true);
        $body = is_array($body) ? $body : $this->request->getPost();
        $instance = $body['instance'] ?? 'modem';
        if (!is_string($instance) || !preg_match('/\A[a-zA-Z0-9._-]{1,32}\z/', $instance)) {
            return null;
        }
        $body['instance'] = $instance;
        return $body;
    }

    public function ploamPasswordAction()
    {
        $body = $this->provisionRequest();
        if ($body === null) {
            return ['ok' => false, 'error' => 'A valid POST request is required.'];
        }
        $this->response->setHeader('Cache-Control', 'no-store');
        return $this->decodeJsonOutput((string)(new Backend())->configdpRun(
            'huaweifibremodem ploam_password',
            [$body['instance']]
        ));
    }

    public function macFilterAction()
    {
        $body = $this->provisionRequest();
        $action = $body['action'] ?? '';
        $value = $body['value'] ?? '';
        $mode = $body['mode'] ?? 'Blacklist';
        if ($body === null || !is_string($value) || !in_array($mode, ['Blacklist', 'Whitelist'], true) ||
            !(($action === 'set' && in_array($value, ['0', '1'], true)) ||
              (in_array($action, ['add', 'remove'], true) && preg_match('/\A(?:[0-9a-f]{2}:){5}[0-9a-f]{2}\z/i', $value)))
        ) {
            return ['ok' => false, 'error' => 'Invalid MAC filter settings or address.'];
        }
        return $this->decodeJsonOutput((string)(new Backend())->configdpRun(
            'huaweifibremodem mac_filter',
            [$body['instance'], $action, strtolower($value), $mode]
        ));
    }

    public function setLanAction()
    {
        $body = $this->provisionRequest();
        $ip = $body['ip_address'] ?? null;
        $mask = $body['subnet_mask'] ?? null;
        $expectedUrl = $body['modem_url'] ?? null;
        if ($body === null || !is_string($ip) || !is_string($mask) || !is_string($expectedUrl) ||
            !filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4) ||
            !filter_var($mask, FILTER_VALIDATE_IP, FILTER_FLAG_IPV4)
        ) {
            return ['ok' => false, 'error' => 'A modem URL, IPv4 address and subnet mask are required.'];
        }

        // Serialize this operation with edits to OPNsense settings so the
        // matching instance still exists when the modem finishes moving.
        $config = Config::getInstance();
        $config->lock();
        try {
            $settings = new Settings();
            $instance = $settings;
            if (strcasecmp($body['instance'], 'modem') !== 0) {
                $instance = null;
                foreach ($settings->modems->modem->iterateItems() as $candidate) {
                    if (strcasecmp((string)$candidate->name, $body['instance']) === 0) {
                        if ($instance !== null) {
                            return ['ok' => false, 'error' => 'More than one modem uses this instance name.'];
                        }
                        $instance = $candidate;
                    }
                }
            }
            $oldUrl = rtrim((string)($instance->modem_url ?? ''), '/');
            if ($instance === null || $oldUrl !== $expectedUrl ||
                !preg_match('~\A(https?://)([0-9.]+)((?::[0-9]+)?(?:/.*)?)\z~', $oldUrl, $parts)
            ) {
                return ['ok' => false, 'error' => 'The modem settings changed or the URL is not an IPv4 address. Refresh and try again.'];
            }
            $newUrl = $parts[1] . $ip . $parts[3];
            $backend = new Backend();
            $result = $this->decodeJsonOutput((string)$backend->configdpRun(
                'huaweifibremodem set_lan',
                [$body['instance'], $oldUrl, $ip, $mask]
            ));
            if (empty($result['ok']) || ($result['modem_url'] ?? '') !== $newUrl) {
                return ['ok' => false, 'error' => $result['error'] ?? 'The modem address could not be confirmed.'];
            }

            $instance->modem_url = $newUrl;
            if ($oldUrl !== $newUrl) {
                if (!$settings->serializeToConfig()) {
                    return ['ok' => false, 'error' => "The modem moved to $newUrl. Save this URL manually in plugin Settings."];
                }
                $config->save();
            }
        } finally {
            $config->unlock();
        }
        $reload = trim((string)$backend->configdRun('template reload OPNsense/HuaweiFibreModem'));
        if ($reload !== 'OK') {
            return ['ok' => false, 'error' => "The modem and saved URL are updated to $newUrl. Plugin configuration reload failed."];
        }
        @chmod('/usr/local/etc/huawei-fibre-modem/config.json', 0600);
        return ['ok' => true, 'modem_url' => $newUrl];
    }

    public function statusAction()
    {
        $backend = new Backend();
        $force = $this->request->getQuery('force', 'int', 0);
        $instance = preg_replace('/[^a-zA-Z0-9._\-]/', '', (string)$this->request->getQuery('instance', 'string', ''));
        if ($force) {
            if ($instance !== '' && $instance !== 'modem') {
                return $this->decodeJsonOutput((string)$backend->configdpRun('huaweifibremodem refresh_one', [$instance]));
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
