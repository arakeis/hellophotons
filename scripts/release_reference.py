#!/usr/bin/env python3
"""Importer le lot d’un run GitHub réussi et sa référence locale, sans publication."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
REPO = "arakeis/hellophotons"
SUMS = "SHA256SUMS.txt"


def digest_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_sums(data):
    files = {}
    for line in data.decode("ascii").splitlines():
        match = re.fullmatch(r"([a-f0-9]{64})  ([A-Za-z0-9][A-Za-z0-9._-]+)", line)
        if not match or match[2] == SUMS or match[2] in files:
            raise ValueError(f"Empreinte invalide ou dupliquée : {line}")
        files[match[2]] = match[1]
    if not files:
        raise ValueError("Liste d’empreintes vide.")
    return files


def expected_files(version, mode, day):
    prefix = f"HelloPhotons-{version}-"
    notices = {"linux-x86_64-appimage-inventory.json", "linux-x86_64-appimage-notices.tar.gz"}
    if mode == "alpha":
        return notices | {f"{prefix}alpha-{day}-{suffix}" for suffix in (
            "macos-arm64.dmg", "macos-x64.dmg", "windows-x64-setup.exe",
            "linux-x64.deb", "linux-x64.AppImage", "source.tar.gz")}
    updates = {"darwin-aarch64.app.tar.gz", "darwin-x86_64.app.tar.gz", "windows-x86_64.exe", "linux-x86_64.AppImage"}
    names = updates | {name + ".sig" for name in updates} | {
        "darwin-aarch64.dmg", "darwin-x86_64.dmg", "linux-x86_64.deb", "source.tar.gz"}
    return notices | {prefix + name for name in names} | {
        "latest.json", "release-notes.md", "release-notes.fr.md", "release-notes.en.md"}


def verify_files(folder, data):
    expected = parse_sums(data)
    if ({p.name for p in folder.iterdir()} != set(expected) | {SUMS}
            or (folder / SUMS).is_symlink() or (folder / SUMS).read_bytes() != data):
        raise ValueError("Le dossier diffère de la liste de référence.")
    for name, digest in expected.items():
        path = folder / name
        if not path.is_file() or path.is_symlink() or not path.stat().st_size:
            raise ValueError(f"Fichier absent, vide ou indirect : {name}")
        if digest_file(path) != digest:
            raise ValueError(f"Fichier différent de la référence : {name}")


def download(run_id, tag, commit, dest):
    def api(path):
        return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/actions/{path}"]))

    run = api(f"runs/{run_id}")
    if (run["path"] != ".github/workflows/installers.yml" or run["conclusion"] != "success"
            or run["head_repository"]["full_name"] != REPO or run["head_branch"] != tag
            or run["head_sha"] != commit or run["event"] not in ("push", "workflow_dispatch")):
        raise ValueError("Ce run ne correspond pas au workflow réussi du tag attendu.")
    candidates = [a for a in api(f"runs/{run_id}/artifacts")["artifacts"] if a["name"] == "HelloPhotons-distribution"]
    if len(candidates) != 1 or candidates[0]["expired"] or candidates[0]["workflow_run"]["head_sha"] != commit:
        raise ValueError("Lot de distribution absent, ambigu, expiré ou d’une autre révision.")
    artifact = candidates[0]
    with dest.open("xb") as stream:
        subprocess.run(["gh", "api", f"repos/{REPO}/actions/artifacts/{artifact['id']}/zip"], stdout=stream, check=True)
    if "sha256:" + digest_file(dest) != artifact["digest"]:
        raise ValueError("L’archive ne correspond pas à l’empreinte GitHub.")
    print(f"{run['html_url']} · {commit} · artefact {artifact['id']} · {artifact['digest']}")


def version_for_tag(tag, mode):
    # Une nouvelle génération avant diffusion garde la même référence publique.
    suffix = r"(?:\+build\.[1-9][0-9]*)?" if mode == "alpha" else ""
    match = re.fullmatch(r"v([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?)" + suffix, tag)
    if not match:
        raise ValueError(f"Tag de version invalide pour le mode {mode} : {tag}")
    return match[1]


def collect(tag, run_id, mode, output):
    version = version_for_tag(tag, mode)
    if output.exists():
        raise ValueError("Indiquez un tag de version et un dossier de destination inexistant.")
    commit = subprocess.check_output(["git", "rev-parse", f"refs/tags/{tag}^{{commit}}"], cwd=ROOT, text=True).strip()
    day = subprocess.check_output(["git", "show", "-s", "--format=%cs", commit], cwd=ROOT, text=True).strip().replace("-", "")
    reference = ROOT / "docs/distribution" / f"v{version}" / SUMS
    with TemporaryDirectory(dir=output.parent) as tmp:
        path = Path(tmp) / "build.zip"
        download(run_id, tag, commit, path)
        files = Path(tmp) / "files"
        with ZipFile(path) as archive:
            names = archive.namelist()
            if len(names) != len(set(names)) or set(names) != expected_files(version, mode, day) | {SUMS}:
                raise ValueError("Le contenu de la distribution diffère des noms attendus pour ce tag et ce mode.")
            archive.extractall(files)
        data = (files / SUMS).read_bytes()
        verify_files(files, data)
        if reference.exists():
            if reference.read_bytes() != data:
                raise ValueError("La référence existe déjà avec d’autres empreintes.")
        else:
            reference.parent.mkdir(parents=True, exist_ok=True)
            with reference.open("xb") as stream:
                stream.write(data)
        files.rename(output)
    print(f"Référence locale à relire et à inclure dans un commit signé : {reference}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("run_id", type=int)
    parser.add_argument("mode", choices=["alpha", "signed"])
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    collect(args.tag, args.run_id, args.mode, args.output)
