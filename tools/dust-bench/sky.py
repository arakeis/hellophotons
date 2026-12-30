"""Note un réseau sur les vrais empilements de mise au point, faits sans flat.

Usage : sky.py RÉSEAU [RÉSEAU ...] [--sure 0.5]

Le corrigé vient des mêmes poses empilées avec le flat. NGC 7023 est réservé à
l'examen et refusé ici.
- zone : tache d'au moins 12 blocs, dont le cœur dépasse la certitude demandée ;
- juste : le corrigé y est vraiment plus sombre que le ciel voisin (0,2 % au moins) ;
- vues : poussières du corrigé couvertes par une zone juste ;
- lisibles : vues parmi celles qui dépassent le relief du ciel à leur taille ;
- propres : zones vues sur le même ciel déjà corrigé par le flat, donc fausses ;
- reste : écart laissé par la correction sur les poussières (100 % = rien fait) ;
- dégât : perte inventée ailleurs, en % de lumière.
"""

import argparse
from functools import cache

import numpy as np
import torch
from scipy import ndimage as nd

from bank import views
from flats import OUT
from judge import load
from maps import flatten, grain, matched, spots
from paste import prepare

STACKS = ("ngc6960-est", "ngc6960-deux", "ic5070-n1-est", "ic5070-n1-ouest", "ic5070-n2-est")
SMALL, REAL = 12, 0.002
GROW, CORE = 0.5, 4  # Étendue d'une tache, et blocs très sûrs qu'elle doit contenir.
WIDEN = (3, 6)  # blocs : au-delà de la tache, correction entière puis en fondu jusqu'à rien
MARGIN = 8  # blocs retirés au bord, comme après le recadrage


def frame(sky):
    """Cadre où toutes les poses se recouvrent."""
    ok = (np.isfinite(sky) & (sky > 0)).all(0)
    ys, xs = (np.flatnonzero(ok.mean(a) > 0.98) for a in (1, 0))
    return slice(ys[0] + MARGIN, ys[-1] + 1 - MARGIN), slice(xs[0] + MARGIN, xs[-1] + 1 - MARGIN)


@cache
def stack(name):
    """Deux vues sans flat, deux vues avec flat, corrigé et ses poussières. Gardé sur le disque."""
    saved = OUT.parent / "views" / f"{name}.npz"
    if not saved.exists():
        data = np.load(OUT.parent / f"{name}.npz")
        rows, cols = frame(data["sky"])
        bare, clean = (views(prepare(np.log(data[k][:, rows, cols].clip(1e-6)))) for k in ("sky", "clean"))
        truth = flatten(np.median(data["truth"][:, rows, cols], 0))
        dust = np.array([(d, x, y, r) for d, x, y, r in spots(truth, depth=0.003)])
        saved.parent.mkdir(exist_ok=True)
        np.savez(saved, bare=bare, clean=clean, truth=truth.astype("f4"), dust=dust)
    return dict(np.load(saved))


def alone(dust):
    """Sans les petits ronds trouvés dans un grand : un anneau inégal en produit plusieurs."""
    return [d for d in dust if not any(b[3] > 1.3 * d[3] and np.hypot(d[1] - b[1], d[2] - b[2]) < b[3] for b in dust)]


def readable(name):
    """Poussières plus profondes que ce que le ciel seul simule à leur taille, dans la meilleure vue."""
    saved = OUT.parent / "views" / f"{name}-lisibles.npy"
    if not saved.exists():
        s, out = stack(name), []
        for depth, x, y, r in alone(s["dust"]):
            m = int(4 * r) + 2
            box = tuple(slice(max(0, int(p) - m), int(p) + m + 1) for p in (y, x))
            near = tuple(slice(max(0, int(p) - b.start - int(2 * r)), int(p) - b.start + int(2 * r) + 1) for p, b in zip((y, x), box))
            relief = min(np.sqrt((matched(v[box], r, 0.35, grain(v[box]))[0][near] ** 2).mean()) for v in s["clean"])
            out.append(depth > relief)
        np.save(saved, out)
    return np.load(saved)


