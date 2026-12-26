"""Comparer le portage Rust (hp-dust-detect) au moteur Python, sur les mêmes pixels.

cargo build --release -p hp-dust-detect --example reference
python compare_rust.py image.fits [--mode auto missing] [--diffuse] [--point X Y] [--marker X Y R]
"""

import argparse
import json
import subprocess
import tempfile
import time
from pathlib import Path

import numpy as np

import dust
from image_io import bayer_pattern, read_image

ROOT = Path(__file__).resolve().parents[2]


def python_case(image, pattern, maps, case):
    began = time.perf_counter()
    original = (image, pattern)
    zones = dust.detect(maps, case["mode"], "v4", case["diffuse"], original=original)
    elapsed = round(1000 * (time.perf_counter() - began))
    marks = dust.assist(
        *maps, *dust.weights("v4"), case["mode"], zones, case["points"], case["diffuse"], original=original
    )
    markers = [dust.measure_marker(original, zones, case["mode"], *m) for m in case["markers"]]
    refits = [
        dust.refit(maps, dust.weights("v4"), case["mode"], zones, zones[int(p[0]) - 1], p[1], p[2],
                   case["diffuse"], original=original, radius=p[3] if len(p) > 3 else None)
        for p in case["refits"](zones)
    ]
    case["refits"] = case["refits"](zones)
    return dict(zones=zones, marks=marks, markers=markers, refits=refits, ms=elapsed)


def moves(zones):
    """Déplacer et redimensionner les premières zones, comme le ferait l'utilisateur."""
    out = []
    for z in zones[:8]:
        i, x, y, r = z["id"], z["x"], z["y"], z["radius"]
        out += [[i, x + 0.08 * r, y - 0.05 * r], [i, x, y, 1.15 * r], [i, x - 0.1 * r, y, 0.85 * r]]
    return out


def gap(a, b):
    """Écart entre deux mesures : position et rayon en pixels, gain en pourcentage."""
    if a is None or "x" not in b:
        return None if a is None and "x" not in b else "décision"
    if a["sign"] != b["sign"] or any((a.get(k) is None) != (b.get(k) is None)
                                      for k in ("inner_radius", "log_harmonics", "halo_offset")):
        return "nature"
    place = max(abs(a[k] - b[k]) for k in ("x", "y", "radius"))
    gain = 100 * np.abs(np.subtract(a["log_profile"], b["log_profile"])).max()
    if a.get("log_harmonics"):
        gain = max(gain, 100 * np.abs(np.subtract(a["log_harmonics"], b["log_harmonics"])).max())
    return place, gain, abs(a["score"] - b["score"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("file", type=Path)
    p.add_argument("--mode", nargs="+", default=["auto", "missing"])
    p.add_argument("--point", nargs=2, type=float, action="append", default=[])
    p.add_argument("--marker", nargs=3, type=float, action="append", default=[])
    p.add_argument("--diffuse", action="store_true")
    args = p.parse_args()
    image, header = read_image(args.file)
    pattern = bayer_pattern(image, header)
    image = np.ascontiguousarray(image, dtype="<f4")
    began = time.perf_counter()
    maps = dust.prepare(image, pattern)
    prepared = round(1000 * (time.perf_counter() - began))
    cases = [dict(mode=m, diffuse=args.diffuse, points=args.point, markers=args.marker, refits=moves)
             for m in args.mode]
    expected = [python_case(image, pattern, maps, c) for c in cases]
    h, w = image.shape[-2:]
    with tempfile.TemporaryDirectory() as tmp:
        pixels = Path(tmp) / "pixels.bin"
        image.tofile(pixels)
        request = Path(tmp) / "request.json"
        request.write_text(json.dumps(dict(pixels=str(pixels), width=w, height=h, pattern=pattern, cases=cases)))
        program = ROOT / "target/release/examples/reference"
        found = json.loads(subprocess.run([program, request], check=True, capture_output=True).stdout)
    print(f"{args.file.name} · {w} × {h} · cartes {prepared} ms en Python, {found['prepareMs']} ms en Rust")
    failed = False
    for case, a, b in zip(cases, expected, found["cases"]):
        print(f"  {case['mode']}{' diffus' if args.diffuse else ''} · {len(a['zones'])} zones en Python "
              f"({a['ms']} ms), {len(b['zones'])} en Rust ({b['ms']} ms)")
        failed |= len(a["zones"]) != len(b["zones"])
        for key in ("zones", "markers", "refits"):
            gaps = [gap(u, v) for u, v in zip(a[key], b[key])]
            wrong = [(i, g) for i, g in enumerate(gaps) if isinstance(g, str)]
            values = np.array([g for g in gaps if isinstance(g, tuple)])
            refused = sum(g is None for g in gaps)
            if gaps:
                text = "aucune mesure" if not len(values) else (
                    "écarts max {:.4f} px, gain {:.4f} %, score {:.5f}".format(*values.max(axis=0)))
                print(f"    {key} : {len(values)} mesures, {refused} refus communs, {text}")
            for i, g in wrong:
                failed = True
                print("    DIFFÉRENT", key, i, g, a[key][i], b[key][i])
        for u, v in zip(a["marks"], b["marks"]):
            same = (u["id"] == v["id"] and
                    (u["status"] == v["status"] or u.get("reason") == v["status"]))
            failed |= not same
            print("    croix", "identique" if same else "DIFFÉRENTE", u, v)
    raise SystemExit(failed)


if __name__ == "__main__":
    main()
