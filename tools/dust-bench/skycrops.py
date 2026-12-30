"""Découpe de vrais empilements sans flat, pour savoir quelles poussières se voient.

Usage : skycrops.py

Trois sortes d'endroits, mélangés et jamais distingués à l'écran :
- poussières : le corrigé, calculé avec le flat, y est vraiment plus sombre ;
- creux du ciel : taches sombres de la nébuleuse, là où le corrigé est plat ;
- vides : pris au hasard, là où le corrigé est plat.
Quelques endroits reviennent une seconde fois, pour savoir si l'œil est stable.

Seules les images de mise au point servent. Aucun réseau n'est consulté.
Les endroits restent dans validation/sky-places.json : ils donnent leur sens aux réponses.
"""

import json
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from scipy import ndimage as nd

from crops import CELLS, FIELD, WIDE, encode, neutral
from flats import HERE, OUT
from maps import STEP, spots

TARGET = OUT.parent / "sky-crops.json"
ANSWERS = HERE / "validation/sky.json"
PLACES = HERE / "validation/sky-places.json"
FAINT, HOLES, EMPTY, TWICE = 15, 14, 14, 8  # Poussières pâles en plus, creux, vides, répétitions.
FLAT = 0.001  # Écart du corrigé sous lequel un endroit est sans poussière.


