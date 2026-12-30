#!/usr/bin/env python3
"""Vérifie le DEB installé et l’AppImage montée avec FUSE sous Ubuntu."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time


FIXTURE = Path(__file__).resolve().parent / "fixtures/project-smoke.hellophotons"
EXECUTABLE = Path("/usr/bin/hellophotons")


def fuse_mounts():
    mounts = set()
    for line in Path("/proc/self/mountinfo").read_text().splitlines():
        mount, filesystem = line.split(" - ", 1)
        path = mount.split()[4]
        if Path(path).name.startswith(".mount_Hello") and filesystem.split()[0].startswith("fuse."):
            mounts.add(path)
    return mounts


def verify_project(executable, runtime, *, require_fuse=False):
    env = os.environ.copy()
    for key in ("APPIMAGE_EXTRACT_AND_RUN", "APPIMAGE_EXTRACT", "APPIMAGE", "APPDIR"):
        env.pop(key, None)
    env.update(
        HP_UI_ASSOCIATION="1",
        HP_AUTOTEST=str(runtime),
        LIBGL_ALWAYS_SOFTWARE="1",
        WEBKIT_DISABLE_DMABUF_RENDERER="1",
    )
    existing_mounts = fuse_mounts() if require_fuse else set()
    observed_mounts = set()
    document = runtime.with_name("Projet d’essai " + runtime.stem + ".hellophotons")
    document.write_bytes(FIXTURE.read_bytes())
    with subprocess.Popen(["xvfb-run", "-a", str(executable), str(document)], env=env, start_new_session=True) as launch:
        deadline = time.monotonic() + 120
        try:
            while True:
                if require_fuse:
                    observed_mounts.update(fuse_mounts() - existing_mounts)
                code = launch.poll()
                if code is not None:
                    break
                if time.monotonic() >= deadline:
                    raise TimeoutError(f"Délai dépassé pendant le lancement de {executable.name}")
                time.sleep(0.05)
        finally:
            if launch.poll() is None:
                os.killpg(launch.pid, signal.SIGKILL)
    if code != 0:
        raise RuntimeError(f"Le lancement de {executable.name} a échoué (code {code}).")
    if require_fuse and not observed_mounts:
        raise RuntimeError("Le montage FUSE de l’AppImage n’a pas été observé.")

    data = json.loads(runtime.read_text(encoding="utf-8"))
    before = data["reopened"]
    view = before["view"]
    after = data["afterRedo"]
    if (
        data["passed"] is not True
        or before["name"] != "source-synthetique-absente.fits"
        or (before["width"], before["height"], before["step"]) != (32, 24, 7)
        or before["redoAvailable"] is not True
        or before["stretched"] is not False
        or before["history"] != [1]
        or view["fitted"] is not False
        or len(view["center"]) != 2
        or not all(abs(actual - expected) < 0.0001 for actual, expected in zip(view["center"], (14.25, 10.5)))
        or abs(view["scale"] - 1.31) >= 0.0001
        or view["split"] is None
        or abs(view["split"] - 0.35) >= 0.0001
        or view["raw"] is not True
        or (view["starsAmount"], view["starsSize"]) != (65, 80)
        or after["stretched"] is not True
        or after["history"] != [1, 7]
    ):
        raise RuntimeError(f"État inattendu après réouverture du projet synthétique. Rapport obtenu {json.dumps(data)}")
    return {"runtime": data, "fuseMounts": sorted(observed_mounts)}


def sha256(path):
    with path.open("rb") as stream:
        digest = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("deb", type=Path)
    parser.add_argument("appimage", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    deb = args.deb.resolve(strict=True)
    appimage = args.appimage.resolve(strict=True)
    package = subprocess.check_output(["dpkg-deb", "-f", deb, "Package"], text=True).strip()
    installed = subprocess.run(
        ["dpkg-query", "-W", "-f=${db:Status-Status}", package], capture_output=True, text=True,
    )
    if EXECUTABLE.exists() or installed.stdout.strip() == "installed":
        raise RuntimeError("Le test exige une machine sans installation HelloPhotons existante.")
    with tempfile.TemporaryDirectory(prefix="hellophotons-linux-") as directory:
        work = Path(directory)
        try:
            subprocess.run(["sudo", "-n", "dpkg", "--install", deb], check=True)
            mime = "application/x-hellophotons"
            kind = subprocess.check_output(["xdg-mime", "query", "filetype", str(FIXTURE)], text=True).strip()
            if kind != mime:
                raise RuntimeError(f"xdg-mime a détecté {kind} pour le projet de test au lieu de {mime}.")
            desktop = [f.read_text() for f in Path("/usr/share/applications").glob("*.desktop")
                       if "hellophotons" in f.name.lower()]
            if not any(mime in entry and any(line.startswith("Exec=") and "%F" in line
                                             for line in entry.splitlines()) for entry in desktop):
                raise RuntimeError("Le lanceur doit déclarer le type MIME et accepter les fichiers.")
            deb_result = verify_project(EXECUTABLE, work / "deb.json")
        finally:
            subprocess.run(["sudo", "-n", "dpkg", "--remove", package], check=True)
        appimage_result = verify_project(appimage, work / "appimage.json", require_fuse=True)
    report = {
        "deb": {"sha256": sha256(deb), **deb_result},
        "appimage": {"sha256": sha256(appimage), **appimage_result},
    }
    args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print("DEB et AppImage FUSE vérifiés. Le projet et son étirement sont rétablis.")


if __name__ == "__main__":
    main()
