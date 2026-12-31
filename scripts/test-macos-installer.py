#!/usr/bin/env python3
"""Vérifier le bundle installé depuis un DMG de HelloPhotons sur macOS."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

from macos_dmg import CONFIG, MINIMUM, README, ROOT, check_bundle, instructions


def verify_project(report):
    reopened = report["reopened"]
    view = reopened["view"]
    redo = report["afterRedo"]
    if not (
        report["passed"] is True
        and reopened["name"] == "source-synthetique-absente.fits"
        and (reopened["width"], reopened["height"], reopened["step"]) == (32, 24, 7)
        and reopened["redoAvailable"] is True
        and reopened["stretched"] is False
        and reopened["history"] == [1]
        and view["fitted"] is False
        and len(view["center"]) == 2
        and all(abs(actual - expected) < 0.0001 for actual, expected in zip(view["center"], (14.25, 10.5)))
        and abs(view["scale"] - 1.31) < 0.0001
        and view["split"] is not None
        and abs(view["split"] - 0.35) < 0.0001
        and view["raw"] is True
        and (view["starsAmount"], view["starsSize"]) == (65, 80)
        and redo == {"stretched": True, "history": [1, 7]}
    ):
        raise ValueError(f"État inattendu après réouverture du projet synthétique. Rapport obtenu {json.dumps(report)}")


def check_developer_id(path, team):
    requirement = (
        "anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists "
        "and certificate leaf[field.1.2.840.113635.100.6.1.13] exists "
        f'and certificate leaf[subject.OU] = "{team}"'
    )
    subprocess.run(["codesign", "--verify", "--strict", f"-R={requirement}", str(path)], check=True)


def check_runtime(path, team):
    check_developer_id(path, team)
    signature = subprocess.run(
        ["codesign", "--display", "--verbose=4", str(path)], check=True, capture_output=True, text=True,
    ).stderr
    flags = re.search(r"\bflags=(0x[0-9a-fA-F]+)", signature)
    if not flags or not int(flags[1], 16) & 0x10000 or not re.search(r"^Timestamp=.+", signature, re.MULTILINE):
        raise ValueError(f"Runtime durci ou horodatage sécurisé absent pour {path}.")
    digest = re.search(r"^CDHash=([0-9a-f]+)$", signature, re.MULTILINE)
    if not digest:
        raise ValueError(f"Empreinte de signature introuvable pour {path}.")
    return digest[1]


def check_notarized_app(app, team):
    subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], check=True)
    subprocess.run(["xcrun", "stapler", "validate", str(app)], check=True, timeout=90)
    subprocess.run(["/usr/bin/syspolicy_check", "distribution", str(app)], check=True, timeout=90)
    return check_runtime(app, team), check_runtime(app / "Contents/MacOS/hp-astap", team)


def check_distribution(disk, installed, updater, team, work):
    check_developer_id(disk, team)
    subprocess.run(["xcrun", "stapler", "validate", str(disk)], check=True, timeout=90)
    installed_hashes = check_notarized_app(installed, team)
    extracted = work / "update"
    extracted.mkdir()
    subprocess.run(["/usr/bin/tar", "-xzf", str(updater), "-C", str(extracted)], check=True)
    check_bundle(extracted / installed.name, platform.machine())
    if installed_hashes != check_notarized_app(extracted / installed.name, team):
        raise ValueError("Le DMG et l’archive de mise à jour contiennent des applications différentes.")
    return {
        "team": team,
        "appCodeDirectoryHash": installed_hashes[0],
        "astapCodeDirectoryHash": installed_hashes[1],
        "hardenedRuntime": True,
        "notarized": True,
        "updaterSha256": hashlib.sha256(updater.read_bytes()).hexdigest(),
    }


def test_disk(disk, architecture, updater=None, team=None, *, planetary=False):
    if platform.system() != "Darwin" or platform.machine() != architecture:
        raise RuntimeError(f"Le test exige un processus macOS de l’architecture {architecture}.")
    translated = subprocess.check_output(
        ["/usr/bin/arch", f"-{architecture}", "/usr/sbin/sysctl", "-in", "sysctl.proc_translated"],
        text=True,
    ).strip() == "1"
    fixture = Path(__file__).resolve().parent / "fixtures" / "project-smoke.hellophotons"
    with TemporaryDirectory(prefix="hellophotons-dmg-") as directory:
        work = Path(directory)
        mount = work / "volume"
        mount.mkdir()
        installed = work / "HelloPhotons.app"
        subprocess.run(["hdiutil", "verify", str(disk)], check=True)
        subprocess.run(
            ["hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", str(mount), str(disk)],
            check=True,
        )
        try:
            if (mount / README).read_text(encoding="utf-8") != instructions(architecture, bool(updater)):
                raise ValueError("Aide d’installation absente ou incorrecte.")
            for name in ("LICENSE", "CREDITS.md"):
                if (mount / name).read_bytes() != (ROOT / name).read_bytes():
                    raise ValueError(f"{name} ne correspond pas au dépôt.")
            if (mount / "Applications").readlink() != Path("/Applications"):
                raise ValueError("Le lien Applications est incorrect.")
            subprocess.run(["ditto", str(mount / installed.name), str(installed)], check=True)
        finally:
            subprocess.run(["diskutil", "eject", str(mount)], check=True)
        info = check_bundle(installed, architecture)
        subprocess.run(["codesign", "--verify", "--deep", "--strict", installed], check=True)
        distribution = check_distribution(disk, installed, updater, team, work) if updater else None
        runtime = work / "runtime.json"
        uti = "fr.boostedminds.hellophotons.project"
        if not any(uti in item.get("LSItemContentTypes", []) and item.get("CFBundleTypeRole") == "Editor"
                   for item in info.get("CFBundleDocumentTypes", [])):
            raise ValueError("Le bundle ne déclare pas les projets HelloPhotons.")
        document = work / "Projet été.hellophotons"
        document.write_bytes(fixture.read_bytes())
        subprocess.run(
            ["/usr/bin/open", "-n", "-W", "-a", str(installed), "--env", f"HP_AUTOTEST={runtime}",
             "--env", "HP_UI_ASSOCIATION=1", str(document)],
            timeout=90, check=True,
        )
        report = json.loads(runtime.read_text(encoding="utf-8"))
        verify_project(report)
        if planetary:
            # Avec --bundles dmg, Tauri supprime le .app intermédiaire.
            check = Path(__file__).resolve().parents[1] / "tools/planetary-p5/window.py"
            subprocess.run([sys.executable, str(check), "--sample", str(installed)], check=True, timeout=720)
    result = {
        "version": CONFIG["version"],
        "minimumSystemVersion": MINIMUM,
        "architecture": architecture,
        "rosetta": translated,
        "dmgSha256": hashlib.sha256(disk.read_bytes()).hexdigest(),
        "runtime": report,
    }
    if distribution:
        result["distribution"] = distribution
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("architecture", choices=["arm64", "x86_64"])
    parser.add_argument("disk", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--planetary", action="store_true", help="Tester le planétaire sur la copie du DMG.")
    parser.add_argument("--distribution-team", help="Identifiant Apple de l’équipe Developer ID.")
    parser.add_argument("--updater", type=Path, help="Archive macOS signée destinée aux mises à jour.")
    args = parser.parse_args()
    if args.updater or args.distribution_team:
        if not args.updater or not re.fullmatch(r"[A-Z0-9]{10}", args.distribution_team or ""):
            parser.error("Le contrôle de distribution exige l’archive de mise à jour et l’identifiant d’équipe Apple.")
    result = test_disk(
        args.disk.resolve(strict=True), args.architecture,
        args.updater.resolve(strict=True) if args.updater else None, args.distribution_team,
        planetary=args.planetary,
    )
    args.report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print("Montage, copie et rétablissement du projet validés.")


if __name__ == "__main__":
    main()
