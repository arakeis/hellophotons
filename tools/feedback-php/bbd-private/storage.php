<?php
declare(strict_types=1);

namespace ByeByeDonut;

// Le mode LWS doit être choisi explicitement dans le point d'entrée.
function storageDirectory(array $server, bool $lws): string
{
    $root = $server['DOCUMENT_ROOT'] ?? '';
    $web = $root === '' ? false : realpath($root);
    $dir = __DIR__ . '/library';
    demand($web !== false && $web !== '/' && realpath($dir) === $dir && is_dir($dir), 503);
    if (!$lws) {
        demand(!str_starts_with(__DIR__ . '/', $web . '/'), 503);
        return $dir;
    }
    demand(__DIR__ === $web . '/bbd-private', 503);
    foreach ([__DIR__, $dir] as $base) {
        $deny = $base . '/.htaccess';
        demand(is_file($deny) && !is_link($deny) && filesize($deny) <= 64 &&
            trim((string)file_get_contents($deny)) === 'Require all denied', 503);
        $probe = $base . '/access-check.txt';
        demand(is_file($probe) && !is_link($probe), 503);
    }
    return $dir;
}

// Seuls les témoins publics sans secret sont interrogés. Pas de redirection ni
// d'envoi du jeton. L'hôte de la requête entrante ne détermine jamais l'URL.
function checkAccess(): void
{
    foreach (['www.hellophotons.org', 'hellophotons.org'] as $host) {
        foreach (['', 'library/'] as $folder) {
            $url = "https://$host/bbd-private/{$folder}access-check.txt?" . bin2hex(random_bytes(8));
            $curl = curl_init($url);
            curl_setopt_array($curl, [
                CURLOPT_FOLLOWLOCATION => false,
                CURLOPT_SSL_VERIFYHOST => 2,
                CURLOPT_SSL_VERIFYPEER => true,
                CURLOPT_CONNECTTIMEOUT_MS => 1000,
                CURLOPT_TIMEOUT_MS => 2000,
                CURLOPT_WRITEFUNCTION => static fn($handle, string $part): int => strlen($part),
            ]);
            demand(curl_exec($curl) && curl_getinfo($curl, CURLINFO_RESPONSE_CODE) === 403, 503);
        }
    }
}

// Premier envoi authentifié de la journée. Un contrôle en échec ne valide
// aucun lot. Ne pas faire attendre les autres processus du mutualisé.
function checkPeriodically(string $dir, callable $verify): void
{
    $path = $dir . '/access.lock';
    demand(!is_link($path), 503);
    $lock = fopen($path, 'c+');
    try {
        demand(flock($lock, LOCK_EX | LOCK_NB), 503);
        $now = time();
        $last = (int)fread($lock, 16);
        if ($last > $now - 86400 && $last <= $now) {
            return;
        }
        $verify();
        demand(rewind($lock) && ftruncate($lock, 0) &&
            fwrite($lock, (string)$now) === strlen((string)$now) && fflush($lock), 503);
    } finally {
        fclose($lock);
    }
}
