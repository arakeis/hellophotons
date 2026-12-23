"""Contrat de la fenêtre intégrée. Aucun fichier privé n'est nécessaire."""

import json
import tempfile
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from editor import load_project
from session import Session


class EditorTests(unittest.TestCase):
    def test_return_and_reopen_exact_selection(self):
        y, x = np.mgrid[-220:221, -416:417]
        sky = np.exp(x * 0.00004 + y * 0.00002)
        for pos, sign in [(-186, -1), (186, 1)]:
            r = np.hypot(x - pos, y)
            sky *= np.exp(sign * 0.09 * nd.gaussian_filter(((r > 24) & (r < 60)).astype("f"), 10))
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            image = folder / "image.fits"
            fits.writeto(image, sky.astype("f"))
            request = folder / "input.json"
            request.write_text(json.dumps({"name": "Projet.xisf", "notifyApplied": True}))
            session, notify = load_project(folder, lambda _: None)
            self.assertTrue(notify)
            self.assertEqual(session.source.path.name, "Projet.xisf")
            self.assertEqual({c["sign"] for c in session.candidates}, {"dark", "bright"})
            item = session.candidates[0]
            self.assertTrue(session.recenter(1, item["x"] + 1, item["y"] + 1))
            moved = session.candidates[0]
            self.assertTrue(session.recenter(1, moved["x"], moved["y"], radius=57.6))
            self.assertEqual(session.candidates[0]["radius"], 57.6)
            session.select([1])
            selection = session.selection()
            self.assertEqual(len(selection["zones"]), 1)
            self.assertEqual(selection["channels"], 1)
            request.write_text(json.dumps({"name": "Projet.xisf", "previous": selection}))
            restored, notify = load_project(folder, lambda _: None)
            self.assertFalse(notify)
            self.assertEqual(restored.selection(), selection)
            np.testing.assert_array_equal(restored.result, session.result)
            np.testing.assert_array_equal(fits.getdata(image), sky.astype("f"))

            # Recette V3 antérieure au champ detector, avec centre déplacé.
            legacy = Session(session.source, model="v3")
            item = legacy.candidates[0]
            self.assertTrue(legacy.recenter(1, item["x"] + 1, item["y"] + 1))
            old = legacy.selection()
            self.assertEqual(old["version"], 1)
            old.pop("detector")
            request.write_text(json.dumps({"name": "Ancien", "previous": old}))
            reopened, _ = load_project(folder, lambda _: None)
            np.testing.assert_array_equal(reopened.result, legacy.result)
            self.assertEqual(reopened.candidates, legacy.candidates)
