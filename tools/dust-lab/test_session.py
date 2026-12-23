"""Contrôles du moteur de l'application, sans fenêtre et sans données privées."""

import tempfile
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

import dust
from session import Display, Session, Source, read_image


class SessionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.path = self.root / "source.fit"

    def test_linear_fits_only(self):
        for shape, dtype in [((128, 200), "f"), ((4, 200, 200), "f"), ((200, 200), "u1")]:
            fits.writeto(self.path, np.ones(shape, dtype=dtype), overwrite=True)
            with self.assertRaises(ValueError):
                read_image(self.path)
        fits.writeto(
            self.path,
            np.ones((200, 200), dtype="f"),
            fits.Header({"BAYERPAT": "RGBW"}),
            overwrite=True,
        )
        with self.assertRaises(ValueError):
            read_image(self.path)
        fits.writeto(self.path, np.zeros((200, 200), dtype="f"), overwrite=True)
        with self.assertRaises(ValueError):
            read_image(self.path)

    def test_unsigned_stack_saves_real_values(self):
        image = np.full((3, 271, 309), 45001, dtype="uint16")
        image[1, 10, 10] = 61003
        fits.writeto(self.path, image, fits.Header({"OBJECT": "Cible"}))
        s = Session(Source.load(self.path, lambda s: None), "missing", False)
        self.assertFalse(s.enabled)
        with self.assertRaises(ValueError):
            s.save(self.root / "vide.fits")
        candidate = {
            "id": 1,
            "x": 156,
            "y": 125,
            "radius": 35,
            "sign": "dark",
            "log_profile": [-0.01] * 15,
        }
        s.candidates.append(candidate)
        s.select([1])
        new = self.root / "essai.fits"
        s.save(new)
        data, h = fits.getdata(new, header=True)
        self.assertEqual(h["OBJECT"], "Cible")
        self.assertNotIn("BZERO", h)
        self.assertLess(h["BITPIX"], 0)
        self.assertEqual(data[1, 10, 10], 61003)
        self.assertGreater(data[0, 125, 156], 45001)
        np.testing.assert_array_equal(data, s.result)
        for f in [self.path, new]:
            with self.assertRaises(FileExistsError):
                s.save(f)
        np.testing.assert_array_equal(fits.getdata(self.path), image)

    def test_checkboxes_restore_pixels_and_both_views(self):
        rng = np.random.default_rng(42)
        image = rng.uniform(0.7, 1.3, (323, 351)).astype("f")
        image[:5, :3] = np.nan
        fits.writeto(self.path, image)
        s = Session(Source.load(self.path, lambda s: None), "missing", False)
        self.assertFalse(s.enabled)
        # Les rectangles se recoupent, les disques d'application restent séparés.
        s.candidates = [
            {
                "id": i + 1,
                "x": 90.5 + 92 * i,
                "y": 90.5 + 92 * i,
                "radius": 42,
                "sign": "dark",
                "log_profile": [-0.008] * 15,
            }
            for i in range(2)
        ]
        for ids in ([1], [1, 2], [2], [], [2, 1], []):
            s.select(ids)
            expected = image.copy()
            for i in ids:
                dust.apply(expected, s.candidates[i - 1])
            np.testing.assert_array_equal(s.result, expected)
            scratch = Display(image, expected)
            for view in (False, True):
                before, after, _ = s.display.pixels(view)
                np.testing.assert_array_equal(before, scratch.pixels(view)[0])
                np.testing.assert_array_equal(after, scratch.pixels(view)[1])
        np.testing.assert_array_equal(image, s.source.data)

    def test_manual_half_ring_near_one_edge_replays_and_never_wraps(self):
        y, x = np.mgrid[:500, :500]
        for center in [(250, 490), (250, 10), (10, 250), (490, 250), (10, 10)]:
            cx, cy = center
            r = np.hypot(x - cx, y - cy)
            ring = nd.gaussian_filter(((r > 38) & (r < 100)).astype("f"), 9)
            image = 1 - 0.03 * ring
            fits.writeto(self.path, image, overwrite=True)
            s = Session(Source.load(self.path, lambda _: None))
            self.assertFalse(s.candidates)
            hit = s.measure_marker(cx, cy, 100)
            if center == (10, 10):
                self.assertIsNone(hit)
                self.assertFalse(s.marks)
                continue
            self.assertEqual(hit, 1)
            self.assertTrue(s.candidates[0]["clipped"])
            self.assertEqual(s.candidates[0]["sign"], "dark")
            self.assertLess(np.mean(abs(s.result - 1)), 0.25 * np.mean(abs(image - 1)))
            np.testing.assert_array_equal(s.result[r > 145], image[r > 145])
            self.assertIsNone(s.measure_marker(cx, cy, 100))
            replay = Session(s.source)
            replay.replay_marks(s.marks)
            np.testing.assert_array_equal(s.result, replay.result)
            s.undo_point()
            np.testing.assert_array_equal(s.result, image)
        fits.writeto(self.path, np.exp(0.00005 * x + 0.00004 * y), overwrite=True)
        s = Session(Source.load(self.path, lambda _: None))
        self.assertIsNone(s.measure_marker(250, 490, 100))

    def test_strong_manual_shadow_uses_all_channels_and_replays_legacy_gain(self):
        y, x = np.mgrid[:500, :500]
        r = np.hypot(x - 250, y - 490)
        ring = nd.gaussian_filter(((r > 38) & (r < 100)).astype("f"), 9)
        for depths in ((0.18, 0.16, 0.17), (0.18, 0.16, 0.01)):
            image = np.stack([np.exp(-d * ring) for d in depths])
            fits.writeto(self.path, image, overwrite=True)
            s = Session(Source.load(self.path, lambda _: None))
            self.assertEqual(s.measure_marker(250, 490, 100, name="B"), 1)
            peak = max(map(abs, s.candidates[0]["log_profile"]))
            self.assertLessEqual(peak, 0.18)
            if depths[-1] < 0.05:
                self.assertLessEqual(peak, 0.04)
            else:
                self.assertGreater(peak, 0.12)
                self.assertLess(np.mean(abs(s.result - 1)), 0.3 * np.mean(abs(image - 1)))
            old = Session(s.source)
            old.replay_marks([dict(x=250, y=490, radius=100, status="added", id=1)])
            self.assertLessEqual(max(map(abs, old.candidates[0]["log_profile"])), 0.04)

    def test_recenter_replaces_one_profile_without_stacking_and_can_be_undone(self):
        y, x = np.mgrid[-240:241, -240:241]
        r = np.hypot(y, x)
        ring = nd.gaussian_filter(((r > 30) & (r < 60)).astype("f"), 4.8)
        image = 1 + 0.008 * ring
        fits.writeto(self.path, image)
        source = Source.load(self.path, lambda _: None)
        s = Session(source, "residual", False)
        self.assertEqual(len(s.candidates), 1)
        original = s.candidates[0].copy()
        initial = s.result.copy()
        self.assertFalse(s.recenter(1, 288, 233))
        self.assertEqual(s.candidates, [original])
        self.assertFalse(s.marks)
        np.testing.assert_array_equal(s.result, initial)

        self.assertTrue(s.recenter(1, 238.25, 243.5))
        self.assertEqual(len(s.candidates), 1)
        c = s.candidates[0]
        self.assertEqual((c["x"], c["y"]), (238.25, 243.5))
        for key in ("radius", "id", "sign"):
            self.assertEqual(c[key], original[key])
        self.assertNotEqual(c["log_profile"], original["log_profile"])
        expected = image.copy()
        dust.apply(expected, c)
        np.testing.assert_array_equal(s.result, expected)
        self.assertFalse(np.array_equal(s.result, initial))
        np.testing.assert_array_equal(s.display.after, Display(image, expected).after)
        s.save(self.root / "recentre.fits")
        np.testing.assert_array_equal(fits.getdata(self.root / "recentre.fits"), expected)

        replay = Session(source, "residual", True)
        replay.replay_marks(s.marks)
        np.testing.assert_array_equal(replay.result, expected)
        s.select(set())
        self.assertTrue(s.recenter(1, 242, 238))
        self.assertFalse(s.enabled)
        np.testing.assert_array_equal(s.result, image)
        s.undo_point()
        s.select({1})
        np.testing.assert_array_equal(s.result, expected)
        s.undo_point()
        self.assertEqual(s.candidates, [original])
        np.testing.assert_array_equal(s.result, initial)
        np.testing.assert_array_equal(s.source.data, image)

        # Même sur une couronne nette, refuser un chevauchement ou une inversion du signe.
        s.candidates.append(dict(original, id=2, x=425))
        self.assertFalse(s.recenter(1, 249, 238))
        s.candidates.pop()
        s.candidates[0] = dict(original, sign="dark")
        self.assertFalse(s.recenter(1, 242, 238))
        self.assertFalse(s.marks)

    def test_auto_corrects_both_signs_independently_on_one_image(self):
        y, x = np.mgrid[-220:221, -416:417]
        defect = np.zeros_like(x, dtype=float)
        for center, sign in ((-186, -1), (186, 1)):
            r = np.hypot(x - center, y)
            defect += sign * nd.gaussian_filter(((r > 24) & (r < 60)).astype("f"), 10)
        image = np.exp(x * 0.00004 + y * 0.00002 + 0.09 * defect).astype("f")
        fits.writeto(self.path, image)
        s = Session(Source.load(self.path, lambda _: None))
        ids = {c["sign"]: c["id"] for c in s.candidates}
        self.assertEqual(len(s.candidates), 2)
        self.assertEqual(set(ids), {"dark", "bright"})
        self.assertEqual(dust.analyze(self.path), s.candidates)
        self.assertEqual(dust.analyze(self.path, "residual"), s.candidates)
        self.assertEqual([c["sign"] for c in dust.analyze(self.path, "missing")], ["dark"])
        both = s.result.copy()
        self.assertTrue(np.all(both[x < 0] >= image[x < 0]))
        self.assertTrue(np.all(both[x > 0] <= image[x > 0]))
        self.assertTrue(np.any(both > image) and np.any(both < image))
        for sign, side in (("dark", x < 0), ("bright", x > 0)):
            s.select({ids[sign]})
            np.testing.assert_array_equal(s.result[side], both[side])
            np.testing.assert_array_equal(s.result[~side], image[~side])
        s.select(set())
        np.testing.assert_array_equal(s.result, image)
        s.select(set(ids.values()))
        np.testing.assert_array_equal(s.result, both)
        s.save(self.root / "mixed.fits")
        np.testing.assert_array_equal(fits.getdata(self.root / "mixed.fits"), both)
        guided = []
        dust.assist(
            *s.source.maps,
            *s.weights,
            "auto",
            guided,
            [(230, 220), (602, 220)],
            original=s.source.original,
        )
        self.assertEqual([c["sign"] for c in guided], ["dark", "bright"])


if __name__ == "__main__":
    unittest.main()
