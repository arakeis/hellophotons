<?php
declare(strict_types=1);

namespace ByeByeDonut;

const MEDIA = 'application/vnd.byebyedonut.feedback-v1';
const MAX_BODY = 67108864;
const MAX_HEADER = 2097152;

final class Rejection extends \RuntimeException {}

function demand(bool $valid, int $status = 400): void
{
    if (!$valid) {
        throw new Rejection('', $status);
    }
}

function fields(mixed $value, array $required, array $optional = []): void
{
    demand($value instanceof \stdClass);
    $keys = array_keys(get_object_vars($value));
    demand(!array_diff($required, $keys) && !array_diff($keys, $required, $optional));
}

function number(mixed $n, float $min, float $max): void
{
    demand((is_int($n) || is_float($n)) && $n >= $min && $n <= $max);
}

function vector(mixed $row, int $count, int $limit): void
{
    demand(is_array($row) && count($row) === $count);
    foreach ($row as $n) {
        number($n, -$limit, $limit);
    }
}

function validateZone(mixed $z, int $w, int $h): void
{
    fields($z, ['x','y','radius','sign','score','log_profile'],
        ['inner_radius','axis_ratio','angle','log_harmonics','halo_offset']);
    number($z->x, 0, $w - 1);
    number($z->y, 0, $h - 1);
    number($z->radius, 1, 1024);
    number($z->score, 0, 1);
    demand(in_array($z->sign, ['dark','bright'], true));
    vector($z->log_profile, 15, 1);
    if (isset($z->inner_radius)) {
        number($z->inner_radius, 0, $z->radius);
    }
    if (property_exists($z, 'axis_ratio') || property_exists($z, 'angle')) {
        number($z->axis_ratio ?? null, 0.1, 1);
        number($z->angle ?? null, -2 * M_PI, 2 * M_PI);
    }
    if (property_exists($z, 'halo_offset')) {
        demand(!property_exists($z, 'log_harmonics'));
        vector($z->halo_offset, 2, 1024);
    }
    if (property_exists($z, 'log_harmonics')) {
        demand(is_array($z->log_harmonics) && count($z->log_harmonics) === 5);
        foreach ($z->log_harmonics as $row) {
            vector($row, 20, 1);
        }
    }
}

// Garder les objets et tableaux JSON distincts, y compris les tableaux vides.
function parseHeader(string $json, int $pixelBytes): \stdClass
{
    // Borne aussi le nombre de valeurs avant toute allocation par json_decode.
    $tokens = preg_match_all('/[,:{\[]/', $json);
    demand($tokens !== false && $tokens <= 80000);
    try {
        $m = json_decode($json, false, 10, JSON_THROW_ON_ERROR);
    } catch (\JsonException) {
        throw new Rejection('', 400);
    }
    fields($m, ['schema','consent','client','version','detector','weights','diffuse',
        'paired','mode','channels','bayer','items']);
    demand($m->schema === 1 && $m->consent === 'training-evaluation-v1');
    demand(in_array($m->client, ['HelloPhotons','ByeByeDonut'], true));
    demand(is_string($m->version) && preg_match('/^[0-9]{1,3}(\.[0-9]{1,3}){1,2}$/D', $m->version));
    demand(is_string($m->weights) && preg_match('/^[a-f0-9]{64}$/D', $m->weights));
    demand(in_array($m->detector, ['v1','v2','v3','v4','v5'], true));
    demand(in_array($m->mode, ['auto','missing','residual'], true));
    demand(is_bool($m->diffuse) && is_bool($m->paired));
    demand(in_array($m->channels, [1,3], true));
    demand($m->bayer === null || ($m->channels === 1 &&
        in_array($m->bayer, ['RGGB','GRBG','GBRG','BGGR'], true)));
    demand(is_array($m->items) && count($m->items) >= 1 && count($m->items) <= 200);
    foreach ($m->items as $item) {
        fields($item, ['width','height','origin','point','initial','zone','selected','decision']);
        $w = $item->width;
        $h = $item->height;
        demand(is_int($w) && is_int($h) && min($w, $h) >= 1 && max($w, $h) <= 1024);
        demand(is_bool($item->selected) && in_array($item->origin, ['automatic','manual'], true));
        $automatic = $item->origin === 'automatic';
        $expected = $item->selected ? ($automatic ? 'validated' : 'created') : 'invalidated';
        demand($item->decision === $expected);
        if ($automatic) {
            demand($item->point === null);
        } else {
            vector($item->point, 2, 1024);
            [$x, $y] = $item->point;
            demand($x >= 0 && $x < $w && $y >= 0 && $y < $h);
        }
        validateZone($item->zone, $w, $h);
        if ($item->initial !== null) {
            validateZone($item->initial, $w, $h);
        }
        $pixelBytes -= 8 * $w * $h * $m->channels;
    }
    demand($pixelBytes === 0);
    return $m;
}
