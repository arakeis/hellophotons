"""Contrôles Qt hors écran. Nécessite les dépendances de requirements-app.txt."""

import os
import tempfile
import time
import unittest
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from image_io import read_image
from session import Session, Source

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6.QtCore import QPoint, Qt
from PySide6.QtGui import QKeySequence
from PySide6.QtTest import QTest

from desktop import Application, Window, findings_text


class DisplayTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = Application.instance() or Application([])
        cls.app.setStyle("Fusion")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.w = Window()
        self.addCleanup(self.w.close)
        self.w.resize(876, 590)
        self.w.show()
        self.load((3, 240, 320))

    def load(self, shape):
        path = self.root / "source.fits"
        fits.writeto(path, np.full(shape, 0.12, dtype="f"), overwrite=True)
        s = Session(Source.load(path, lambda _: None))
        self.w.loaded(s)
        self.app.processEvents()
        self.w.canvas.zoom(1)
        return s

    def test_comparison_and_brightness(self):
        w = self.w
        # Deux couleurs connues de part et d’autre de la séparation.
        d = w.session.display
        d.before[:] = [40, 80, 120]
        d.after[:] = [180, 90, 45]
        w.compare.click()

        def samples():
            image = w.canvas.grab().toImage()
            return np.array(
                [
                    image.pixelColor(image.width() // 2 + dx, image.height() // 2).getRgb()[:3]
                    for dx in (-70, 70)
                ]
            )

        for view in (w.color, w.mono, w.background):
            view.click()
            normal = samples()
            if view is w.color:
                np.testing.assert_array_equal(normal, [[40, 80, 120], [180, 90, 45]])
            else:
                self.assertTrue((normal[:, 0:1] == normal).all())
            for value in (40, 160):
                w.brightness.setValue(value)
                np.testing.assert_allclose(samples(), np.clip(normal * value / 100, 0, 255), atol=2)
                self.assertEqual(w.level.text(), f"{value} %")
            w.level.click()
            self.assertEqual(w.brightness.value(), 100)
            np.testing.assert_array_equal(samples(), normal)

    def test_shortcuts_and_mono_source(self):
        w = self.w
        for key, view in [
            (Qt.Key_N, w.mono),
            (Qt.Key_B, w.background),
            (Qt.Key_B, w.mono),
            (Qt.Key_N, w.color),
        ]:
            QTest.keyClick(w.canvas, key)
            self.assertTrue(view.isChecked())
        w.brightness.setValue(68)
        self.load((240, 320))
        self.assertEqual(w.brightness.value(), 100)
        self.assertFalse(w.color.isEnabled())
        self.assertTrue(w.mono.isChecked())
        self.assertEqual(w.canvas.view, "mono")

    def halo_source(self):
        y, x = np.mgrid[-240:241, -240:241]
        r = np.hypot(y, x)
        ring = nd.gaussian_filter(((r > 30) & (r < 60)).astype("f"), 4.8)
        path = self.root / "halo.fits"
        fits.writeto(path, 1 + 0.008 * ring)
        return Source.load(path, lambda _: None)

    def test_auto_on_open_counts_detections_separately_from_selections(self):
        w = self.w
        source = self.halo_source()
        halo = source.data
        path = self.root / "ensemble.fits"
        fits.writeto(path, np.hstack((2 - halo, halo)))
        w.open_path(path)
        self.wait_for_analysis()
        self.assertEqual(w.session.mode, "auto")
        self.assertFalse(w.diffuse.isChecked())
        self.assertEqual(w.findings.text(), "1 ombre · 1 halo clair")
        self.assertEqual(w.count.text(), "Zones · 2 / 2")
        self.assertEqual(findings_text(2 * w.session.candidates), "2 ombres · 2 halos clairs")
        for i in range(w.zones.count()):
            if "Halo clair" in w.zones.item(i).text():
                w.zones.item(i).setCheckState(Qt.Unchecked)
        self.assertEqual(w.count.text(), "Zones · 1 / 2")
        for _ in range(2):
            w.diffuse.click()
            self.wait_for_analysis()
            self.assertEqual(w.findings.text(), "1 ombre · 1 halo clair")
            self.assertEqual(w.count.text(), "Zones · 1 / 2")
            s = w.session
            self.assertEqual([c["sign"] for c in s.candidates if c["id"] in s.enabled], ["dark"])
            np.testing.assert_array_equal(s.result[:, halo.shape[1] :], halo)
        w.open_path(source.path)
        self.wait_for_analysis()
        self.assertEqual(w.findings.text(), "1 halo clair")
        self.assertEqual(w.count.text(), "Zones · 1 / 1")

    def test_diffuse_retries_only_the_cross_still_in_place(self):
        y, x = np.mgrid[:1080, :1080]
        disc = np.hypot(y - 350.5, x - 530.5) < 156
        path = self.root / "diffuse.fits"
        fits.writeto(path, 1 + 0.007 * nd.gaussian_filter(disc.astype("f"), 31.2))
        w = self.w
        w.open_path(path)
        self.wait_for_analysis()
        for move in (False, True):
            self.assertEqual(w.findings.text(), "Aucune zone confirmée")
            w.point(533, 338)
            self.assertIn("Inclure les taches diffuses", w.info.text())
            self.assertFalse(w.export.isEnabled())
            if move:
                QTest.keyClick(w.canvas, Qt.Key_Right)
            w.diffuse.click()
            self.wait_for_analysis()
            self.assertEqual(w.session.enabled, set() if move else {1})
            if not move:
                self.assertEqual(w.findings.text(), "1 halo clair")
                self.assertTrue(w.export.isEnabled())
                w.undo.click()
                self.assertEqual(w.findings.text(), "Aucune zone confirmée")
            w.diffuse.click()
            self.wait_for_analysis()

    def wait_for_analysis(self):
        # Laisser le thread Python de calcul progresser entre deux tours Qt.
        deadline = time.monotonic() + 5
        while self.w.worker and time.monotonic() < deadline:
            time.sleep(0.01)
            self.app.processEvents()
        self.assertIsNone(self.w.worker, "Analyse bloquée")

    def test_recenter_with_comparison_keeps_zoom_and_supports_escape_and_undo(self):
        w = self.w
        s = Session(self.halo_source(), "residual", False)
        w.loaded(s)
        canvas = w.canvas
        initial = s.result.copy()
        original = s.candidates[0].copy()

        def click(x, y):
            QTest.mouseClick(canvas, Qt.LeftButton, Qt.NoModifier, canvas.pixel(x, y).toPoint())

        click(242, 239)
        self.assertEqual(canvas.active, 1)
        self.assertIsNone(canvas.adjusting)
        w.compare.click()
        center = canvas.origin().toPoint()
        end = center - QPoint(80, 0)
        QTest.mousePress(canvas, Qt.LeftButton, Qt.NoModifier, center)
        QTest.mouseMove(canvas, end)
        QTest.mouseRelease(canvas, Qt.LeftButton, Qt.NoModifier, end)
        self.assertLess(canvas.split, 0.5)
        self.assertIsNone(canvas.adjusting)
        framing = canvas.center, canvas.scale, canvas.split
        click(239, 240)
        self.assertEqual(canvas.adjusting, 1)
        self.assertFalse(w.export.isEnabled())
        self.assertIn("Entrée", w.info.text())
        QTest.keyClick(canvas, Qt.Key_Escape)
        self.assertIsNone(canvas.adjusting)
        self.assertTrue(w.export.isEnabled())
        self.assertFalse(s.marks)
        click(288, 233)
        QTest.keyClick(canvas, Qt.Key_Return)
        self.assertIn("non confirmé", w.info.text())
        self.assertFalse(s.marks)
        np.testing.assert_array_equal(s.result, initial)
        click(239, 240)
        x, y = canvas.cross
        QTest.keyClick(canvas, Qt.Key_Right)
        QTest.keyClick(canvas, Qt.Key_Return)
        self.assertEqual((s.candidates[0]["x"], s.candidates[0]["y"]), (x + 1, y))
        self.assertEqual((canvas.center, canvas.scale, canvas.split), framing)
        self.assertEqual(w.zones.count(), 1)
        self.assertTrue(w.export.isEnabled())
        QTest.keySequence(canvas, QKeySequence(QKeySequence.Undo))
        self.assertEqual(s.candidates, [original])
        np.testing.assert_array_equal(s.result, initial)

    def test_drag_radius_then_cancel_commit_and_restore(self):
        w = self.w
        s = Session(self.halo_source())
        w.loaded(s)
        w.focus_zone(1)
        canvas = w.canvas
        initial = s.result.copy()
        before = s.candidates[0].copy()
        self.assertIn("R ext.", w.zones.item(0).text())
        self.assertIn("Épaisseur", w.dimensions.text())
        w.compare.click()
        canvas.split = canvas.handle().x() / canvas.width()
        position = canvas.split

        def drag():
            start = canvas.handle().toPoint()
            end = start - QPoint(9, 0)
            QTest.mousePress(canvas, Qt.LeftButton, Qt.NoModifier, start)
            QTest.mouseMove(canvas, end)
            QTest.mouseRelease(canvas, Qt.LeftButton, Qt.NoModifier, end)
            self.assertEqual(canvas.split, position)
            self.assertLess(canvas.pending_radius, before["radius"])
            self.assertFalse(w.export.isEnabled())
            np.testing.assert_array_equal(s.result, initial)

        drag()
        QTest.keyClick(canvas, Qt.Key_Escape)
        self.assertIsNone(canvas.pending_radius)
        self.assertFalse(s.marks)
        drag()
        radius = canvas.pending_radius
        QTest.keyClick(canvas, Qt.Key_Return)
        self.assertEqual(s.candidates[0]["radius"], radius)
        self.assertTrue(w.export.isEnabled())
        self.assertEqual(s.marks[-1]["status"], "resized")
        self.assertFalse(np.array_equal(initial, s.result))
        for key in ("x", "y", "sign", "id"):
            self.assertEqual(before[key], s.candidates[0][key])
        self.assertFalse(s.recenter(1, before["x"], before["y"], radius=1000))
        QTest.keySequence(canvas, QKeySequence(QKeySequence.Undo))
        np.testing.assert_array_equal(s.result, initial)
        self.assertEqual(s.candidates, [before])

    def test_export_is_independent_of_display(self):
        w = self.w
        s = w.session
        s.candidates.append(
            {"id": 1, "x": 123, "y": 115, "radius": 32, "sign": "dark", "log_profile": [-0.01] * 15}
        )
        s.select([1])
        expected = s.result.copy()
        for view, value, ext in [(w.mono, 160, "fits"), (w.background, 40, "xisf")]:
            view.click()
            w.brightness.setValue(value)
            w.compare.click()
            w.canvas.grab()
            path = self.root / ("out." + ext)
            s.save(path)
            np.testing.assert_array_equal(read_image(path)[0], expected)
            np.testing.assert_array_equal(s.result, expected)
