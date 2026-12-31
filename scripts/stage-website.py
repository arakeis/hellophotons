#!/usr/bin/env python3
"""Préparer localement les fichiers publics, sans transfert ni écrasement."""

import argparse
import json
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile, ZIP_DEFLATED

from release_reference import SUMS, parse_sums, verify_files

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "website"
APACHE = ROOT / "tools/suivi-php/apache"


def downloads(files, packages):
    page = (SITE / "index.html").read_text(encoding="utf-8")
    links = set(re.findall(r'href="/(downloads/[^"]+)"', page))
    releases = json.loads((SITE / "app-versions.json").read_text(encoding="utf-8"))["releases"]
    allowed = set()
    for version in {release["version"] for release in releases}:
        data = (ROOT / "docs/distribution" / f"v{version}" / SUMS).read_bytes()
        names = parse_sums(data)
        paths = {Path(link).parent for link in links if Path(link).name in names and
                 Path(link).name.startswith(f"HelloPhotons-{version}-")}
        if len(paths) != 1:
            raise ValueError(f"Dossier de téléchargement absent ou ambigu pour {version}.")
        folder = paths.pop()
        if not re.fullmatch(r"downloads/[a-z0-9-]+", str(folder)):
            raise ValueError("Dossier incompatible avec le compteur.")
        allowed.update(str(folder / name) for name in [*names, SUMS])
        if packages and version == json.loads((ROOT / "app/src-tauri/tauri.conf.json").read_text())["version"]:
            verify_files(packages, data)
            for name in [*names, SUMS]:
                files[str(folder / name)] = packages / name
    if links - allowed or not any(link.endswith("/" + SUMS) for link in links):
        raise ValueError(f"Liens de téléchargement incohérents avec les références : {links - allowed}")


def stage(output, packages):
    subprocess.run(["node", ROOT / "scripts/check-version-notice.mjs"], check=True)
    rules = (SITE / ".htaccess").read_bytes()
    if not rules.endswith((APACHE / "racine.htaccess").read_bytes()):
        raise ValueError("Réconcilier les règles de cache du suivi et du site avant de continuer.")
    files = {name: SITE / name for name in (".htaccess", "index.html", "app-versions.json", "images/og-image.jpg")}
    files["downloads/.htaccess"] = APACHE / "downloads.htaccess"
    downloads(files, packages)
    for image in sorted((SITE / "assets").iterdir()):
        if image.suffix in (".jpg", ".png"):
            files["assets/" + image.name] = image
    with ZipFile(output, "x", ZIP_DEFLATED) as archive:
        for name, source in files.items():
            archive.write(source, name)
    with ZipFile(output) as archive:
        if set(archive.namelist()) != set(files) or any(archive.read(k) != v.read_bytes() for k, v in files.items()):
            raise ValueError("Archive web incomplète.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--packages", type=Path, help="Inclure le lot vérifié de la version courante.")
    args = parser.parse_args()
    stage(args.output, args.packages)
