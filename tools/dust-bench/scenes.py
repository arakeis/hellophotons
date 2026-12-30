"""Vrais flats où poser les poussières simulées, avec leurs voisines masquées.

Usage : scenes.py

Seuls servent les jeux d'apprentissage sans aucun endroit jugé par Arnaud. Les
taches déjà présentes y sont repérées largement : l'entraînement ignore ces
zones, car leur vraie réponse est inconnue.
"""

import json
from concurrent.futures import ProcessPoolExecutor

import numpy as np

from clean import TARGET as CLEAN
from crops import ANSWERS
from flats import OUT, STEP, catalogue, pixels, relief
from maps import spots

TARGET = OUT.parent / "scenes.npz"


def unknown(z):
    """Zones où se trouve peut-être déjà une poussière."""
    y, x = np.indices(z.shape)
    mask = np.zeros(z.shape, bool)
    for _, cx, cy, r in spots(z, depth=0.0015, sure=10):
        mask |= np.hypot(x - cx, y - cy) < 1.35 * r + 1
    return mask


def scene(item):
    z = relief(pixels(OUT / f"{item['id']}.fits"), STEP).astype("f4")
    return item["id"], z, unknown(z)


def main():
    ready = dict(np.load(TARGET)) if TARGET.exists() else {}
    judged = {a["flat"] for a in json.loads(ANSWERS.read_text()).values()}
    ready = {k: v for k, v in ready.items() if k.split("/")[0] not in judged}
    for name, z in np.load(CLEAN).items():
        ready[f"moana-{name}/map"], ready[f"moana-{name}/unknown"] = z, np.abs(z) > 0.01
    wanted = [
        item
        for item in catalogue()
        if item["lot"] == "apprentissage"
        and not item.get("crowded")
        and item["id"] not in judged
        and f"{item['id']}/map" not in ready
        and (OUT / f"{item['id']}.json").exists()
    ]
    with ProcessPoolExecutor(5) as pool:
        for name, z, mask in pool.map(scene, wanted):
            print(name, f"{mask.mean():.0%} masqué", flush=True)
            ready[f"{name}/map"], ready[f"{name}/unknown"] = z, mask
    np.savez(TARGET, **ready)
    print(len(ready) // 2, "vrais fonds")


if __name__ == "__main__":
    main()
