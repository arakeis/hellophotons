<?php
declare(strict_types=1);

// Copier en config.php hors racine web. Aucun jeton en clair dans ce fichier.
return [
    'dsn' => 'mysql:host=localhost;dbname=CHANGE_ME;charset=utf8mb4',
    // Si MySQL est distant, fournir les autorités PEM validant son certificat.
    'ssl_ca' => null,
    'user' => 'CHANGE_ME',
    'password' => '',
    'token_hashes' => [
        // Une empreinte SHA-256 hexadécimale par installation autorisée.
    ],
    'max_bytes' => 64 * 1024 * 1024,
    'requests_per_minute' => 6,
    'bytes_per_day' => 256 * 1024 * 1024,
];
