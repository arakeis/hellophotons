<?php
declare(strict_types=1);

ini_set('display_errors', '0');
header('Cache-Control: no-store');
if ($_SERVER['REQUEST_METHOD'] !== 'POST') {
    header('Allow: POST');
    http_response_code(405);
    exit;
}
// Les navigateurs récents annoncent l'origine : seule notre page peut compter une visite.
if (!in_array($_SERVER['HTTP_SEC_FETCH_SITE'] ?? 'same-origin', ['same-origin', 'same-site'], true)) {
    http_response_code(403);
    exit;
}
$origin = (string)file_get_contents('php://input', false, null, 0, 101);
http_response_code(204);
require dirname(__DIR__) . '/suivi-private/suivi.php';
Suivi\afterResponse(static fn() => Suivi\record(Suivi\db(), $_SERVER, 'visit', origin: $origin));
