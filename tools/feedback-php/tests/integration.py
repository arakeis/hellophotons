"""Essai de bout en bout avec MySQL isolé sans TCP et PHP local. Ne lit aucun secret du site."""

import fcntl
import hashlib
import http.client
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from contextlib import contextmanager
from pathlib import Path

import numpy as np
from astropy.io import fits

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE.parent / "dust-lab"))

from feedback import Destination, can_replay, estimated_transfer, packet, selection
from feedback_format import MEDIA, PACKED, RECIPE, ROUTE, decode, pack
from session import Session, Source
from test_feedback import ring


def command(*args, data=None):
    return subprocess.check_output(args, text=True, input=data).strip()


@contextmanager
def process(args, log, ready):
    with log.open("w") as stream:
        child = subprocess.Popen(args, stdout=stream, stderr=stream)
        try:
            for _ in range(300):
                if child.poll() is not None:
                    raise RuntimeError(log.read_text())
                if ready():
                    break
                time.sleep(0.1)
            else:
                raise TimeoutError(log.read_text())
            yield
        finally:
            if child.poll() is None:
                child.terminate()
            child.wait(timeout=15)


@contextmanager
def mysql(root):
    sock = root / "mysql.sock"
    server = [
        "mysqld",
        "--no-defaults",
        f"--datadir={root}/db",
        f"--socket={sock}",
        "--skip-networking",
        "--mysqlx=OFF",
        "--secure-file-priv=NULL",
    ]
    command(*server, "--initialize-insecure")
    client = [
        "mysql",
        "--no-defaults",
        "--no-login-paths",
        "-uroot",
        "-N",
        "-B",
        "--protocol=socket",
        f"--socket={sock}",
    ]

    def ready():
        return (
            sock.exists()
            and subprocess.run(
                [*client, "-e", "SELECT 1"], capture_output=True, check=False
            ).returncode
            == 0
        )

    with process(server, root / "mysql.log", ready):
        command(*client, "-e", "CREATE DATABASE bbd")

        def query(sql):
            return command(*client, "bbd", data=sql)

        query((HERE / "schema.sql").read_text())
        query("""CREATE USER 'receiver'@'localhost';
            GRANT SELECT,UPDATE ON bbd.bbd_capacity TO 'receiver'@'localhost';
            GRANT SELECT,INSERT,UPDATE ON bbd.bbd_limits TO 'receiver'@'localhost';
            GRANT SELECT(batch),INSERT ON bbd.bbd_batches TO 'receiver'@'localhost';
            GRANT INSERT(batch,position_in_batch,origin,decision,scene,after_hash,byte_offset,plane_bytes,details) ON bbd.bbd_points TO 'receiver'@'localhost';""")
        yield query, sock


