"""Prépare le corrigé d'un couple déjà empilé : mêmes poses, sans puis avec flat.

Usage : pairs.py NOM SANS.fits AVEC.fits

Même sortie que prepare.py, utilisable par sky.py. Le bilan de l'empilement, à côté
du FITS, donne sa place : seule la partie commune aux deux est gardée. Regarder l'image
avec flat avant de s'y fier : un flat mal calibré fausse le corrigé.
"""

import json
import sys
from pathlib import Path

import numpy as np
from astropy.io import fits

from prepare import OUT, reduce


def common(images, places):
    """Même rectangle du ciel dans les deux images, d'après l'origine de chacune."""
    left, top = (max(p[k] for p in places) for k in ("x", "y"))
    right = min(p["x"] + i.shape[2] for i, p in zip(images, places))
    bottom = min(p["y"] + i.shape[1] for i, p in zip(images, places))
    return [i[:, top - p["y"] : bottom - p["y"], left - p["x"] : right - p["x"]] for i, p in zip(images, places)]


def pair(bare, flatted):
    sky, clean = reduce(bare), reduce(flatted)
    with np.errstate(all="ignore"):
        truth = np.log(sky) - np.log(clean)
    return dict(truth=truth.astype("f4"), sky=sky, clean=clean)


def main():
    name, *paths = sys.argv[1:]
    bare, flatted = (fits.getdata(Path(p)).astype("f4") for p in paths)
    places = [json.loads((Path(p).parent / "bilan.hpstack.json").read_text())["preparation"]["bounds"] for p in paths]
    bare, flatted = common((bare, flatted), places)
    np.savez_compressed(OUT / f"{name}.npz", **pair(bare, flatted))
    # Les places de sky.py se rapportent à cette image.
    fits.writeto(OUT / f"{name}.fits", bare, overwrite=True)
    print(name, bare.shape)


if __name__ == "__main__":
    main()
