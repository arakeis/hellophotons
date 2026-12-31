"""Contrôles locaux du binaire Tauri, sans installation ni données privées."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import runpy
import shutil
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parents[2]
diagnostics = root / "target/diagnostics"


def fixture(path, partial):
    count = 80 if partial else 480
    side = 96
    # Une mire mobile en Bayer, jamais présentée comme une observation réelle.
    with path.open("xb") as f:
        f.write(struct.pack("<14s7I", b"LUCAM-RECORDER", 0, 8, 0, side, side, 8, count).ljust(178, b"\0"))
        for i in range(count):
            if partial and i == count - 1:
                f.write(b"partial")
                return
            cx, cy = 47 + i % 4, 48 + i % 3
            f.write(bytes(int(130 + (18 + i % 9) * math.cos((y - cy)*.7) + 10*math.sin((x - cx)*.4))
                          if (x - cx)**2 + (y - cy)**2 < 22**2 else 4
                          for y in range(side) for x in range(side)))
        for i in range(count):
            f.write(struct.pack("<Q", 638713702242561773 + i*200000))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--corpus", action="store_true", help="Ajouter Jupiter P0 et le lot daté P4 (FFmpeg requis)")
    parser.add_argument("--languages", nargs="+", choices=("fr", "en"), default=["fr", "en"])
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if binary.suffix == ".app":
        binary /= "Contents/MacOS/hellophotons"
    dest = diagnostics / "planetary-p5"
    dest.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="windows-", dir=dest))
    print(folder, flush=True)
    report = {"os": platform.platform(), "binarySha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
              "corpus": args.corpus, "tests": {}}
    verify_project = runpy.run_path(str(root / "scripts/test-macos-installer.py"))["verify_project"]
    if args.corpus:
        source = diagnostics / "planetary-p0/jupiter-robin-1200.ser"
        p4 = diagnostics / "planetary-p4"
        case = next(c for c in json.loads((p4 / "cases.json").read_text(encoding="utf-8")) if c["id"] == "jup")
        verify_series = runpy.run_path(str(root / "tools/planetary-p4/review.py"))["verify_native"]
        if not source.exists() or not shutil.which("ffmpeg"):
            parser.error("Le corpus P0 et FFmpeg sont nécessaires pour --corpus")

    def run(lang, contract, path):
        name = f"{lang}-{contract or 'legacy'}"
        env = {k: v for k, v in os.environ.items() if not k.startswith("HP_")}
        result = folder / (name + ".json")
        env.update(HP_P5_LANGUAGE=lang, HP_AUTOTEST=str(result), HP_FILE=str(path))
        if contract:
            env["HP_UI_CONTRACT"] = contract
        with (folder / (name + ".log")).open("wb") as log:
            proc = subprocess.run([binary], env=env, stdout=log, stderr=subprocess.STDOUT, timeout=600)
        if not result.exists():
            raise RuntimeError(f"{name} sans rapport, code {proc.returncode}")
        values = json.loads(result.read_text(encoding="utf-8"))
        if proc.returncode or values.get("passed") is not True:
            raise RuntimeError(f"{name} : {values.get('error', proc.returncode)}")
        report["tests"][name] = "OK"
        print(name, "OK", flush=True)
        return values

    partial = folder / "essai tronqué.ser"
    complete = folder / "mire.ser"
    fixture(partial, True)
    fixture(complete, False)
    legacy = folder / "Ancienne recette.hellophotons"
    shutil.copyfile(root / "scripts/fixtures/project-smoke.hellophotons", legacy)
    for lang in args.languages:
        read = run(lang, "planetary", partial)
        assert read["language"] == lang and read["recovery"] and read["frames"][2]["index"] == 78
        stack = run(lang, "planetary-p2", complete)
        assert stack["cancelled"] and stack["local"]["frames"] == 120
        capture = source if args.corpus else complete
        balance = run(lang, "planetary-balance", capture)
        assert [s["rate"] for s in balance["samples"]] == [5, 10, 25, 50, 75, 100]
        verify_project(run(lang, "", legacy))
        finished = run(lang, "planetary-p3", capture)
        assert len(finished["halves"]) == 2 and Path(finished["writes"]["save"]).is_file()
        if args.corpus:
            series = run(lang, "planetary-p4", p4 / case["folder"] / "series.json")
            verify_series(case, series)
            # La zone Web exclut les décorations natives de la fenêtre 800 × 600.
            assert series["language"] == lang
            assert 740 <= series["width"] <= 800 and 500 <= series["height"] <= 600
            report["viewport"] = [series["width"], series["height"]]
    (folder / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
