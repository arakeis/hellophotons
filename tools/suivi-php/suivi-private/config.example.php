<?php
// Copier en config.php sur le serveur uniquement. La base est celle de bbd-private.
return [
    'password_hash' => 'CHANGE_ME', // password_hash(..., PASSWORD_DEFAULT)
    'secret' => 'CHANGE_ME',        // bin2hex(random_bytes(32))
];
