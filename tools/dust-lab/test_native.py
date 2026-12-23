"""Contrat de la bibliothèque Rust livrée avec les deux versions de ByeByeDonut."""

import math
import unittest
from unittest.mock import patch

import numpy as np

import dust_native

ZONE = {"x": 90, "y": 90, "radius": 40, "sign": "dark", "log_profile": [-0.02] * 15}


class NativeTests(unittest.TestCase):
    def test_strided_big_endian_and_sub_float32_signal(self):
        for dtype in (">f8", "<f8", ">f4", "<f4"):
            with self.subTest(dtype=dtype):
                image = np.full((3, 184, 368), 1.0, dtype=dtype)
                view = image[:, ::-1, ::2]
                view[0, 90, 90] += 2**-38
                view[1, 90, 90] = np.inf
                view[2, 90, 90] = np.nan
                dust_native.apply(view, ZONE)
                expected = (1 + 2**-38) * math.exp(0.02)
                self.assertAlmostEqual(view[0, 90, 90], expected, delta=2 * np.finfo(dtype).eps)
                self.assertTrue(np.isposinf(view[1, 90, 90]))
                self.assertTrue(np.isnan(view[2, 90, 90]))
                np.testing.assert_array_equal(image[:, :, 1::2], 1)
                np.testing.assert_array_equal(view[:, :30], 1)

    def test_directional_and_paired_profiles(self):
        plane = np.ones((1, 184, 184), dtype="f")
        profile = [[v] * 20 for v in (0.08, 0.02, 0, 0, 0)]
        dust_native.apply(plane, dict(ZONE, log_harmonics=profile))
        for x, level in [(50, 0.06), (90, 0.08), (130, 0.10)]:
            self.assertEqual(plane[0, 90, x], np.float32(math.exp(level)))
        plane.fill(1)
        pair = dict(ZONE, axis_ratio=1, angle=0, inner_radius=12, halo_offset=[20, 0])
        dust_native.apply(plane, pair)
        for x, level in [(40, 0.02), (90, 0), (160, -0.02)]:
            self.assertEqual(plane[0, 90, x], np.float32(math.exp(level)))

    def test_bad_recipe_or_buffer_cannot_change_pixels(self):
        for image, zone in (
            (np.ones((200, 200)), dict(ZONE, x=1)),
            (np.ones((200, 200)), dict(ZONE, log_profile=[-1] * 15)),
            (np.ones((200, 200)), dict(ZONE, log_profile=[-0.01] * 14)),
            (np.ones((200, 200), dtype="u2"), ZONE),
            (np.ones((2, 200, 200)), ZONE),
            (np.broadcast_to(1.0, (200, 200)), ZONE),
        ):
            with self.assertRaises(ValueError):
                dust_native.apply(image, zone)
            np.testing.assert_array_equal(image, 1)

    def test_missing_engine_is_explicit(self):
        dust_native.engine.cache_clear()
        with (
            patch("dust_native.ctypes.CDLL", side_effect=OSError),
            self.assertRaisesRegex(OSError, "moteur de correction"),
        ):
            dust_native.apply(np.ones((200, 200)), ZONE)
