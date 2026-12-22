import argparse
import json
from pathlib import Path

import numpy as np

from dust import channels, filter_candidates, gain, guarded, r, sky, weights


def shape(R, template):
    return np.interp(R, np.r_[r[:15, 0], 1.55], np.r_[template, 0])


def trial():
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", choices=["v1", "v2", "v3"], default="v3")
    model = parser.parse_args().model
    w, cnn = weights(model)
    templates = np.load(Path(__file__).with_name("profils.npz"))["Palomar"]
    rng = np.random.default_rng(1284)
    rows = []
    n_outside = 0
    for key in ["M16", "NGC7000"]:
        f = next(Path(".").glob(key + "_*.fits"))
        src, v = sky(f)
        ch, _ok = channels(f)
        for j, template in enumerate(templates):
            for depth in (-0.03, -0.01, 0.01, 0.03):
                side = 144
                u0 = rng.integers(0, src.shape[0] - side)
                v0 = rng.integers(0, src.shape[1] - side)
                sl = np.s_[u0 : u0 + side, v0 : v0 + side]
                base = src[sl]
                rgb = ch[:, sl[0], sl[1]]
                valid = v[sl]
                y, x = rng.uniform(62, 82, 2)
                b = rng.uniform(7, 20)
                angle = rng.uniform(0, np.pi)
                Y, X = np.mgrid[:side, :side]
                U = (X - x) * np.cos(angle) + (Y - y) * np.sin(angle)
                V = -(X - x) * np.sin(angle) + (Y - y) * np.cos(angle)
                radius = np.hypot(U, V * rng.uniform(0.85, 1.15)) / b
                add = np.log1p(-depth * shape(radius, template))
                z = base + add
                out, m = filter_candidates(z, valid, rgb + add, w, cnn=cnn, refine=model == "v3")
                h = guarded(m, out)
                err = add.copy()
                hit = 0
                for xx, yy, bb, t, p, i in out:
                    if (
                        np.hypot(x - xx, y - yy) < b * 0.5
                        and t * depth > 0
                        and 0.5 * b <= bb <= 1.6 * b
                    ):
                        hit += 1
                    else:
                        n_outside += 1
                    err -= gain(xx, yy, bb, h[int(i)], X, Y)
                improvement = 1 - np.sum(abs(np.expm1(err))) / np.sum(abs(np.expm1(add)))
                rows.append([key, j, depth, hit, len(out), float(improvement)])
    Path(f"injections-{model}.json").write_text(json.dumps(rows, indent=1))
    print("trials", len(rows), "unmatched", n_outside)
    for a in [None, -0.03, -0.01, 0.01, 0.03]:
        rr = [q for q in rows if a is None or a == q[2]]
        vals = [q[-1] for q in rr if q[3]]
        print(
            "amp",
            a,
            "cases",
            len(rr),
            "hit",
            len(vals),
            "better",
            sum(q[-1] > 0 for q in rr),
            "worse",
            sum(q[-1] < 0 for q in rr),
            "med/hit",
            round(float(np.median(vals)), 4) if vals else None,
        )


if __name__ == "__main__":
    trial()
