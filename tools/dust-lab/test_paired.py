"""Deux anneaux superposés, sans utiliser le champ qui a motivé la détection."""

import json
import unittest
from pathlib import Path

import numpy as np
from scipy import ndimage as nd

import dust
from session import Session, Source


def pair(radius, dx, dy):
    y, x = np.ogrid[:240, :260]

    def ring(x0, y0):
        d = np.hypot(x - x0, y - y0)
        mask = (d < radius) & (d > 0.34 * radius)
        return nd.gaussian_filter(mask.astype(float), 0.11 * radius)

    shadow = -0.019 * ring(125, 115)
    return shadow, 0.019 * ring(125 + dx, 115 + dy), 0.00005 * x - 0.00004 * y


def maps(z):
    return z, np.ones_like(z, bool), z[None]


class PairTests(unittest.TestCase):
    def test_shifted_flat_on_sloping_sky(self):
        for r, dx, dy in [(28, 15, -12), (36, -20, 17), (44, 5, 30)]:
            with self.subTest(radius=r):
                shadow, halo, sky = pair(r, dx, dy)
                zones = dust.detect(maps(sky + shadow + halo))
                self.assertEqual(len(zones), 1)
                zone = zones[0]
                self.assertAlmostEqual(zone["radius"], r * dust.STEP, delta=6)
                np.testing.assert_allclose(
                    zone["halo_offset"], np.array([dx, dy]) * dust.STEP, atol=6
                )
                self.assertAlmostEqual(zone["x"], 125 * dust.STEP + 2.5, delta=5)
                self.assertAlmostEqual(zone["y"], 115 * dust.STEP + 2.5, delta=5)

    def test_reject_incomplete_or_inconsistent_pairs(self):
        dark, light, sky = pair(30, 20, -12)
        z = sky + dark + light
        _, valid, _ = maps(z)
        rgb = np.stack([sky, z, z])
        cases = [
            maps(sky),
            maps(sky + dark),
            maps(sky + light),
            (z, valid, rgb),
            maps(z[:, 98:]),
        ]
        for data in cases:
            self.assertFalse(any("halo_offset" in c for c in dust.detect(data)))
        for kwargs in ({"mode": "missing"}, {"model": "v3"}):
            self.assertFalse(any("halo_offset" in c for c in dust.detect(maps(z), **kwargs)))

    def test_correction_selection_and_undo(self):
        dark, light, _sky = pair(28, 15, -12)
        signal = dark + light
        levels = np.exp(signal).repeat(6, axis=0).repeat(6, axis=1).astype("f")
        rgb = np.stack([levels, levels * 2, levels * 3])
        session = Session(Source(Path("test.fit"), rgb, None, dust.prepare(rgb)))
        recipe = json.loads(json.dumps(session.selection(), allow_nan=False))
        self.assertEqual(recipe["version"], 3)
        (zone,) = recipe["zones"]
        initial = session.result.copy()
        self.assertLess(np.abs(initial[0] - 1).mean(), 0.3 * np.abs(levels - 1).mean())
        np.testing.assert_allclose(initial[2], initial[0] * 3, rtol=2e-7)
        self.assertTrue(session.recenter(1, zone["x"] + 1, zone["y"], radius=zone["radius"] + 1))
        self.assertEqual(session.candidates[0]["halo_offset"], zone["halo_offset"])
        session.undo_point()
        np.testing.assert_array_equal(initial, session.result)
        session.select([])
        np.testing.assert_array_equal(rgb, session.result)
        self.assertEqual(session.selection()["version"], 2)
        session.select([1])
        np.testing.assert_array_equal(initial, session.result)
