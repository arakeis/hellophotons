"""Contrats des catalogues, des préférences et du démarrage intégré."""

import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6.QtWidgets import QDialogButtonBox, QFileDialog

import editor
from desktop import Application, Window, image_dialog
from dust_messages import FIELDS, DustValueError, resource_root
from language_dialog import LanguageDialog
from qt_language import configure_language, error_text, language_preference, number, percent, save_language, t


class LanguageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.app = Application.instance() or Application([])

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.settings = self.folder / "ByeByeDonut" / "language.json"
        self.addCleanup(configure_language, self.app, parent_language="fr")

    def test_catalogue_shape_and_named_parameters(self):
        def unique(pairs):
            obj = dict(pairs)
            self.assertEqual(len(obj), len(pairs))
            return obj

        fr, en = [
            json.loads(
                (resource_root() / lang / "dust.json").read_text(encoding="utf-8"),
                object_pairs_hook=unique,
            )
            for lang in ("fr", "en")
        ]
        self.assertEqual(fr.keys(), en.keys())
        for key in fr:
            with self.subTest(key=key):
                if isinstance(fr[key], str):
                    variants = [(fr[key], en[key])]
                else:
                    self.assertEqual(fr[key]["countBy"], en[key]["countBy"])
                    self.assertEqual(fr[key]["forms"].keys(), en[key]["forms"].keys())
                    self.assertTrue({"one", "other"} <= fr[key]["forms"].keys())
                    variants = [(a, en[key]["forms"][k]) for k, a in fr[key]["forms"].items()]
                for original, translated in variants:
                    self.assertTrue(translated.strip())
                    self.assertEqual(set(FIELDS.findall(original)), set(FIELDS.findall(translated)))
                    self.assertNotIn("{", FIELDS.sub("", translated))

    def test_preference_and_selection_persist_for_next_launch(self):
        with patch("qt_language.system_language", return_value="fr-CA"):
            self.assertEqual(configure_language(self.app, settings=self.settings), "fr")
            window = Window(settings=self.settings)
            self.addCleanup(window.close)
            self.assertEqual(window.open_file.text(), "Ouvrir une image…")
            dialog = LanguageDialog(window, self.settings)
            self.assertEqual(set(dialog.options), {None, "en", "fr"})
            self.assertTrue(dialog.options[None].isChecked())
            dialog.options["en"].click()
            self.assertEqual(language_preference(self.settings), "en")
            self.assertIn("prochain démarrage", dialog.notice.text())
            self.assertEqual(window.open_file.text(), "Ouvrir une image…")
            with patch("qt_language.os.replace", side_effect=PermissionError()):
                dialog.options["fr"].click()
                self.assertTrue(dialog.options["en"].isChecked())
                self.assertIn("Impossible", dialog.notice.text())
                self.assertEqual(language_preference(self.settings), "en")
            self.assertEqual(configure_language(self.app, settings=self.settings), "en")
            reset = LanguageDialog(window, self.settings)
            reset.options[None].click()
            self.assertFalse(self.settings.exists())
        self.settings.write_text('"fr-FR"', encoding="utf-8")
        with patch("qt_language.system_language", return_value="de-DE"):
            self.assertEqual(configure_language(self.app, settings=self.settings), "en")

    def test_integrated_entry_reads_parent_before_constructing_window(self):
        self.assertTrue(save_language(self.settings, "fr"))
        with patch("qt_language.system_language", return_value="fr-CH"):
            cases = (
                ({"uiLanguage": "en"}, "HelloPhotons project image"),
                ({"uiLanguage": []}, "Image du projet HelloPhotons"),
                ({}, "Image du projet HelloPhotons"),
            )
            for field, expected in cases:
                with self.subTest(field=field):
                    (self.folder / "input.json").write_text(
                        json.dumps({"name": "Target.fits", **field}), encoding="utf-8"
                    )
                    windows = []

                    def window_factory(**kwargs):
                        window = Window(**kwargs)
                        windows.append(window)
                        self.assertEqual(window.canvas.empty_text, expected)
                        self.assertEqual(window.menuBar().actions(), [])
                        return window

                    with (
                        patch.object(editor, "Application", return_value=self.app),
                        patch.object(editor.sys, "argv", ["editor", str(self.folder)]),
                        patch.object(editor, "Window", side_effect=window_factory),
                        patch.object(Window, "start"),
                        patch.object(self.app, "exec", return_value=0),
                        patch("qt_language.language_preference", side_effect=AssertionError("autonome")),
                    ):
                        self.assertEqual(editor.main(), 0)
                    for window in windows:
                        window.close()
        self.assertEqual(language_preference(self.settings), "fr")

    def test_restart_notice_only_when_effective_language_changes(self):
        with patch("qt_language.system_language", return_value="fr-CA"), patch("language_dialog.system_language", return_value="fr-CA"):
            configure_language(self.app, settings=self.settings)
            dialog = LanguageDialog(None, self.settings)
            self.addCleanup(dialog.close)
            dialog.options["fr"].click()
            self.assertEqual(language_preference(self.settings), "fr")
            self.assertEqual(dialog.notice.text(), "")
            self.assertTrue(dialog.notice.isHidden())
            dialog.options["en"].click()
            self.assertIn("prochain démarrage", dialog.notice.text())
            dialog.options[None].click()
            self.assertEqual(language_preference(self.settings), None)
            self.assertEqual(dialog.notice.text(), "")
            self.assertTrue(dialog.notice.isHidden())

    def test_formatting_and_plain_text(self):
        for language, size, rate, one, many in (
            ("fr", "1\u202f234,5", "100 %", "1 ombre", "2 ombres"),
            ("en", "1,234.5", "100%", "1 dust shadow", "2 dust shadows"),
        ):
            with self.subTest(language=language):
                configure_language(self.app, parent_language=language)
                self.assertEqual(number(1234.5, 1), size)
                self.assertEqual(percent(100), rate)
                self.assertEqual(t("dust.findings.shadows", count=1), one)
                self.assertEqual(t("dust.findings.shadows", count=2), many)
                self.assertIn("1" + size[1] + "234", t("dust.findings.shadows", count=1234))
                self.assertTrue(t("dust.findings.shadows", count=0).startswith("0 "))
                error = DustValueError("dust.error.xisfCompression", codec="<b>{pattern}</b>")
                self.assertIn("<b>{pattern}</b>", error_text(error))

    def test_standard_file_dialog_buttons_follow_the_application(self):
        for language, cancel in (("en", "Cancel"), ("fr", "Annuler")):
            configure_language(self.app, parent_language=language)

            def dismiss(dialog):
                self.assertTrue(dialog.testOption(dialog.Option.DontUseNativeDialog))
                self.assertEqual(dialog.locale().name(), "fr_FR" if language == "fr" else "en_GB")
                buttons = dialog.findChild(QDialogButtonBox)
                self.assertEqual(buttons.button(QDialogButtonBox.Cancel).text().replace("&", ""), cancel)
                return 0

            class DismissedDialog(QFileDialog):
                def exec(self):
                    return dismiss(self)

            with patch("desktop.QFileDialog", DismissedDialog):
                self.assertEqual(image_dialog(None, "test", None, ["FITS (*.fits)"]), ("", ""))
