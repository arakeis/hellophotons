-- Installation unique avec un compte d'administration. Toutes les tables sont privées.
CREATE TABLE bbd_capacity (
    id TINYINT UNSIGNED PRIMARY KEY,
    used_bytes BIGINT UNSIGNED NOT NULL DEFAULT 0,
    max_bytes BIGINT UNSIGNED NOT NULL
) ENGINE=InnoDB;

-- Budget initial de 2 Gio, hors index, temporaires et fichiers système.
INSERT INTO bbd_capacity (id, max_bytes) VALUES (1, 2147483648);

CREATE TABLE bbd_limits (
    key_id BINARY(32) PRIMARY KEY,
    minute_id BIGINT UNSIGNED NOT NULL,
    requests INT UNSIGNED NOT NULL,
    day_id BIGINT UNSIGNED NOT NULL,
    daily_bytes BIGINT UNSIGNED NOT NULL
) ENGINE=InnoDB;

CREATE TABLE bbd_batches (
    batch BINARY(32) PRIMARY KEY,
    file_id BINARY(16) NOT NULL UNIQUE,
    received TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    size_bytes INT UNSIGNED NOT NULL,
    point_count SMALLINT UNSIGNED NOT NULL,
    client ENUM('HelloPhotons','ByeByeDonut') NOT NULL,
    detector VARCHAR(8) NOT NULL,
    app_version VARCHAR(12) NOT NULL,
    settings JSON NOT NULL,
    INDEX (detector, received)
) ENGINE=InnoDB DEFAULT CHARSET=ascii;

CREATE TABLE bbd_points (
    batch BINARY(32) NOT NULL,
    position_in_batch SMALLINT UNSIGNED NOT NULL,
    origin ENUM('automatic','manual') NOT NULL,
    decision ENUM('validated','created','invalidated') NOT NULL,
    review ENUM('pending','approved','rejected') NOT NULL DEFAULT 'pending',
    scene BINARY(32) NOT NULL,
    after_hash BINARY(32) NOT NULL,
    byte_offset INT UNSIGNED NOT NULL,
    plane_bytes INT UNSIGNED NOT NULL,
    details JSON NOT NULL,
    PRIMARY KEY (batch, position_in_batch),
    INDEX (review, decision, origin),
    INDEX (scene),
    FOREIGN KEY (batch) REFERENCES bbd_batches(batch) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=ascii;
