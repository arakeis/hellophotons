"""Contrôles du format PixInsight sans dépendre de fichiers privés."""

import base64
import hashlib
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

import lz4.block
import numpy as np
import zstandard
from astropy.io import fits

from image_io import read_image, save_image
from session import Session, Source

ZONE = {"id": 1, "x": 112, "y": 95, "radius": 34, "sign": "dark", "log_profile": [-0.01] * 15}


class XisfTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.src = self.root / "source.XISF"
        self.dest = self.root / "copie.xisf"

    def fixture(self, image, blocks=b""):
        xml = f'<xisf xmlns="http://www.pixinsight.com/xisf" version="1.0">{image}</xisf>'.encode()
        prefix = b"XISF0100" + struct.pack("<II", len(xml), 0)
        self.src.write_bytes((prefix + xml).ljust(4096, b"\0") + blocks)

    def test_roundtrip_float_and_fits_keywords(self):
        pixels = np.full((3, 200, 224), 0.09999999999, dtype=">f8")
        pixels[:, 0, :4] = [-0.5, 1.2, np.nan, 0.0]
        header = fits.Header({"OBJECT": "L'Iris", "CRVAL1": 315.123456, "TRACKING": True})
        save_image(self.src, header, pixels, [ZONE], "residual", True)
        image, doc = read_image(self.src)
        creator = doc.root.findtext("{*}Metadata/{*}Property[@id='XISF:CreatorApplication']")
        self.assertEqual(creator, "ByeByeDonut 4.1")
        self.assertFalse(image.flags.writeable)
        self.assertEqual(image.dtype.itemsize, 8)
        np.testing.assert_array_equal(image, pixels)
        target = self.root / "export.fits"
        save_image(target, doc, image.copy(), [ZONE], "missing", False)
        result, h = fits.getdata(target, header=True)
        for key in header:
            self.assertEqual(h[key], header[key])
        self.assertIn(creator, str(h["HISTORY"]))
        self.assertIn("hp-dust v4", str(h["HISTORY"]))
        np.testing.assert_array_equal(result, pixels)
        with self.assertRaises(FileExistsError):
            save_image(self.src, doc, image, [ZONE], "missing", False)
        raw = bytearray(self.src.read_bytes())
        raw[-1] ^= 1
        self.src.write_bytes(raw)
        with self.assertRaisesRegex(ValueError, "contrôle"):
            read_image(self.src)

    def test_subblocks_shuffle_interleaved_big_endian(self):
        pixels = np.arange(200 * 224 * 3, dtype=">f4").reshape(200, 224, 3)
        shuffled = pixels.view("u1").reshape(-1, 4).T.tobytes()
        for codec, pack in [
            ("lz4", lambda b: lz4.block.compress(b, store_size=False)),
            ("lz4hc", lambda b: lz4.block.compress(b, mode="high_compression", store_size=False)),
            ("zlib", zlib.compress),
            ("zstd", zstandard.ZstdCompressor().compress),
        ]:
            with self.subTest(codec=codec):
                parts = (shuffled[:8192], shuffled[8192:])
                zipped = list(map(pack, parts))
                data = b"".join(zipped)
                subs = ":".join(f"{len(z)},{len(b)}" for z, b in zip(zipped, parts))
                self.fixture(
                    f'<Image geometry="224:200:3" sampleFormat="Float32" colorSpace="RGB" '
                    f'pixelStorage="Normal" byteOrder="big" location="attachment:4096:{len(data)}" '
                    f'compression="{codec}+sh:{len(shuffled)}:4" subblocks="{subs}" '
                    f'checksum="sha512:{hashlib.sha512(data).hexdigest()}"/>',
                    data,
                )
                result, _ = read_image(self.src)
                np.testing.assert_array_equal(result, pixels.transpose(2, 0, 1))

    def test_preserve_solution_and_rejection_map(self):
        a = np.full((200, 224), 0.175, dtype="<f4")
        solution = b"astrometry"
        mask = b"\x00\x01\x02\x03"
        start = 4096 + a.nbytes
        self.fixture(
            f'<Image id="integration" geometry="224:200:1" sampleFormat="Float32" '
            f'colorSpace="Gray" bounds="0:1" location="attachment:4096:{a.nbytes}">'
            f'<Property id="PCL:AstrometricSolution:SplineWorldTransformation" type="UI8Vector" '
            f'length="{len(solution)}" location="attachment:{start}:{len(solution)}"/>'
            '<Thumbnail geometry="1:1:1" sampleFormat="UInt8" location="inline:hex">AA</Thumbnail>'
            '</Image><Image id="rejection_low" geometry="2:2:1" sampleFormat="UInt8" '
            f'colorSpace="Gray" location="attachment:{start + len(solution)}:4"/>',
            a.tobytes() + solution + mask,
        )
        session = Session(Source.load(self.src, lambda _: None), "missing", False)
        session.candidates.append(ZONE)
        session.select([1])
        session.save(self.dest)
        copy, doc = read_image(self.dest)
        self.assertGreater(copy[95, 112], a[95, 112])
        np.testing.assert_array_equal(copy[:35], a[:35])
        np.testing.assert_array_equal(copy, session.result)
        self.assertIsNone(doc.image.find("{*}Thumbnail"))
        self.assertEqual(len(doc.root.findall("{*}Image")), 2)
        for node, expected in [
            (doc.image.find("{*}Property"), solution),
            (doc.root.findall("{*}Image")[1], mask),
        ]:
            _, pos, count = node.get("location").split(":")
            self.assertEqual(self.dest.read_bytes()[int(pos) : int(pos) + int(count)], expected)
        self.src.write_bytes(b"source changed")
        partial = self.root / "partiel.xisf"
        with self.assertRaisesRegex(ValueError, "changé"):
            session.save(partial)
        self.assertFalse(partial.exists())

    def test_unsigned_mono_and_fits_units(self):
        a = np.full((200, 224), 45000, dtype="<u2")
        self.fixture(
            '<Image geometry="224:200:1" sampleFormat="UInt16" location="embedded">'
            f'<Data encoding="base64">{base64.b64encode(a).decode()}</Data></Image>'
        )
        mono, _ = read_image(self.src)
        np.testing.assert_allclose(mono, 45000 / 65535)
        f = self.root / "adu.fits"
        fits.writeto(f, a[None])
        data, h = read_image(f)
        save_image(self.dest, h, data, [ZONE], "missing", False)
        mono, doc = read_image(self.dest)
        self.assertEqual(doc.image.get("bounds"), "0:65535")
        np.testing.assert_array_equal(mono, a)

    def test_reject_ambiguous_unsupported_and_incomplete_data(self):
        start = (
            '<Image geometry="224:200:1" sampleFormat="Float32" location="attachment:4096:179200">'
        )
        for xml in (
            start + '</Image><Image id="other"/>',
            start + '<ColorFilterArray pattern="RGGB" width="6"/></Image>',
            start + '<FITSKeyword name="BAYERPAT" value="RGBW"/></Image>',
            start + "</Image>",
        ):
            with self.subTest(xml=xml):
                self.fixture(
                    xml,
                    b""
                    if xml == start + "</Image>"
                    else np.ones((200, 224), dtype="<f4").tobytes(),
                )
                with self.assertRaises(ValueError):
                    read_image(self.src)


if __name__ == "__main__":
    unittest.main()
