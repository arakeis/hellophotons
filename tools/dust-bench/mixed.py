"""Note les cas de l'empilement mal calibré, sur de vrais couples de flats.

Usage : mixed.py RÉSEAU [RÉSEAU ...]

Un flat divisé par celui d'une autre date montre ce que laisse une mauvaise
calibration : ombre de la première date, halo de la seconde. Leur moyenne montre
une poussière présente la moitié du temps. Les réponses d'Arnaud sur chaque flat
donnent le corrigé, sans nouveau jugement.
"""

import argparse
from itertools import combinations

import numpy as np

from flats import STEP, catalogue
from judge import DISTANCE, certainty, load, read, relief
from maps import HOLES, grain, matched
from places import patch, places

MOST = 12  # couples par télescope


def depth(z, p):
    """Profondeur de l'ombre à cet endroit et à cette taille, au meilleur trou."""
    near = patch(z, p["x"], p["y"], mode="reflect").astype(float)
    n = near.shape[0] // 2
    fits = [[layer[n, n] for layer in matched(near, p["r"] / STEP, hole, grain(near))] for hole in HOLES]
    return max(fits, key=lambda f: f[1])[0]


def couples():
    items, flats = places()
    known = {c["id"]: (c["who"], c["telescope"]) for c in catalogue()}
    groups = {}
    for name in sorted(flats):
        groups.setdefault((*known[name], flats[name].shape), []).append(name)
    rng = np.random.default_rng(5)
    for names in groups.values():
        pairs = list(combinations(names, 2))
        for i in rng.permutation(len(pairs))[:MOST]:
            a, b = pairs[i]
            yield flats[a], flats[b], [p for p in items if p["flat"] == a], [p for p in items if p["flat"] == b]


def cases():
    """(genre, scène, endroit, attendu) : attendu vaut ombre, halo ou rien."""
    for a, b, on_a, on_b in couples():
        divided, mean = a - b, np.log((np.exp(a) + np.exp(b)) / 2)
        for p, mine, other, kind in [(p, a, b, "ombre") for p in on_a] + [(p, b, a, "halo") for p in on_b]:
            here, there = depth(mine, p), depth(other, p)
            if p["dust"] and there < 0.35 * here:
                yield "calibration", divided, p, kind
                yield "mouvement", mean, p, "ombre"
            elif p["dust"] and abs(here - there) < 0.2 * here:
                yield "calibration", divided, p, "rien"  # Restée en place : le flat l'efface.
            elif not p["dust"] and abs(there) < 0.0015:
                yield "calibration", divided, p, "rien"
                yield "mouvement", mean, p, "rien"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="+")
    todo = list(cases())
    for name in parser.parse_args().names:
        network, seen = load(name), {}
        rows = []
        for case, scene, p, want in todo:
            if id(scene) not in seen:
                seen[id(scene)] = read(network, scene)
            lost, dark, bright = (patch(m, p["x"], p["y"]) for m in seen[id(scene)])
            z, near = patch(scene, p["x"], p["y"]), DISTANCE < 1.4 * p["r"] / STEP
            fixed = z - lost * (np.fmax(dark, bright) > 0.2)
            rows.append(
                (case, want, certainty(dark, p["r"] / STEP), certainty(bright, p["r"] / STEP), relief(fixed, near) / relief(z, near))
            )
        for case in ("mouvement", "calibration"):
            mine = [r for r in rows if r[0] == case]
            print(f"{name:8} {case:12}", end="")
            for side, k in (("ombre", 2), ("halo", 3)):
                yes = np.array([r[k] for r in mine if r[1] == side])
                no = np.array([r[k] for r in mine if r[1] != side])
                if not len(yes):
                    continue
                cut = np.sort(no)[::-1][int(np.ceil(0.05 * len(no))) - 1]
                left = [r[4] for r in mine if r[1] == side]
                found = (yes > cut).mean()
                print(f"  {side} {found:4.0%} de {len(yes):3} (5 % de {len(no)} fausses), reste {np.median(left):4.0%}", end="")
            print()


if __name__ == "__main__":
    main()
