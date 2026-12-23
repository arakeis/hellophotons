"""Contrôles de géométrie à résolution native, sans images privées."""

import unittest

import numpy as np
from scipy.special import ndtr

import dust
import geometry


def field(radius, ratio, sign):
    y, x = np.mgrid[:501, :501]
    x = x - 250.35
    y = y - 249.36
    angle = 0.63
    u = np.cos(angle) * x + np.sin(angle) * y
    v = np.cos(angle) * y - np.sin(angle) * x
    r = np.hypot(u, v / ratio) / radius
    ring = ndtr((1 - r) / 0.11) - ndtr((0.35 - r) / 0.11)
    sky = np.exp(x * 0.00004 + y * 0.00002) + np.exp(-((x - 18) ** 2 + (y - 8) ** 2) / 3)
    return sky * np.exp(sign * 0.018 * ring), sky


class GeometryTests(unittest.TestCase):
    def test_manual_scale_rejects_gradient_and_missing_reference(self):
        y, x = np.mgrid[:600, :600]
        c = dict(id=1, x=130, y=300, radius=170, seed_radius=42,
                 sign="bright", log_profile=[0.02] * 15)
        sky = np.exp(x * 0.0001 + y * 0.0002)
        self.assertIsNone(dust._adjust((sky, None), c, [], locked=True))
        image, _ = field(170, 1, -1)
        self.assertIsNone(dust._adjust((image[100:400, 100:400], None),
                                       dict(c, x=150, y=150), [], locked=True))

    def test_native_edges_and_distinct_sizes_in_one_detection_scale(self):
        for radius, ratio, sign in (
            (37.4, 0.84, -1),
            (46.7, 0.91, -1),
            (46.7, 0.91, 1),
            (79.6, 1, 1),
        ):
            with self.subTest(radius=radius, sign=sign):
                image, sky = field(radius, ratio, sign)
                (c,) = dust.inspect_pixels(image)["candidates"]
                if radius < 50:
                    self.assertEqual(c["seed_radius"], 42)
                self.assertAlmostEqual(c["x"], 250.35, delta=0.2)
                self.assertAlmostEqual(c["y"], 249.36, delta=0.2)
                self.assertAlmostEqual(c["radius"], radius, delta=0.25)
                self.assertAlmostEqual(c["inner_radius"], radius * 0.35, delta=0.25)
                self.assertAlmostEqual(c["axis_ratio"], ratio, delta=0.01)
                if ratio != 1:
                    self.assertAlmostEqual(c["angle"], 0.63, delta=0.02)
                result = image.copy()
                dust.apply(result, c)
                error = np.mean(abs(np.log(result / sky)))
                self.assertLess(error, 0.15 * np.mean(abs(np.log(image / sky))))

    def test_invalid_fits_do_not_replace_the_seed(self):
        image, sky = field(46.7, 0.91, -1)
        (c,) = dust.inspect_pixels(image, model="v3")["candidates"]
        self.assertNotIn("axis_ratio", c)
        self.assertIsNone(geometry.measure((sky, None), c))
        self.assertIsNone(geometry.measure((image, None), dict(c, x=1)))
        self.assertIsNone(dust._adjust((image, None), c, [dict(c, id=2, x=c["x"] + 130)]))
        self.assertNotIn("inner_radius", c)

    def test_bayer_keeps_the_native_coordinates_and_one_gain(self):
        image, _ = field(46.7, 0.91, -1)
        mosaic = image * np.tile([[0.7, 1.0], [1.0, 0.53]], (251, 251))[:-1, :-1]
        (c,) = dust.inspect_pixels(mosaic, pattern="RGGB")["candidates"]
        self.assertAlmostEqual(c["radius"], 46.7, delta=0.5)
        self.assertAlmostEqual(c["x"], 250.35, delta=0.4)
        self.assertAlmostEqual(c["y"], 249.36, delta=0.4)
        plain, corrected = image.copy(), mosaic.copy()
        dust.apply(plain, c)
        dust.apply(corrected, c)
        np.testing.assert_allclose(corrected / mosaic, plain / image, atol=1e-12)
