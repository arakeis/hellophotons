"""Contrôles des données capteur, de la mesure et des copies FITS et XISF."""

import struct
import tempfile
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits

import bayer
import dust
from image_io import bayer_pattern, read_image, save_image
from session import Display, Session, Source

ZONE = {"id": 1, "x": 141.5, "y": 123.5, "radius": 34, "sign": "dark", "log_profile": [-0.01] * 15}


class BayerTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_patterns_odd_dimensions_green_samples_and_borders(self):
        for pattern in bayer.PATTERNS:
            with self.subTest(pattern=pattern):
                plane = np.empty((197, 223), "f")
                for i, color in enumerate(pattern):
                    plane[i // 2 :: 2, i % 2 :: 2] = {"R": 75, "G": 108, "B": 157}[color]
                rgb = bayer.demosaic(plane, pattern)
                for channel, expected in zip(rgb, [75, 108, 157]):
                    np.testing.assert_array_equal(channel, expected)
                for i in range(4):
                    plane[i // 2 :: 2, i % 2 :: 2] += i
                rgb = bayer.demosaic(plane, pattern)
                for i, color in enumerate(pattern):
                    np.testing.assert_array_equal(
                        rgb["RGB".index(color), i // 2 :: 2, i % 2 :: 2],
                        plane[i // 2 :: 2, i % 2 :: 2],
                    )
                for a, b in zip(dust.prepare(plane, pattern), dust.prepare(rgb)):
                    np.testing.assert_array_equal(a, b)

    def test_sensor_offsets_and_rgb_with_stale_metadata(self):
        for dx, dy, pattern in ((0, 0, "RGGB"), (1, 0, "GRBG"), (0, 1, "GBRG"), (-1, 3, "BGGR")):
            h = fits.Header({"BAYERPAT": "rggb", "XBAYROFF": dx, "YBAYROFF": dy})
            self.assertEqual(bayer_pattern(np.ones((1, 240, 240)), h), pattern)
            self.assertIsNone(bayer_pattern(np.ones((3, 240, 240)), h))
        self.assertEqual(bayer.pattern_for({"COLORTYP": "GBRG"}), "GBRG")
        with self.assertRaises(ValueError):
            bayer.pattern_for({"BAYERPAT": "GRBG"}, {"pattern": "BGGR"})

    def test_strong_halo_recenter_and_undo_restore_the_entire_mosaic(self):
        y, x = np.mgrid[-300:301, -300:301]
        r = np.hypot(y, x)
        ring = dust.nd.gaussian_filter(((r < 60) & (r > 23)).astype("f"), 11.4)
        plane = np.exp(x * 0.00026 - y * 0.00034 + 0.10 * ring).astype("f")
        plane[::2, ::2] *= 0.72
        plane[1::2, 1::2] *= 0.68
        path = self.root / "halo.fits"
        fits.writeto(path, plane, fits.Header({"BAYERPAT": "RGGB"}))
        s = Session(Source.load(path, lambda _: None), "residual", False)
        (zone,) = s.candidates
        self.assertIn("log_harmonics", zone)
        initial = s.result.copy()
        self.assertTrue(s.recenter(1, 301.5, 298))
        self.assertIn("log_harmonics", s.candidates[0])
        expected = plane.copy()
        dust.apply(expected, s.candidates[0])
        np.testing.assert_array_equal(s.result, expected)
        s.select(set())
        np.testing.assert_array_equal(s.result, plane)
        np.testing.assert_array_equal(s.display.before, s.display.after)
        s.select({1})
        s.undo_point()
        np.testing.assert_array_equal(s.result, initial)

    def test_reversible_choice_and_native_resolution_copies(self):
        src = self.root / "sensor.fits"
        a = np.random.default_rng(42).integers(900, 1200, (277, 301), dtype="u2")
        h = fits.Header({"BAYERPAT": "RGGB", "XBAYROFF": 1, "YBAYROFF": 0, "ROWORDER": "TOP-DOWN"})
        fits.writeto(src, a, h)
        s = Session(Source.load(src, lambda _: None), "missing", False)
        self.assertEqual(s.source.pattern, "GRBG")
        self.assertEqual(s.display.before.shape, (*a.shape, 3))
        self.assertFalse(s.enabled)
        s.candidates.append(ZONE)
        expected = a.astype("f")
        dust.apply(expected, ZONE)
        for enabled in ([1], [], [1]):
            s.select(enabled)
            np.testing.assert_array_equal(s.result, expected if enabled else a)
            reference = Display(a, s.result, "GRBG")
            for background in (True, False):
                np.testing.assert_array_equal(
                    s.display.pixels(background)[1], reference.pixels(background)[1]
                )
        self.assertGreater(expected[124, 142], a[124, 142])
        np.testing.assert_array_equal(expected[:70], a[:70])
        for ext in (".fits", ".xisf"):
            dst = self.root / ("result" + ext)
            s.save(dst)
            data, meta = read_image(dst)
            self.assertEqual(bayer_pattern(data, meta), "GRBG")
            np.testing.assert_array_equal(data, expected)
            if ext == ".xisf":
                self.assertEqual(meta.image.find("{*}ColorFilterArray").get("pattern"), "GRBG")
                meta = meta.fits_header()
            for k in h:
                self.assertEqual(h[k], meta[k])
        np.testing.assert_array_equal(fits.getdata(src), a)

    def test_native_xisf_cfa_survives_conversion_to_fits(self):
        src = self.root / "native.xisf"
        a = np.ones((231, 270), dtype="<f8")
        xml = (
            f'<xisf xmlns="http://www.pixinsight.com/xisf" version="1.0">'
            f'<Image geometry="270:231:1" sampleFormat="Float64" colorSpace="Gray" '
            f'location="attachment:4096:{a.nbytes}" bounds="0:1">'
            '<FITSKeyword name="XBAYROFF" value="1"/><ColorFilterArray width="2" height="2" pattern="BGGR"/></Image></xisf>'
        ).encode()
        src.write_bytes(
            (b"XISF0100" + struct.pack("<II", len(xml), 0) + xml).ljust(4096, b"\0") + a.tobytes()
        )
        pixels, meta = read_image(src)
        self.assertEqual(bayer_pattern(pixels, meta), "BGGR")
        for ext in (".fits", ".xisf"):
            target = self.root / ("corrected" + ext)
            result = pixels.copy()
            dust.apply(result, ZONE)
            save_image(target, meta, result, [ZONE], "missing", False)
            saved, header = read_image(target)
            self.assertEqual(bayer_pattern(saved, header), "BGGR")
            if ext == ".fits":
                self.assertEqual(header["BAYERPAT"], "GBRG")
                self.assertEqual(header["XBAYROFF"], 1)
            self.assertEqual(saved.dtype.itemsize, 8)
            np.testing.assert_array_equal(saved, result)
