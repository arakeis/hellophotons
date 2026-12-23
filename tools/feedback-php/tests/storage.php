<?php
declare(strict_types=1);

namespace ByeByeDonut;

require_once __DIR__ . '/../bbd-private/format.php';
require_once __DIR__ . '/../bbd-private/storage.php';

function refused(callable $run): void
{
    try {
        $run();
    } catch (Rejection $e) {
        if ($e->getCode() === 503) {
            return;
        }
    }
    throw new \RuntimeException('Stockage non protégé accepté');
}

// Exécuter dans une copie temporaire. Ne jamais modifier les règles du dépôt.
if ($argc === 1) {
    $root = sys_get_temp_dir() . '/bbd-check-' . bin2hex(random_bytes(12));
    mkdir("$root/tests", 0700, true);
    mkdir("$root/bbd-private/library", 0700, true);
    $files = ['tests/storage.php', 'bbd-private/storage.php', 'bbd-private/format.php'];
    foreach (['bbd-private', 'bbd-private/library'] as $dir) {
        foreach (['.htaccess', 'access-check.txt'] as $name) {
            $files[] = "$dir/$name";
        }
    }
    try {
        foreach ($files as $name) {
            copy(dirname(__DIR__) . "/$name", "$root/$name");
        }
        passthru(escapeshellarg(PHP_BINARY) . ' ' . escapeshellarg("$root/tests/storage.php") . ' ' . escapeshellarg($root), $result);
    } finally {
        foreach (array_merge($files, ['bbd-private/library/access.lock']) as $file) {
            if (is_file("$root/$file")) {
                unlink("$root/$file");
            }
        }
        foreach (['tests', 'bbd-private/library', 'bbd-private', ''] as $dir) {
            rmdir("$root/$dir");
        }
    }
    exit($result);
}
$root = realpath($argv[1]);
if ($root !== dirname(__DIR__) || !str_starts_with($root, realpath(sys_get_temp_dir()) . '/bbd-check-')) {
    exit(1);
}
$server = ['DOCUMENT_ROOT' => $root];
refused(fn() => storageDirectory($server, false));
refused(fn() => storageDirectory([], true));
$dir = storageDirectory($server, true);
foreach ([$dir, dirname($dir)] as $base) {
    $file = "$base/.htaccess";
    unlink($file);
    refused(fn() => storageDirectory($server, true));
    file_put_contents($file, "Require all denied\nRequire all granted\n");
    refused(fn() => storageDirectory($server, true));
    file_put_contents($file, "Require all denied\n");
}
$calls = 0;
refused(fn() => checkPeriodically($dir, fn() => demand(false, 503)));
for ($i = 0; $i < 2; $i++) {
    checkPeriodically($dir, function () use (&$calls) { $calls++; });
}
if ($calls !== 1) {
    throw new \RuntimeException('Fréquence de contrôle incorrecte');
}
echo "Stockage LWS vérifié\n";
