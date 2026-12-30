"""Essaie le duo : le réseau trouve les ombres, le moteur de l'application les mesure et les corrige.

Usage : duo.py RÉSEAU [RÉSEAU ...] [--on EMPILEMENT ...]

Pour chaque zone du réseau, écart restant (100 % = rien fait) face au corrigé tiré du flat, selon :
- moteur : couronne mesurée au centre du réseau, au rayon le plus net ;
- croix : recherche habituelle sous une croix posée au même endroit ;
- main : réglage de départ, sans mesure fiable ;
- carte : correction dessinée par le réseau lui-même.
"""

import argparse
import json
import subprocess
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import torch
from astropy.io import fits
from scipy import ndimage as nd

from flats import OUT
from judge import load
from maps import STEP
from prepare import reduce
from sky import alone, frame, look, mend, shaded, stack, zones
from whole import BUILT

STACKS = "ngc6960-est ngc6960-deux ic5070-n1-est ic5070-n1-ouest ic5070-n2-est ic443 ngc2264 sh2129-3 sh2129-6".split()
SIZES = (0.8, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5)
REAL = 0.002


def play(image, steps):
    """Rejoue des gestes dans la séance de l'application, toutes propositions décochées."""
    with tempfile.TemporaryDirectory() as out:
        pixels, request = Path(out) / "pixels.bin", Path(out) / "request.json"
        image.astype("<f4").tofile(pixels)
        ask = dict(pixels=str(pixels), width=image.shape[2], height=image.shape[1], pattern=None, out=out)
        empty = [dict(do="enable", id=i, on=False) for i in range(1, 60)]
        request.write_text(json.dumps(ask | dict(steps=empty + steps)))
        done = subprocess.run([BUILT / "session", request], check=True, capture_output=True).stdout
        fixed = np.fromfile(Path(out) / "steps-0.bin", "<f4").reshape(image.shape)
    return json.loads(done)["steps"][len(empty) :], fixed


def tune(place, method):
    return dict(do="tune", at=[float(v) for v in place], method=method)


def left(truth, fix, x, y, r):
    """Relief restant dans la zone et son pourtour, le niveau du ciel voisin ne compte pas."""
    v, u = np.indices(truth.shape)
    d = np.hypot(u - x, v - y) / r
    inside, sky = d < 1.4, (d > 1.6) & (d < 2.2)
    rms = lambda m: np.sqrt(((m[inside] - np.median(m[sky])) ** 2).mean())
    return float(rms(truth - fix) / rms(truth))


def trial(job):
    net, name = job
    torch.set_num_threads(1)
    s = stack(name)
    truth, dust = s["truth"], alone(s["dust"])
    image = fits.getdata(OUT.parent / f"{name}.fits").astype("f4")
    rows, cols = frame(np.load(OUT.parent / f"{name}.npz")["sky"])
    lost, dark, _ = look(load(net), s["bare"])
    y, x = np.indices(truth.shape)
    near = np.any([np.hypot(x - a, y - b) < 1.3 * r for _, a, b, r in dust] or [np.zeros(truth.shape, bool)], 0)
    before = np.log(reduce(image)[:, rows, cols])
    out = []
    for zone in zones(dark, 0.95):
        b, a = nd.center_of_mass(zone)
        r = np.sqrt(zone.sum() / np.pi)
        row = dict(net=net, name=name, x=round(a), y=round(b), r=round(r, 1), real=100 * shaded(truth, zone, near))
        row["carte"] = left(truth, mend(lost, [zone]), a, b, r)
        place = ((a + cols.start + 0.5) * STEP - 0.5, (b + rows.start + 0.5) * STEP - 0.5)
        undo = dict(do="undo")
        steps = [s for k in SIZES for s in (tune((*place, k * r * STEP), "measured"), undo)]
        # Une annulation après un refus n'a rien à défaire : ne pas la compter.
        answers = play(image, steps)[0][::2]
        fits_ = [
            (z["score"], k) for k, got in zip(SIZES, answers) if got["answer"] for z in got["selection"]["zones"][-1:]
        ]
        ways = {"croix": [dict(do="point", at=[*place, 0])], "main": [tune((*place, r * STEP), "manual")]}
        if fits_:
            row["taille"] = max(fits_)[1]
            ways["moteur"] = [tune((*place, max(fits_)[1] * r * STEP), "measured")]
        for way, asked in ways.items():
            answer, fixed = play(image, asked)
            if answer[0]["answer"]:
                after = np.log(reduce(fixed)[:, rows, cols])
                row[way] = left(truth, np.median(before - after, 0), a, b, r)
        out.append(row)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--on", nargs="+", default=STACKS)
    args = parser.parse_args()
    with ProcessPoolExecutor(5) as pool:
        rows = [r for part in pool.map(trial, [(n, s) for n in args.names for s in args.on]) for r in part]
    ways = ("moteur", "croix", "main", "carte")
    for r in rows:
        cells = " ".join(f"{w} {r[w]:4.0%}" if w in r else f"{w}   — " for w in ways)
        print(f"{r['net']} {r['name']:16} {r['x']:4} {r['y']:4} r {r['r']:4} vrai {r['real']:5.2f} %  {cells}  taille {r.get('taille', '—')}")
    for net in args.names:
        good = [r for r in rows if r["net"] == net and r["real"] < -100 * REAL and not r["name"].startswith("sh2")]
        print(net, len(good), "justes", {w: (len(v), round(float(np.median(v)), 2)) for w in ways if (v := [r[w] for r in good if w in r])})


if __name__ == "__main__":
    main()
