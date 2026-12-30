"""Note un détecteur de poussières contre le corrigé de prepare.py.

Usage : bench.py [--save NOM] [série ...]

Le corrigé est la transmission réelle (log sans flat − log avec flat), privée
de ses grandes variations : le vignetage n'est pas une poussière.
- poussière : tache du corrigé, repérée à toutes les tailles ;
- visible : assez profonde face aux structures du ciel au même endroit ;
- juste : vraie poussière, dont la correction retire au moins 25 % de l'écart ;
- ratée : vraie poussière, mais corrigée trop peu ou de travers ;
- fausse : aucune poussière sombre à cet endroit.
"""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import fft as sfft
from scipy import ndimage as nd

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/diagnostics/dust-bench"
sys.path.insert(0, str(ROOT / "tools/dust-lab"))
from dust_native import apply  # noqa: E402

STEP = 6
REFERENCE = ROOT / "target/release/examples/reference"
RADII = np.array([4, 5, 7, 10, 14, 20, 28, 34, 40, 48])
MARGIN = 8  # blocs retirés au bord, comme après le recadrage


def frame(sky):
    """Cadre où toutes les poses se recouvrent, à la marge près."""
    ok = (np.isfinite(sky) & (sky > 0)).all(0)
    ys, xs = (np.flatnonzero(ok.mean(a) > 0.98) for a in (1, 0))
    return slice(ys[0] + MARGIN, ys[-1] + 1 - MARGIN), slice(xs[0] + MARGIN, xs[-1] + 1 - MARGIN)


def flatten(z, size=60):
    """Retire les variations plus larges que la plus grande poussière."""
    small = nd.median_filter(z, 5)[::4, ::4]
    n = size // 4
    # Le prolongement impair suit la pente du vignetage jusqu'au bord.
    padded = np.pad(small, 2 * n, mode="reflect", reflect_type="odd")
    wide = nd.gaussian_filter(nd.median_filter(padded, 2 * n + 1), 4)[2 * n : -2 * n, 2 * n : -2 * n]
    y, x = np.indices(z.shape) / 4
    return z - nd.map_coordinates(wide, [y, x], order=1, mode="nearest")


def stamp(r, hole):
    """Disque ou anneau à bords doux, de profondeur 1."""
    n = int(np.ceil(1.6 * r))
    y, x = np.mgrid[-n : n + 1, -n : n + 1]
    d = np.hypot(x, y)
    soft = max(0.7, 0.05 * r)
    k = 1 / (1 + np.exp((d - r) / soft))
    if hole:
        k -= 1 / (1 + np.exp((d - hole * r) / soft))
    # Le fond autour compte aussi : la marque doit s'arrêter au bord.
    return np.where(d <= 1.5 * r, k, 0), d <= 1.5 * r


SHAPES = [(r, hole) for r in RADII for hole in (0, 0.35, 0.5)]


def correlate(z, k):
    """Corrélation par Fourier, au bord prolongé."""
    n = k.shape[0] // 2
    padded = np.pad(z, n, mode="reflect")
    shape = [sfft.next_fast_len(s + 2 * n, real=True) for s in padded.shape]
    f = sfft.irfft2(sfft.rfft2(padded, shape) * np.conj(sfft.rfft2(k, shape)), shape, workers=4)
    return f[: z.shape[0], : z.shape[1]]


def matched(z, r, hole):
    """Profondeur ajustée au mieux en chaque point, et part expliquée du relief."""
    k, area = stamp(r, hole)
    centred = np.where(area, k - k[area].mean(), 0)
    energy = (centred**2).sum()
    depth = correlate(z, centred) / energy
    mean = correlate(z, area / area.sum())
    var = correlate(z**2, area.astype(float)) - area.sum() * mean**2
    return depth, depth**2 * energy / np.maximum(var, 1e-12)


def spots(z, depth=0.004, share=0.45):
    """Poussières du corrigé : la mieux ajustée d'abord, puis on la retire et on recommence."""
    rest, kept = nd.median_filter(z, 3), []
    fits_at = {s: matched(rest, *s) for s in SHAPES}
    for _ in range(60):
        best = None
        for (r, hole), (d, fit) in fits_at.items():
            value = np.where((-d > depth) & (fit > share), d**2 * r, 0)
            y, x = np.unravel_index(value.argmax(), value.shape)
            if value[y, x] and (best is None or value[y, x] > best[0]):
                best = value[y, x], -d[y, x], x, y, r, hole
        if best is None:
            break
        _, d, x, y, r, hole = best
        kept.append((d, x, y, r))
        k, _ = stamp(r, hole)
        n = k.shape[0] // 2
        ys, xs = slice(max(0, y - n), y + n + 1), slice(max(0, x - n), x + n + 1)
        rest[ys, xs] += d * k[ys.start - y + n :, xs.start - x + n :][: rest[ys, xs].shape[0], : rest[ys, xs].shape[1]]
        # Seul le voisinage a changé.
        for (q, h), (dd, ff) in fits_at.items():
            m = n + int(np.ceil(1.6 * q))
            outer = tuple(slice(max(0, p - 2 * m), p + 2 * m + 1) for p in (y, x))
            inner = tuple(slice(max(0, p - m), p + m + 1) for p in (y, x))
            a, b = matched(rest[outer], q, h)
            back = tuple(slice(i.start - o.start, None) for i, o in zip(inner, outer))
            size = dd[inner].shape
            dd[inner], ff[inner] = (v[back][: size[0], : size[1]] for v in (a, b))
    return kept


