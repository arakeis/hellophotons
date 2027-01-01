"""Contrôles du binaire Tauri, sans installation ni données privées."""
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
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
diagnostics = root / "target/diagnostics"


def jupiter_sample(folder):
    """Les 96 premières images de MONO-01, en six prises contiguës, avec les UTC d'origine."""
    manifest = json.loads((root / "docs/PLAN-PLANETAIRE-V2-SER.json").read_text(encoding="utf-8"))
    entry = next(item for item in manifest if item["id"] == "MONO-01")
    local = diagnostics / "planetary-p0/corpus/ser-tests" / entry["source"].split("/")[-1]
    if local.is_file():
        data = local.read_bytes()
    else:
        data = subprocess.check_output(["curl", "-fsSL", "--proto", "=https", "--retry", "2",
                                        "--max-time", "90", "--max-filesize", str(entry["bytes"]), entry["source"]])
    if len(data) != entry["bytes"] or hashlib.sha256(data).hexdigest() != entry["sha256"]:
        raise ValueError("Empreinte de MONO-01 incorrecte")
    header = bytearray(data[:178])
    assert struct.unpack_from("<6I", header, 18) == (0, 0, 640, 480, 8, 100)
    struct.pack_into("<I", header, 38, 16)
    header[162:] = bytes(16)
    ticks = struct.unpack_from("<100Q", data, len(data) - 800)
    size = 16 * 640 * 480
    for i in range(6):
        pixels = data[178 + i * size:178 + (i + 1) * size]
        times = struct.pack("<16Q", *ticks[i * 16:(i + 1) * 16])
        (folder / f"part-{i + 1}.ser").write_bytes(header + pixels + times)
    return ticks, entry["sha256"]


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


def playback_report(series):
    """Conserver les intervalles de dessin sans inclure les chemins ni les images du lot."""
    data = series["playback"]
    intervals = data["intervalsMs"]
    assert data["visibility"] in ("visible", "hidden") and data["fps"] == 6
    assert len(intervals) >= 5 and all(math.isfinite(ms) and ms > 0 for ms in intervals)
    return {"visibility": data["visibility"], "fps": data["fps"], "intervalsMs": intervals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--corpus", action="store_true", help="Ajouter Jupiter P0 et le lot daté P4 (FFmpeg requis)")
    sources.add_argument("--sample", action="store_true", help="Tester le lot Jupiter MONO-01 (téléchargé si absent)")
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
    sys.path.insert(0, str(root / "scripts"))  # macos_dmg, importé par le contrôle du DMG
    verify_project = runpy.run_path(str(root / "scripts/test-macos-installer.py"))["verify_project"]
    review = runpy.run_path(str(root / "tools/planetary-p4/review.py"))
    if args.sample:
        timestamps, report["mono01Sha256"] = jupiter_sample(folder)
        review["mono_fixtures"](folder)
        series_path = folder / "part-1.ser"
    if args.corpus:
        source = diagnostics / "planetary-p0/jupiter-robin-1200.ser"
        p4 = diagnostics / "planetary-p4"
        case = next(c for c in json.loads((p4 / "cases.json").read_text(encoding="utf-8")) if c["id"] == "jup")
        series_path = p4 / case["folder"] / "series.json"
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
        live = run(lang, "planetary-live", complete)
        assert live["first"] != live["second"] and live["label"]
        stack = run(lang, "planetary-p2", complete)
        assert stack["cancelled"] and stack["local"]["frames"] == 120
        capture = source if args.corpus else complete
        balance = run(lang, "planetary-balance", capture)
        assert [s["rate"] for s in balance["samples"]] == [5, 10, 25, 50, 75, 100]
        verify_project(run(lang, "", legacy))
        finished = run(lang, "planetary-p3", capture)
        assert len(finished["halves"]) == 2 and Path(finished["writes"]["save"]).is_file()
        if args.corpus or args.sample:
            series = run(lang, "planetary-p4", series_path)
            if args.sample:
                rows = review["verify_exports"](series)
                assert [row["id"] for row in rows] == [5, 4, 3, 2, 1, 0]
                assert all(row["count"] == 4 for row in rows)
                review["verify_dates"](Path(series["index"]).parent, rows, timestamps, 16)
                review["verify_metadata"](Path(series["dest"]), [rows[i] for i in (0, 2, 3, 4, 5)])
                dates = [row["dates"]["mean"] for row in rows]
                assert dates == report.setdefault("meanUtc", dates)
                print(lang, "MONO-01", dates[0], dates[-1], "UTC, FITS, APNG OK", flush=True)
            else:
                review["verify_native"](case, series)
            # La zone Web exclut les décorations natives de la fenêtre 800 × 600.
            assert series["language"] == lang
            assert 740 <= series["width"] <= 800 and 500 <= series["height"] <= 600, (
                lang, series["width"], series["height"])
            report["viewport"] = [series["width"], series["height"]]
            report.setdefault("playback", {})[lang] = playback_report(series)
    (folder / "report.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
