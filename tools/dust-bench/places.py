"""Endroits jugés par Arnaud, et cartes des flats où ils se trouvent."""

import json

import numpy as np

from crops import neutral
from flats import OUT, STEP, catalogue, pixels, relief
from validate import ANSWERS

SIZE = 128
FIRST = ANSWERS.with_name("crops-first.json")  # Premier jugement d'Arnaud, avant relecture.


def patch(z, x, y, size=SIZE, mode="constant"):
    """Morceau centré sur l'endroit. Hors du flat : rien (NaN), ou un prolongement."""
    fill = dict(constant_values=np.nan) if mode == "constant" else {}
    padded = np.pad(z.astype("f4"), size // 2, mode=mode, **fill)
    i, j = int(round(y / STEP - 0.5)), int(round(x / STEP - 0.5))
    return padded[i : i + size, j : j + size]


def places(exam=False):
    """L'examen ne s'ouvre qu'une fois, à la fin : il faut le demander."""
    answers = json.loads(ANSWERS.read_text())
    lots = {c["id"]: c["lot"] for c in catalogue()}
    # Jugé deux fois avec deux réponses : on ne sait pas, donc on ne note pas dessus.
    first = json.loads(FIRST.read_text()) if FIRST.exists() else {}
    # Une relecture demandée puis faite tranche le désaccord.
    reviews = [json.loads(p.read_text()) for p in ANSWERS.parent.glob("review*.json")]
    settled = {k for r in reviews for k in r["crops"] if answers.get(k, {}).get("saved", "") > r["since"]}
    split = {k for k, a in first.items() if k not in settled and answers.get(k, a)["reply"] != a["reply"]}
    maps, out = {}, []
    for key, a in answers.items():
        where = {k: a[k] for k in ("flat", "x", "y", "r")}
        if key != neutral(where) or a["reply"] == "unsure" or key in split or (lots[a["flat"]] == "examen") != exam:
            continue
        if a["flat"] not in maps:
            maps[a["flat"]] = relief(pixels(OUT / f"{a['flat']}.fits"), STEP)
        out.append(dict(**where, dust=a["reply"] == "yes"))
    return out, maps
