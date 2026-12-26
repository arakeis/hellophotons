"""Messages des scripts d'étude, en français et en anglais."""

import json
import locale
import logging
import os
import re
from dataclasses import dataclass
from functools import cache
from pathlib import Path

FIELDS = re.compile(r"\{([a-z][a-zA-Z0-9]*)\}")
LOCALES = {"fr": "fr-FR", "en": "en-GB"}


def resolve_language(preference, system=None):
    if isinstance(preference, str) and preference in LOCALES:
        return preference
    if isinstance(system, str):
        primary = system.strip().replace("_", "-").split("-")[0].lower()
        if primary in LOCALES:
            return primary
    return "en"


def command_language():
    for key in ("LC_ALL", "LC_MESSAGES", "LANG"):
        if os.environ.get(key):
            return resolve_language(None, os.environ[key].split(".")[0])
    return resolve_language(None, locale.getlocale()[0])


@cache
def catalog(language):
    """Les textes communs viennent de HelloPhotons, les autres de messages.json."""
    here = Path(__file__).resolve()
    shared = here.parents[2] / "app" / "src" / "i18n" / language
    entries = json.loads(here.with_name("messages.json").read_text(encoding="utf-8"))[language]
    for domain in ("common", "dust"):
        entries.update(json.loads((shared / f"{domain}.json").read_text(encoding="utf-8")))
    return entries


@cache
def _warn(language, key):
    logging.getLogger(__name__).warning("i18n: %s/%s", language, key)


@dataclass(frozen=True)
class Message:
    code: str
    args: dict

    def render(self, language, number=str):
        key = self.code
        entry = catalog(language).get(key)
        if entry is None:
            _warn(language, key)
            entry = catalog("fr").get(key)
            rules = "fr"
        else:
            rules = language
        counter = None
        if isinstance(entry, dict):
            counter = entry["countBy"]
            count = self.args.get(counter)
            if type(count) is int and count >= 0:
                forms = entry["forms"]
                one = count == 1 or (count == 0 and rules == "fr")
                entry = forms.get(f"={count}", forms["one" if one else "other"])
            else:
                entry = None
        if isinstance(entry, str):
            fields = set(FIELDS.findall(entry))
            if counter:
                fields.add(counter)
            try:
                if fields == self.args.keys():
                    return FIELDS.sub(lambda match: self._parameter(match[1], number), entry)
            except (KeyError, TypeError, ValueError):
                pass
        _warn(language, key)
        return catalog(language)["common.unavailable"]

    def _parameter(self, name, number):
        arg = self.args[name]
        if isinstance(arg, str):
            return arg
        if type(arg) in (int, float):
            return number(arg)
        raise TypeError(name)

    def __str__(self):
        # Diagnostic historique pour les appelants sans interface.
        return self.render("fr")


def message(code, **args):
    return Message(code, args)


class MessageError(Exception):
    def __init__(self, code, **args):
        self.message = message(code, **args)
        super().__init__(self.message)


class DustValueError(MessageError, ValueError):
    pass


class DustIOError(MessageError, OSError):
    pass