def colour(image, p, field=0):
    """Morceau en couleur, pente retirée. Même contraste pour les trois couleurs :
    une ombre reste grise, un creux de nébuleuse garde sa teinte."""
    half = max(120, FIELD * p["r"] / 2, field / 2)
    step = max(2, 2 * round(half / CELLS))
    n = int(half // step)
    y, x = (int(v) // 2 * 2 - n * step for v in (p["y"], p["x"]))
    rows, cols = (np.arange(start, start + 2 * n * step) for start in (y, x))
    known = ((rows >= 0) & (rows < image.shape[1]))[:, None] & ((cols >= 0) & (cols < image.shape[2]))
    part = image[:, np.clip(rows, 0, image.shape[1] - 1)][:, :, np.clip(cols, 0, image.shape[2] - 1)]
    cells = np.log(np.maximum(part.reshape(3, 2 * n, step, 2 * n, step).mean((2, 4)), 1e-6))
    # Hors de l'image, ou coin qu'aucune pose ne couvre : fond uni.
    seen = known.reshape(2 * n, step, 2 * n, step).all((1, 3)) & np.isfinite(cells).all(0) & (cells > np.log(2e-6)).all(0)
    cells = np.where(seen, cells, 0)
    v, u = np.mgrid[-n:n, -n:n] * step
    around = seen & (np.hypot(u, v) > 1.4 * p["r"])
    plane = np.stack([np.ones_like(u), u, v], -1).astype(float)
    for c in cells:  # Les étoiles ne doivent ni pencher le plan, ni prendre tout le contraste.
        sky = around
        for _ in range(3):
            gap = c - plane @ np.linalg.lstsq(plane[sky], c[sky], rcond=None)[0]
            middle = np.median(gap[around])
            wide = 1.4826 * np.median(np.abs(gap[around] - middle))
            sky = around & (gap < middle + 2.5 * wide)
        c[:] = np.where(seen, np.minimum(gap, middle + 8 * wide), 0)
    cells = nd.gaussian_filter(cells, (0, 1.6, 1.6))
    low, high = np.percentile(cells[:, seen], [1, 90])
    spread = max(high, -low, 0.004)
    return np.where(seen, np.clip(0.42 + 0.42 * cells / spread, 0, 1), 0.42).transpose(1, 2, 0), 2 * n * step


def apart(a, b):
    return np.hypot(a["x"] - b["x"], a["y"] - b["y"])


def twin(a, b):
    """Même poussière, revue sur un autre empilement du même champ."""
    return apart(a, b) < 0.5 * max(a["r"], b["r"]) and 0.7 < a["r"] / b["r"] < 1.4


def step_of(truth, p):
    """Écart du corrigé entre le disque et son pourtour, en blocs."""
    y, x = np.indices(truth.shape)
    d = np.hypot(x - p["x"], y - p["y"])
    return truth[d < p["r"]].mean() - np.median(truth[(d > 1.2 * p["r"]) & (d < 2 * p["r"] + 2)])


def inside(p, shape):
    return min(p["x"], p["y"], shape[1] - 1 - p["x"], shape[0] - 1 - p["y"]) > p["r"]


def clear(p, truth, taken):
    """Loin de toute poussière et de tout endroit déjà pris, sur un corrigé plat."""
    free = all(apart(p, q) > 1.3 * (p["r"] + q["r"]) for q in taken)
    return free and inside(p, truth.shape) and abs(step_of(truth, p)) < FLAT


def dusts(stacks):
    """Toutes les poussières lisibles, puis quelques pâles prises au hasard. Chacune une fois."""
    from sky import alone, readable

    shown, plain, faint = {}, [], []
    for name, s in stacks.items():
        for (depth, x, y, r), easy in zip(alone(s["dust"]), readable(name)):
            p = dict(x=x, y=y, r=r)
            covered = any(apart(p, q) < 0.8 * q["r"] and q["r"] > r for q in s["near"] if q["depth"] > depth)
            whole = dict(x=x + s["left"], y=y + s["top"], r=r)
            same = shown.setdefault(name[:7], [])
            if covered or not inside(p, s["truth"].shape) or any(twin(whole, q) for q in same):
                continue
            same.append(whole)
            (plain if easy else faint).append(dict(stack=name, kind="dust", depth=depth, readable=bool(easy), **p))
    rng = np.random.default_rng(5)
    return plain + [faint[i] for i in rng.permutation(len(faint))[:FAINT]]


def dark_places(job):
    name, s = job
    found = []
    for depth, x, y, r in spots(s["clean"][0].astype(float), depth=0.004, share=0.3, limit=40):
        p = dict(x=float(x), y=float(y), r=float(r))
        if clear(p, s["truth"], s["near"] + found):
            found.append(dict(stack=name, kind="hole", depth=float(depth), **p))
    return found


def holes(stacks, count):
    """Creux les plus nets du ciel corrigé par le flat, répartis entre les empilements."""
    with ProcessPoolExecutor(len(stacks)) as pool:
        found = list(pool.map(dark_places, stacks.items()))
    ranked = [p for row in range(count) for f in found for p in f[row : row + 1]]
    return ranked[:count]


def blanks(stacks, taken, count):
    rng, out, names = np.random.default_rng(6), [], list(stacks)
    sizes = [p["r"] for p in taken if p["kind"] == "dust"]
    for k in range(2000):
        if len(out) == count:
            break
        name = names[len(out) % len(names)]
        s, r = stacks[name], float(rng.choice(sizes))
        h, w = s["truth"].shape
        p = dict(x=float(rng.uniform(0, w)), y=float(rng.uniform(0, h)), r=r)
        if clear(p, s["truth"], s["near"] + [q for q in taken + out if q["stack"] == name]):
            out.append(dict(stack=name, kind="empty", depth=0.0, **p))
    return out


def choose():
    from sky import STACKS, frame, stack

    stacks = {}
    for name in STACKS:
        s = stack(name)
        rows, cols = frame(np.load(OUT.parent / f"{name}.npz")["sky"])
        near = [dict(depth=d, x=x, y=y, r=r) for d, x, y, r in s["dust"]]
        stacks[name] = dict(s, near=near, top=int(rows.start), left=int(cols.start))
    kept = dusts(stacks)
    kept += holes(stacks, HOLES)
    kept += blanks(stacks, kept, EMPTY)
    places = {}
    for p in kept:
        s = stacks[p["stack"]]
        # Du bloc de la carte au pixel de l'empilement entier.
        where = dict(
            stack=p["stack"],
            x=round((p["x"] + s["left"] + 0.5) * STEP),
            y=round((p["y"] + s["top"] + 0.5) * STEP),
            r=round(p["r"] * STEP),
        )
        places[neutral(where)] = dict(where, **{k: p[k] for k in ("kind", "depth", "readable") if k in p})
    rng, first = np.random.default_rng(8), list(places)
    for kind, count in (("dust", TWICE - 2), ("hole", 1), ("empty", 1)):
        same = [k for k in first if places[k]["kind"] == kind and places[k].get("readable", True)]
        for key in rng.permutation(same)[:count]:
            where = {k: places[key][k] for k in ("stack", "x", "y", "r")}
            places[neutral(where, 1)] = dict(places[key], again=str(key))
    return places


def cut(name, places):
    from astropy.io import fits

    image, out = fits.getdata(OUT.parent / f"{name}.fits").astype("f4"), []
    for key, p in places.items():
        if p["stack"] == name:
            near, field = colour(image, p)
            around, reach = colour(image, p, WIDE)
            where = {k: p[k] for k in ("stack", "x", "y", "r")}
            out.append(dict(id=key, **where, field=field, image=encode(near), reach=reach, around=encode(around)))
    return out


def main():
    # Une liste déjà jugée ne change plus : les réponses y renvoient.
    if PLACES.exists():
        places = json.loads(PLACES.read_text())
    else:
        places = choose()
        PLACES.write_text(json.dumps(places, indent=1))
    with ProcessPoolExecutor(3) as pool:
        names = sorted({p["stack"] for p in places.values()})
        out = [c for part in pool.map(cut, names, [places] * len(names)) for c in part]
    out.sort(key=lambda c: c["id"])  # Ordre stable et sans indice.
    TARGET.write_text(json.dumps(out))
    kinds = [p["kind"] for p in places.values()]
    print(len(out), "morceaux", {k: kinds.count(k) for k in ("dust", "hole", "empty")}, TARGET.stat().st_size // 1000, "ko")


if __name__ == "__main__":
    main()
