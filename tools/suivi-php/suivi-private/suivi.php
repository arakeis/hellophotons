<?php
declare(strict_types=1);

namespace Suivi;

use PDO;

const KEEP_IP_DAYS = 30;
const KEEP_ROWS_MONTHS = 12;
const ROWS_PER_IP_AND_DAY = 60;
const ROWS_PER_DAY = 20000;

// Même connexion et même contrôle TLS que le récepteur de contributions.
function db(): PDO
{
    $base = dirname(__DIR__) . '/bbd-private';
    require_once $base . '/database.php';
    return \ByeByeDonut\connect(require $base . '/config.php');
}

/** Système et navigateur, ou null pour un robot connu. L'en-tête complet n'est jamais conservé. */
function client(string $agent): ?array
{
    if ($agent === '' || preg_match('~bot\b|bot/|crawl|spider|slurp|headless|lighthouse|preview|scan|monitor|uptime|facebookexternalhit|facebookcatalog|meta-external|whatsapp|telegram|embedly|python|java/|go-http|okhttp|axios|node-fetch|undici|libwww|scrapy|httpx|gptbot|bytespider|dataprovider|censys|zgrab|masscan~i', $agent)) {
        return null;
    }
    $first = static function (array $patterns) use ($agent): string {
        foreach ($patterns as $name => $pattern) {
            if (preg_match("~$pattern~i", $agent)) {
                return $name;
            }
        }
        return 'Autre';
    };
    return [
        $first(['iOS' => 'iPhone|iPad|iPod', 'Android' => 'Android', 'Windows' => 'Windows NT',
            'macOS' => 'Macintosh|Mac OS X', 'Linux' => 'Linux|X11; (?!CrOS)']),
        $first(['Edge' => 'Edg(e|A|iOS)?/', 'Opera' => 'OPR/|Opera', 'Samsung' => 'SamsungBrowser',
            'Firefox' => 'Firefox/|FxiOS/', 'Chrome' => 'Chrome/|CriOS/', 'Safari' => 'Safari/']),
    ];
}

/** Pays estimé avec le fichier local pays.bin (voir build_countries.py). Chaîne vide si inconnu. */
function country(string $ip): string
{
    // Une adresse IPv4 présentée en IPv6 se cherche en IPv4.
    if (strlen($ip) === 16 && str_starts_with($ip, str_repeat("\0", 10) . "\xff\xff")) {
        $ip = substr($ip, 12);
    }
    $file = @fopen(__DIR__ . '/pays.bin', 'rb');
    if (!$file) {
        return '';
    }
    try {
        $sizes = unpack('Nv4/Nv6', (string)fread($file, 8));
        $width = strlen($ip) === 4 ? 4 : 8;
        $count = $width === 4 ? $sizes['v4'] : $sizes['v6'];
        $start = $width === 4 ? 8 : 8 + 6 * $sizes['v4'];
        $key = substr($ip, 0, $width);
        // Dernier début de plage inférieur ou égal à l'adresse.
        for ($low = 0, $high = $count; $high - $low > 1;) {
            $middle = intdiv($low + $high, 2);
            fseek($file, $start + $middle * $width);
            if (strcmp((string)fread($file, $width), $key) <= 0) {
                $low = $middle;
            } else {
                $high = $middle;
            }
        }
        fseek($file, $start + $count * $width + 2 * $low);
        $code = (string)fread($file, 2);
        return preg_match('/^[A-Z]{2}$/D', $code) && $code !== 'ZZ' ? $code : '';
    } finally {
        fclose($file);
    }
}

function utc(string $when = 'now'): string
{
    return (new \DateTimeImmutable($when, new \DateTimeZone('UTC')))->format('Y-m-d H:i:s');
}

function today(string $when = 'now'): string
{
    return (new \DateTimeImmutable($when, new \DateTimeZone('Europe/Paris')))->format('Y-m-d');
}

