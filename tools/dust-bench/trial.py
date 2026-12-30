"""Épreuve : les vraies poussières validées par Arnaud, posées sur des ciels jamais appris.

Usage : trial.py RÉSEAU [RÉSEAU ...] [--sure 0.95] [--detail]

Chaque poussière est découpée dans son flat, ramenée à une profondeur tirée au
sort, puis posée cinq fois sur les ciels de skies.TRIAL, toujours avant la préparation :
- dedans : ombre entière dans le cadre ;
- bord : centre sur le bord de l'image, une moitié visible ;
- halo : même forme, claire, comme laissée par un flat trop fort ;
- décalé : ombre et halo séparés, comme laissés par un flat d'une autre date ;
- vide : rien n'est posé, toute zone retenue est fausse.

Force : profondeur de la poussière divisée par le relief du ciel à cet endroit et à
cette taille. La règle est celle de l'application : une zone retenue par sky.zones.
Les images sont fabriquées une fois puis gardées, donc identiques pour tous.
"""

import argparse
import zlib
from concurrent.futures import ProcessPoolExecutor
from functools import partial

import numpy as np
import torch
from scipy import ndimage as nd

from bank import views
from flats import OUT, STEP
from judge import load
from maps import grain, matched
from mixed import depth
from paste import background, prepare, skies
from places import SIZE, patch, places
from skies import TRIAL
from sky import look, mend, zones

TARGET = OUT.parent / "trial"
SHAPES = OUT.parent / "trial-shapes.npz"
CASES = ("dedans", "bord", "halo", "décalé")
DEPTHS = (0.006, 0.03)
IMAGES = 16  # par ciel
EMPTY = 4  # endroits vides par image
FEW = 0.4  # part d'une poussière à couvrir pour la dire trouvée


def shape(z, p):
    """Forme d'une vraie poussière, de profondeur 1, ou None si le grain du flat la couvre."""
    r, near = p["r"] / STEP, patch(z, p["x"], p["y"], mode="reflect").astype(float)
    y, x = np.mgrid[:SIZE, :SIZE] - SIZE // 2
    d = np.hypot(x, y)
    around = (d > 1.35 * r) & (d < 1.9 * r + 1)
    plane = np.stack([np.ones_like(d), x, y], -1)
    near = near - plane @ np.linalg.lstsq(plane[around], near[around], rcond=None)[0]
    deep = depth(z, p)
    width = max(0.7, 0.07 * r)
    noise = grain(z) / (2 * np.sqrt(np.pi) * width)  # Grain restant après l'adoucissement.
    if deep <= 0 or noise > 0.12 * deep:
        return None
    fade = np.clip((1.6 * r + 1 - d) / (0.3 * r + 1), 0, 1)
    return nd.gaussian_filter(near, width) * fade / deep


def shapes():
    """Les vraies poussières utilisables, gardées sur le disque."""
    if not SHAPES.exists():
        items, flats = places()
        found = [(shape(flats[p["flat"]], p), p["r"] / STEP) for p in items if p["dust"]]
        kept = [f for f in found if f[0] is not None]
        print(len(kept), "poussières utilisables sur", len(found))
        np.savez(SHAPES, shapes=np.stack([k for k, _ in kept]).astype("f4"), radius=[r for _, r in kept])
    saved = np.load(SHAPES)
    return saved["shapes"], saved["radius"]


def lay(truth, stamp, x, y):
    """Ajoute une forme centrée en (x, y), coupée aux bords de l'image."""
    n, (h, w) = SIZE // 2, truth.shape
    ys, xs = slice(max(0, y - n), min(h, y + n)), slice(max(0, x - n), min(w, x + n))
    truth[ys, xs] += stamp[ys.start - y + n : ys.stop - y + n, xs.start - x + n : xs.stop - x + n]


