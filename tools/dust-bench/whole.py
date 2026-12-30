"""Essaie un réseau sur une image entière empilée, à côté du détecteur livré.

Usage : whole.py IMAGE.fits RÉSEAU [RÉSEAU ...] [--sure 0.95] [--lift] [--out DOSSIER]

Écrit zones.json, l'image corrigée par chaque réseau et celle du détecteur livré
(`cargo build --release -p hp-dust-detect --example reference --example session`).
--lift : une image dont le fond de ciel a été retiré, ou déjà étirée, montre des ombres et un
grain bien plus forts que ceux appris. Un socle ajouté puis retiré ramène le grain
à LEVEL. Diagnostic seulement, la règle n'est pas validée.
Sans corrigé : seul l'œil peut dire si une zone est juste.
"""

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from bank import views
from flats import OUT
from judge import load
from maps import STEP
from paste import grain, prepare
from prepare import ROOT, reduce
from sky import look, mend, zones

LEVEL = 0.01  # grain de la vue grise, au milieu de ce que l'entraînement montre
BUILT = ROOT / "target/release/examples"


def covered(light):
    """Cadre où l'image existe. Elle est déjà recadrée : aucune marge en plus."""
    ok = (np.isfinite(light) & (light > 0)).all(0)
    ys, xs = (np.flatnonzero(ok.mean(a) > 0.98) for a in (1, 0))
    return slice(ys[0], ys[-1] + 1), slice(xs[0], xs[-1] + 1)


def pedestal(light):
    """Socle par couleur qui ramène le grain de la vue grise à LEVEL. Zéro s'il est déjà plus faible."""
    middle = np.nanmedian(light, (1, 2), keepdims=True)
    # Le grain est fin : inutile de retirer le vignetage pour le mesurer.
    for share in np.concatenate([[0], np.geomspace(0.1, 100, 31)]):
        if grain(np.log((light + share * middle).clip(1e-6)).mean(0)) <= LEVEL:
            break
    return share * middle


def spread(fix, frame, shape):
    """Carte en blocs, ramenée aux pixels de l'image."""
    full = np.zeros([n // STEP for n in shape], "f4")
    full[frame] = fix
    where = np.meshgrid(*((np.arange(n, dtype="f4") + 0.5) / STEP - 0.5 for n in shape), indexing="ij")
    return nd.map_coordinates(full, where, order=1, mode="nearest")


def search(network, image, limit, lift=False):
    """Zones retenues, en pixels, et image corrigée."""
    light = reduce(image)
    frame = covered(light)
    light = light[:, *frame]
    base = pedestal(light) if lift else np.zeros((3, 1, 1), "f4")
    lost, dark, bright = look(network, views(prepare(np.log((light + base).clip(1e-6)))))
    found, kept = [], []
    for kind, sure in (("ombre", dark), ("halo", bright)):
        for zone in zones(sure, limit):
            kept.append(zone)
            y, x = nd.center_of_mass(zone)
            size = np.sqrt(zone.sum() / np.pi)
            place = dict(x=(x + frame[1].start + 0.5) * STEP, y=(y + frame[0].start + 0.5) * STEP, r=size * STEP)
            deep = -100 * float(np.percentile(lost[zone], 10 if kind == "ombre" else 90))
            found.append(dict(kind=kind, **{k: round(float(v)) for k, v in place.items()}, percent=round(deep, 2), sure=round(float(sure[zone].max()), 3)))
    return found, ((image + base) / np.exp(spread(mend(lost, kept), frame, image.shape[1:])) - base).astype("f4")


def delivered(image, out):
    """Zones cochées d'office par le détecteur de l'application, et son image corrigée."""
    pixels = out / "pixels.bin"
    image.astype("<f4").tofile(pixels)
    ask = dict(pixels=str(pixels), width=image.shape[2], height=image.shape[1], pattern=None, out=str(out))
    request = out / "request.json"

    def run(name, **more):
        request.write_text(json.dumps(ask | more))
        return json.loads(subprocess.run([BUILT / name, request], check=True, capture_output=True).stdout)

    found = run("reference", cases=[dict(mode="auto", diffuse=False)])["cases"][0]["zones"]
    run("session", steps=[])
    fixed = np.fromfile(out / "steps-0.bin", "<f4").reshape(image.shape)
    for path in (pixels, request, out / "steps-0.bin"):
        path.unlink()
    return found, fixed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--sure", type=float, default=0.95)
    parser.add_argument("--lift", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    out = args.out or OUT.parent / "entieres" / args.image.stem
    out.mkdir(parents=True, exist_ok=True)
    image = fits.getdata(args.image).astype("f4")
    report = {}
    for name in args.names:
        report[name], fixed = search(load(name), image, args.sure, args.lift)
        fits.writeto(out / f"{name}.fits", fixed, overwrite=True)
    if not args.lift:
        report["livré"], fixed = delivered(image, out)
        fits.writeto(out / "livre.fits", fixed, overwrite=True)
    (out / "zones.json").write_text(json.dumps(report, indent=1, ensure_ascii=False))
    for name, found in report.items():
        print(name, len(found), "zones")
        for z in found:
            print("  ", {k: z[k] for k in ("kind", "x", "y", "r", "radius", "sign", "percent", "sure", "score") if k in z})


if __name__ == "__main__":
    main()