def check(root, query, sock, image):
    private = root / "bbd-private"
    public = root / "public"
    shutil.copytree(
        HERE / "bbd-private",
        private,
        ignore=shutil.ignore_patterns("config.php", "library"),
    )
    shutil.copytree(HERE / "public", public)
    library = private / "library"
    library.mkdir()
    client = root / "feedback.json"
    ident = command("php", private / "issue-token.php", client)
    os.environ["BBD_FEEDBACK_CONFIG"] = str(client)
    destination = Destination.configured()
    assert destination.url == "https://www.hellophotons.org/v1/feedback"
    assert hashlib.sha256(destination.token.encode()).hexdigest() == ident
    assert client.stat().st_mode & 0o777 == 0o600
    config = private / "config.php"
    settings = (
        (private / "config.example.php")
        .read_text()
        .replace(
            "mysql:host=localhost;dbname=CHANGE_ME",
            f"mysql:unix_socket={sock};dbname=bbd",
        )
    )
    settings = settings.replace("CHANGE_ME", "receiver").replace(
        "'token_hashes' => [", f"'token_hashes' => ['{ident}',"
    )
    config.write_text(settings)
    router = root / "router.php"
    # Simule exclusivement dans le banc de test la terminaison TLS du frontal.
    router.write_text("""<?php
    register_shutdown_function(function() { file_put_contents(__DIR__.'/peak', memory_get_peak_usage(true)); });
    if (!isset($_SERVER['HTTP_TEST_HTTP'])) $_SERVER['HTTPS']='on';
    $_SERVER['HTTP_HOST']='www.hellophotons.org';
    require __DIR__.'/public/v1/feedback.php';
    """)
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]

    def ready():
        with socket.socket() as s:
            return s.connect_ex(("127.0.0.1", port)) == 0

    def request(body, status, method="POST", route=ROUTE, **extra):
        con = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
        headers = {
            "Authorization": "Bearer " + destination.token,
            "Content-Type": MEDIA,
        } | extra
        con.request(method, route, body, headers)
        res = con.getresponse()
        data = res.read()
        con.close()
        assert res.status == status, (
            status,
            res.status,
            data,
            (root / "php.log").read_text()[-900:],
        )
        assert json.loads(data) == {"received": status in (200, 201)}

    source = root / "input.fits"
    fits.writeto(source, np.hstack((ring(), 2 - ring(), ring())))
    session = Session(Source.load(source, lambda _: None))
    session.select([])
    session.candidates.sort(key=lambda c: c["x"])
    session.candidates.pop()
    session.automatic = 2
    for i, c in enumerate(session.candidates, 1):
        c["id"] = i
    assert session.point(1602, 280)["status"] == "added"
    session.select([1, 3])
    body = packet(session, integrated=False, consent=True)
    meta, pixels = decode(body)

    def forged(header):
        raw = json.dumps(header).encode()
        return struct.pack(">I", len(raw)) + raw + pixels

    php = [
        "php",
        "-d",
        "memory_limit=32M",
        "-d",
        "enable_post_data_reading=0",
        "-d",
        "opcache.enable_cli=0",
        "-S",
        f"127.0.0.1:{port}",
        "-t",
        public,
        router,
    ]
    with process(php, root / "php.log", ready):
        request(b"x", 401, Authorization="Bearer " + "x" * 64)
        request(b"x", 405, method="GET")
        request(b"x", 403, **{"Test-Http": "1"})
        request(b"x", 404, route=ROUTE + "?extra=1")
        request(b"x", 415, **{"Content-Type": "text/plain"})
        assert query("SELECT COUNT(*) FROM bbd_limits") == "0"
        with (
            (library / "slot-0.lock").open("w") as a,
            (library / "slot-1.lock").open("w") as b,
        ):
            fcntl.flock(a, fcntl.LOCK_EX)
            fcntl.flock(b, fcntl.LOCK_EX)
            request(b"x", 503)
        config.write_text(settings.replace("64 * 1024 * 1024", "100"))
        request(body, 413)
        config.write_text(settings)
        request(body[:-1], 400)
        request(forged(meta | {"path": "private"}), 400)
        request(forged(meta | {"consent": None}), 400)
        meta["items"][0]["decision"] = "created"
        request(forged(meta), 400)
        request(struct.pack(">I", 2**31), 400)
        request(body, 201)
        assert (
            query(
                "SELECT GROUP_CONCAT(decision ORDER BY position_in_batch) FROM bbd_points"
            )
            == "validated,invalidated,created"
        )
        assert query("SELECT COUNT(*) FROM bbd_points WHERE review='pending'") == "3"
        query("UPDATE bbd_limits SET requests=6, minute_id=FLOOR(UNIX_TIMESTAMP()/60)")
        request(body, 429)
        query(
            "UPDATE bbd_limits SET requests=0, day_id=FLOOR(UNIX_TIMESTAMP()/86400), daily_bytes=268435456"
        )
        request(body, 429)
        query("DELETE FROM bbd_limits")
        request(body, 200)
        assert len(list(library.glob("*.bin"))) == 1
        query("UPDATE bbd_capacity SET max_bytes=used_bytes")
        more = packet(session, integrated=True, consent=True)
        request(more, 507)
        assert query("SELECT used_bytes FROM bbd_capacity") == str(len(body))
        assert len(list(library.glob("*.bin"))) == 1
        query("UPDATE bbd_capacity SET max_bytes=2147483648")
        query(
            "CREATE TRIGGER test_fail BEFORE INSERT ON bbd_points FOR EACH ROW SIGNAL SQLSTATE '45000'"
        )
        request(more, 503)
        query("DROP TRIGGER test_fail")
        assert query("SELECT used_bytes FROM bbd_capacity") == str(len(body))
        assert len(list(library.glob("*.bin"))) == 1
        query("DELETE FROM bbd_limits")
        media, zipped = pack(body)
        assert media == PACKED
        opt = {"Content-Type": media}
        header_end = 4 + int.from_bytes(zipped[:4], "big")
        frame = header_end + 4
        request(
            zipped[:header_end] + struct.pack(">I", 2**30) + zipped[frame:], 413, **opt
        )
        request(zipped[:-1], 400, **opt)
        request(zipped + b"x", 400, **opt)
        excess = zlib.compress(bytes(512 * 1024))
        request(zipped[:frame] + struct.pack(">I", len(excess)) + excess, 400, **opt)
        length = int.from_bytes(zipped[frame : frame + 4], "big")
        request(
            zipped[:frame] + struct.pack(">I", length + 1) + zipped[frame + 4 :],
            400,
            **opt,
        )
        assert len(list(library.glob("*.bin"))) == 1
        query("DELETE FROM bbd_limits")
        request(zipped, 200, **opt)
        assert query("SELECT daily_bytes FROM bbd_limits") == str(len(body))
        query("UPDATE bbd_limits SET daily_bytes=268435456-" + str(len(zipped)))
        request(zipped, 429, **opt)
        query("DELETE FROM bbd_limits")
        if image:
            session = Session(Source.load(image, lambda _: None))
            session.select({1, 3, 4})
            more = packet(session, integrated=True, consent=True)
        _, previous = pack(more)
        media, wire = pack(more, replay=can_replay)
        assert media == RECIPE
        opt = {"Content-Type": media}
        frame = 8 + int.from_bytes(wire[:4], "big")
        assert wire[frame] == 1
        tampered = bytearray(wire)
        tampered[frame + 1] ^= 1
        request(tampered, 422, **opt)
        assert len(list(library.glob("*.bin"))) == 1
        tampered[frame] = 5
        request(tampered, 400, **opt)
        query("DELETE FROM bbd_limits")
        assert decode(wire, media) == decode(more)
        print("Estimation", round(estimated_transfer(session, selection(session))))
        start = time.monotonic()
        local = Destination(f"http://127.0.0.1:{port}{ROUTE}", destination.token)
        assert "Merci" in local.send(session, integrated=True, consent=True)
        elapsed = time.monotonic() - start
        start = time.monotonic()
        request(wire, 200, **opt)
        print(
            f"{len(more)} -> {len(previous)} -> {len(wire)} octets, client complet {elapsed:.3f}s, réémission HTTP locale {time.monotonic() - start:.3f}s, pic PHP {(root / 'peak').read_text()} octets"
        )
        request(more, 200)
        request(previous, 200, **{"Content-Type": PACKED})
        assert query("SELECT COUNT(*) FROM bbd_batches") == "2"
        frame = 8 + int.from_bytes(wire[:4], "big")
        assert query("SELECT used_bytes FROM bbd_capacity") == str(
            len(body) + len(wire)
        )
        assert sorted(f.read_bytes() for f in library.glob("*.bin")) == sorted(
            [bytes(pixels), bytes(wire[frame:])]
        )
        batch = query("SELECT HEX(batch) FROM bbd_batches WHERE client='HelloPhotons'")
        # Plus de 25 points et presque 64 Mio en une seule demande.
        many = decode(body)[0]
        item = many["items"][0] | {"width": 512, "height": 512}
        many["items"] = [item] * 31
        raw = json.dumps(many).encode()
        large = struct.pack(">I", len(raw)) + raw + bytes(31 * 512 * 512 * 8)
        request(large, 201)
        print(
            f"Lot de {len(large)} octets, pic PHP {(root / 'peak').read_text()} octets"
        )
        assert int((root / "peak").read_text()) < 16 * 1024**2
        assert (
            query(
                "SELECT COUNT(*) FROM bbd_points p JOIN bbd_batches b ON p.batch=b.batch WHERE point_count=31"
            )
            == "31"
        )
        query("DELETE FROM bbd_limits")
        media, tiny = pack(large)
        request(tiny, 200, **{"Content-Type": media})
        assert query("SELECT COUNT(*) FROM bbd_batches") == "3"
        # Une différence d’un bit sur le premier après impose une paire pour ce point seul.
        mixed = bytearray(body)
        first = meta["items"][0]
        mixed[len(body) - len(pixels) + 4 * first["width"] * first["height"]] ^= 1
        media, wire = pack(bytes(mixed), replay=can_replay)
        assert media == RECIPE and wire[8 + int.from_bytes(wire[:4], "big")] == 0
        request(wire, 201, **{"Content-Type": media})
        request(mixed, 200)
    config.write_text(settings.replace("'user' => 'receiver'", "'user' => 'root'"))
    export = ["php", private / "export.php"]
    command(*export, root / "empty")
    assert not list((root / "empty").iterdir())
    for i, t in enumerate(selection(session), 1):
        command(*export, root / f"inspect{i}", batch, str(i))
        (sample,) = (root / f"inspect{i}").iterdir()
        for name, plane in zip(["before", "after"], t.planes(session), strict=True):
            assert (sample / (name + ".f32")).read_bytes() == plane.tobytes()
    legacy = query(
        "SELECT HEX(batch) FROM bbd_batches WHERE client='ByeByeDonut' AND point_count=3 AND JSON_EXTRACT(settings,'$.compression') IS NULL"
    )
    command(*export, root / "legacy", legacy, "1")
    query(
        "UPDATE bbd_points SET review='approved' WHERE batch=UNHEX('"
        + batch
        + "') AND position_in_batch=2"
    )
    command(*export, root / "approved")
    (sample,) = (root / "approved").iterdir()
    assert (
        json.loads((sample / "metadata.json").read_text())["decision"] == "invalidated"
    )
    for name, plane in zip(
        ["before", "after"], selection(session)[1].planes(session), strict=True
    ):
        assert (sample / (name + ".f32")).read_bytes() == plane.tobytes()
    query(
        f"UPDATE bbd_points SET after_hash=UNHEX(REPEAT('00',32)) WHERE batch=UNHEX('{batch}') AND position_in_batch=1"
    )
    failed = subprocess.run(
        [*export, root / "failed", batch, "1"], check=False, capture_output=True
    )
    assert failed.returncode and not list((root / "failed").iterdir())
    print(
        "OK : validation, quotas, rejet, dédoublonnage, rollback, sélection et export privé"
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
        root = Path(tmp)
        with mysql(root) as (query, sock):
            check(root, query, sock, sys.argv[1] if len(sys.argv) > 1 else None)
