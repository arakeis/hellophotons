"""Assembler le DMG final à partir du bundle Tauri, sans modifier l’original."""

import argparse
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
CONFIG = json.loads((ROOT / "app/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
MINIMUM = CONFIG["bundle"]["macOS"]["minimumSystemVersion"]
LABEL = {"arm64": "Apple Silicon", "x86_64": "Intel"}
README = "READ-ME-LIRE-MOI.txt"


def instructions(arch, distribution):
    warning = "" if distribution else """
Cette alpha porte une signature ad hoc. Apple ne l’a pas notarisée.
Si macOS 15 ou ultérieur ne peut pas vérifier l’app ou son développeur, fermez l’alerte.
Uniquement si vous faites confiance à cette copie vérifiée, ouvrez dans l’heure
Réglages Système → Confidentialité et sécurité → Sécurité. Pour HelloPhotons,
cliquez sur Ouvrir quand même, authentifiez-vous si nécessaire et confirmez.
"""
    warning_en = "" if distribution else """
This alpha is ad hoc signed and has not been notarized by Apple.
If macOS 15 or later can’t verify the app or its developer, close the alert.
Only if you trust this verified copy, go to System Settings → Privacy & Security
→ Security within about an hour. For HelloPhotons, click Open Anyway,
authenticate if asked and confirm.
"""
    return f"""HelloPhotons {CONFIG['version']} · macOS {MINIMUM}+ · {LABEL[arch]}

 → À propos de ce Mac. Puce Apple M = Apple Silicon. Processeur Intel = Intel.
Vérifiez la provenance du DMG et son SHA-256 avant de continuer.
Dans Terminal, tapez « shasum -a 256 » puis une espace, glissez le DMG et
validez. Comparez les 64 caractères avec la ligne du même fichier.
En cas de doute, d’écart, de fichier endommagé ou d’alerte de logiciel
malveillant, arrêtez-vous. Gardez vos originaux et travaillez sur des copies.
Glissez HelloPhotons dans Applications et ouvrez-le depuis ce dossier.
{warning}
 → About This Mac. Apple M chip = Apple Silicon. Intel processor = Intel.
Verify the DMG’s origin and SHA-256 before continuing.
In Terminal, type “shasum -a 256” followed by a space, drag the DMG and
press Return. Compare all 64 characters with the matching filename.
Stop if unsure, if the checksum differs or if macOS reports damage or malware.
Work on copies and keep the originals.
Drag HelloPhotons to Applications and open it from there.
{warning_en}
Téléchargement officiel, sources et empreintes / Official download, sources and checksums
https://www.hellophotons.org/#alpha
GNU GPL v3 only · Copyright 2026 Arnaud de Villèle · LICENSE, CREDITS.md
"""


def check_bundle(app, architecture):
    contents = app / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    expected = {"CFBundleIdentifier": CONFIG["identifier"], "CFBundleExecutable": "hellophotons",
                "CFBundleShortVersionString": CONFIG["version"], "LSMinimumSystemVersion": MINIMUM}
    for key, value in expected.items():
        if info.get(key) != value:
            raise ValueError(f"{key} doit valoir {value}, trouvé {info.get(key)}.")
    for name in ("hellophotons", "hp-astap"):
        binary = contents / "MacOS" / name
        actual = subprocess.check_output(["lipo", "-archs", binary], text=True).strip()
        if actual != architecture:
            raise ValueError(f"{name} doit être {architecture}, trouvé {actual}.")
        commands = subprocess.check_output(["otool", "-l", binary], text=True)
        version = re.search(r"cmd LC_(?:BUILD_VERSION|VERSION_MIN_MACOSX)\n\s*cmdsize \d+\n"
                            r"(?:\s*platform \S+\n)?\s*(?:minos|version) ([\d.]+)", commands)
        def parts(number):
            return (list(map(int, number.split("."))) + [0, 0])[:3]
        if not version or parts(version[1]) > parts(MINIMUM):
            raise ValueError(f"Minimum Mach-O de {name} inconnu ou supérieur à macOS {MINIMUM}.")
    return info


def build(app, arch, output, distribution):
    check_bundle(app, arch)
    if output.exists() or output.suffix != ".dmg":
        raise ValueError("Indiquez un nouveau fichier .dmg.")
    output.parent.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(prefix="hp-image-") as directory:
        folder = Path(directory) / "content"
        folder.mkdir()
        copy = folder / "HelloPhotons.app"
        subprocess.run(["ditto", app, copy], check=True)
        if not distribution:
            for item in (copy / "Contents/MacOS/hp-astap", copy):
                subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", item], check=True)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", copy], check=True)
        for name in ("LICENSE", "CREDITS.md"):
            shutil.copyfile(ROOT / name, folder / name)
        (folder / "Applications").symlink_to("/Applications")
        (folder / README).write_text(instructions(arch, distribution), encoding="utf-8")
        image = folder.parent / output.name
        subprocess.run(["hdiutil", "create", "-volname", f"HelloPhotons {CONFIG['version']} {LABEL[arch]}",
                        "-srcfolder", folder, "-format", "UDZO", image], check=True)
        if distribution:
            subprocess.run(["codesign", "--sign", os.environ["APPLE_SIGNING_IDENTITY"],
                            "--timestamp", image], check=True)
        shutil.copyfile(image, output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("architecture", choices=LABEL)
    parser.add_argument("app", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--distribution", action="store_true")
    args = parser.parse_args()
    build(args.app, args.architecture, args.output, args.distribution)
