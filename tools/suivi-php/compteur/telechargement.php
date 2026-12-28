<?php
declare(strict_types=1);

// Appelé par downloads/.htaccess. Apache envoie ensuite le fichier lui-même (reprises comprises).
ini_set('display_errors', '0');
header('Cache-Control: no-store');
$path = (string)parse_url($_SERVER['REQUEST_URI'] ?? '', PHP_URL_PATH);
if (!preg_match('~^/downloads/[a-z0-9-]+/(HelloPhotons-(\d+(?:\.\d+)+)-[A-Za-z0-9_-]+\.(dmg|exe))$~D', $path, $found)) {
    http_response_code(404);
    exit;
}
header('Location: ' . $path . '?fichier=1', true, 302);
$library = dirname(__DIR__) . '/suivi-private/suivi.php';
if (is_file($library)) {
    require $library;
    Suivi\afterResponse(static fn() => Suivi\record(Suivi\db(), $_SERVER,
        $found[3] === 'dmg' ? 'macos' : 'windows', $found[1], $found[2]));
}
