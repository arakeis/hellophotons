"""Essais sur IC 1805 et M31 avec des anneaux ajoutés sur une copie. Aucune modification du FITS fourni."""

import argparse
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

from dust import analyze, apply

HASHES = json.loads(Path(__file__).with_name("nocturne.json").read_text())
IC1805 = HASHES["IC1805_drizzle_331x10s_55min.fits"]
M31 = HASHES["M31_302x10s_50min.fits"]


def inject(data, field=IC1805):
    """Nombre égal d'empreintes pour chaque couple contraste et signe."""
    if field == IC1805:
        nx, width, height = 6, 720, 768
        rng = np.random.default_rng(3112026)
        levels = np.tile([-0.03, -0.01, -0.005, 0.005, 0.01, 0.03], 10)
    else:
        nx, width, height = 12, 700, 700
        rng = np.random.default_rng(122271)
        # La mosaïque de M31 comporte des bords et des cellules entières à zéro.
        # Sélectionner la grille sur la seule couverture, avant de distribuer les contrastes.
        area = data[:, :4200, :8400]
        covered = (np.isfinite(area) & (area > 0)).all(axis=0)
        complete = covered.reshape(6, height, nx, width).all(axis=(1, 3))
        cells = rng.choice(np.flatnonzero(complete), size=48, replace=False)
        levels = np.tile([-0.03, -0.01, -0.005, -0.003, 0.003, 0.005, 0.01, 0.03], 6)
    depths = rng.permutation(levels)
    marks = []
    for j, d in enumerate(depths):
        if field == M31:
            j = cells[j]
        x = (j % nx) * width + width // 2 + rng.integers(-45, 46)
        y = (j // nx) * height + height // 2 + rng.integers(-45, 46)
        R = rng.uniform(39, 146)
        inner = rng.uniform(0.36, 0.62)
        # Disque évidé et déplacement cumulé de plusieurs poses dans une direction.
        Y, X = np.mgrid[-220:221, -220:221]
        length = rng.uniform(0.08, 0.38)
        angle = rng.uniform(0, 2 * np.pi)
        mask = np.zeros(X.shape)
        for t in np.linspace(-length / 2, length / 2, 15):
            u = X / R - t * np.cos(angle)
            v = Y / R - t * np.sin(angle)
            radius = np.hypot(u, v)
            mask += ((radius >= inner) & (radius <= 1)) / 15
        mask = nd.gaussian_filter(mask, R * rng.uniform(0.055, 0.105))
        data[:, y - 220 : y + 221, x - 220 : x + 221] *= 1 + d * mask
        marks.append((int(x), int(y), float(R), float(d)))
    return marks


def photometry(reference, bad, trial):
    """Flux d'ouverture des pics stellaires mesurables dans l'empreinte injectée."""
    y, x = np.mgrid[-13:14, -13:14]
    r2 = x * x + y * y
    core = r2 <= 36
    sky = (r2 >= 81) & (r2 <= 169)

    def flux(a):
        return a[core].sum() - core.sum() * np.median(a[sky])

    q = reference[1]
    peaks = (q == nd.maximum_filter(q, 27)) & (q > np.nanmedian(q) * 1.03)
    peaks[:13] = peaks[-13:] = False
    peaks[:, :13] = peaks[:, -13:] = False
    values = []
    for yy, xx in np.argwhere(peaks):
        if q[yy, xx] <= 0 or abs(bad[1, yy, xx] / q[yy, xx] - 1) < 0.0025:
            continue
        roi = np.s_[yy - 13 : yy + 14, xx - 13 : xx + 14]
        f = flux(q[roi])
        if f > 0:
            values.append([float(abs(flux(v[1][roi]) / f - 1)) for v in (bad, trial)])
    return values


def relative_error(a, b):
    ok = np.isfinite(a) & (a > 0)
    return float(np.sum(abs(np.divide(b, a, out=np.ones_like(a), where=ok) - 1), dtype=np.float64))


def evaluate_image(ref, bad, cs, marks, cell=(720, 768)):
    width, height = cell
    trial = bad.copy()
    for c in cs:
        apply(trial, c)
    used = set()
    rows = []
    stars = []
    for x, y, r, d in marks:
        # Une cellule entière par défaut, sans chevauchement ni débordement.
        y0, x0 = (y // height) * height, (x // width) * width
        roi = np.s_[:, y0 : y0 + height, x0 : x0 + width]
        match = [
            c
            for c in cs
            if np.hypot(c["x"] - x, c["y"] - y) < 0.5 * r
            and (c["sign"] == "dark") == (d < 0)
            and 0.5 * r <= c["radius"] <= 1.6 * r
        ]
        used.update(c["id"] for c in match)
        before, after = [relative_error(ref[roi], v[roi]) for v in (bad, trial)]
        stars.extend(photometry(ref[roi], bad[roi], trial[roi]))
        rows.append(
            {
                "x": x,
                "y": y,
                "radius": r,
                "depth": d,
                "detected": bool(match),
                "gain": 1 - after / before,
            }
        )

    def total(v):
        return sum(relative_error(a, b) for a, b in zip(ref, v))

    return {
        "hits": sum(t["detected"] for t in rows),
        "extra": len(cs) - len(used),
        "worse": sum(t["gain"] < 0 for t in rows),
        "better": sum(t["gain"] > 0 for t in rows),
        "gain": 1 - total(trial) / total(bad),
        "stars": len(stars),
        "flux_median": np.median(stars, axis=0).tolist() if stars else [],
        "flux_p90": np.percentile(stars, 90, axis=0).tolist() if stars else [],
        "details": rows,
    }


def run(f):
    with f.open("rb") as fd:
        field = hashlib.file_digest(fd, "sha256").hexdigest()
        if field not in (IC1805, M31):
            raise ValueError("Le test requiert le FITS original de Nocturne pour IC 1805 ou M31.")
    versions = ("v1", "v2", "v3") if field == IC1805 else ("v2", "v3")
    cell = (720, 768) if field == IC1805 else (700, 700)
    result = {}
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "avec-anneaux.fits"
        ref = fits.getdata(f).astype("f")
        bad = ref.copy()
        marks = inject(bad, field)
        fits.writeto(path, bad)
        # Même précision de stockage avant et après correction.
        for version in versions:
            null = analyze(f, "residual", version)
            cs = analyze(path, "residual", version)
            stats = evaluate_image(ref, bad, cs, marks, cell)
            result[version] = {"original": len(null), **stats}
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    print(json.dumps(run(parser.parse_args().file), indent=2, allow_nan=False))
