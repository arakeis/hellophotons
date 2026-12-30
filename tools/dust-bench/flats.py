"""Prépare les flats à valider : un master, une vue en gris et des cercles proposés.

Usage : flats.py [jeu ...]   (tous ceux de catalogue.json par défaut)

Les jeux viennent des archives publiques citées dans le catalogue, ou du disque
d'Arnaud (variable DUST_DISK). Rien n'est modifié à la source. Les coordonnées
sont en pixels du flat, première ligne du FITS en haut.
"""

import json
import os
import struct
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor
from io import BytesIO
from pathlib import Path

import numpy as np
from astropy.io import fits

from maps import STEP, blocks, flatten, spots
from remote import RemoteZip, fetch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "target/diagnostics/dust-bench/flats"
DISK = Path(os.environ.get("DUST_DISK", "/Volumes/SD Orange"))
VIEW = 4  # pixels du flat par pixel de la vue
RANGE = 0.02  # écart au gris moyen qui donne le noir ou le blanc


def catalogue():
    return json.loads((HERE / "catalogue.json").read_text())


def pixels(source):
    with fits.open(source, memmap=False) as f:
        return f[0].data.astype("f4").squeeze()


def unpack(data):
    """Fichier FITS de l'ESO, compressé au vieux format « .Z » que gzip sait lire."""
    if data[:2] == b"\x1f\x9d":
        data = subprocess.run(["gzip", "-dc"], input=data, capture_output=True, check=True).stdout
    return pixels(BytesIO(data))


def trim(view):
    """Retire les bandes non éclairées du bord, qui donnent le niveau noir."""
    level = np.median(view)
    rows, cols = (np.median(view, axis) > 0.5 * level for axis in (1, 0))
    y, x = (np.flatnonzero(lit) for lit in (rows, cols))
    dark = np.concatenate([view[~rows].ravel(), view[:, ~cols].ravel()])
    black = np.median(dark) if dark.size > 1000 else 0
    # Deux pixels de garde : la limite n'est pas toujours franche.
    return view[y[0] + 2 : y[-1] - 1, x[0] + 2 : x[-1] - 1] - (black if black < 0.1 * level else 0)


def frames(item):
    """Vues du jeu, niveau noir retiré."""
    if "files" in item:
        views = [unpack(fetch(url)) for url in item["files"]]
        # Certaines vues ne lisent qu'un petit carré du capteur.
        full = max(v.size for v in views)
        views = [trim(v) for v in views if v.size == full]
        h, w = (min(v.shape[k] for v in views) for k in (0, 1))
        views = [v[:h, :w] for v in views]
        if min(h, w) < 900:
            raise ValueError(f"vues trop petites : {w} × {h}")
        # Flats de crépuscule : écarter les vues trop sombres ou proches de la saturation.
        good = [v for v in views if 3000 < np.median(v) < 55000]
        if len(good) < 4:
            raise ValueError(f"{len(good)} vues bien exposées seulement")
        return good
    if url := item.get("archive"):
        flats = RemoteZip(url)
        blacks = RemoteZip(item["blackArchive"]) if "blackArchive" in item else flats
        views = [pixels(BytesIO(data)) for data in flats.read_all(item["flats"])]
        dark = [pixels(BytesIO(data)) for data in blacks.read_all(item["blacks"])]
    else:
        views, dark = ([pixels(DISK / name) for name in item[key]] for key in ("flats", "blacks"))
    black = np.median(dark, 0)
    signal = min(np.median(v - black) for v in views)
    if signal < 200:
        raise ValueError(f"flat trop faible : {signal:.0f} au-dessus du noir")
    # Des flats rangés par erreur avec les darks fausseraient toutes les profondeurs.
    levels = [np.median(d) for d in dark]
    if max(levels) - min(levels) > 0.05 * signal:
        raise ValueError("les noirs ne se ressemblent pas : certains sont éclairés")
    return [v - black for v in views]


def master(item):
    views = np.stack(frames(item))
    level = np.median(views[:, ::9, ::9], (1, 2))
    if level.min() <= 0:
        raise ValueError("flat sans signal")
    # Toutes les vues au même niveau avant la médiane.
    return np.median(views / level[:, None, None], 0), level


def png(image, path):
    """Gris (h, w) ou couleur (h, w, 3) en 8 bits, sans dépendance."""
    h, w = image.shape[:2]
    rows = b"".join(b"\0" + row.tobytes() for row in image)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    head = struct.pack(">IIBBBBB", w, h, 8, 0 if image.ndim == 2 else 2, 0, 0, 0)
    body = chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + body)


def relief(flat, step):
    return flatten(np.log(np.maximum(blocks(flat, step), 1e-3)), 360 // step)


def prepare(item):
    target = OUT / f"{item['id']}.json"
    if target.exists():
        return f"{item['id']} déjà prêt"
    path = OUT / f"{item['id']}.fits"
    if path.exists():
        flat, level = pixels(path), None
    else:
        flat, level = master(item)
        fits.writeto(path, flat.astype("f4"))
    view = np.clip(0.5 + relief(flat, VIEW) / (2 * RANGE), 0, 1)
    png((view * 255).round().astype("u1"), OUT / f"{item['id']}.png")
    found = spots(relief(flat, STEP))
    points = [
        dict(x=round((x + 0.5) * STEP), y=round((y + 0.5) * STEP), r=round(r * STEP), depth=round(float(d), 5))
        for d, x, y, r in found
    ]
    size = dict(width=view.shape[1] * VIEW, height=view.shape[0] * VIEW)
    # Écrit en dernier : sa présence dit que tout le reste est complet.
    target.write_text(json.dumps(dict(id=item["id"], **size, points=points)))
    return f"{item['id']} {flat.shape} niveau {None if level is None else level.round()} : {len(points)} cercles"


def attempt(item):
    try:
        return prepare(item)
    except Exception as error:  # Un jeu illisible n'arrête pas les autres.
        return f"{item['id']} ÉCHEC {error!r}"


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    wanted = [c for c in catalogue() if not sys.argv[1:] or c["id"] in sys.argv[1:]]
    with ProcessPoolExecutor(4) as pool:
        for line in pool.map(attempt, sorted(wanted, key=lambda c: "archive" in c or "files" in c)):
            print(line, flush=True)
