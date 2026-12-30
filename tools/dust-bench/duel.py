"""Prépare un duel à l'aveugle entre le repérage simple et un réseau.

Usage : duel.py RÉSEAU
        duel.py --score

Sur des flats que personne n'a vus, chacun propose ses meilleures poussières.
S'y ajoutent des endroits pris au hasard. La page les mélange sans dire d'où
ils viennent : seul validation/duel.json le sait.
"""

import json
import sys

import numpy as np
from scipy import ndimage as nd

from crops import ANSWERS, neutral
from flats import OUT, STEP, catalogue, pixels, relief
from judge import load, read
from maps import RADII, correlate, spots

TARGET = ANSWERS.with_name("duel.json")
EACH = 4  # propositions par flat et par concurrent
FILTERS = ("Clear", "Rc", "Ic", "I+z", "Exo", "z", "I", "R", "V")


def best(sure, count):
    """Taches les plus nettes du réseau, avec la même note que judge.py."""
    p = np.clip(sure, 1e-5, 1 - 1e-5)
    odds, found = np.log(p / (1 - p)), []
    for r in RADII[RADII < 45]:
        n = int(1.8 * r) + 1
        d = np.hypot(*np.mgrid[-n : n + 1, -n : n + 1])
        core, ring = (d < 0.6 * r).astype(float), ((d > 1.3 * r) & (d < 1.8 * r)).astype(float)
        note = correlate(odds, core / core.sum() - ring / ring.sum())
        peaks = (note == nd.maximum_filter(note, 2 * int(r) + 1)) & (note > 1)
        found += [(note[i, j], j, i, r) for i, j in np.argwhere(peaks)]
    kept = []
    for f in sorted(found, reverse=True):
        if len(kept) < count and all(np.hypot(f[1] - k[1], f[2] - k[2]) > 0.7 * max(f[3], k[3]) for k in kept):
            kept.append(f)
    return [k[1:] for k in kept]


def prepare(name):
    network, duel, rng = load(name), {}, np.random.default_rng(11)
    for item in catalogue():
        if item["telescope"] != "TRAPPIST-Sud" or item["filter"] not in FILTERS:
            continue
        if not (OUT / f"{item['id']}.json").exists():
            continue
        z = relief(pixels(OUT / f"{item['id']}.fits"), STEP)
        h, w = z.shape
        inside = [s for s in RADII if s < 45]
        sides = {
            "simple": [s[1:] for s in spots(z, limit=4 * EACH)],
            "réseau": best(read(network, z)[1], 4 * EACH),
            "hasard": [(*rng.integers(12, [w - 12, h - 12]), rng.choice(inside[:6]))],
        }
        for side, places in sides.items():
            # Loin du bord : le capteur y a ses propres marques.
            places = [p for p in places if min(p[0], p[1], w - p[0], h - p[1]) > max(8, 0.8 * p[2])][:EACH]
            for x, y, r in places:
                x, y, r = (round(float(v)) for v in ((x + 0.5) * STEP, (y + 0.5) * STEP, r * STEP))
                same = [
                    d
                    for d in duel.values()
                    if d["flat"] == item["id"]
                    and np.hypot(d["x"] - x, d["y"] - y) < 0.5 * max(r, d["r"])
                    and 0.6 < r / d["r"] < 1.7
                ]
                if same:
                    same[0]["from"] = sorted({*same[0]["from"], side})
                    continue
                where = dict(flat=item["id"], x=x, y=y, r=r)
                duel[neutral(where)] = where | {"from": [side]}
    TARGET.parent.mkdir(exist_ok=True)
    TARGET.write_text(json.dumps(dict(network=name, places=duel), indent=1, ensure_ascii=False))
    print(len(duel), "endroits sur", len({d["flat"] for d in duel.values()}), "flats")


def score():
    duel, answers = json.loads(TARGET.read_text()), json.loads(ANSWERS.read_text())
    judged = [(d, answers[k]["reply"]) for k, d in duel["places"].items() if k in answers]
    real = sum(reply == "yes" for _, reply in judged)
    print(len(judged), "jugés sur", len(duel["places"]), "·", real, "vraies poussières en tout")
    for side in ("simple", "réseau", "hasard"):
        mine = [reply for d, reply in judged if side in d["from"]]
        yes, no = mine.count("yes"), mine.count("no")
        print(f"{side:8} {len(mine):3} proposées  {yes:3} vraies  {no:3} fausses ({no / max(1, yes + no):.0%})")


if __name__ == "__main__":
    score() if sys.argv[1] == "--score" else prepare(sys.argv[1])
