"""Découpe les flats en morceaux qui montrent une poussière au plus.

Usage : crops.py

Un morceau est centré sur une tache isolée trouvée par flats.py, ou sur un
endroit vide. Une même poussière vue à plusieurs dates n'est montrée qu'une fois.
"""

import base64
import hashlib
import json
import os
from functools import lru_cache

import numpy as np
from scipy import ndimage as nd

from flats import HERE, OUT, catalogue, pixels, png
from maps import STEP, blocks, flatten

TARGET = OUT.parent / "crops.json"
ANSWERS = HERE / "validation/crops.json"
DUEL = HERE / "validation/duel.json"
FIELD = 6  # largeur du morceau, en rayons
WIDE = 1600  # largeur de la vue large, en pixels du flat
CELLS = 160  # finesse voulue pour la vue
WIDEST = 0.45  # part du flat au-delà de laquelle un morceau n'en est plus un
EMPTY = 5  # un endroit vide pour tant de taches


def apart(a, b):
    return np.hypot(a["x"] - b["x"], a["y"] - b["y"])


def isolated(p, points, width, height):
    inside = min(p["x"], p["y"], width - p["x"], height - p["y"]) > p["r"]
    small = FIELD * p["r"] < WIDEST * min(width, height)
    return inside and small and all(p is q or apart(p, q) > 2.2 * p["r"] + q["r"] for q in points)


def empty(points, count, width, height, seed):
    """Endroits sans tache proposée, de tailles prises parmi celles du flat."""
    rng, found = np.random.default_rng(seed), []
    for _ in range(400):
        if len(found) == count:
            break
        r = int(rng.choice([p["r"] for p in points]))
        if FIELD * r >= WIDEST * min(width, height):
            continue
        p = dict(x=int(rng.integers(2 * r, width - 2 * r)), y=int(rng.integers(2 * r, height - 2 * r)), r=r)
        if all(apart(p, q) > 1.5 * r + 1.2 * q["r"] for q in points + found):
            found.append(p)
    return found


def even(flat):
    """Flat sans son vignetage, à pleine définition."""
    small = np.log(np.maximum(blocks(flat), 1e-3))
    wide = small - flatten(small)
    y, x = ((np.arange(n) + 0.5) / STEP - 0.5 for n in flat.shape)
    grid = np.meshgrid(y, x, indexing="ij")
    return flat / np.exp(nd.map_coordinates(wide, grid, order=1, mode="nearest"))


def view(flat, p, field=0):
    """Morceau en gris, pente retirée, contraste réglé de la même façon pour tous."""
    half = max(120, FIELD * p["r"] / 2, field / 2)
    step = max(2, 2 * round(half / CELLS))  # Pair : chaque bloc réunit toutes les couleurs.
    n = int(half // step)
    y, x = (int(v) // 2 * 2 - n * step for v in (p["y"], p["x"]))
    rows, cols = (np.arange(start, start + 2 * n * step) for start in (y, x))
    known = ((rows >= 0) & (rows < flat.shape[0]))[:, None] & ((cols >= 0) & (cols < flat.shape[1]))
    part = flat[np.clip(rows, 0, flat.shape[0] - 1)][:, np.clip(cols, 0, flat.shape[1] - 1)]
    cells = np.log(np.maximum(part.reshape(2 * n, step, 2 * n, step).mean((1, 3)), 1e-3))
    seen = known.reshape(2 * n, step, 2 * n, step).all((1, 3))
    v, u = np.mgrid[-n:n, -n:n] * step
    around = seen & (np.hypot(u, v) > 1.4 * p["r"])
    plane = np.stack([np.ones_like(u), u, v], -1).astype(float)
    cells -= plane @ np.linalg.lstsq(plane[around], cells[around], rcond=None)[0]
    # Le grain cache les anneaux pâles : adoucir sans toucher aux formes.
    cells = nd.gaussian_filter(np.where(seen, cells, 0), 1.6)
    low, high = np.percentile(cells[seen], [0.5, 99.5])
    spread = max(high, -low, 0.004)
    if field:  # Une poussière très sombre ne doit pas éteindre toute la vue large.
        spread = min(spread, 0.02)
    return np.where(seen, np.clip(0.5 + cells / (2 * spread), 0, 1), 0.5), 2 * n * step


def encode(image):
    path = OUT / f"morceau-{os.getpid()}.png"  # Plusieurs découpes peuvent tourner ensemble.
    png((image * 255).round().astype("u1"), path)
    coded = base64.b64encode(path.read_bytes()).decode()
    path.unlink()
    return coded


def neutral(where, turn=0):
    """Identifiant stable qui ne dit rien de l'origine."""
    return hashlib.sha256(json.dumps([*where.values(), turn]).encode()).hexdigest()[:12]


def crops(item, shown, ready):
    measured = json.loads((OUT / f"{item['id']}.json").read_text())
    width, height, points = (measured[k] for k in ("width", "height", "points"))
    if not points:
        return
    kept = []
    for p in points:
        same = [q for q in shown if apart(p, q) < 0.5 * p["r"] and 0.7 < p["r"] / q["r"] < 1.4]
        if isolated(p, points, width, height) and not same:
            kept.append(p)
    shown += kept
    seed = int(hashlib.sha256(item["id"].encode()).hexdigest()[:8], 16)
    for p in kept + empty(points, -(-len(kept) // EMPTY), width, height, seed):
        yield crop(dict(flat=item["id"], x=p["x"], y=p["y"], r=p["r"]), ready)


@lru_cache(maxsize=2)
def load(name):
    return even(pixels(OUT / f"{name}.fits"))


def crop(where, ready):
    """Un morceau déjà découpé est repris tel quel. Effacer crops.json pour tout refaire."""
    if neutral(where) in ready:
        return ready[neutral(where)]
    flat = load(where["flat"])
    gray, field = view(flat, where)
    around, reach = view(flat, where, WIDE)
    return dict(id=neutral(where), **where, field=field, image=encode(gray), reach=reach, around=encode(around))


def judged(known, ready):
    """Endroits déjà jugés que la découpe ne propose plus : ils restent consultables."""
    answers = json.loads(ANSWERS.read_text()) if ANSWERS.exists() else {}
    for key, a in answers.items():
        where = {k: a[k] for k in ("flat", "x", "y", "r")}
        if key in known or key != neutral(where):
            continue
        yield crop(where, ready)


def main():
    out, shown = [], {}
    ready = {c["id"]: c for c in json.loads(TARGET.read_text())} if TARGET.exists() else {}
    for item in catalogue():
        # Anneaux entassés : pour les images entières. ESO : passe par duel.py.
        if item.get("crowded") or item["who"] == "ESO":
            continue
        if (OUT / f"{item['id']}.json").exists():
            # Même montage : les poussières restent souvent en place d'une date à l'autre.
            out += crops(item, shown.setdefault((item["who"], item["telescope"]), []), ready)
    out += judged({c["id"] for c in out}, ready)
    if DUEL.exists():
        known = {c["id"] for c in out}
        places = json.loads(DUEL.read_text())["places"]
        out += [crop({k: p[k] for k in ("flat", "x", "y", "r")}, ready) for i, p in places.items() if i not in known]
    # Ordre stable et sans indice, même quand d'autres flats arrivent.
    out.sort(key=lambda c: c["id"])
    TARGET.write_text(json.dumps(out))
    print(len(out), "morceaux", TARGET.stat().st_size // 1000, "ko")


if __name__ == "__main__":
    main()
