"""Récepteur WSGI autonome, sans dépendance de bureau. Voir CONTRIBUTIONS.md."""

import argparse
import hashlib
import hmac
import json
import os
import re
import secrets
import sqlite3
from contextlib import closing
from http import HTTPStatus
from pathlib import Path
from wsgiref.simple_server import make_server

from feedback_format import (
    MAX_BODY,
    MEDIA,
    PACKED,
    RECIPE,
    ROUTE,
    ReplayMismatch,
    decode,
    pixel_size,
)


class Store:
    def __init__(self, path, limit=2 * 1024**3):
        self.path, self.limit = path, limit
        with closing(sqlite3.connect(path)) as db:
            db.execute("""
                CREATE TABLE IF NOT EXISTS samples (
                    id TEXT PRIMARY KEY, batch TEXT NOT NULL, received TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    status TEXT NOT NULL DEFAULT 'pending',
                    scene TEXT NOT NULL, metadata TEXT NOT NULL, pixels BLOB NOT NULL
                )
            """)

    def put(self, meta, pixels):
        # Déduplication indépendante de l'ordre des clés. Stocker uniquement le JSON validé.
        header = json.dumps(
            meta, sort_keys=True, separators=(",", ":"), allow_nan=False
        )
        digest = hashlib.sha256(header.encode())
        digest.update(pixels)
        batch = digest.hexdigest()
        common = {k: v for k, v in meta.items() if k != "items"}
        with closing(sqlite3.connect(self.path)) as db, db:
            db.execute("BEGIN IMMEDIATE")
            if db.execute(
                "SELECT 1 FROM samples WHERE id=?", (batch + "-1",)
            ).fetchone():
                return False
            used = db.execute(
                "SELECT coalesce(sum(length(pixels)+length(metadata)),0) FROM samples"
            ).fetchone()[0]
            offset = 0
            for index, item in enumerate(meta["items"], start=1):
                size = pixel_size(item, meta["channels"])
                block = pixels[offset : offset + size]
                offset += size
                scene = hashlib.sha256(block[: size // 2]).hexdigest()
                row = json.dumps(
                    dict(
                        common,
                        **item,
                        ordinal=index,
                        count=len(meta["items"]),
                    ),
                    allow_nan=False,
                )
                used += len(row) + size
                if used > self.limit:
                    raise OverflowError
                db.execute(
                    "INSERT INTO samples(id,batch,scene,metadata,pixels) VALUES (?,?,?,?,?)",
                    (f"{batch}-{index}", batch, scene, row, block),
                )
            return True

    def review(self, key, decision):
        if decision not in ("approved", "rejected"):
            raise ValueError("Décision inconnue.")
        with closing(sqlite3.connect(self.path)) as db, db:
            if not db.execute(
                "UPDATE samples SET status=? WHERE id=?", (decision, key)
            ).rowcount:
                raise ValueError("Zone introuvable.")

    def items(self):
        with closing(sqlite3.connect(self.path)) as db:
            for key, status, header in db.execute(
                "SELECT id, status, metadata FROM samples ORDER BY received"
            ):
                meta = json.loads(header)
                print(key, status, meta["detector"], meta["origin"], meta["decision"])

    def export(self, folder, *, inspect_id=None):
        """Examen d'une seule zone, ou constitution du corpus explicitement approuvé."""
        query = "SELECT id, batch, scene, metadata, pixels FROM samples WHERE "
        inspect = inspect_id is not None
        query += "id=?" if inspect else "status='approved'"
        with closing(sqlite3.connect(self.path)) as db:
            if (
                inspect
                and not db.execute(
                    "SELECT 1 FROM samples WHERE id=?", (inspect_id,)
                ).fetchone()
            ):
                raise ValueError("Zone introuvable.")
            folder.mkdir(mode=0o700, exist_ok=False)
            for key, batch, scene, header, pixels in db.execute(
                query, (inspect_id,) if inspect else ()
            ):
                meta = json.loads(header)
                size = meta["width"] * meta["height"] * meta["channels"] * 4
                dest = folder / key
                dest.mkdir(mode=0o700)
                (dest / "metadata.json").write_text(
                    json.dumps(dict(meta, batch=batch, scene=scene), indent=2)
                )
                (dest / "before.f32").write_bytes(pixels[:size])
                (dest / "after.f32").write_bytes(pixels[size:])


def receiver(store, token):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{32,128}", token):
        raise ValueError("Jeton de collecte manquant ou invalide.")

    def app(env, start_response):
        def answer(code):
            body = b'{"received":true}' if code in (200, 201) else b'{"received":false}'
            start_response(
                f"{code} {HTTPStatus(code).phrase}",
                [
                    ("Content-Type", "application/json"),
                    ("Cache-Control", "no-store"),
                    ("Content-Length", str(len(body))),
                ],
            )
            return [body]

        if env["PATH_INFO"] != ROUTE or env.get("QUERY_STRING"):
            return answer(404)
        if env["REQUEST_METHOD"] != "POST":
            return answer(405)
        auth = env.get("HTTP_AUTHORIZATION", "")
        if not auth.isascii() or not hmac.compare_digest(auth, "Bearer " + token):
            return answer(401)
        if env.get("CONTENT_TYPE") not in (MEDIA, PACKED, RECIPE) or env.get(
            "HTTP_CONTENT_ENCODING"
        ):
            return answer(415)
        if env.get("HTTP_TRANSFER_ENCODING") or not env.get("CONTENT_LENGTH"):
            return answer(411)
        try:
            length = int(env["CONTENT_LENGTH"])
            if not 0 < length <= MAX_BODY:
                return answer(413)
            data = env["wsgi.input"].read(length)
            if len(data) != length:
                return answer(400)
            meta, pixels = decode(data, env["CONTENT_TYPE"])
        except ReplayMismatch:
            return answer(422)
        except (ValueError, RecursionError, TypeError):
            return answer(400)
        try:
            added = store.put(meta, pixels)
        except OverflowError:
            return answer(507)
        except sqlite3.Error:
            return answer(503)
        return answer(201 if added else 200)

    return app


def application():
    """Point d'entrée pour un serveur WSGI derrière un frontal HTTPS."""
    return receiver(
        Store(os.environ["BBD_FEEDBACK_DB"]), os.environ["BBD_FEEDBACK_TOKEN"]
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", type=Path, required=True)
    commands = parser.add_subparsers(dest="action", required=True)
    local = commands.add_parser("local", help="Serveur d'essai limité à cette machine")
    local.add_argument("--config", type=Path, required=True)
    local.add_argument("--port", type=int, default=8765)
    commands.add_parser("list")
    review = commands.add_parser("review")
    review.add_argument("id")
    review.add_argument("decision", choices=("approved", "rejected"))
    export = commands.add_parser("export")
    export.add_argument("folder", type=Path)
    export.add_argument(
        "--inspect", help="Extraire une seule zone avant de décider", metavar="ID"
    )
    args = parser.parse_args()
    os.umask(0o077)
    store = Store(args.db)
    if args.action == "local":
        url = f"http://127.0.0.1:{args.port}{ROUTE}"
        cfg = args.config
        if cfg.exists():
            settings = json.loads(cfg.read_text())
            if settings["url"] != url:
                parser.error("Ce fichier de configuration désigne un autre serveur.")
            token = settings["token"]
        else:
            token = secrets.token_urlsafe(32)
        with make_server("127.0.0.1", args.port, receiver(store, token)) as httpd:
            if not cfg.exists():
                with cfg.open("x", encoding="utf-8") as file:
                    json.dump({"url": url, "token": token}, file)
            print("Récepteur local", url, flush=True)
            httpd.serve_forever()
    elif args.action == "review":
        store.review(args.id, args.decision)
    elif args.action == "export":
        store.export(args.folder, inspect_id=args.inspect)
    else:
        store.items()


if __name__ == "__main__":
    main()
