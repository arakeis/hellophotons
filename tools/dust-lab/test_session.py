"""Contrôles du moteur de l'application, sans fenêtre et sans données privées."""

import tempfile
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits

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
            fits.Header({"BAYERPAT": "RGGB"}),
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


if __name__ == "__main__":
    unittest.main()
