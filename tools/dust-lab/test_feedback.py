"""Contributions sur images synthétiques et récepteur local isolé."""

import json
import os
import sqlite3
import struct
import tempfile
import threading
import unittest
import zlib
from contextlib import closing
from io import BytesIO
from pathlib import Path
from unittest.mock import patch
from wsgiref.simple_server import make_server

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from branding import VERSION
from feedback import Destination, can_replay, packet, selection
from feedback_format import (
    MAX_BODY,
    MEDIA,
    PACKED,
    RECIPE,
    ROUTE,
    ReplayMismatch,
    decision,
    decode,
    pack,
)
from feedback_server import Store, receiver
from session import Session, Source

TOKEN = "t" * 40


def ring():
    y, x = np.mgrid[-280:281, -320:321]
    r = np.hypot(y, x)
    return 1 + 0.008 * nd.gaussian_filter(((r > 30) & (r < 60)).astype("f"), 4.8)


class FeedbackTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.file = self.root / "private-name.fits"

    def session(self, pixels, **keys):
        fits.writeto(self.file, pixels, fits.Header({"OBJECT": "Sensitive", **keys}))
        return Session(Source.load(self.file, lambda _: None))

    def test_packed_roundtrip_bayer_and_incompressible_fallback(self):
        raw = packet(
            self.session(ring(), BAYERPAT="GBRG"), integrated=False, consent=True
        )
        meta, pixels = decode(raw)
        start = len(raw) - len(pixels)
        # Zéros signés et NaN avec charge utile, sans conversion flottante.
        raw = (
            raw[:start] + struct.pack("<II", 0x80000000, 0x7FC00042) + raw[start + 8 :]
        )
        media, body = pack(raw)
        self.assertEqual(media, PACKED)
        self.assertLess(len(body), len(raw))
        header, restored = decode(body, media)
        self.assertEqual(meta, header)
        self.assertEqual(restored, raw[start:])
        random = raw[:start] + np.random.default_rng(42).bytes(len(pixels))
        self.assertEqual(pack(random), (MEDIA, random))

    def test_recipe_verified_against_reference(self):
        session = self.session(ring(), BAYERPAT="GBRG")
        raw = packet(session, integrated=False, consent=True)
        media, body = pack(raw, replay=can_replay)
        self.assertEqual(media, RECIPE)
        self.assertEqual(decode(body, media), decode(raw))
        frame = 8 + int.from_bytes(body[:4], "big")
        self.assertEqual(body[frame], 1)
        damaged = bytearray(body)
        damaged[frame + 1] ^= 1
        with self.assertRaises(ReplayMismatch):
            decode(damaged, media)

    def test_one_bit_difference_only_falls_back_for_affected_point(self):
        session = self.session(np.hstack((ring(), 2 - ring(), ring())))
        session.select({1, 3})
        first = selection(session)[0]
        session.result.view("u4")[first.top, first.left] ^= 1
        raw = packet(session, integrated=True, consent=True)
        media, body = pack(raw, replay=can_replay)
        self.assertEqual(media, RECIPE)
        frame = 8 + int.from_bytes(body[:4], "big")
        self.assertEqual(body[frame], 0)
        self.assertEqual(decode(body, media), decode(raw))

    def test_invalid_compressed_blocks(self):
        raw = packet(self.session(ring()), integrated=True, consent=True)
        media, body = pack(raw)
        self.assertEqual(media, PACKED)
        size = 4 + int.from_bytes(body[:4], "big")
        frame = size + 4
        excess = zlib.compress(bytes(512 * 1024))
        for bad in (
            body[:-1],
            body + b"x",
            body[:size] + struct.pack(">I", MAX_BODY) + body[frame:],
            body[:frame] + struct.pack(">I", len(excess)) + excess,
            body[:frame] + struct.pack(">I", 3) + b"bad",
        ):
            with self.assertRaises(ValueError):
                decode(bad, media)

    def test_confirmed_adjusted_or_excluded_does_not_change_selection_or_image(self):
        session = self.session(ring())
        (zone,) = session.candidates
        self.assertTrue(session.recenter(1, zone["x"] + 1, zone["y"]))
        copy = session.result.copy()
        body = packet(session, integrated=True, consent=True)
        meta, pixels = decode(body)
        self.assertEqual(meta["client"], "HelloPhotons")
        self.assertNotIn("quality", meta)
        (meta,) = meta["items"]
        self.assertEqual(decision(meta), "validated")
        self.assertEqual(meta["zone"]["x"] - meta["initial"]["x"], 1)
        self.assertNotEqual(meta["zone"]["x"], zone["x"])
        self.assertNotIn(b"private-name", body)
        self.assertNotIn(b"Sensitive", body)
        self.assertNotIn(b"CRVAL", body)
        x = round(zone["x"] - meta["initial"]["x"])
        y = round(zone["y"] - meta["initial"]["y"])
        h, w = meta["height"], meta["width"]
        self.assertLess(h * w, copy.size / 4)
        planes = np.frombuffer(pixels, "<f4").reshape(2, h, w)
        np.testing.assert_array_equal(
            planes[0], session.source.data[y : y + h, x : x + w]
        )
        np.testing.assert_array_equal(planes[1], copy[y : y + h, x : x + w])
        session.select(set())
        m, rejected = decode(packet(session, integrated=False, consent=True))
        self.assertEqual(decision(m["items"][0]), "invalidated")
        self.assertEqual(rejected[: len(rejected) // 2], rejected[len(rejected) // 2 :])
        self.assertNotEqual(pixels, rejected)
        self.assertFalse(session.enabled)
        np.testing.assert_array_equal(session.result, session.source.data)

    def test_batch_reflects_final_state_including_unchecked_and_manual(self):
        image = np.hstack((ring(), 2 - ring(), ring()))
        session = self.session(image)
        # Reproduire une détection manquée sur le dernier anneau.
        self.assertEqual(len(session.candidates), 3)
        session.select(set())
        session.candidates.sort(key=lambda c: c["x"])
        session.candidates.pop()
        session.automatic = 2
        for i, c in enumerate(session.candidates, 1):
            c["id"] = i
        self.assertEqual(session.point(1602, 280)["status"], "added")
        session.select({2})
        session.select({1, 3})
        raw = packet(session, integrated=True, consent=True)
        meta, _ = decode(raw)
        self.assertEqual(
            [i["decision"] for i in meta["items"]],
            ["validated", "invalidated", "created"],
        )
        self.assertEqual(session.enabled, {1, 3})
        store = Store(self.root / "batch.db")
        self.assertTrue(store.put(*decode(raw)))
        self.assertFalse(store.put(*decode(raw)))
        with closing(sqlite3.connect(store.path)) as db:
            rows = db.execute(
                "SELECT batch,metadata FROM samples ORDER BY rowid"
            ).fetchall()
        self.assertEqual(len(rows), 3)
        self.assertEqual(len({r[0] for r in rows}), 1)
        self.assertEqual([json.loads(r[1])["ordinal"] for r in rows], [1, 2, 3])
        # Une limite atteinte au deuxième extrait ne laisse pas un lot partiel.
        store = Store(self.root / "small.db", limit=len(raw) // 2)
        with self.assertRaises(OverflowError):
            store.put(*decode(raw))
        with closing(sqlite3.connect(store.path)) as db:
            self.assertEqual(
                db.execute("SELECT COUNT(*) FROM samples").fetchone()[0], 0
            )
        session.select(set())
        self.assertEqual(
            [decision(t.metadata) for t in selection(session)],
            ["invalidated", "invalidated", "invalidated"],
        )
        session.undo_point()
        self.assertEqual(len(selection(session)), 2)

    def test_user_added_donut_is_a_miss_even_after_adjustment(self):
        with patch("dust.detect", return_value=[]):
            session = self.session(ring())
        self.assertEqual(session.point(320, 280)["status"], "added")
        self.assertTrue(session.recenter(1, 320.5, 280.5))
        data, _ = decode(packet(session, integrated=False, consent=True))
        (m,) = data["items"]
        self.assertEqual((m["origin"], decision(m)), ("manual", "created"))
        self.assertIsNotNone(m["initial"])
        self.assertIn("log_profile", m["zone"])
        self.assertEqual(m["point"][0], m["zone"]["x"] - 0.5)

    def test_bayer_only_confirmed_points_and_even_crop_origin(self):
        session = self.session(ring(), BAYERPAT="GBRG")
        self.assertEqual(len(session.candidates), 1)
        self.assertEqual(session.point(15, 3)["status"], "unconfirmed")
        m, pixels = decode(packet(session, integrated=False, consent=True))
        self.assertEqual(m["bayer"], "GBRG")
        (item,) = m["items"]
        self.assertEqual(len(pixels), item["width"] * item["height"] * 8)
        for k in ("x", "y"):
            self.assertEqual((session.candidates[0][k] - item["zone"][k]) % 2, 0)

    def test_no_whole_frame_or_unsolicited_connection(self):
        session = self.session(ring())
        session.candidates[0]["radius"] = 400
        with self.assertRaisesRegex(ValueError, "trop"):
            selection(session)
        session.candidates[0]["radius"] = 59.5
        s = session
        with patch.dict(
            os.environ, {"BBD_FEEDBACK_CONFIG": str(self.root / "missing.json")}
        ):
            self.assertIsNone(Destination.configured())
        for address in (
            "http://example.org",
            "https://user:pass@example.org",
            "file:///tmp",
            "http://127.0.0.1.evil",
        ):
            with self.assertRaises(ValueError):
                Destination(address + ROUTE, TOKEN)
        dest = Destination("https://example.org" + ROUTE, TOKEN)
        self.assertNotIn(TOKEN, repr(dest))
        with patch("http.client.HTTPSConnection") as conn:
            for consent in (False, None, 1):
                with self.assertRaises(ValueError):
                    dest.send(s, integrated=True, consent=consent)
            conn.assert_not_called()
            conn.return_value.getresponse.return_value.status = 307
            with self.assertRaisesRegex(ValueError, "307"):
                dest.send(s, integrated=True, consent=True)
            conn.return_value.request.assert_called_once()
            headers = conn.return_value.request.call_args.kwargs["headers"]
            self.assertEqual(headers["User-Agent"], f"ByeByeDonut/{VERSION}")
            self.assertEqual(headers["Accept"], "application/json")

    def test_real_transport_deduplication_review_and_export(self):
        s = self.session(ring())
        (tile,) = selection(s)
        _, after = tile.planes(s)
        store = Store(self.root / "test.db")
        with make_server("127.0.0.1", 0, receiver(store, TOKEN)) as server:
            thread = threading.Thread(
                target=server.serve_forever, kwargs={"poll_interval": 0.02}
            )
            thread.start()
            try:
                dest = Destination(
                    f"http://127.0.0.1:{server.server_port}{ROUTE}", TOKEN
                )
                self.assertEqual(dest.send(s, integrated=False, consent=True).code, "dust.share.received")
                self.assertEqual(dest.send(s, integrated=False, consent=True).code, "dust.share.alreadyReceived")
                s.select(set())
                dest.send(s, integrated=False, consent=True)
            finally:
                server.shutdown()
                thread.join()
        with closing(sqlite3.connect(store.path)) as db:
            rows = db.execute(
                "SELECT id, status, scene FROM samples ORDER BY rowid"
            ).fetchall()
        self.assertEqual([r[1] for r in rows], ["pending", "pending"])
        self.assertEqual(rows[0][2], rows[1][2])
        store.export(self.root / "one", inspect_id=rows[1][0])
        (one,) = (self.root / "one").iterdir()
        self.assertEqual(one.name, rows[1][0])
        with self.assertRaises(ValueError):
            store.export(self.root / "unknown", inspect_id="")
        store.export(self.root / "empty")
        self.assertFalse(list((self.root / "empty").iterdir()))
        store.review(rows[0][0], "approved")
        store.review(rows[1][0], "rejected")
        store.export(self.root / "approved")
        (data,) = (self.root / "approved").iterdir()
        self.assertEqual(data.name, rows[0][0])
        self.assertEqual((data / "after.f32").read_bytes(), after.tobytes())

    def test_server_limits_invalid_or_private_fields(self):
        data = packet(self.session(ring()), integrated=True, consent=True)
        store = Store(self.root / "tiny.db", limit=1)
        app = receiver(store, TOKEN)

        def request(body, **extra):
            env = dict(
                PATH_INFO=ROUTE,
                REQUEST_METHOD="POST",
                CONTENT_TYPE=MEDIA,
                CONTENT_LENGTH=str(len(body)),
                HTTP_AUTHORIZATION="Bearer " + TOKEN,
                **{"wsgi.input": BytesIO(body)},
            )
            result = []
            app(env | extra, lambda status, _headers: result.append(status))
            return result[0][:3]

        self.assertEqual(request(data, HTTP_AUTHORIZATION="bad"), "401")
        self.assertEqual(request(data, REQUEST_METHOD="GET"), "405")
        self.assertEqual(request(data, CONTENT_LENGTH=str(MAX_BODY + 1)), "413")
        self.assertEqual(request(data[:-4]), "400")
        self.assertEqual(request(data), "507")
        m, pixels = decode(data)
        (item,) = m["items"]
        invalid = [
            {"decision": "created"},
            {"decision": "invalidated"},
            {"zone": dict(item["zone"], header={})},
            {"origin": "manual"},
            {"width": 99999},
            {"height": False},
            {"zone": dict(item["zone"], x=float("nan"))},
        ]
        for changes in [
            {"consent": None},
            {"path": "private"},
            {"quality": "unknown"},
            {"items": []},
        ] + [{"items": [item | x]} for x in invalid]:
            header = json.dumps(m | changes).encode()
            self.assertEqual(
                request(struct.pack(">I", len(header)) + header + pixels), "400"
            )