def spot(case, r, size, rng):
    """Place au hasard, et place du halo s'il est décalé."""
    h, w = size
    room = 1.5 * r + 2
    x, y = rng.uniform(room, w - room), rng.uniform(room, h - room)
    if case == "bord":
        x, y = ((x, 0), (x, h - 1), (0, y), (w - 1, y))[rng.integers(4)]
    out = [(int(x), int(y))]
    if case == "décalé":
        way, far = rng.uniform(0, 6.3), rng.uniform(1.5, 2.2) * r
        x, y = x + far * np.cos(way), y + far * np.sin(way)
        if not (room < x < w - room and room < y < h - room):
            return None
        out.append((int(x), int(y)))
    return out


def draw(jobs, radius, size, rng):
    """Range le plus de cas possible dans une image, sans que deux se touchent."""
    taken, laid, rest = [], [], []
    for job in jobs:
        k, case, _ = job
        r = radius[k]
        for _ in range(60 if len(laid) < 7 else 0):
            where = spot(case, r, size, rng)
            if where and all(np.hypot(x - a, y - b) > 1.8 * (r + q) + 3 for x, y in where for a, b, q in taken):
                taken += [(x, y, r) for x, y in where]
                laid.append((job, where))
                break
        else:
            rest.append(job)
    return laid, rest, taken


def relief(layers, x, y, r):
    """Ce que le ciel seul simule à cet endroit et à cette taille, dans la vue mélangée."""
    v, m = layers, int(3.7 * r) + 2
    box = tuple(slice(max(0, p - m), p + m + 1) for p in (y, x))
    a, b = np.indices(v.shape)[:, box[0], box[1]]
    near = np.hypot(a - y, b - x) < 2 * r
    return float(np.sqrt((matched(v[box], r, 0.35, grain(v))[0][near] ** 2).mean()))


def sheet(name):
    """Toutes les images d'un ciel : vues sans et avec poussières, corrigé, endroits."""
    torch.set_num_threads(1)
    stamps, radius = shapes()
    rng = np.random.default_rng([21, zlib.crc32(name.encode())])
    mine = [k for k in range(len(radius)) if k % len(TRIAL) == TRIAL.index(name)]
    # Même poussière et même profondeur dans les quatre cas : ils se comparent un à un.
    deep = {k: float(np.exp(rng.uniform(*np.log(DEPTHS)))) for k in mine}
    jobs = [(k, case, deep[k]) for k in mine for case in CASES]
    jobs = sorted((jobs[i] for i in rng.permutation(len(jobs))), key=lambda j: -radius[j[0]])
    # Les grandes d'abord dans chaque image, mais réparties entre les images.
    jobs = [j for start in range(IMAGES) for j in jobs[start::IMAGES]]
    source, count = skies(name)[name], 0
    while count < IMAGES or jobs:
        if count == 2 * IMAGES:
            print(name, len(jobs), "cas sans place", flush=True)
            break
        base = np.log(background(source, rng))
        size = base.shape[1:]
        laid, jobs, taken = draw(jobs, radius, size, rng)
        truth, rows = np.zeros(size), []
        for (k, case, d), where in laid:
            signs = {"halo": [-1], "décalé": [1, -1]}.get(case, [1])
            for (x, y), sign in zip(where, signs):
                lay(truth, sign * d * stamps[k], x, y)
                rows.append([k, CASES.index(case), sign, x, y, radius[k], d])
        bare, full = (views(prepare(z)) for z in (base, base + truth))
        for _ in range(EMPTY):
            for _ in range(200):
                r = float(rng.choice(radius))
                x, y = (int(rng.uniform(r, n - r)) for n in size[::-1])
                if all(np.hypot(x - a, y - b) > 1.2 * (r + q) for a, b, q in taken):
                    taken.append((x, y, r))
                    rows.append([-1, len(CASES), 0, x, y, r, 0])
                    break
        rows = np.array([[*row, relief(bare[1], int(row[3]), int(row[4]), row[5])] for row in rows])
        np.savez(TARGET / f"{name}-{count:02}.npz", bare=bare, full=full, truth=truth.astype("f4"), rows=rows)
        count += 1
    return name, count


def build():
    TARGET.mkdir(exist_ok=True)
    shapes()
    ready = {p.stem.rsplit("-", 1)[0] for p in TARGET.glob("*.npz")}
    with ProcessPoolExecutor(5) as pool:
        for name, count in pool.map(sheet, [n for n in TRIAL if n not in ready]):
            print(name, count, "images", flush=True)


