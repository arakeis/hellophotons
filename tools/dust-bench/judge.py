"""Note le réseau sur les morceaux jugés par Arnaud, face au repérage sans réseau.

Usage : judge.py essai-1 [essai-2 ...] [--exam]

- tri : chance qu'une vraie poussière soit mieux notée qu'un endroit sans poussière ;
- fausses : endroits sans poussière déclarés poussière. Objectif d'Arnaud : moins de 5 % ;
- trouvées : vraies poussières retrouvées, au seuil qui respecte cet objectif
  sur les autres flats ;
- note d'un endroit : certitude moyenne au cœur moins celle du voisinage, au
  meilleur centre à 3 blocs près. Le repérage simple a la même liberté ;
  Attention : presque toutes ces poussières ont été proposées par le repérage
  simple. Ce compte l'avantage donc, il ignore celles que lui seul aurait ratées ;
- reste : relief laissé par la correction à l'endroit d'une poussière (100 % = rien fait) ;
- inventé : perte ajoutée à tort là où il n'y a rien, en % de lumière.
"""

import argparse

import numpy as np
import torch
from scipy import ndimage as nd

from flats import STEP
from maps import HOLES, grain, matched, stamp
from network import restore
from places import SIZE, patch, places
from train import OUT

y, x = np.mgrid[:SIZE, :SIZE] - SIZE // 2
FALSE = 0.05
DISTANCE = np.hypot(x, y)


def simple(z, r):
    """Le repérage de maps.py, limité au centre : note et correction."""
    best = (-np.inf, None)
    n = 3
    window = (slice(SIZE // 2 - n, SIZE // 2 + n + 1),) * 2
    for size in (r / 1.18, r, r * 1.18):
        for hole in HOLES:
            depth, fit, ratio = (layer[window] for layer in matched(z, size, hole, grain(z)))
            value = ratio * fit
            i, j = np.unravel_index(value.argmax(), value.shape)
            if value[i, j] > best[0]:
                best = value[i, j], (depth[i, j], size, hole, i - n, j - n)
    depth, size, hole, i, j = best[1]
    k, _ = stamp(size, hole)
    m = k.shape[0] // 2
    wide = np.zeros((SIZE + 2 * m + 2 * n,) * 2)
    a, b = SIZE // 2 + n + i, SIZE // 2 + n + j
    wide[a : a + 2 * m + 1, b : b + 2 * m + 1] = -max(depth, 0) * k
    return best[0], wide[m + n : m + n + SIZE, m + n : m + n + SIZE]


def certainty(sure, r, n=3):
    """Le cœur se détache-t-il de son voisinage, au meilleur centre ?"""
    p = np.clip(np.nan_to_num(sure), 1e-5, 1 - 1e-5)
    odds, best = np.log(p / (1 - p)), -np.inf
    for i in range(-n, n + 1):
        for j in range(-n, n + 1):
            d = np.hypot(x - j, y - i)
            best = max(best, odds[d < 0.6 * r].mean() - odds[(d > 1.3 * r) & (d < 1.8 * r)].mean())
    return best


def relief(z, near):
    """Relief lissé dans la zone, pente retirée."""
    near = near & np.isfinite(z)
    s = nd.gaussian_filter(np.where(np.isfinite(z), z, 0), 1.5)[near]
    plane = np.c_[np.ones(near.sum()), x[near], y[near]]
    return np.sqrt(np.mean((s - plane @ np.linalg.lstsq(plane, s, rcond=None)[0]) ** 2))


def ranking(scores, dust):
    yes, no = scores[dust], scores[~dust]
    return np.mean((yes[:, None] > no) + 0.5 * (yes[:, None] == no))


def threshold(scores, dust):
    """Le plus bas seuil qui laisse passer moins de FALSE des endroits vides."""
    no = np.sort(scores[~dust])[::-1]
    return no[int(np.ceil(FALSE * len(no))) - 1]


def judge(name, scores, maps, items, patches):
    dust = np.array([p["dust"] for p in items])
    flats = np.array([p["flat"] for p in items])
    guess = np.zeros_like(dust)
    for f in set(flats):
        guess[flats == f] = scores[flats == f] > threshold(scores[flats != f], dust[flats != f])
    left, made = [], []
    for p, m, z in zip(items, maps, patches):
        near = DISTANCE < 1.4 * p["r"] / STEP
        if p["dust"]:
            left.append(relief(z - m, near) / relief(z, near))
        else:
            made.append(100 * np.nanmean(np.abs(m[near])))
    print(
        f"{name:12} tri {ranking(scores, dust):.3f}"
        f"  fausses {(~dust & guess).sum()}/{(~dust).sum()} ({(~dust & guess).sum() / (~dust).sum():.0%})"
        f"  trouvées {(dust & guess).sum()}/{dust.sum()} ({(dust & guess).sum() / dust.sum():.0%})"
        f"  reste {np.median(left):4.0%} (pire {max(left):4.0%}, aggravées {sum(v > 1 for v in left)})"
        f"  inventé {np.mean(made):.3f} %"
    )
    return guess, left


def load(name):
    return restore(OUT / f"{name}.pt").eval()


def read(network, z):
    """Le flat entier passe d'un coup : pas de bord inventé autour des morceaux."""
    with torch.no_grad():
        return [m[0, 0].numpy() for m in network.read(torch.from_numpy(z.astype("f4"))[None, None])]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--exam", action="store_true", help="à n'ouvrir qu'une fois, à la fin")
    args = parser.parse_args()
    items, flats = places(args.exam)
    print(len(items), "morceaux")
    patches = [patch(flats[p["flat"]], p["x"], p["y"]) for p in items]
    around = [patch(flats[p["flat"]], p["x"], p["y"], mode="reflect").astype(float) for p in items]
    scores, maps = zip(*(simple(z, p["r"] / STEP) for p, z in zip(items, around)))
    judge("sans réseau", np.array(scores), maps, items, patches)
    for name in args.names:
        seen = {f: read(load(name), z) for f, z in flats.items()}
        lost, sure, halo = ([patch(seen[p["flat"]][k], p["x"], p["y"]) for p in items] for k in range(3))
        scores = np.array([certainty(s, p["r"] / STEP) for p, s in zip(items, sure)])
        # Une perte dont le réseau doute n'est pas corrigée. Plus haut, un liseré resterait au bord.
        maps = [m * (np.maximum(s, h) > 0.2) for m, s, h in zip(lost, sure, halo)]
        judge(name, scores, maps, items, patches)


if __name__ == "__main__":
    main()
