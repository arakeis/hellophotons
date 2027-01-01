"""Régression des formulaires dans la vraie WebView Tauri, sur une copie de FITS.

Construire app/dist et le binaire avant l'exécution. Aucun moteur externe n'est lancé.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("fits", type=Path)
    parser.add_argument("--languages", nargs="+", choices=("fr", "en"), default=["fr", "en"])
    parser.add_argument("--hold-step", type=int, choices=(3, 5, 11), help="Garder la fenêtre ouverte pour le contrôle souris/clavier")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    dest = root / "target/diagnostics/interactions"
    dest.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="native-", dir=dest))
    binary = args.binary.resolve(strict=True)
    (folder / "binary.json").write_text(json.dumps({"sha256": hashlib.sha256(binary.read_bytes()).hexdigest()}, indent=2))
    source = args.fits.resolve(strict=True)
    before = hashlib.sha256(source.read_bytes()).hexdigest()
    copied = folder / "M51.fits"
    shutil.copyfile(source, copied)
    print(folder, flush=True)
    for language in args.languages:
        profile = folder / (language + "-profile")
        profile.mkdir()
        report = folder / (language + ".json")
        env = {k: v for k, v in os.environ.items() if not k.startswith("HP_")}
        env.update(HOME=str(profile), CFFIXED_USER_HOME=str(profile), HP_P5_LANGUAGE=language,
                   HP_AUTOTEST=str(report), HP_UI_CONTRACT="sliders", HP_FILE=str(copied))
        if args.hold_step:
            env.update(HP_UI_SLIDERS_STOP=str(args.hold_step), HP_AUTOTEST_HOLD="1")
        with (folder / (language + ".log")).open("wb") as log:
            proc = subprocess.Popen([binary], env=env, stdout=log, stderr=subprocess.STDOUT)
            try:
                if args.hold_step:
                    deadline = time.monotonic() + 180
                    while not report.exists() and proc.poll() is None and time.monotonic() < deadline:
                        time.sleep(.2)
                    if not report.exists():
                        raise RuntimeError("Fenêtre de contrôle indisponible")
                else:
                    if proc.wait(timeout=180):
                        raise RuntimeError(f"Échec natif : {language}, voir {report}")
                values = json.loads(report.read_text())
                if not values.get("passed"):
                    raise RuntimeError(str(values))
                print(language, "OK", "PID " + str(proc.pid) if args.hold_step else "", flush=True)
                if args.hold_step:
                    proc.wait(timeout=900)
            except BaseException:
                if proc.poll() is None:
                    proc.terminate()
                    proc.wait(timeout=10)
                raise
    if hashlib.sha256(source.read_bytes()).hexdigest() != before:
        raise RuntimeError("Le FITS source a changé")
    (folder / "source.json").write_text(json.dumps({"sha256": before, "unchanged": True}, indent=2))


if __name__ == "__main__":
    main()
