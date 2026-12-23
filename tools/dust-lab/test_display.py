"""Contrôles Qt hors écran. Nécessite les dépendances de requirements-app.txt."""

import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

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
        self.assertEqual(w.count.text(), "Points · 2")
        self.assertEqual(w.summary.text(), "2 à corriger")
        self.assertEqual(findings_text(2 * w.session.candidates), "2 ombres · 2 halos clairs")
        for i in range(w.zones.count()):
            if "Halo clair" in w.zones.item(i).text():
                w.zones.item(i).setCheckState(Qt.Unchecked)
        self.assertEqual(w.summary.text(), "1 à corriger")
        for _ in range(2):
            w.diffuse.click()
            self.wait_for_analysis()
            self.assertEqual(w.findings.text(), "1 ombre · 1 halo clair")
            self.assertEqual(w.summary.text(), "1 à corriger")
            s = w.session
            self.assertEqual([c["sign"] for c in s.candidates if c["id"] in s.enabled], ["dark"])
            np.testing.assert_array_equal(s.result[:, halo.shape[1] :], halo)
        w.open_path(source.path)
        self.wait_for_analysis()
        self.assertEqual(w.findings.text(), "1 halo clair")
        self.assertEqual(w.count.text(), "Points · 1")
        self.assertEqual(w.summary.text(), "1 à corriger")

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

    def test_markers_are_independent_of_zones_and_survive_a_refusal(self):
        from feedback import selection

        y, x = np.mgrid[:600, :1000]
        r = np.hypot(x - 160, y - 300)
        ring = nd.gaussian_filter(((r > 30) & (r < 90)).astype("f"), 8)
        path = self.root / "missed.fits"
        fits.writeto(path, 1 - 0.02 * ring)
        with patch("dust.detect", return_value=[]):
            s = Session(Source.load(path, lambda _: None))
        w = self.w
        w.loaded(s)
        w.mark_button.click()
        c = w.canvas
        self.app.processEvents()

        def click(x, y):
            QTest.mouseClick(c, Qt.LeftButton, Qt.NoModifier, c.pixel(x, y).toPoint())

        def drag(start, end):
            QTest.mousePress(c, Qt.LeftButton, Qt.NoModifier, start)
            QTest.mouseMove(c, end)
            QTest.mouseRelease(c, Qt.LeftButton, Qt.NoModifier, end)

        click(160, 300)
        a = c.marker
        drag(c.handle().toPoint(), c.pixel(250, 300).toPoint())
        self.assertAlmostEqual(a.radius, 90, delta=2)
        click(600, 300)
        b = c.marker
        self.assertEqual([m.name for m in c.markers], ["A", "B"])
        self.assertEqual(a.radius, b.radius)
        drag(c.pixel(b.x, b.y).toPoint(), c.pixel(615, 300).toPoint())
        self.assertAlmostEqual(b.x, 615, delta=2)
        QTest.keyClick(c, Qt.Key_Return)
        self.assertIn("conservé", w.info.text())
        self.assertEqual(c.markers, [a, b])
        self.assertFalse(s.selection()["marks"])
        self.assertFalse(s.candidates)
        self.assertFalse(w.export.isEnabled())
        np.testing.assert_array_equal(s.result, s.source.data)
        QTest.keyClick(c, Qt.Key_Escape)
        self.assertFalse(w.mark_button.isChecked())
        self.assertIsNone(c.marker)
        click(a.x, a.y)
        self.assertIs(c.marker, a)
        w.guides.click()
        self.assertFalse(w.measure_button.isEnabled())
        w.guides.click()
        QTest.keyClick(c, Qt.Key_Return)
        self.assertEqual(c.markers, [b])
        self.assertEqual(w.zones.count(), 2)
        self.assertIn("A · Ombre", w.zones.item(0).text())
        self.assertIn("B · Repère", w.zones.item(1).text())
        self.assertTrue(w.export.isEnabled())
        self.assertEqual(s.enabled, {1})
        self.assertEqual(s.candidates[0]["sign"], "dark")
        self.assertEqual([t.metadata["decision"] for t in selection(s)], ["created"])
        self.assertEqual(len(s.marks), 1)
        with patch("dust.detect", return_value=[]):
            replay = Session(s.source)
        replay.replay_marks(s.marks)
        np.testing.assert_array_equal(s.result, replay.result)
        w.zones.setCurrentRow(1)
        self.assertIs(c.marker, b)
        self.assertIn("conservé", w.info.text())
        w.remove_button.click()
        self.assertFalse(c.markers)
        self.assertFalse(w.measure_button.isVisible())
        self.assertEqual(w.zones.count(), 1)
        self.assertTrue(w.export.isEnabled())
        w.undo.click()
        np.testing.assert_array_equal(s.result, s.source.data)

    def test_pending_markers_follow_image_and_do_not_duplicate_a_zone(self):
        w, c = self.w, self.w.canvas
        w.point(125, 100)
        self.assertEqual(c.cross, (125, 100))
        w.mark_button.click()
        self.assertEqual((c.marker.x, c.marker.y), (125, 100))
        QTest.keyClick(c, Qt.Key_Backspace)
        self.assertFalse(c.markers)
        w.loaded(Session(self.halo_source()))
        w.focus_zone(1)
        w.mark_button.click()
        QTest.mouseClick(c, Qt.LeftButton, Qt.NoModifier, c.origin().toPoint())
        marker = c.marker
        self.assertIsNotNone(marker)
        w.measure_button.click()
        self.assertIn("Chevauchement avec le point 1", w.info.text())
        self.assertIs(c.marker, marker)
        self.assertEqual(len(w.session.candidates), 1)
        self.assertFalse(w.session.marks)
        w.diffuse.click()
        self.wait_for_analysis()
        self.assertEqual(c.markers, [marker])
        w.focus_zone(1)
        self.assertIsNone(c.marker)
        self.assertFalse(c.marking)
        self.load((320, 320))
        self.assertFalse(c.markers)
        self.assertEqual(w.zones.count(), 0)

    def test_unified_points_keep_their_letters_when_measured_in_reverse(self):
        y, x = np.mgrid[:600, :1000]
        r = np.minimum(np.hypot(x - 250, y - 300), np.hypot(x - 750, y - 300))
        path = self.root / "manual.fits"
        fits.writeto(path, 1 - 0.02 * nd.gaussian_filter(((r > 25) & (r < 60)).astype("f"), 6))
        w = self.w
        with patch("dust.detect", return_value=[]):
            s = Session(Source.load(path, lambda _: None))
        w.loaded(s)
        w.mark_button.click()
        w.add_marker(250, 300)
        w.add_marker(750, 300)
        w.measure_button.click()
        self.assertIn("A · Repère", w.zones.item(0).text())
        self.assertIn("B · Ombre", w.zones.item(1).text())
        w.zones.setCurrentRow(0)
        QTest.keyClick(w.canvas, Qt.Key_Return)
        self.app.processEvents()
        self.assertEqual([c["label"] for c in s.candidates], ["B", "A"])
        self.assertEqual(w.zones.item(0).data(Qt.UserRole), 2)
        self.assertEqual(w.zones.item(1).data(Qt.UserRole), 1)
        w.focus_zone(1)
        self.assertEqual(w.zones.currentRow(), 1)
        first = w.zones.visualItemRect(w.zones.item(0))
        QTest.mouseClick(w.zones.viewport(), Qt.LeftButton, Qt.NoModifier, QPoint(19, first.center().y()))
        self.assertEqual(s.enabled, {1})
        self.assertIn("Manuel · Exclu", w.zones.item(0).text())
        w.zones.setCurrentRow(0)
        QTest.keyClick(w.zones, Qt.Key_Space)
        self.assertEqual(s.enabled, {1, 2})
        self.assertIn("À corriger", w.zones.item(0).text())

    def test_expand_small_halo_to_shadow_across_left_edge(self):
        y, x = np.mgrid[:600, :600]
        r = np.hypot(x - 130, y - 300)
        ring = nd.gaussian_filter(((r > 65) & (r < 170)).astype("f"), 14)
        image = np.exp(0.00002 * x - 0.03 * ring).astype("f")
        path = self.root / "edge.fits"
        fits.writeto(path, image)
        s = Session(Source.load(path, lambda _: None))
        s.select([])
        seed = dict(id=1, x=105, y=300, sign="bright", radius=42, log_profile=[0.01] * 15)
        s.candidates = [seed]
        s.select([1])
        initial = s.result.copy()
        w = self.w
        w.loaded(s)
        w.focus_zone(1)
        canvas = w.canvas
        canvas.zoom(1)
        start = canvas.handle().toPoint()
        end = start + QPoint(128, 0)
        QTest.mousePress(canvas, Qt.LeftButton, Qt.NoModifier, start)
        QTest.mouseMove(canvas, end)
        QTest.mouseRelease(canvas, Qt.LeftButton, Qt.NoModifier, end)
        self.assertAlmostEqual(canvas.pending_radius, 170, delta=1)
        QTest.mouseClick(canvas, Qt.LeftButton, Qt.NoModifier, canvas.pixel(130, 300).toPoint())
        np.testing.assert_array_equal(s.result, initial)
        QTest.keyClick(canvas, Qt.Key_Return)
        adjusted = s.candidates[0]
        self.assertTrue(adjusted["clipped"])
        self.assertEqual(adjusted["sign"], "dark")
        self.assertAlmostEqual(adjusted["radius"], 170, delta=1)
        self.assertGreater(s.result[300, 0], image[300, 0])
        np.testing.assert_array_equal(s.result[:, 400:], image[:, 400:])
        s.select([])
        np.testing.assert_array_equal(s.result, image)
        s.select([1])
        QTest.keySequence(canvas, QKeySequence(QKeySequence.Undo))
        self.assertEqual(s.candidates, [seed])
        np.testing.assert_array_equal(s.result, initial)

    def test_drag_radius_then_cancel_commit_and_restore(self):
        w = self.w
        s = Session(self.halo_source())
        w.loaded(s)
        w.focus_zone(1)
        canvas = w.canvas
        initial = s.result.copy()
        before = s.candidates[0].copy()
        self.assertNotIn("≈", w.zones.item(0).text())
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

    def test_refused_click_can_be_tuned_kept_reopened_and_undone(self):
        w = self.w
        s = w.session
        q = w.correction
        w.point(145, 112)
        q.prepare()
        self.assertEqual(q.method, "manual")
        self.assertFalse(q.details.isVisible())
        self.assertTrue(q.keep.isEnabled())
        self.assertFalse(s.selection()["zones"])
        self.assertFalse(s.selection()["marks"])
        np.testing.assert_array_equal(s.source.data, s.result)
        self.assertTrue(np.any(s.display.before != s.display.after))
        q.fine.click()
        q.bright.click()
        q.sliders["inner"].setValue(170)
        q.sliders["soft"].setValue(55)
        q.sliders["power"].setValue(73)
        q.sliders["radius"].setValue(550)
        q.sliders["radius"].setValue(515)
        q.prepare()
        self.assertEqual(q.controls["power"], 73)
        self.assertEqual(q.controls["sign"], "bright")
        self.assertEqual(q.controls["soft"], 55)
        self.assertEqual(q.base["radius"], 51.5)
        preview = s.display.after.copy()
        q.keep.click()
        self.assertFalse(w.canvas.markers)
        self.assertTrue(w.export.isEnabled())
        np.testing.assert_array_equal(s.display.after, preview)
        self.assertTrue((s.result[:, 112, 183] < s.source.data[:, 112, 183]).all())
        validated = s.result.copy()
        q.sliders["power"].setValue(60)
        q.preview()
        q.sliders["power"].setValue(73)
        q.preview()
        np.testing.assert_array_equal(preview, s.display.after)
        q.sliders["power"].setValue(44)
        q.keep.click()
        self.assertEqual(w.point_label(1), "A")
        replay = Session(s.source)
        replay.replay_marks(s.marks)
        self.assertEqual(replay.selection(), s.selection())
        np.testing.assert_array_equal(replay.result, s.result)
        w.undo.click()
        np.testing.assert_array_equal(s.result, validated)
        w.undo.click()
        np.testing.assert_array_equal(s.result, s.source.data)

    def test_tuning_is_separate_from_display_and_history(self):
        w = self.w
        s = Session(self.halo_source())
        w.loaded(s)
        w.focus_zone(1)
        q = w.correction
        result = s.result.copy()
        initial = s.display.after.copy()
        q.sliders["power"].setValue(45)
        q.preview()
        self.assertFalse(w.export.isEnabled())
        self.assertTrue(np.any(initial != s.display.after))
        np.testing.assert_array_equal(s.result, result)
        q.reset.click()
        self.assertTrue(w.export.isEnabled())
        np.testing.assert_array_equal(initial, s.display.after)
        q.sliders["power"].setValue(60)
        q.preview()
        w.undo.click()
        self.assertFalse(s.marks)
        np.testing.assert_array_equal(initial, s.display.after)
        q.sliders["power"].setValue(45)
        q.keep.click()
        q.reset.click()
        q.keep.click()
        np.testing.assert_array_equal(result, s.result)
        replay = Session(s.source)
        replay.replay_marks(s.marks)
        np.testing.assert_array_equal(result, replay.result)
        w.mark_button.click()
        w.add_marker(239, 239)
        q.prepare()
        self.assertFalse(q.isVisible())
        self.assertIn("Chevauchement", w.info.text())
        np.testing.assert_array_equal(s.display.after, initial)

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
