"""L'éditeur ne propose le partage qu'une fois l'opération confirmée."""

import json
import os
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import numpy as np
from astropy.io import fits

from desktop import Application, Window
from feedback import Destination, UploadReplayMismatch
from dust_messages import message
from feedback_dialog import ShareDialog
from feedback_format import ROUTE, ReplayMismatch
from session import Session, Source
from test_feedback import TOKEN, ring

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6.QtCore import Qt
from PySide6.QtTest import QSignalSpy, QTest
from PySide6.QtWidgets import QLabel


class SharingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = Application.instance() or Application([])
        cls.app.setStyle("Fusion")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.config = self.root / "feedback.json"
        config = patch.dict(os.environ, {"BBD_FEEDBACK_CONFIG": str(self.config)})
        config.start()
        self.addCleanup(config.stop)
        self.config.write_text(
            json.dumps({"url": "https://example.org" + ROUTE, "token": TOKEN})
        )
        send = patch.object(Destination, "send")
        self.sent = send.start()
        self.addCleanup(send.stop)
        self.modal = Mock(return_value=0)
        dialog = patch.object(ShareDialog, "exec", lambda view: self.modal(view))
        dialog.start()
        self.addCleanup(dialog.stop)
        source = self.root / "source.fits"
        fits.writeto(source, np.hstack((ring(), 2 - ring())))
        self.session = Session(Source.load(source, lambda _: None))
        self.session.select({1})

    def window(self, project=None):
        w = Window(project)
        self.addCleanup(w.close)
        w.loaded(self.session)
        w.show()
        self.events = QSignalSpy(w.validated)
        return w

    def wait(self, w):
        deadline = time.monotonic() + 5
        while w.worker and time.monotonic() < deadline:
            self.app.processEvents()
            time.sleep(0.01)
        self.assertIsNone(w.worker)

    def test_project_receipt_required(self):
        w = self.window(self.root)
        w.notify_applied = True
        w.choose_output()
        self.assertTrue((self.root / "wait-for-apply").is_file())
        data = json.loads((self.root / "selection.json").read_text())
        self.assertEqual(len(data["zones"]), 1)
        self.assertNotIn("items", data)
        self.assertNotIn(TOKEN, str(data))
        QTest.qWait(150)
        self.assertEqual(self.events.count(), 0)
        self.modal.assert_not_called()
        regions = json.loads((self.root / "wait-for-apply").read_text())
        self.assertEqual(len(regions), 2)
        actual = self.session.result.copy()
        x, y = regions[0][:2]
        actual[y, x] += 0.0001
        with (self.root / "applied.tmp").open("wb") as stream:
            for a, b, w0, h0 in regions:
                stream.write(actual[b : b + h0, a : a + w0].astype("<f4").tobytes())
        (self.root / "applied.tmp").rename(self.root / "applied")
        self.wait(w)
        self.assertEqual(self.events.count(), 1)
        self.assertIs(self.events.at(0)[0], self.session)
        np.testing.assert_array_equal(self.session.result, actual)
        self.assertFalse((self.root / "applied").exists())
        self.assertEqual(self.events.at(0)[1], Destination.configured())
        self.modal.assert_called_once()
        self.sent.assert_not_called()
        self.assertFalse(w.isVisible())

    def test_incomplete_project_receipt_skips_sharing(self):
        w = self.window(self.root)
        w.notify_applied = True
        w.choose_output()
        (self.root / "applied").write_bytes(b"")
        self.wait(w)
        self.assertEqual(self.events.count(), 0)
        self.modal.assert_not_called()
        self.sent.assert_not_called()

    def test_unconfirmed_project_never_offers_to_share(self):
        folder = self.root / "exchange"
        folder.mkdir()
        w = self.window(folder)
        w.notify_applied = True
        w.choose_output()
        folder.rename(self.root / "cancelled")
        self.wait(w)
        self.assertEqual(self.events.count(), 0)
        self.sent.assert_not_called()

    def test_legacy_host_does_not_wait(self):
        w = self.window(self.root)
        w.choose_output()
        self.assertTrue((self.root / "selection.json").exists())
        self.assertFalse((self.root / "wait-for-apply").exists())
        self.assertFalse(w.isVisible())
        self.assertEqual(self.events.count(), 0)

    def test_only_a_verified_copy_with_config_offers_to_share(self):
        w = self.window()
        target = self.root / "copy.fits"
        w.write(target)
        self.wait(w)
        np.testing.assert_array_equal(fits.getdata(target), self.session.result)
        self.assertEqual(self.events.count(), 1)
        self.assertTrue(w.isVisible())
        with patch("desktop.notice") as warning:
            w.write(target)
            self.wait(w)
            warning.assert_called_once()
        self.config.unlink()
        w.write(self.root / "offline.fits")
        self.wait(w)
        self.assertEqual(self.events.count(), 1)
        self.sent.assert_not_called()
        self.modal.assert_called_once()

    def test_preview_decline_and_escape_never_send(self):
        w = self.window()

        def preview(dialog):
            dialog.show()
            self.assertEqual(dialog.points.topLevelItemCount(), 2)
            self.assertEqual(dialog.points.verticalScrollBar().maximum(), 0)
            self.assertTrue(
                any(
                    "Modèle V4" in label.text() for label in dialog.findChildren(QLabel)
                )
            )
            self.assertEqual(dialog.points.topLevelItem(0).text(2), "Validé")
            self.assertEqual(dialog.points.topLevelItem(1).text(2), "Invalidé")
            self.assertEqual(dialog.share.text(), "Partager les 2 points")
            dialog.toggle.click()
            dialog.points.setCurrentItem(dialog.points.topLevelItem(1))
            self.assertIn("point 2", dialog.toggle.text())
            left, right = [i.pixmap().toImage() for i in dialog.images]
            self.assertFalse(left.isNull())
            self.assertEqual(left, right)
            if decline:
                dialog.decline.click()
            else:
                QTest.keyClick(dialog, Qt.Key_Escape)
            self.assertFalse(dialog.isVisible())
            self.sent.assert_not_called()

        self.modal.side_effect = preview
        for decline in (True, False):
            w.offer_share(self.session, Destination.configured())
        self.assertEqual(self.modal.call_count, 2)

    def test_single_manual_point(self):
        with patch("dust.detect", return_value=[]):
            session = Session(self.session.source)
        self.assertEqual(session.point(320, 280)["status"], "added")

        def preview(dialog):
            self.assertEqual(dialog.share.text(), "Partager ce point")
            self.assertEqual(dialog.points.topLevelItem(0).text(2), "Créé")

        self.modal.side_effect = preview
        self.window().offer_share(session, Destination.configured())
        self.modal.assert_called_once()
        self.sent.assert_not_called()

    def test_explicit_upload_with_failure_and_manual_retry(self):
        w = self.window(self.root)
        self.sent.side_effect = [
            UploadReplayMismatch("dust.error.shareRecipeRefused"), message("dust.share.received"),
        ]

        def retry(dialog):
            dialog.show()
            self.sent.assert_not_called()
            for attempt in (1, 2):
                dialog.share.click()
                dialog.share.click()
                dialog.reject()
                self.assertTrue(dialog.isVisible())
                self.assertTrue(dialog.upload.wait(2000))
                self.app.processEvents()
                self.assertEqual(self.sent.call_count, attempt)
                self.sent.assert_called_with(
                    self.session,
                    consent=True,
                    integrated=True,
                    **({"recipe": False} if attempt == 2 else {}),
                )
                if attempt == 1:
                    self.assertIn("Recette refusée", dialog.note.text())
                    self.assertTrue(dialog.share.isEnabled())
            self.assertIn("reçue", dialog.note.text())
            self.assertEqual(self.session.enabled, {1})
            dialog.close()

        self.modal.side_effect = retry
        w.offer_share(self.session, Destination.configured())
        self.modal.assert_called_once()
