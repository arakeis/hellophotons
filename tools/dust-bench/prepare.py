"""Prépare le corrigé : mêmes poses empilées sans puis avec flat.

Usage : prepare.py [série ...]   (toutes par défaut)

Les flats servent à noter le détecteur. Il ne les voit jamais.
Seule l'image « sans » est gardée en entier. Le rapport avec/sans est réduit
par blocs de 6 px, comme les cartes du détecteur.
"""

import json
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from astropy.io import fits

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/diagnostics/dust-bench"
SD = Path("/Volumes/SD Orange")
WE, VEIL = SD / "weastro2026", SD / "veilneb04102026"
TWINS = ROOT / "target/release/examples/twins"
STEP = 6

# Flats de ciel ou d'écran pris au plus près de chaque nuit, tous à 800 mm.
FLATS = {
    "0911": (WE / "Flat", lambda h: h["DATE-OBS"][:10] == "2026-09-11" and h["EXPTIME"] < 0.01),
    "0912": (VEIL / "Flats/L Pro", lambda h: h["EXPTIME"] < 0.015),
    "1005": (VEIL / "good flat", lambda h: True),
}
BLACKS = {
    "0911": (VEIL / "DarkFlat", lambda h: h["EXPTIME"] < 0.01),
    "0912": (VEIL / "DarkFlat", lambda h: h["EXPTIME"] < 0.01),
    "1005": (VEIL / "good dark flat", lambda h: True),
}
DARKS = {
    120: (WE / "Dark", lambda h: round(h["EXPTIME"]) == 120 and h["GAIN"] == 121),
    180: (WE / "Dark/180S", lambda h: round(h["EXPTIME"]) == 180),
    300: (VEIL / "Dark", lambda h: round(h["EXPTIME"]) == 300),
}
IC1, IC2 = WE / "IC_5070/Light", WE / "IC_5070/Lights 2e nuit"
IRIS, NGC = WE / "NGC_7023/Light", VEIL / "NGC_6960/Light/L Extreme"
# nom : (dossier, côtés de la monture, flat, temps de pose)
SERIES = {
    "ic5070-n1-est": (IC1, "EAST", "0911", 120),
    "ic5070-n1-ouest": (IC1, "WEST", "0911", 120),
    "ic5070-n2-est": (IC2, "EAST", "0911", 120),
    "ngc7023-est": (IRIS, "EAST", "0912", 180),
    "ngc7023-ouest": (IRIS, "WEST", "0912", 180),
    "ngc7023-deux": (IRIS, "EAST WEST", "0912", 180),
    "ngc6960-est": (NGC, "EAST", "1005", 300),
    "ngc6960-deux": (NGC, "EAST WEST", "1005", 300),
}
POSES = 24


def files(folder):
    found = [p for p in sorted(folder.glob("*.fit*")) if not p.name.startswith("._")]
    # Une copie interrompue laisse un fichier plus court que les autres.
    full = max((p.stat().st_size for p in found), default=0)
    return [p for p in found if p.stat().st_size == full]


def spread(items, n):
    """Répartit le choix sur toute la nuit."""
    if len(items) <= n:
        return items
    return [items[i] for i in np.linspace(0, len(items) - 1, n).round().astype(int)]


def median_of(source, n=24):
    folder, keep = source
    paths = spread([p for p in files(folder) if keep(fits.getheader(p))], n)
    with ThreadPoolExecutor(4) as pool:
        stack = np.stack(list(pool.map(lambda p: fits.getdata(p).astype("f4"), paths)))
    return stack, paths


def clean_header(path):
    header = fits.getheader(path)
    for name in ("BZERO", "BSCALE"):
        header.remove(name, ignore_missing=True)
    return header


def master_flat(key):
    target = OUT / f"flat-{key}.fits"
    if target.exists():
        return target
    black = np.median(median_of(BLACKS[key], 15)[0], 0)
    stack, paths = median_of(FLATS[key])
    stack -= black
    level = np.median(stack[:, ::9, ::9], (1, 2))
    if (level > 60000).any():
        raise SystemExit(f"Flats saturés : {key}")
    # Chaque flat au même niveau avant la médiane.
    stack *= (level.mean() / level)[:, None, None]
    flat = np.median(stack, 0)
    fits.writeto(target, flat, clean_header(paths[0]))
    print(f"flat {key} : {len(paths)} vues, niveau {level.mean():.0f}", flush=True)
    return target


def master_dark(exposure):
    target = OUT / f"dark-{exposure}.fits"
    if not target.exists():
        stack, paths = median_of(DARKS[exposure], 20)
        fits.writeto(target, np.median(stack, 0), clean_header(paths[0]))
        print(f"dark {exposure} s : {len(paths)} vues", flush=True)
    return target


def reduce(planes):
    """Médiane par bloc et par canal, sans pixel noir du bord."""
    c, h, w = planes.shape
    h, w = h // STEP * STEP, w // STEP * STEP
    q = planes[:, :h, :w].reshape(c, h // STEP, STEP, w // STEP, STEP).swapaxes(2, 3)
    return np.median(q.reshape(c, h // STEP, w // STEP, -1), -1)


def series(name):
    done = OUT / f"{name}.npz"
    if done.exists():
        return print(name, "déjà prêt")
    folder, sides, flat, exposure = SERIES[name]
    lights = []
    for side in sides.split():
        found = [
            p
            for p in files(folder)
            if (h := fits.getheader(p)).get("PIERSIDE") == side and h["FILTER"] in ("L", "L Extreme")
        ]
        lights += spread(found, POSES // len(sides.split()))
    work = OUT / "work" / name
    work.mkdir(parents=True, exist_ok=True)
    request = work / "recette.json"
    request.write_text(
        json.dumps(
            {
                "lights": [str(p) for p in lights],
                "dark": str(master_dark(exposure)),
                "flat": str(master_flat(flat)),
                "folder": str(work),
            }
        )
    )
    run = subprocess.run([TWINS, request], capture_output=True, text=True)
    if run.returncode:
        return print(name, "ÉCHEC", run.stderr[-600:], flush=True)
    bare, flatted = (json.loads(line) for line in run.stdout.splitlines())
    if bare["bounds"] != flatted["bounds"] or bare["poses"] != flatted["poses"]:
        return print(name, "ÉCHEC géométries différentes", bare, flatted, flush=True)
    a, b = (fits.getdata(r["fits"]).astype("f4") for r in (bare, flatted))
    ra, rb = reduce(a), reduce(b)
    with np.errstate(all="ignore"):
        truth = np.log(ra) - np.log(rb)
    (OUT / f"{name}.fits").write_bytes(Path(bare["fits"]).read_bytes())
    np.savez_compressed(done, truth=truth.astype("f4"), sky=ra, clean=rb, info=json.dumps(bare))
    shutil.rmtree(work)  # Dossier créé plus haut, ne contient que ces deux calculs.
    print(name, a.shape, bare["poses"], "poses,", bare["ms"] + flatted["ms"], "ms", flush=True)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or SERIES:
        series(name)
