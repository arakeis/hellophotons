"""Langue de la fenêtre et des contrôles Qt, résolue une fois au démarrage."""

import json
import math
import os
from pathlib import Path
from tempfile import NamedTemporaryFile

from PySide6.QtCore import QLibraryInfo, QLocale, QStandardPaths, QTranslator

from dust_messages import LOCALES, Message, MessageError, message, resolve_language, resource_root

_language = "fr"
_locale = QLocale(LOCALES[_language])


def system_language():
    return next(iter(QLocale.system().uiLanguages()), None)


def preferences():
    base = QStandardPaths.writableLocation(QStandardPaths.GenericConfigLocation)
    return Path(base) / "ByeByeDonut" / "language.json"


def language_preference(settings):
    try:
        saved = json.loads(settings.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return saved if isinstance(saved, str) and saved in LOCALES else None


def save_language(settings, choice):
    temp = None
    try:
        if choice is None:
            settings.unlink(missing_ok=True)
            return True
        if not isinstance(choice, str) or choice not in LOCALES:
            return False
        settings.parent.mkdir(parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=settings.parent, mode="w", encoding="utf-8", delete=False) as stream:
            temp = Path(stream.name)
            json.dump(choice, stream)
        os.replace(temp, settings)
        return True
    except OSError:
        if temp is not None:
            try:
                temp.unlink(missing_ok=True)
            except OSError:
                pass
        return False


def configure_language(app, *, parent_language=None, settings=None):
    global _language, _locale
    choice = language_preference(settings) if settings is not None else parent_language
    _language = resolve_language(choice, system_language())
    _locale = QLocale(LOCALES[_language])

    if getattr(app, "qt_language", None):
        app.removeTranslator(app.qt_language)
        app.qt_language.deleteLater()
    app.qt_language = None
    if _language == "fr":
        translator = QTranslator(app)
        bundled = resource_root() / "qt"
        qt_path = QLibraryInfo.path(QLibraryInfo.TranslationsPath)
        for directory in (bundled, qt_path):
            if translator.load("qtbase_fr", str(directory)):
                app.installTranslator(translator)
                app.qt_language = translator
                break
    return _language


def number(value, digits=None):
    if type(value) is int and digits is None:
        return _locale.toString(value)
    if not math.isfinite(value):
        raise ValueError("Non-finite display value")
    if digits is None:
        return _locale.toString(float(value), "g", 12)
    return _locale.toString(float(value), "f", digits)


def display_locale():
    return _locale


def t(code, **args):
    return render(message(code, **args))


def render(value):
    return value.render(_language, number) if isinstance(value, Message) else value


def error_text(error, context="dust.error.operation"):
    if isinstance(error, MessageError):
        return render(error.message)
    return t(context)


def error_detail(error):
    # Le diagnostic des bibliothèques reste dans sa langue d’origine.
    original = error.__cause__ if isinstance(error, MessageError) else error
    if original is not None:
        return (str(original) or type(original).__name__)[:2000]
    return None


def percent(value):
    return t("dust.unit.percent", value=number(value, 0))


def pixels(value, digits=1):
    return t("dust.unit.pixels", value=number(value, digits))
