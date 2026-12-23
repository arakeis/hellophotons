<?php
declare(strict_types=1);

namespace ByeByeDonut;

require_once __DIR__ . '/format.php';

const PACKED = MEDIA . '-packed';
const RECIPE = MEDIA . '-recipe';
const BLOCK = 131072;

function readExact($input, int $size): string
{
    $data = stream_get_contents($input, $size);
    demand($data !== false && strlen($data) === $size);
    return $data;
}

// Un bloc contient l’avant et éventuellement son écart binaire avec l’après. Les quatre octets
// d'un flottant sont regroupés par poids pour la compression, sans arrondi.
function readBlock($input, int $size, bool $single): array
{
    $expanded = $single ? $size : 2 * $size;
    $prefix = readExact($input, 4);
    $length = unpack('N', $prefix)[1];
    demand($length > 0 && $length <= $expanded + 256);
    $compressed = readExact($input, $length);

    // Limiter l'expansion en cours de lecture et refuser les octets après la fin zlib.
    $stream = inflate_init(ZLIB_ENCODING_DEFLATE);
    $raw = '';
    set_error_handler(static function (): never {
        throw new Rejection('', 400);
    });
    try {
        for ($i = 0; $i < $length; $i += 1024) {
            $part = inflate_add($stream, substr($compressed, $i, 1024), ZLIB_NO_FLUSH);
            demand($part !== false && strlen($raw) + strlen($part) <= $expanded);
            $raw .= $part;
            if (inflate_get_status($stream) === ZLIB_STREAM_END) {
                break;
            }
        }
        demand(inflate_get_status($stream) === ZLIB_STREAM_END &&
            inflate_get_read_len($stream) === $length && strlen($raw) === $expanded);
    } finally {
        restore_error_handler();
    }

    $n = intdiv($size, 4);
    $linear = '';
    for ($base = 0; $base < $expanded; $base += $size) {
        $end = $base + $n;
        for ($a = $base, $b = $end, $c = $b + $n, $d = $c + $n; $a < $end; $a++, $b++, $c++, $d++) {
            $linear .= $raw[$a] . $raw[$b] . $raw[$c] . $raw[$d];
        }
    }
    if ($single) {
        return [$linear, null, $prefix . $compressed];
    }
    $before = substr($linear, 0, $size);
    return [$before, $before ^ substr($linear, $size), $prefix . $compressed];
}

// Profil v1 figé, 15 échantillons de 0,05 à 1,45 rayon, à pas de 0,10.
function radial(float $u, float $v, float $radius, array $profile): float
{
    $r = hypot($u, $v) / $radius;
    if ($r > 1.4500000000000002) {
        return 0.0;
    }
    $position = max(0.0, min(14.0, ($r - 0.05) * 10));
    $i = min(13, (int)$position);
    return $profile[$i] + ($position - $i) * ($profile[$i + 1] - $profile[$i]);
}

function gains(\stdClass $zone, int $width, int $pos, int $count): array
{
    demand(!isset($zone->log_harmonics));
    $cos = cos($zone->angle ?? 0);
    $sin = sin($zone->angle ?? 0);
    $ratio = $zone->axis_ratio ?? 1;
    $halo = $zone->halo_offset ?? null;
    $x = $pos % $width;
    $y = intdiv($pos, $width);
    $factors = [];
    for ($i = 0; $i < $count; $i++) {
        $dx = $x - $zone->x;
        $dy = $y - $zone->y;
        $u = $cos * $dx + $sin * $dy;
        $v = ($cos * $dy - $sin * $dx) / $ratio;
        $gain = radial($u, $v, $zone->radius, $zone->log_profile);
        if ($halo !== null) {
            $gain -= radial($u - $halo[0], $v - $halo[1], $zone->radius, $zone->log_profile);
        }
        $factors[] = $gain == 0.0 ? 1.0 : exp(-$gain);
        if (++$x === $width) {
            $x = 0;
            $y++;
        }
    }
    return $factors;
}

// Le RVB partage le même gain. Garder un seul plan de doubles (8 Mio au plus)
// pour ne calculer la géométrie et les exponentielles qu’une fois par pixel.
function replayBlock(string $before, int $offset, \stdClass $item, ?string &$cache): string
{
    if (!$item->selected) {
        return $before;
    }
    $values = unpack('g*', $before);
    $plane = $item->width * $item->height;
    $i = 1;
    while ($i <= count($values)) {
        $at = intdiv($offset, 4) + $i - 1;
        $pos = $at % $plane;
        $n = min($plane - $pos, count($values) - $i + 1);
        if ($at < $plane) {
            $factors = gains($item->zone, $item->width, $pos, $n);
            if ($cache !== null) {
                $cache .= pack('e*', ...$factors);
            }
        } else {
            $factors = unpack('e' . $n, $cache, $pos * 8);
        }
        foreach ($factors as $factor) {
            demand(is_finite($values[$i]));
            $values[$i++] *= $factor;
        }
    }
    return pack('g*', ...$values);
}

// Même décodeur borné à la réception et à la relecture du corpus.
function pointBlocks($input, string $codec, \stdClass $item, int $bytes): \Generator
{
    demand(in_array($codec, ['xor-zlib-v1', 'recipe-v1'], true));
    $prefix = $codec === 'recipe-v1' ? readExact($input, 1) : '';
    demand($prefix === '' || $prefix === "\x00" || $prefix === "\x01");
    $single = $prefix === "\x01";
    $expected = $single ? readExact($input, 32) : null;
    $prefix .= $expected ?? '';
    $cache = $bytes > 4 * $item->width * $item->height ? '' : null;
    for ($pos = 0; $pos < $bytes; $pos += BLOCK) {
        [$a, $b, $frame] = readBlock($input, min(BLOCK, $bytes - $pos), $single);
        yield [$a, $b ?? replayBlock($a, $pos, $item, $cache), $prefix . $frame, $expected];
        $prefix = '';
    }
}
