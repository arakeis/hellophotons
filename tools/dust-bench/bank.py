"""Réserve d'images fabriquées, prêtes pour l'entraînement.

Usage : bank.py [--count 48]

Chaque ciel de Moana donne plusieurs images entières (zoom, grain, vignetage et
poussières différents), chaque vrai flat aussi. Les poussières sont posées avant la
préparation, comme dans la réalité : ce calcul efface une partie des grandes, et
plus encore au bord. Le corrigé reste l'ombre entière.

Les ciels de l'épreuve (skies.TRIAL) n'entrent jamais ici.
"""

import argparse
from concurrent.futures import ProcessPoolExecutor

import numpy as np
import torch

from maps import flatten
from paste import crowd, mix, paste, prepare, skies
from scenes import TARGET as FLATS
from simulate import dust, ground
from skies import FIELDS, TARGET, TRIAL

BANK = TARGET.parent / "scenes"
PURE = 100  # flats entièrement simulés, sans aucune poussière inconnue


def views(z):
    """Vue grise et vue aux couleurs mélangées d'une image préparée."""
    return np.stack([z.mean(0), mix(z)]).astype("f4")


def save(name, shown, answer, places):
    np.savez(BANK / f"{name}.npz", views=shown.astype("f2"), answer=answer.astype("f2"), places=places)


def sky(job):
    name, count = job
    torch.set_num_threads(1)
    source = None
    for k in range(count):
        if not (BANK / f"ciel-{name}-{k:02}.npz").exists():
            source = source or skies(name)[name]
            z, answer, places = paste(source, np.random.default_rng([sum(name.encode()), k]))
            save(f"ciel-{name}-{k:02}", views(prepare(z)), answer, places)
    return name


def flat(job):
    """Poussières simulées sur un vrai flat. Ses zones douteuses ne comptent pas."""
    seed, name, more = job
    torch.set_num_threads(1)
    if (BANK / f"flat-{seed:04}.npz").exists():
        return
    rng = np.random.default_rng([11, seed])
    torch.manual_seed(seed)
    if name:
        saved = np.load(FLATS)
        z, unknown = saved[f"{name}/map"].astype(float), saved[f"{name}/unknown"]
        if more:  # Un flat divisé par un autre : le vrai fond d'un empilement mal calibré.
            z, unknown = z - np.flip(saved[f"{more}/map"], 1), unknown | np.flip(saved[f"{more}/unknown"], 1)
    else:
        z = ground(1, "cpu", (300, 400))[0, 0].numpy().astype(float)
        unknown = np.zeros(z.shape, bool)
    *answer, places = dust(1, "cpu", z.shape, most=crowd(*z.shape, rng))
    answer = np.concatenate([a[0].numpy() for a in answer])
    answer[3] *= ~unknown
    x, y = (places[0, :, k].numpy().astype(int).clip(0, n - 1) for k, n in ((0, z.shape[1]), (1, z.shape[0])))
    places[0, :, 3] *= torch.as_tensor(~unknown[y, x])
    z = flatten(z + answer[0])
    save(f"flat-{seed:04}", np.stack([z, z]), answer, places[0].numpy())


def flats(count):
    """Chaque vrai flat plusieurs fois, une fois sur quatre divisé par un autre de même taille."""
    saved, rng = np.load(FLATS), np.random.default_rng(12)
    unknown = {k.removesuffix("/unknown"): saved[k] for k in saved if k.endswith("/unknown")}
    names = [n for n, u in unknown.items() if u.mean() < 0.6]
    jobs = []
    for name in np.repeat(names, count):
        same = [n for n in names if n != name and unknown[n].shape == unknown[name].shape]
        jobs.append((str(name), str(rng.choice(same)) if same and rng.random() < 0.25 else None))
    return [(i, *job) for i, job in enumerate(jobs + [(None, None)] * PURE)]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--count", type=int, default=48, help="images par ciel")
    parser.add_argument("--flats", type=int, default=8, help="images par flat")
    args = parser.parse_args()
    BANK.mkdir(parents=True, exist_ok=True)
    names = [n for n in FIELDS if (TARGET / f"{n}.npz").exists() and n not in TRIAL]
    with ProcessPoolExecutor(5) as pool:
        for name in pool.map(sky, [(n, args.count) for n in names]):
            print(name, flush=True)
        done = sum(1 for _ in pool.map(flat, flats(args.flats), chunksize=8))
    print(done, "flats")


if __name__ == "__main__":
    main()