/** Enregistre une visite ou un téléchargement. Renvoie false si la demande n'est pas à compter. */
function record(PDO $db, array $server, string $action, string $file = '', string $version = '', string $origin = ''): bool
{
    clean($db);
    $client = client($server['HTTP_USER_AGENT'] ?? '');
    $ip = inet_pton($server['REMOTE_ADDR'] ?? '');
    if (!$client || $ip === false) {
        return false;
    }
    [$os, $browser] = $client;
    // Une visite dure tant que deux ouvertures sont espacées de moins de 30 min.
    // Un double clic ou une reprise du même fichier ne compte qu'une fois en 10 min.
    $same = $db->prepare('SELECT 1 FROM suivi_events WHERE ip=? AND at>=? AND action=? AND file=? AND os=? AND browser=? LIMIT 1');
    $same->execute([$ip, utc($action === 'visit' ? '-30 minutes' : '-10 minutes'), $action, $file, $os, $browser]);
    if ($same->fetchColumn()) {
        return false;
    }
    // Plafonds contre le remplissage volontaire de la base.
    $count = $db->prepare('SELECT COUNT(*), COALESCE(SUM(ip=?),0) FROM suivi_events WHERE day=?');
    $count->execute([$ip, today()]);
    [$all, $mine] = $count->fetch(PDO::FETCH_NUM);
    if ($all >= ROWS_PER_DAY || $mine >= ROWS_PER_IP_AND_DAY) {
        return false;
    }
    $lang = preg_match('/^([a-z]{2,3})(?![a-z])/i', $server['HTTP_ACCEPT_LANGUAGE'] ?? '', $found) ? strtolower($found[1]) : '';
    $origin = strtolower($origin);
    if (!preg_match('/^(?=.{1,100}$)[a-z0-9-]+(\.[a-z0-9-]+)+$/D', $origin) || preg_match('/(^|\.)hellophotons\.org$/D', $origin)) {
        $origin = '';
    }
    $db->prepare('INSERT INTO suivi_events (at,day,action,file,version,ip,country,os,browser,lang,origin)
        VALUES (?,?,?,?,?,?,?,?,?,?,?)')->execute([utc(), today(), $action, $file, $version, $ip,
            country($ip), $os, $browser, $lang, $origin]);
    return true;
}

/** Applique les durées annoncées dans la page Confidentialité. Appelée à chaque demande, sans tâche planifiée. */
function clean(PDO $db): void
{
    // IPv4 sans son dernier octet, IPv6 réduite à ses 48 premiers bits.
    $db->prepare("UPDATE suivi_events SET ip_full=0,
        ip=IF(LENGTH(ip)=4, CONCAT(LEFT(ip,3),x'00'), CONCAT(LEFT(ip,6),REPEAT(x'00',10)))
        WHERE ip_full=1 AND at<?")->execute([utc('-' . KEEP_IP_DAYS . ' days')]);
    $limit = today('-' . KEEP_ROWS_MONTHS . ' months');
    $old = $db->prepare('SELECT 1 FROM suivi_events WHERE day<? LIMIT 1');
    $old->execute([$limit]);
    if (!$old->fetchColumn()) {
        return;
    }
    // Un seul processus transforme les lignes anciennes en totaux.
    if (!$db->query("SELECT GET_LOCK(CONCAT(DATABASE(),'.suivi'),0)")->fetchColumn()) {
        return;
    }
    try {
        $db->beginTransaction();
        $db->prepare('INSERT INTO suivi_totals (day,action,total)
            SELECT day,action,COUNT(*) FROM suivi_events WHERE day<? GROUP BY day,action
            ON DUPLICATE KEY UPDATE total=total+VALUES(total)')->execute([$limit]);
        $db->prepare('DELETE FROM suivi_events WHERE day<?')->execute([$limit]);
        $db->commit();
    } catch (\Throwable $failure) {
        $db->rollBack();
        throw $failure;
    } finally {
        $db->query("SELECT RELEASE_LOCK(CONCAT(DATABASE(),'.suivi'))")->fetchColumn();
    }
}

/** Répond d'abord au visiteur, compte ensuite. Une panne du suivi reste invisible pour lui. */
function afterResponse(callable $work): void
{
    ignore_user_abort(true);
    if (function_exists('fastcgi_finish_request')) {
        fastcgi_finish_request();
    }
    try {
        $work();
    } catch (\Throwable $failure) {
        error_log('Suivi: ' . $failure::class . ' ' . $failure->getCode());
    }
}
