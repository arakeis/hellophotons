"""Contrôle natif #8. Utiliser un dossier de brutes FITS d’une même série."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def manifest(path):
    with path.open("rb") as stream:
        signature = stream.read(8)
        if signature not in (b"HPROJ\x01\0\0", b"HPROJ\x02\0\0"):
            raise ValueError(f"Signature de projet incorrecte dans {path}")
        length, = struct.unpack("<Q", stream.read(8))
        if length > 16 * 1024 * 1024:
            raise ValueError("Manifeste trop volumineux")
        data = stream.read(length)
        if signature[5] == 2:
            decoder = zlib.decompressobj()
            data = decoder.decompress(data, 64 * 1024 * 1024 + 1)
            if not decoder.eof or len(data) > 64 * 1024 * 1024:
                raise ValueError("Manifeste compressé invalide")
        return json.loads(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lights", type=Path)
    parser.add_argument("--app", type=Path, default=Path("target/debug/hellophotons"))
    parser.add_argument("--legacy", type=Path, help="Ancien Filtre.hpstack du scénario #6 avec son Filtre.hellophotons voisin")
    args = parser.parse_args()
    base = Path(tempfile.mkdtemp(prefix="hp-filter-projects-")).resolve()
    print(base, flush=True)
    inputs = [p for p in args.lights.rglob("*") if p.suffix.lower() in (".fits", ".fit", ".fts") and p.is_file()]
    if len(inputs) < 2:
        parser.error("Au moins deux brutes FITS sont nécessaires")
    if args.legacy:
        inputs.extend([args.legacy, args.legacy.with_suffix(".hellophotons")])
    before = {p: digest(p) for p in inputs}

    def run(mode, path, language):
        # Un répertoire de données distinct par processus. Aucune bibliothèque partagée.
        folder = base / mode
        folder.mkdir()
        report = folder / "result.json"
        env = dict(os.environ, HP_AUTOTEST=str(report), HP_UI_FILTERS="project-" + mode, HP_FILE=str(path.resolve()))
        cmd = [args.app.resolve()]
        if sys.platform == "darwin":
            cmd.extend(["-AppleLanguages", f"({language})"])
        with (folder / "app.log").open("w") as log:
            result = subprocess.run(cmd, env=env, timeout=600, stdout=log, stderr=subprocess.STDOUT)
        data = json.loads(report.read_text()) if report.exists() else {}
        if result.returncode or not data.get("passed"):
            raise RuntimeError(f"Échec {mode} dans {folder} · {data.get('error', result.returncode)}")
        print(mode, data["language"], data["choice"]["name"], data["pixels"], flush=True)
        return data

    # Rendre les chemins des poses inaccessibles au second processus sans déplacer les originaux.
    copies = base / "lights"
    for source in inputs:
        if source.suffix.lower() not in (".fits", ".fit", ".fts"):
            continue
        dest = copies / source.relative_to(args.lights)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, dest)
    created = run("create", copies, "fr")
    stack = Path(created["path"])
    post = stack.with_suffix(".hellophotons")
    saved = {p: digest(p) for p in [stack, post, stack.with_name("Proposition.hellophotons")]}
    if json.loads((base / "create/test-filters/filters.json").read_text())["records"]:
        raise RuntimeError("La fiche de contrôle n’a pas été supprimée")
    # Seuls les projets voyagent. Ni les brutes ni les fichiers annexes du bilan ne sont copiés.
    portable = base / "portable"
    portable.mkdir()
    for path in saved:
        shutil.copyfile(path, portable / path.name)
    copies.rename(base / "offline-lights")
    offline = base / "offline-stack"
    stack.parent.rename(offline)
    try:
        reopened = run("reopen", portable / stack.name, "en")
    finally:
        offline.rename(stack.parent)
        (base / "offline-lights").rename(copies)
    if any(created[k] != reopened[k] for k in ("choice", "pixels", "poses")):
        raise RuntimeError("Définition, rendu ou nombre de poses différents sur le second poste simulé")
    doc = manifest(portable / post.name)
    active = doc["states"][doc["cursor"] - 1]
    recipe = active["recipe"]["entries"][-1]
    if (active["identity"]["filterChoice"] != created["choice"] or recipe["process"] != "identify"
            or recipe["params"]["filterChoice"] != created["choice"]):
        raise RuntimeError("Identification absente de la recette ou du manifeste")
    for path in copies.rglob("*"):
        if path.is_file() and digest(path) != before[args.lights / path.relative_to(copies)]:
            raise RuntimeError(f"Acquisition modifiée pendant le test · {path}")
    if args.legacy:
        run("legacy", args.legacy, "fr")
    for path, checksum in {**before, **saved}.items():
        if digest(path) != checksum:
            raise RuntimeError(f"Fichier modifié pendant le test · {path}")
    print("Projets, identité et rendu vérifiés, empreintes des fichiers inchangées.")


if __name__ == "__main__":
    main()