def grade(path, names, limit):
    """Une ligne par endroit : trouvé ou non, et écart laissé par la correction."""
    torch.set_num_threads(1)
    s, out = np.load(path), []
    y, x = np.indices(s["truth"].shape)
    for net in names:
        network = load(net)
        for kind, view in (("full", s["full"]), ("bare", s["bare"])):
            lost, dark, bright = look(network, view)
            kept = zones(dark, limit), zones(bright, limit)
            union = [np.any(z or [np.zeros(lost.shape, bool)], 0) for z in kept]
            fix = mend(lost, kept[0] + kept[1])
            sky = path.stem.rsplit("-", 1)[0]
            if kind == "bare":
                out.append(dict(net=net, sky=sky, case="image", dark=len(kept[0]), bright=len(kept[1])))
            for k, case, sign, a, b, r, d, noise in s["rows"]:
                if (case == len(CASES)) != (kind == "bare"):
                    continue
                far = np.hypot(x - a, y - b)
                row = dict(net=net, sky=sky, r=r, depth=d, sign=int(sign), force=d / noise)
                if kind == "bare":
                    row.update(case="vide", hit=bool((union[0] | union[1])[far < 0.9 * r].any()))
                else:
                    near, t = far < 1.3 * r, s["truth"]
                    left = np.sqrt(((t - fix)[near] ** 2).mean() / (t[near] ** 2).mean())
                    row.update(case=CASES[int(case)], hit=bool(union[int(sign < 0)][far < 0.9 * r].mean() > FEW), left=left, dust=int(k))
                out.append(row)
    return out


def rate(rows):
    return f"{np.mean([r['hit'] for r in rows]):4.0%} de {len(rows):<3}" if rows else "   –       "


def report(rows, detail):
    empty = [r for r in rows if r["case"] == "vide"]
    images = [r for r in rows if r["case"] == "image"]
    wrong = sum(r["hit"] for r in empty)
    print(f"  vides déclarés poussière {wrong}/{len(empty)} ({wrong / len(empty):.1%})", end="")
    print(f" · zones inventées par image : {np.mean([r['dark'] for r in images]):.2f} ombre, {np.mean([r['bright'] for r in images]):.2f} halo")
    bands = (("force < 2", 0, 2), ("2 à 4", 2, 4), ("4 à 8", 4, 8), ("> 8", 8, 1e9))
    print("  " + " " * 14 + "".join(f"{n:>14}" for n, *_ in bands) + "         toutes   reste si trouvée")
    for title, case, sign in (("dedans", "dedans", 1), ("bord", "bord", 1), ("halo", "halo", -1), ("décalé, ombre", "décalé", 1), ("décalé, halo", "décalé", -1)):
        mine = [r for r in rows if r["case"] == case and r["sign"] == sign]
        cells = [rate([r for r in mine if a <= r["force"] < b]) for _, a, b in bands]
        left = [r["left"] for r in mine if r["hit"]]
        print(f"  {title:14}" + "".join(f"{c:>14}" for c in cells), f"{rate(mine):>14}", f"{np.median(left):8.0%}" if left else "       –")
    if detail:
        for sky in TRIAL:
            mine = [r for r in rows if r["sky"] == sky]
            kinds = {c: rate([r for r in mine if r["case"] == c]) for c in (*CASES, "vide")}
            print(f"    {sky:12}", *(f"{c} {v}" for c, v in kinds.items()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="*")
    parser.add_argument("--sure", type=float, default=0.95)
    parser.add_argument("--detail", action="store_true", help="ciel par ciel")
    args = parser.parse_args()
    build()
    if not args.names:
        return
    with ProcessPoolExecutor(5) as pool:
        rows = [r for part in pool.map(partial(grade, names=args.names, limit=args.sure), sorted(TARGET.glob("*.npz"))) for r in part]
    for net in args.names:
        print(net, f"certitude {args.sure}")
        report([r for r in rows if r["net"] == net], args.detail)


if __name__ == "__main__":
    main()
