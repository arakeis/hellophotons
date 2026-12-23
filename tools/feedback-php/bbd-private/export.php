<?php
declare(strict_types=1);

namespace ByeByeDonut;

if (PHP_SAPI !== 'cli' || !in_array($argc, [2, 4], true)) {
    exit(1);
}
require __DIR__ . '/database.php';
require __DIR__ . '/blocks.php';
umask(0077);
// Sur une copie privée, avec un compte en lecture seule. Jamais de route publique.
$db = connect(require __DIR__ . '/config.php');
$sql = 'SELECT HEX(p.batch) AS batch_id, HEX(b.file_id) AS file_id, b.settings, b.point_count,
    p.position_in_batch, p.details, p.plane_bytes, p.byte_offset, HEX(p.scene) AS scene_id,
    HEX(p.after_hash) AS after_id
    FROM bbd_points p JOIN bbd_batches b ON p.batch=b.batch WHERE ';
if ($argc === 4) {
    if (!preg_match('/^[a-f0-9]{64}$/iD', $argv[2]) || !preg_match('/^[1-9][0-9]{0,2}$/D', $argv[3])) {
        exit(1);
    }
    $query = $db->prepare($sql . 'p.batch=UNHEX(?) AND p.position_in_batch=?');
    $query->execute([$argv[2], $argv[3]]);
} else {
    $query = $db->query($sql . "p.review='approved' ORDER BY p.batch, p.position_in_batch");
}
if (!mkdir($argv[1], 0700)) {
    exit(1);
}
$count = 0;
while ($row = $query->fetch(\PDO::FETCH_ASSOC)) {
    $batch = strtolower($row['batch_id']);
    $ordinal = (int)$row['position_in_batch'];
    $target = $argv[1] . '/' . $batch . '-' . $ordinal;
    $folder = $argv[1] . '/.pending';
    $source = fopen(__DIR__ . '/library/' . strtolower($row['file_id']) . '.bin', 'rb');
    $bytes = (int)$row['plane_bytes'];
    if (!$source || fseek($source, (int)$row['byte_offset']) !== 0 || !mkdir($folder, 0700)) {
        throw new \RuntimeException('Extrait indisponible');
    }
    try {
        $settings = json_decode($row['settings'], true, 10, JSON_THROW_ON_ERROR);
        $before = fopen("$folder/before.f32", 'xb');
        $after = fopen("$folder/after.f32", 'xb');
        if (isset($settings['compression'])) {
            $item = json_decode($row['details'], false, 10, JSON_THROW_ON_ERROR);
            foreach (pointBlocks($source, $settings['compression'], $item, $bytes) as [$a, $b]) {
                $size = strlen($a);
                if (fwrite($before, $a) !== $size || fwrite($after, $b) !== $size) {
                    throw new \RuntimeException('Extrait incomplet');
                }
            }
            unset($settings['compression']);
        } elseif (stream_copy_to_stream($source, $before, $bytes) !== $bytes ||
            stream_copy_to_stream($source, $after, $bytes) !== $bytes) {
            throw new \RuntimeException('Extrait incomplet');
        }
        fclose($before);
        fclose($after);
        fclose($source);
        $scene = strtolower($row['scene_id']);
        if (!hash_equals($scene, hash_file('sha256', "$folder/before.f32")) ||
            !hash_equals(strtolower($row['after_id']), hash_file('sha256', "$folder/after.f32"))) {
            throw new \RuntimeException('Extrait incohérent');
        }
        $data = ['batch' => $batch, 'ordinal' => $ordinal, 'scene' => $scene, 'count' => (int)$row['point_count']]
            + $settings
            + json_decode($row['details'], true, 10, JSON_THROW_ON_ERROR);
        $json = json_encode($data, JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT);
        if (file_put_contents("$folder/metadata.json", $json) !== strlen($json)) {
            throw new \RuntimeException('Export incomplet');
        }
        if (!rename($folder, $target)) {
            throw new \RuntimeException('Publication impossible');
        }
    } finally {
        if (is_dir($folder)) {
            foreach (['before.f32', 'after.f32', 'metadata.json'] as $name) {
                if (is_file("$folder/$name")) {
                    unlink("$folder/$name");
                }
            }
            rmdir($folder);
        }
    }
    $count++;
}
echo $count . " extrait(s) exporté(s)\n";
exit($argc === 4 && $count === 0 ? 1 : 0);