def detect(planes):
    """Moteur livré dans HelloPhotons. Remplacer cette fonction pour essayer un autre modèle."""
    with tempfile.TemporaryDirectory(dir=OUT) as folder:
        raw = Path(folder) / "pixels.raw"
        planes.astype("<f4").tofile(raw)
        request = Path(folder) / "demande.json"
        height, width = planes.shape[-2:]
        case = {"mode": "auto", "diffuse": False}
        request.write_text(json.dumps(dict(pixels=str(raw), width=width, height=height, pattern=None, cases=[case])))
        answer = json.loads(subprocess.check_output([REFERENCE, request]))
    return answer["cases"][0]["zones"], answer["prepareMs"] + answer["cases"][0]["ms"]


def blocks(z):
    h, w = (s // STEP * STEP for s in z.shape)
    return z[:h, :w].reshape(h // STEP, STEP, w // STEP, STEP).mean((1, 3))


def grade(name, finder=detect):
    data = np.load(OUT / f"{name}.npz")
    rows, cols = frame(data["sky"])
    truth = flatten(np.median(data["truth"], 0)[rows, cols])
    clean = np.log(np.maximum(data["clean"][:, rows, cols].mean(0), 1e-6))
    full = tuple(slice(s.start * STEP, s.stop * STEP) for s in (rows, cols))
    pixels = np.ascontiguousarray(fits.getdata(OUT / f"{name}.fits")[(slice(None), *full)], dtype="f4")
    zones, ms = finder(pixels)

    calm = flatten(clean)
    reliefs = {r: matched(calm, r, 0.35)[0] ** 2 for r in RADII}
    dust = []
    for c, x, y, r in spots(truth):
        # Ce que le ciel seul simule à cette taille, autour de cet endroit.
        window = tuple(slice(max(0, int(p - 2 * r)), int(p + 2 * r) + 1) for p in (y, x))
        relief = np.sqrt(np.mean(reliefs[r][window]))
        dust.append(
            dict(x=int(x) * STEP, y=int(y) * STEP, radius=int(r) * STEP, depth=float(c), ratio=float(c / relief))
        )

    total = np.zeros_like(truth)
    yy, xx = np.indices(truth.shape) * STEP + STEP / 2
    verdicts = []
    for zone in zones:
        ones = np.ones((1, *pixels.shape[-2:]), "f4")
        apply(ones, zone)
        gain = blocks(np.log(ones[0]))
        total += gain
        near = np.hypot(xx - zone["x"], yy - zone["y"]) < 1.5 * zone["radius"]
        level = np.median(truth[near & (np.hypot(xx - zone["x"], yy - zone["y"]) > 1.2 * zone["radius"])])
        before = truth[near] - level
        after = before + gain[near]
        left = float((after**2).sum() / (before**2).sum())
        real = [
            i
            for i, d in enumerate(dust)
            if np.hypot(d["x"] - zone["x"], d["y"] - zone["y"]) < 0.6 * max(d["radius"], zone["radius"])
            and 0.5 < d["radius"] / zone["radius"] < 2
        ]
        verdict = "fausse" if not real or zone["sign"] == "bright" else "juste" if left < 0.75 else "ratée"
        verdicts.append(dict(id=zone["id"], x=zone["x"], y=zone["y"], radius=zone["radius"], sign=zone["sign"], left=left, dust=real, verdict=verdict))
    hit = {i for v in verdicts if v["verdict"] != "fausse" for i in v["dust"]}
    seen = [i for i, d in enumerate(dust) if d["ratio"] >= 1]
    mask = np.zeros(truth.shape, bool)
    for d in dust:
        mask |= np.hypot(xx - d["x"], yy - d["y"]) < 1.2 * d["radius"]
    return dict(
        name=name,
        dust=dust,
        zones=verdicts,
        ms=ms,
        visible=len(seen),
        found=len(hit & set(seen)),
        right=sum(v["verdict"] == "juste" for v in verdicts),
        weak=sum(v["verdict"] == "ratée" for v in verdicts),
        wrong=sum(v["verdict"] == "fausse" for v in verdicts),
        # Écart quadratique restant sur les poussières, et ajouté ailleurs.
        residual=float(np.sqrt((((truth + total)[mask]) ** 2).mean() / (truth[mask] ** 2).mean())),
        damage=float(100 * np.sqrt((total[~mask] ** 2).mean())),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--save")
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    names = args.names or sorted(p.stem for p in OUT.glob("*.npz"))
    results = [grade(n) for n in names]
    print(f"{'série':16}{'poussières':>11}{'visibles':>9}{'trouvées':>9}{'justes':>7}{'ratées':>8}{'fausses':>8}{'reste':>7}{'dégât %':>8}{'ms':>6}")
    for r in results:
        print(f"{r['name']:16}{len(r['dust']):11}{r['visible']:9}{r['found']:9}{r['right']:7}{r['weak']:8}{r['wrong']:8}{r['residual']:7.0%}{r['damage']:8.3f}{r['ms']:6}")
    if args.save:
        (OUT / f"{args.save}.json").write_text(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
