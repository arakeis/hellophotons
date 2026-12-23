<?php
declare(strict_types=1);

namespace ByeByeDonut;

require_once __DIR__ . '/blocks.php';
require_once __DIR__ . '/database.php';
require_once __DIR__ . '/storage.php';

function requestSize(array $server): int
{
    demand(($server['HTTPS'] ?? '') === 'on' &&
        strtolower($server['HTTP_HOST'] ?? '') === 'www.hellophotons.org', 403);
    demand(($server['REQUEST_URI'] ?? '') === '/v1/feedback', 404);
    demand(($server['REQUEST_METHOD'] ?? '') === 'POST', 405);
    demand(in_array($server['CONTENT_TYPE'] ?? '', [MEDIA, PACKED, RECIPE], true) && !isset($server['HTTP_CONTENT_ENCODING']), 415);
    $length = $server['CONTENT_LENGTH'] ?? '';
    demand(!isset($server['HTTP_TRANSFER_ENCODING']) && preg_match('/^[1-9][0-9]*$/D', $length), 411);
    demand((int)$length <= MAX_BODY, 413);
    return (int)$length;
}

function authenticate(array $server, array $config): string
{
    $auth = $server['HTTP_AUTHORIZATION'] ?? $server['REDIRECT_HTTP_AUTHORIZATION'] ?? '';
    demand(preg_match('/^Bearer ([A-Za-z0-9_-]{32,128})$/D', $auth, $matches) === 1, 401);
    $hash = hash('sha256', $matches[1]);
    foreach ($config['token_hashes'] as $allowed) {
        if (hash_equals($allowed, $hash)) {
            return hex2bin($hash);
        }
    }
    throw new Rejection('', 401);
}

// Deux écritures simultanées maximum, sans file d'attente dans les processus du site.
function reserveSlot(string $dir)
{
    foreach ([0, 1] as $i) {
        $slot = fopen("$dir/slot-$i.lock", 'c');
        if (flock($slot, LOCK_EX | LOCK_NB)) {
            return $slot;
        }
        fclose($slot);
    }
    throw new Rejection('', 503);
}

function storePixels($input, $output, \stdClass $meta, $digest, int $storedBytes): array
{
    $rows = [];
    foreach ($meta->items as $index => $item) {
        $bytes = 4 * $item->width * $item->height * $meta->channels;
        $offset = ftell($output);
        $before = hash_init('sha256');
        $after = hash_init('sha256');
        $expected = null;
        if (isset($meta->compression)) {
            foreach (pointBlocks($input, $meta->compression, $item, $bytes) as [$a, $b, $frame, $expected]) {
                hash_update($before, $a);
                hash_update($after, $b);
                demand(fwrite($output, $frame) === strlen($frame), 507);
            }
        } else {
            foreach ([$before, $after] as $checksum) {
                for ($left = $bytes; $left > 0; $left -= BLOCK) {
                    $data = readExact($input, min(BLOCK, $left));
                    hash_update($checksum, $data);
                    demand(fwrite($output, $data) === strlen($data), 507);
                }
            }
        }
        // Identité indépendante du transport et du niveau de compression.
        $hashes = [hash_final($before, true), hash_final($after, true)];
        demand($expected === null || hash_equals($expected, $hashes[1]), 422);
        hash_update($digest, $hashes[0] . $hashes[1]);
        $rows[] = [$index + 1, $item->origin, $item->decision, $hashes[0], $hashes[1],
            $offset, $bytes, json_encode($item, JSON_THROW_ON_ERROR)];
    }
    demand(fread($input, 1) === '');
    demand(fflush($output) && ftell($output) === $storedBytes, 507);
    return $rows;
}

function receive(array $server, bool $lws = false): int
{
    $length = requestSize($server);
    $dir = storageDirectory($server, $lws);
    $config = require __DIR__ . '/config.php';
    $key = authenticate($server, $config);
    demand($length <= $config['max_bytes'], 413);
    $slot = reserveSlot($dir);
    $db = connect($config);
    throttle($db, $key, $length, $config);
    if ($lws) {
        checkPeriodically($dir, checkAccess(...));
    }
    $input = fopen('php://input', 'rb');
    $size = unpack('N', readExact($input, 4))[1];
    demand($size > 0 && $size <= MAX_HEADER && $size + 4 < $length);
    $json = readExact($input, $size);
    $remaining = $length - $size - 4;
    if ($server['CONTENT_TYPE'] !== MEDIA) {
        $rawBytes = unpack('N', readExact($input, 4))[1];
        demand($rawBytes + $size + 4 <= MAX_BODY, 413);
        demand($remaining < $rawBytes && $remaining > 4);
        $meta = parseHeader($json, $rawBytes);
        // Le quota journalier borne le travail même sur des images très compressibles.
        $extra = $rawBytes - $remaining;
        $charge = $db->prepare('UPDATE bbd_limits SET daily_bytes=daily_bytes+?
            WHERE key_id=? AND daily_bytes+? <= ?');
        $charge->execute([$extra, $key, $extra, $config['bytes_per_day']]);
        demand($charge->rowCount() === 1, 429);
        $meta->compression = $server['CONTENT_TYPE'] === RECIPE ? 'recipe-v1' : 'xor-zlib-v1';
        $remaining -= 4;
    } else {
        $meta = parseHeader($json, $remaining);
    }
    $digest = hash_init('sha256');
    hash_update($digest, $json);
    unset($json);
    $file = random_bytes(16);
    $path = $dir . '/' . bin2hex($file) . '.bin';
    $output = fopen($path, 'xb');
    demand($output !== false, 507);
    $remove = true;
    try {
        $rows = storePixels($input, $output, $meta, $digest, $remaining);
        demand(fclose($output), 507);
        indexBatch($db, hash_final($digest, true), $file, $length, $meta, $rows);
        // Une rupture de connexion lors du COMMIT laisse son résultat indéterminé.
        // Préserver le fichier dans ce seul cas pour ne jamais casser une référence.
        $remove = false;
        $db->commit();
        return 201;
    } finally {
        if ($remove) {
            if (is_resource($output)) {
                fclose($output);
            }
            unlink($path);
            if ($db->inTransaction()) {
                $db->rollBack();
            }
        }
        fclose($slot);
    }
}
