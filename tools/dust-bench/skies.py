"""Vrais ciels en trois couleurs, à partir des poses par filtre de Moana.

Usage : skies.py [champ ...]   (tous par défaut)

Moana Project, Erellaz, CC BY 4.0. Quelques poses par filtre sont calibrées,
alignées puis réduites par blocs de 6 px. Seules ces cartes sont gardées.
NGC 6960, IC 5070, M1, M101 et la Tête de Cheval sont écartés : ils servent
à la note ou à l'examen.
"""

import json
import re
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from flats import OUT, STEP
from remote import RemoteZip

BASE = "https://erellaz.com/wp-content/uploads/"
TARGET = OUT.parent / "skies"
CACHE = Path(tempfile.gettempdir()) / "moana-masters"
OLD, NEW = "2022/12/Calibration_Masters_G90.zip", "2023/10/2023-10-01_Calibration.zip"
POSES = 8
NAMES = {"R": "R", "Red": "R", "G": "G", "Green": "G", "B": "B", "Blue": "B", "Ha": "Ha", "OIII": "OIII"}
# champ : (calibration, filtres, archives)
FIELDS = json.loads((Path(__file__).parent / "skies.json").read_text())
# Ciels de l'épreuve (trial.py) : jamais montrés à l'entraînement.
TRIAL = ("tulip-hoo", "tulip-rgb", "rosette-hoo", "m78", "ngc253", "ic443-hoo")


def kind(name):
    """Filtre lu dans le nom du fichier."""
    found = re.search(r"_(Red|Green|Blue|R|G|B|Ha|OIII)_", name, re.I)
    return found and NAMES[found[1] if found[1] in NAMES else found[1].capitalize()]


def data(raw):
    hdu = next(h for h in fits.open(BytesIO(raw)) if h.data is not None)
    return hdu.data.astype("f4"), hdu.header


def masters(archive):
    """Darks par durée et flats par filtre, gardés le temps du travail."""
    folder = CACHE / Path(archive).stem
    folder.mkdir(parents=True, exist_ok=True)
    if not (folder / "done").exists():
        remote = RemoteZip(BASE + archive)

        def save(name):
            if m := re.search(r"masterDark.*EXPOSURE-(\d+)", name):
                key = f"dark-{int(m[1])}"
            elif "masterFlat" in name and (m := re.search(r"FILTER-([A-Za-z]+)", name)):
                key = f"flat-{NAMES.get(m[1], m[1])}"
            else:
                return
            if not (folder / f"{key}.npy").exists():
                np.save(folder / f"{key}.npy", data(remote.read(name))[0])
                print(archive, key, flush=True)

        with ThreadPoolExecutor(4) as pool:
            list(pool.map(save, remote.names()))
        (folder / "done").touch()
    return folder


def spread(items, n):
    return [items[i] for i in np.unique(np.linspace(0, len(items) - 1, n).round().astype(int))]


def calibrate(raw, name, folder):
    image, _ = data(raw)
    # Les poses de 2022 n'ont ni durée ni filtre dans l'en-tête, le nom les donne toujours.
    seconds = round(float(re.search(r"_([\d.]+)s(?:ec)?_", name)[1]))
    dark = np.load(folder / f"dark-{seconds}.npy", mmap_mode="r")
    flat = np.load(folder / f"flat-{kind(name)}.npy", mmap_mode="r")
    dark = dark * (65535 if np.median(dark[::50, ::50]) < 1 else 1)
    # Un ou deux pixels morts valent zéro dans ces flats.
    return (image - dark) / np.maximum(flat / np.median(flat[::9, ::9]), 0.1)


