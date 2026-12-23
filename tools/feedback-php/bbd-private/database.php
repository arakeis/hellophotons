<?php
declare(strict_types=1);

namespace ByeByeDonut;

use PDO;

function connect(array $config): PDO
{
    // Conserver les doubles de la recette lors de leur passage en JSON MySQL.
    ini_set('serialize_precision', '-1');
    if ((int)ini_get('serialize_precision') !== -1) {
        throw new \RuntimeException('Précision JSON insuffisante');
    }
    $multi = PHP_VERSION_ID >= 80400 ? \Pdo\Mysql::ATTR_MULTI_STATEMENTS : PDO::MYSQL_ATTR_MULTI_STATEMENTS;
    $infile = PHP_VERSION_ID >= 80400 ? \Pdo\Mysql::ATTR_LOCAL_INFILE : PDO::MYSQL_ATTR_LOCAL_INFILE;
    $options = [
        PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
        PDO::ATTR_EMULATE_PREPARES => false,
        PDO::ATTR_TIMEOUT => 3,
        $multi => false,
        $infile => false,
    ];
    $remote = !preg_match('/^mysql:(unix_socket=|host=(localhost|127\.0\.0\.1);)/D', $config['dsn']);
    if ($remote) {
        $ca = $config['ssl_ca'] ?? '';
        if (!$ca || !is_readable($ca)) {
            throw new \RuntimeException('Autorité MySQL absente');
        }
        $options[PHP_VERSION_ID >= 80400 ? \Pdo\Mysql::ATTR_SSL_CA : PDO::MYSQL_ATTR_SSL_CA] = $ca;
        $options[PHP_VERSION_ID >= 80400 ? \Pdo\Mysql::ATTR_SSL_VERIFY_SERVER_CERT : PDO::MYSQL_ATTR_SSL_VERIFY_SERVER_CERT] = true;
    }
    $db = new PDO($config['dsn'], $config['user'], $config['password'], $options);
    if ($remote && !$db->query("SHOW SESSION STATUS LIKE 'Ssl_cipher'")->fetchColumn(1)) {
        throw new \RuntimeException('Connexion MySQL sans TLS');
    }
    $db->exec('SET SESSION innodb_lock_wait_timeout = 3');
    return $db;
}

// Un compteur par jeton autorisé, jamais par adresse ou valeur fournie sans contrôle.
// Les tentatives authentifiées mal formées et les reprises consomment aussi le budget.
function throttle(PDO $db, string $key, int $length, array $config): void
{
    $now = time();
    $minute = intdiv($now, 60);
    $day = intdiv($now, 86400);
    $db->prepare('INSERT INTO bbd_limits (key_id,minute_id,requests,day_id,daily_bytes)
        VALUES (?,0,0,0,0) ON DUPLICATE KEY UPDATE key_id=key_id')->execute([$key]);
    $update = $db->prepare('UPDATE bbd_limits SET
        requests=IF(minute_id=?,requests,0)+1, minute_id=?,
        daily_bytes=IF(day_id=?,daily_bytes,0)+?, day_id=?
        WHERE key_id=? AND IF(minute_id=?,requests,0) < ?
        AND IF(day_id=?,daily_bytes,0)+? <= ?');
    $update->execute([$minute, $minute, $day, $length, $day, $key,
        $minute, $config['requests_per_minute'], $day, $length, $config['bytes_per_day']]);
    demand($update->rowCount() === 1, 429);
}

// Transaction courte. Les pixels ont déjà été lus, vérifiés en taille et fermés.
function indexBatch(PDO $db, string $batch, string $file, int $length, \stdClass $meta, array $rows): void
{
    $db->beginTransaction();
    // Sérialise le dernier contrôle de capacité et la déduplication entre processus PHP.
    $capacity = $db->query('SELECT max_bytes-used_bytes FROM bbd_capacity WHERE id=1 FOR UPDATE')
        ->fetchColumn();
    $known = $db->prepare('SELECT 1 FROM bbd_batches WHERE batch=?');
    $known->execute([$batch]);
    if ($known->fetchColumn()) {
        throw new Rejection('', 200);
    }
    demand($capacity !== false && $length <= (int)$capacity, 507);
    $db->prepare('UPDATE bbd_capacity SET used_bytes=used_bytes+? WHERE id=1')->execute([$length]);
    unset($meta->items);
    $db->prepare('INSERT INTO bbd_batches
        (batch,file_id,size_bytes,point_count,client,detector,app_version,settings)
        VALUES (?,?,?,?,?,?,?,?)')->execute([$batch, $file, $length, count($rows),
            $meta->client, $meta->detector, $meta->version, json_encode($meta, JSON_THROW_ON_ERROR)]);
    // Plusieurs lignes par requête sans dépasser les petits max_allowed_packet.
    foreach (array_chunk($rows, 25) as $group) {
        $params = [];
        foreach ($group as $row) {
            array_push($params, $batch, ...$row);
        }
        $values = implode(',', array_fill(0, count($group), '(?,?,?,?,?,?,?,?,?)'));
        $db->prepare('INSERT INTO bbd_points
            (batch,position_in_batch,origin,decision,scene,after_hash,byte_offset,plane_bytes,details)
            VALUES ' . $values)->execute($params);
    }
}
