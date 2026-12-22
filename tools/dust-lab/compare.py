"""Comparer deux empilements déjà alignés, même sélection et même référence."""

import argparse
import json
from pathlib import Path

import numpy as np
from astropy.io import fits

from dust import apply, inspect_image


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sans", type=Path)
    parser.add_argument("avec", type=Path)
    parser.add_argument("--model", choices=["v1", "v2", "v3", "v4"], default="v4")
    parser.add_argument("--mode", choices=["missing", "residual"], default="missing")
    parser.add_argument("--point", action="append", nargs=2, type=float, metavar=("X", "Y"))
    args = parser.parse_args()
    a = fits.getdata(args.sans).astype(float)
    b = fits.getdata(args.avec).astype(float)
    if a.shape != b.shape or a.ndim != 3 or a.shape[0] != 3:
        parser.error("Deux images RVB de mêmes dimensions sont requises.")
    cs = inspect_image(args.sans, args.mode, args.model, points=args.point or [])["candidates"]
    result = []
    for c in cs:
        y, x, R = c["y"], c["x"], c["radius"]
        i, j = int(x), int(y)
        r0 = int(2 * R)
        y0, y1 = max(0, j - r0), min(a.shape[1], j + r0 + 1)
        x0, x1 = max(0, i - r0), min(a.shape[2], i + r0 + 1)
        yy, xx = np.mgrid[y0:y1, x0:x1]
        sl = np.s_[:, y0:y1, x0:x1]
        U = (xx - x) / R
        V = (yy - y) / R
        d = np.hypot(U, V)
        outer = (d >= 1.55) & (d < 2)
        inner = d <= 1.5
        corrected = a.copy()
        apply(corrected, c)
        stats = []
        per_channel = []
        for degree in [1, 2]:
            f = [np.ones_like(d), U, V]
            if degree == 2:
                f += [U * U, U * V, V * V]
            M = np.stack(f, axis=-1)
            scores = []
            for aa, bb, cc in zip(a[sl], b[sl], corrected[sl]):
                mask = np.isfinite(aa) & np.isfinite(bb) & (aa > 0) & (bb > 0)
                z = np.log(aa / bb)
                use = outer & mask
                for _ in range(3):
                    beta = np.linalg.lstsq(M[use], z[use], rcond=None)[0]
                    trend = M @ beta
                    resid = z - trend
                    sigma = 1.4826 * np.median(abs(resid[use]))
                    use = outer & mask & (abs(resid) < 3 * sigma)
                scores.append(
                    [
                        100 * np.mean(np.abs(field[inner & mask]))
                        for field in [resid, np.log(cc / bb) - trend]
                    ]
                )
            before, after = np.mean(scores, axis=0)
            stats.append([before, after, 100 * (1 - after / before)])
            per_channel.append(scores)

        result.append(
            {"id": c["id"], "x": x, "y": y, "radius": R, "stats": stats, "scores": per_channel}
        )
    print(json.dumps(result, indent=1, allow_nan=False))


if __name__ == "__main__":
    run()
