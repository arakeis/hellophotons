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
        halo, edge = dust.assist(
            z, valid, z[None], w, cnn, "missing", empty, [(463, 442), (12, 12)]
        )
        self.assertFalse(empty)
        self.assertEqual(halo["reason"], "bright")
        self.assertEqual(halo["status"], "unconfirmed")
        self.assertIsNone(halo["id"])
        self.assertNotIn("reason", edge)

    def test_guided_diffuse_near_edge_requires_opt_in_and_sky(self):
        y, x = np.mgrid[:180, :180]
        r = np.hypot(y - 58, x - 88)
        slope = (x * 0.00003 + y * 0.00001).astype("f")
        disc = dust.nd.gaussian_filter((r < 26).astype("f"), 5.2) * 0.007
        valid = np.ones_like(x, bool)
        w, cnn = dust.weights("v3")
        click = (533, 338)
        for sign, mode in [(-1, "missing"), (1, "residual")]:
            z = slope + sign * disc
            cs = []
            args = z, valid, z[None], w, cnn
            dust.assist(*args, mode, cs, [click])
            self.assertFalse(cs)
            if sign > 0:
                halo = dust.assist(*args, "missing", cs, [click], diffuse=True)[0]
                self.assertEqual(halo["reason"], "bright")
                self.assertFalse(cs)
            marks = dust.assist(*args, mode, cs, [click, click], diffuse=True)
            self.assertEqual([m["status"] for m in marks], ["added", "matched"])
            self.assertEqual(cs[0]["guided"], "diffuse")
            self.assertLessEqual(np.hypot(cs[0]["x"] - click[0], cs[0]["y"] - click[1]), 30)
            self.assertEqual(cs[0]["radius"], 156)
            c = np.array([[88, 58, 26, sign * 0.007]])
            self.assertFalse(dust.outer_reference(z, valid, c)[0])
            self.assertTrue(dust.outer_reference(z, valid, c, near_edge=True)[0])
            self.assertFalse(dust.outer_reference(z, r < 73, c, near_edge=True)[0])

    def test_guided_diffuse_rejects_colored_objects_and_filaments(self):
        y, x = np.mgrid[:180, :180]
        r = np.hypot(y - 58, x - 88)
        disc = dust.nd.gaussian_filter((r < 26).astype("f"), 5.2) * 0.007
        valid = np.ones_like(x, bool)
        slope = (x * 0.00003 + y * 0.00001).astype("f")
        z = slope - disc
        stripe = slope - dust.nd.gaussian_filter((abs(x - 88) < 18).astype("f"), 5) * 0.007
        w, cnn = dust.weights("v3")
        for field, rgb in [
            (z, np.stack([slope, z, z])),
            (z, np.stack([slope + disc, z, z])),
            (stripe, stripe[None]),
        ]:
            candidates = []
            result = dust.assist(
                field, valid, rgb, w, cnn, "residual", candidates, [(533, 338)], diffuse=True
            )
            self.assertEqual(result[0]["status"], "unconfirmed")
            self.assertFalse(candidates)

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
            dust.apply(data, {
                "x": 90, "y": 90, "radius": 30, "sign": "dark" if sign < 0 else "bright",
                "log_profile": [sign * 0.02] * 15,
            })
            y, x = np.mgrid[-90:90, -90:90]
            outer = np.hypot(x, y) >= 45
            np.testing.assert_array_equal(src[:, outer], data[:, outer])
            np.testing.assert_array_equal(data[0] * 2, data[1])
            np.testing.assert_array_equal(data[0] * 4, data[2])
            self.assertTrue(np.all(np.isnan(data[:, 89, 89])))
            self.assertLess(float((data[0, 90, 90] - 1) * sign), 0)

    def test_strong_rings_on_gradient_restore_known_sky_and_stars(self):
        y, x = np.mgrid[-300:301, -300:301]
        radius = np.hypot(y, x) / 60
        angle = np.arctan2(y, x)
        ring = dust.nd.gaussian_filter(((radius < 1) & (radius > 0.38)).astype(float), 11.4)
        ring *= 1 + 0.1 * np.cos(angle) + 0.11 * np.sin(2 * angle)
        sky = np.exp(x * 0.00026 - y * 0.00034)
        for sx, sy, height in [(23, -10, 0.2), (-95, 8, 0.95), (101, -45, 1.3)]:
            sky += height * np.exp(-((x - sx) ** 2 + (y - sy) ** 2) / 5.5)
        reference = np.stack((sky * 0.72, sky, sky * 0.68))
        for model in ("v3", "v4"):
            for sign in (-1, 1):
                image = reference * np.exp(sign * 0.1 * ring)
                report = dust.inspect_pixels(image, "residual", model, False, [])
                (zone,) = report["candidates"]
                self.assertIn("log_harmonics", zone)
                result = image.copy()
                dust.apply(result, zone)
                error = np.log(result / reference)
                self.assertLess(np.mean(abs(error[:, radius < 1.6])), 0.004)
                self.assertGreater((sign * error).min(), -0.01)
                self.assertLess(abs(error[:, 290, 323]).max(), 0.01)
                ratios = result / image
                self.assertLess(np.ptp(ratios, axis=0).max(), 1e-12)
                self.assertLessEqual(np.max(abs(np.log(ratios))), 0.120001)
                outside = (
                    np.hypot(x + 300 - zone["x"], y + 300 - zone["y"]) >= 1.95 * zone["radius"]
                )
                np.testing.assert_array_equal(result[:, outside], image[:, outside])

    def test_extended_profile_requires_room_and_an_annular_signal(self):
        y, x = np.mgrid[-300:301, -300:301]
        r = np.hypot(y, x)
        ring = dust.nd.gaussian_filter(((r < 60) & (r > 25)).astype(float), 9)
        strong = np.exp(0.10 * ring)
        weak = np.exp(0.01 * ring)
        (small,) = dust.inspect_pixels(weak, "residual", "v3", False, [])["candidates"]
        self.assertNotIn("log_harmonics", small)
        z, valid, rgb = dust.prepare(strong)
        (zone,) = dust.detect((z, valid, rgb), "residual", original=(strong, None))
        self.assertIn("log_harmonics", zone)
        base = {k: v for k, v in zone.items() if k != "log_harmonics"}
        neighbor = dict(base, id=2, x=zone["x"] + 3.2 * zone["radius"])
        self.assertFalse(dust._overlaps(base, [neighbor]))
        self.assertTrue(dust._overlaps(zone, [neighbor]))
        dust._strong_ring((strong, None), z, rgb, base, [base, neighbor])
        self.assertNotIn("log_harmonics", base)
        # Le ciel extérieur ne confirme pas le profil fourni par le détecteur.
        bad_sky = strong.copy()
        bad_sky[r > 1.6 * zone["radius"]] = np.nan
        dust._strong_ring((bad_sky, None), z, rgb, base, [])
        self.assertNotIn("log_harmonics", base)


if __name__ == "__main__":
    unittest.main()
