"""Note la recherche de l'application, de bout en bout, sur les vrais empilements faits sans flat.

Usage : app.py [--on EMPILEMENT ...] [--board DOSSIER]
(`cargo build --release -p hp-dust-detect --example session`)

L'image est recadrée comme à l'étape 2, puis la séance de l'application propose et corrige.
Seules les zones cochées d'office comptent. Le corrigé vient des mêmes poses avec le flat.
"""

import argparse
import json
import subprocess
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from astropy.io import fits

from duo import REAL, STACKS
from flats import OUT
from maps import STEP
from prepare import reduce
from sky import alone, frame, shaded, stack
from whole import BUILT


def search(image, model):
    """Zones cochées, et image corrigée."""
    with tempfile.TemporaryDirectory() as out:
        pixels, request = Path(out) / "pixels.bin", Path(out) / "request.json"
        image.astype("<f4").tofile(pixels)
        ask = dict(pixels=str(pixels), width=image.shape[2], height=image.shape[1], out=out, model=model)
        request.write_text(json.dumps(ask | dict(steps=[dict(do="enable", id=9999, on=False)])))
        done = subprocess.run([BUILT / "session", request], check=True, capture_output=True).stdout
        fixed = np.fromfile(Path(out) / "steps-0.bin", "<f4").reshape(image.shape)
    return json.loads(done)["steps"][0]["selection"]["zones"], fixed


def grade(name):
    s = stack(name)
    truth, dust = s["truth"], alone(s["dust"])
    rows, cols = frame(np.load(OUT.parent / f"{name}.npz")["sky"])
    image = fits.getdata(OUT.parent / f"{name}.fits").astype("f4")
    image = image[:, rows.start * STEP : rows.stop * STEP, cols.start * STEP : cols.stop * STEP]
    y, x = np.indices(truth.shape)
    none = [np.zeros(truth.shape, bool)]
    near = np.any([np.hypot(x - a, y - b) < 1.3 * r for _, a, b, r in dust] or none, 0)
    out = []
    for model in ("v4", "v5"):
        found, fixed = search(image, model)
        fix = np.median(np.log(reduce(image)) - np.log(reduce(fixed)), 0)
        judged = []
        for z in found:
            disc = np.hypot(x - z["x"] / STEP, y - z["y"] / STEP) < z["radius"] / STEP
            depth, sign = shaded(truth, disc, near), 1 if z["sign"] == "bright" else -1
            around = np.hypot(x - z["x"] / STEP, y - z["y"] / STEP) < 1.4 * z["radius"] / STEP
            level = [np.sqrt(((m - np.median(m[~near]))[around] ** 2).mean()) for m in (truth - fix, truth)]
            judged.append(dict(x=round(z["x"]), y=round(z["y"]), r=round(z["radius"]), real=100 * depth, right=sign * depth > REAL, left=level[0] / level[1]))
        right = np.any([np.hypot(x - z["x"] / STEP, y - z["y"] / STEP) < z["r"] / STEP for z in judged if z["right"]] or none, 0)
        seen = sum(right[np.hypot(x - a, y - b) < 0.9 * r].mean() > 0.4 for _, a, b, r in dust)
        out.append(dict(name=name, model=model, zones=judged, seen=int(seen), dust=len(dust), image=image, fixed=fixed))
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--on", nargs="+", default=STACKS)
    parser.add_argument("--board", type=Path, help="écrit aussi les images avant et après")
    args = parser.parse_args()
    with ProcessPoolExecutor(3) as pool:
        rows = [r for part in pool.map(grade, args.on) for r in part]
    for model in ("v4", "v5"):
        mine = [r for r in rows if r["model"] == model]
        for r in mine:
            print(model, r["name"], f"vues {r['seen']}/{r['dust']}", *(f"[{z['x']},{z['y']} r{z['r']} {z['real']:+.2f} % {'juste' if z['right'] else 'FAUX'} reste {z['left']:.0%}]" for z in r["zones"]))
        zones = [z for r in mine for z in r["zones"]]
        good = [z["left"] for z in zones if z["right"]]
        print(model, "zones", len(zones), "fausses", len(zones) - len(good), "reste médian", f"{np.median(good):.0%}")
    if args.board:
        args.board.mkdir(parents=True, exist_ok=True)
        for r in rows:
            zones = [[z[k] for k in ("x", "y", "r", "right")] for z in r["zones"]]
            np.savez(args.board / f"{r['name']}-{r['model']}.npz", before=reduce(r["image"]), after=reduce(r["fixed"]), zones=np.array(zones).reshape(-1, 4))


if __name__ == "__main__":
    main()