def look(network, z):
    with torch.no_grad():
        return [m[0, 0].numpy() for m in network.read(torch.from_numpy(z)[None])]


def zones(sure, limit):
    """Taches où la certitude dépasse GROW, gardées si leur cœur dépasse la limite."""
    marks, n = nd.label(sure > GROW)
    index = range(1, n + 1)
    sizes = nd.sum_labels(np.ones_like(marks), marks, index)
    cores = nd.sum_labels(sure > limit, marks, index)
    return [marks == i + 1 for i in range(n) if sizes[i] >= SMALL and cores[i] >= CORE]


def mend(lost, found):
    """Correction des taches retenues, un peu élargie : coupée au ras, elle laissait un liseré."""
    if not found:
        return np.zeros_like(lost)
    far = nd.distance_transform_edt(~np.any(found, 0))
    return lost * np.clip((WIDEN[1] - far) / (WIDEN[1] - WIDEN[0]), 0, 1).astype("f4")


def shaded(truth, zone, near):
    """Assombrissement réel de la zone face au ciel voisin, hors de toute poussière.

    Comparer au simple pourtour compterait fausse une zone posée au cœur d'un anneau.
    """
    box = tuple(slice(max(0, s.start - 40), s.stop + 40) for s in nd.find_objects(zone.astype(int))[0])
    sky = truth[box][~near[box] & ~zone[box]]
    return truth[zone].mean() - (np.median(sky) if len(sky) else 0)


def grade(network, name, limit):
    s = stack(name)
    truth = s["truth"]
    lost, dark, bright = look(network, s["bare"])
    y, x = np.indices(truth.shape)
    dust = alone(s["dust"])
    discs = [np.hypot(x - a, y - b) < 0.9 * r for _, a, b, r in dust]
    near = np.any([np.hypot(x - a, y - b) < 1.3 * r for _, a, b, r in dust], 0)
    found = [(z, shaded(truth, z, near) < -REAL) for z in zones(dark, limit)] + [
        (z, shaded(truth, z, near) > REAL) for z in zones(bright, limit)
    ]
    right = np.any([z for z, ok in found if ok] or [np.zeros(truth.shape, bool)], 0)
    seen = np.array([right[d].mean() > 0.4 for d in discs])
    fix = mend(lost, [z for z, _ in found])
    clean = look(network, s["clean"])
    return dict(
        zones=len(found),
        wrong=sum(not ok for _, ok in found),
        dust=len(discs),
        seen=int(seen.sum()),
        clear=int(readable(name).sum()),
        read=int(seen[readable(name)].sum()),
        clean=len(zones(clean[1], limit)) + len(zones(clean[2], limit)),
        left=float(np.sqrt(((truth - fix)[near] ** 2).mean() / (truth[near] ** 2).mean())),
        harm=float(100 * np.sqrt((fix[~near] ** 2).mean())),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--on", nargs="+", default=STACKS, help="empilements à noter")
    parser.add_argument("--sure", type=float, nargs="+", default=[0.5, 0.8])
    args = parser.parse_args()
    for net in args.names:
        network = load(net)
        for limit in args.sure:
            rows = {n: grade(network, n, limit) for n in args.on}
            for field in dict.fromkeys(n.split("-")[0] for n in args.on):
                mine = [r for n, r in rows.items() if n.startswith(field)]
                total = {k: sum(r[k] for r in mine) for k in ("zones", "wrong", "dust", "seen", "clear", "read", "clean")}
                left, harm = (np.mean([r[k] for r in mine]) for k in ("left", "harm"))
                print(
                    f"{net:12} sûr {limit:.2f} {field:8} fausses {total['wrong']:3}/{total['zones']:<3}"
                    f" vues {total['seen']:3}/{total['dust']:<3} lisibles {total['read']:2}/{total['clear']:<3} propres {total['clean']:3}"
                    f"  reste {left:4.0%}  dégât {harm:.3f} %",
                    flush=True,
                )


if __name__ == "__main__":
    main()