def stars(image):
    """Étoiles en relief, sur une image quatre fois plus petite, pour aligner."""
    h, w = (n // 4 * 4 for n in image.shape)
    small = image[:h, :w].reshape(h // 4, 4, w // 4, 4).mean((1, 3))
    small = small - nd.uniform_filter(small, 25)
    noise = 1.4826 * np.median(np.abs(small))
    return np.clip(small / noise - 4, 0, 40)


def offset(reference, moving):
    """Décalage en pixels et netteté du pic de corrélation."""
    f = np.fft.rfft2(reference) * np.conj(np.fft.rfft2(moving))
    c = np.fft.irfft2(f / (np.abs(f) + 1e-3 * np.abs(f).max()), reference.shape)
    peak = np.unravel_index(c.argmax(), c.shape)
    out = []
    for axis, n in enumerate(c.shape):
        a, b, d = (c[tuple((p + k * (i == axis)) % c.shape[i] for i, p in enumerate(peak))] for k in (-1, 0, 1))
        fine = peak[axis] + 0.5 * (a - d) / (a - 2 * b + d)
        out.append(round(4 * (fine - n * (fine > n / 2))))
    return out, float(c.max() / c.std())


def move(image, by):
    """Décale d'un nombre entier de pixels, le vide devient inconnu."""
    out = np.full_like(image, np.nan)
    (a, b), (h, w) = by, image.shape
    out[max(a, 0) : h + min(a, 0), max(b, 0) : w + min(b, 0)] = image[
        max(-a, 0) : h + min(-a, 0), max(-b, 0) : w + min(-b, 0)
    ]
    return out


def reduce(image):
    h, w = (n // STEP * STEP for n in image.shape)
    blocks = image[:h, :w].reshape(h // STEP, STEP, w // STEP, STEP).swapaxes(1, 2)
    return np.median(blocks.reshape(h // STEP, w // STEP, -1), -1).astype("f4")


def field(name):
    target = TARGET / f"{name}.npz"
    if target.exists():
        return
    calibration, filters, archives = FIELDS[name]
    folder = masters({"old": OLD, "new": NEW}[calibration])
    remotes = [RemoteZip(BASE + a) for a in archives]
    reference, planes, info = None, [], {}
    for color in filters:
        found = sorted((n, i) for i, r in enumerate(remotes) for n in r.names() if n.endswith(("fit", "fits")) and kind(n) == color)
        chosen = spread(found, POSES)
        maps = []

        def load(item):
            try:
                image = calibrate(remotes[item[1]].read(item[0]), item[0], folder)
                return item[0], image.astype("f4"), stars(image)
            except Exception as error:
                print(name, item[0], "écartée :", error, flush=True)

        with ThreadPoolExecutor(5) as pool:
            for loaded in pool.map(load, chosen):
                if loaded is None:
                    continue
                path, image, points = loaded
                if reference is None:
                    reference = points
                tries = [offset(reference, p) for p in (points, points[::-1, ::-1])]
                side = tries[1][1] > tries[0][1]
                by, sure = tries[side]
                if sure < 12 or max(map(abs, by)) > 900:
                    print(name, path, f"mal alignée ({sure:.0f}, {by})", flush=True)
                    continue
                maps.append(reduce(move(image[::-1, ::-1] if side else image, by)))
        if len(maps) < 4:
            return print(name, color, "trop peu de poses", len(maps), flush=True)
        maps = np.stack(maps)
        level = np.nanmedian(maps, (1, 2))
        planes.append(np.nanmedian(maps + (np.median(level) - level)[:, None, None], 0))
        planes[-1][np.isnan(maps).any(0)] = np.nan
        info[color] = [len(maps), float(np.median(level))]
    planes = np.stack(planes)
    TARGET.mkdir(parents=True, exist_ok=True)
    np.savez_compressed(target, sky=planes, info=json.dumps(info))
    print(name, planes.shape, info, f"connu {100 * np.isfinite(planes).all(0).mean():.0f} %", flush=True)


if __name__ == "__main__":
    for name in sys.argv[1:] or FIELDS:
        try:
            field(name)
        except Exception as error:
            print(name, "ÉCHEC", repr(error), flush=True)
