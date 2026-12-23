<?php
declare(strict_types=1);

use ByeByeDonut\Rejection;

ini_set('display_errors', '0');
umask(0077);
header('Content-Type: application/json; charset=utf-8');
header('Cache-Control: no-store');
header('X-Content-Type-Options: nosniff');
set_error_handler(static function (int $severity): never {
    throw new RuntimeException('Erreur interne', $severity);
});

// Garder false sauf sur le mutualisé LWS après contrôle des deux dossiers.
const LWS_STORAGE = false;
try {
    $base = LWS_STORAGE ? dirname(__DIR__) : dirname(__DIR__, 2);
    require $base . '/bbd-private/receiver.php';
    $status = ByeByeDonut\receive($_SERVER, LWS_STORAGE);
} catch (Rejection $failure) {
    $status = $failure->getCode();
} catch (Throwable $failure) {
    error_log('ByeByeDonut: ' . $failure::class . ' ' . $failure->getCode());
    $status = 503;
}
if ($status === 405) {
    header('Allow: POST');
}
if ($status === 401) {
    header('WWW-Authenticate: Bearer');
}
http_response_code($status);
echo in_array($status, [200, 201], true) ? '{"received":true}' : '{"received":false}';
