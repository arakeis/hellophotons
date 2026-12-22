"""Contrôles rapides sans données externes, y compris les refus de correction."""

import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits

import dust
from context_cnn import context, predict


class DustTests(unittest.TestCase):
    def test_outer_reference_rejects_inverse_center(self):
        y, x = np.mgrid[-52:53, -52:53]
        distance = np.hypot(y, x)
        ok = np.ones_like(y, bool)
        slope = x * 0.0004 + y * 0.0001
        for sign in (-1, 1):
            # Même contraste local. Seul le deuxième profil revient au niveau du centre au loin.
            spot = slope + sign * 0.02 * (distance < 10)
            ring = slope - sign * 0.02 * ((distance >= 10) & (distance <= 24))
            c = np.array([[52, 52, 10, sign * 0.02]])
            self.assertTrue(dust.outer_reference(spot, ok, c)[0])
            self.assertFalse(dust.outer_reference(ring, ok, c)[0])
            self.assertFalse(dust.outer_reference(spot, ok & (distance < 26), c)[0])

    def test_seam_and_tilt(self):
        rng = np.random.default_rng(42)
        patches = rng.normal(size=(4, 20, 48)) * 0.004
        signs = [1, 1, -1, -1]
        _, cnn = dust.weights("v2")
        normalized = context(patches, signs)
        tilted = patches + 0.03 * dust.dx - 0.01 * dust.dy + 0.025
        np.testing.assert_allclose(normalized, context(tilted, signs), atol=2e-6)
        # Après estimation de la pente, 4 colonnes donnent un pas entier du CNN.
        scores = predict(normalized, cnn)
        rotated = np.roll(normalized, 4, axis=-1)
        np.testing.assert_allclose(scores, predict(rotated, cnn), atol=2e-6)
        # La médiane calculée sur les axes est équivariante au demi-tour.
        opposite = np.roll(tilted, 24, axis=-1)
        np.testing.assert_allclose(scores, predict(context(opposite, signs), cnn), atol=2e-6)

    def test_achromatic_ring_and_stable_color_shift(self):
        y, x = np.mgrid[-51:52, -51:52]
        radius = np.hypot(y, x)
        annulus = ((radius < 15) & (radius > 6)).astype(float)
        for sign in (-1, 1):
            c = np.array([[51, 51, 15, sign * 0.003]])
            z = annulus * sign * 0.004
            rgb = np.stack([z + x * 0.0004, z, z - y * 0.0003])
            self.assertTrue(dust.consistent_color(rgb, c)[0])
            self.assertTrue(dust.consistent_color(rgb[:1], c)[0])
            rgb[0] += annulus * 0.002
            self.assertFalse(dust.consistent_color(rgb, c)[0])
            self.assertTrue(dust.continuous_ring(z + x * 0.0004, c)[0])
            self.assertFalse(dust.continuous_ring(z * (x < 0), c)[0])

    def test_weak_ring_on_a_gradient(self):
        y, x = np.mgrid[-70:71, -70:71]
        radius = np.hypot(y, x)
        ring = dust.nd.gaussian_filter(((radius < 14) & (radius > 7)).astype(float), 1.3)
        w, cnn = dust.weights("v3")
        valid = np.ones_like(x, dtype=bool)
        for sign in (-1, 1):
            z = sign * 0.003 * ring + x * 0.00001
            out, _ = dust.filter_candidates(z, valid, z[None], w, cnn=cnn, refine=True)
            self.assertEqual(len(out), 1)
            self.assertEqual(np.sign(out[0, 3]), sign)
            self.assertLess(np.hypot(*(out[0, :2] - 70)), 3)
            if sign > 0:
                out, _ = dust.filter_candidates(z, valid, z[None], w, False, cnn, True)
                self.assertEqual(len(out), 0)

    def test_diffuse_requires_explicit_request(self):
        y, x = np.mgrid[-80:81, -80:81]
        spot = dust.nd.gaussian_filter((np.hypot(y, x) < 20).astype(float), 7)
        w, cnn = dust.weights("v3")
        valid = np.ones_like(x, dtype=bool)
        for sign in (-1, 1):
            z = sign * 0.005 * spot
            plain, _ = dust.filter_candidates(z, valid, z[None], w, cnn=cnn, refine=True)
            out, _ = dust.filter_candidates(
                z, valid, z[None], w, cnn=cnn, refine=True, diffuse=True
            )
            self.assertEqual(len(plain), 0)
            self.assertEqual(len(out), 1)
            self.assertEqual(np.sign(out[0, 3]), sign)
        with self.assertRaises(ValueError):
            dust.filter_candidates(z, valid, z[None], w, cnn=cnn, diffuse=True)

    def test_guided_click_refines_center_without_duplicates(self):
        y, x = np.mgrid[-75:76, -75:76]
        r = np.hypot(y, x)
        w, cnn = dust.weights("v3")
        valid = np.ones_like(x, dtype=bool)
        for sign in (-1, 1):
            z = sign * 0.008 * dust.nd.gaussian_filter(((r > 5) & (r < 10)).astype(float), 0.8)
            cs = []
            clicks = [(463, 442), (457, 448), (12, 12)]
            marks = dust.assist(z, valid, z[None], w, cnn, "residual", cs, clicks)
            self.assertEqual([m["status"] for m in marks], ["added", "matched", "unconfirmed"])
            self.assertEqual([m["id"] for m in marks], [1, 1, None])
            self.assertEqual(len(cs), 1)
            self.assertLess(np.hypot(cs[0]["x"] - 452.5, cs[0]["y"] - 452.5), 12)
            self.assertEqual(cs[0]["sign"], "dark" if sign < 0 else "bright")
        empty = []
        dust.assist(z, valid, z[None], w, cnn, "missing", empty, [(463, 442)])
        self.assertFalse(empty)

    def test_click_on_uniform_sky_and_invalid_coordinates(self):
        with TemporaryDirectory() as folder:
            f = Path(folder) / "sky.fits"
            fits.writeto(f, np.ones((480, 480), dtype="f"))
            result = dust.inspect_image(f, "missing", points=[(242, 236)])
            self.assertFalse(result["candidates"])
            self.assertEqual(result["points"][0]["status"], "unconfirmed")
            for point in [(480, 0), (-1, 240), (np.nan, 1)]:
                with self.assertRaises(ValueError):
                    dust.inspect_image(f, "missing", points=[point])
            with self.assertRaises(ValueError):
                dust.inspect_image(f, "missing", "v2", points=[(240, 240)])

    def test_no_proposals_on_uniform_field(self):
        with TemporaryDirectory() as folder:
            f = Path(folder) / "uniform.fits"
            fits.writeto(f, np.ones((420, 420), dtype="f"))
            for model in ["v1", "v2", "v3"]:
                self.assertEqual(dust.analyze(f, "residual", model), [])
        self.assertNotIn("torch", sys.modules)

    def test_one_gain_for_all_channels_and_untouched_border(self):
        src = np.broadcast_to(
            np.array([1.0, 2.0, 4.0], dtype="f")[:, None, None], (3, 180, 180)
        ).copy()
        src[:, 89, 89] = np.nan
        for sign in [-1, 1]:
            data = src.copy()
            dust.apply(data, {"x": 90, "y": 90, "radius": 30, "log_profile": [sign * 0.02] * 15})
            y, x = np.mgrid[-90:90, -90:90]
            outer = np.hypot(x, y) >= 45
            np.testing.assert_array_equal(src[:, outer], data[:, outer])
            np.testing.assert_array_equal(data[0] * 2, data[1])
            np.testing.assert_array_equal(data[0] * 4, data[2])
            self.assertTrue(np.all(np.isnan(data[:, 89, 89])))
            self.assertLess(float((data[0, 90, 90] - 1) * sign), 0)


if __name__ == "__main__":
    unittest.main()
