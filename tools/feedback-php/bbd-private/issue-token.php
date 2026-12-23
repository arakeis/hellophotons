<?php
declare(strict_types=1);

if (PHP_SAPI !== 'cli' || $argc !== 2) {
    exit(1);
}
umask(0077);
$token = bin2hex(random_bytes(32));
$settings = json_encode([
    'url' => 'https://www.hellophotons.org/v1/feedback',
    'token' => $token,
], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
$out = fopen($argv[1], 'xb');
if (!$out || fwrite($out, $settings) !== strlen($settings) || !fclose($out)) {
    exit(1);
}
echo hash('sha256', $token), PHP_EOL;
