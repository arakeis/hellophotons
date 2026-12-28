CREATE TABLE IF NOT EXISTS suivi_events (
  id INT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  at DATETIME NOT NULL,                       -- UTC
  day DATE NOT NULL,                          -- jour à Paris
  action ENUM('visit','macos','windows') NOT NULL,
  file VARCHAR(120) NOT NULL DEFAULT '',
  version VARCHAR(20) NOT NULL DEFAULT '',
  ip VARBINARY(16) NOT NULL,
  ip_full TINYINT NOT NULL DEFAULT 1,
  country CHAR(2) NOT NULL DEFAULT '',
  os VARCHAR(12) NOT NULL,
  browser VARCHAR(12) NOT NULL,
  lang VARCHAR(3) NOT NULL DEFAULT '',
  origin VARCHAR(100) NOT NULL DEFAULT '',
  KEY by_day (day), KEY by_ip (ip, at), KEY by_age (ip_full, at)
) ENGINE=InnoDB DEFAULT CHARSET=ascii;

CREATE TABLE IF NOT EXISTS suivi_totals (
  day DATE NOT NULL,
  action ENUM('visit','macos','windows') NOT NULL,
  total INT UNSIGNED NOT NULL,
  PRIMARY KEY (day, action)
) ENGINE=InnoDB DEFAULT CHARSET=ascii;

CREATE TABLE IF NOT EXISTS suivi_attempts (
  who BINARY(32) NOT NULL,
  at DATETIME NOT NULL,
  KEY by_who (who, at), KEY by_age (at)
) ENGINE=InnoDB DEFAULT CHARSET=ascii;
