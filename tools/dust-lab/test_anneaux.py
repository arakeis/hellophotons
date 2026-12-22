import argparse
import json
from pathlib import Path

import numpy as np

from dust import channels, filter_candidates, gain, guarded, nd, sky, weights


def process(base, valid, rgb, w, cnn, model):
    out, m = filter_candidates(base, valid, rgb, w, cnn=cnn, refine=model == "v3")
    return out, guarded(m, out)


def run():
    rng = np.random.default_rng(8192)
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", choices=["v1", "v2", "v3"], default="v3")
    model = parser.parse_args().model
    w, cnn = weights(model)
    results = []
    for key in ["M45", "NGC281"]:
        f = next(Path(".").glob(key + "_*.fits"))
        z, v = sky(f)
        rgb, ok = channels(f)
        valid = v & ok
        out, h = process(z, valid, rgb, w, cnn, model)
        print(key, "propositions avant injection dans tout le champ", len(out), flush=True)
        for sample in range(32):
            side = 144
            u = rng.integers(0, z.shape[0] - side)
            t = rng.integers(0, z.shape[1] - side)
            sub = np.s_[u : u + side, t : t + side]
            center = rng.uniform(62, 82, 2)
            y, x = center
            b = rng.uniform(7, 22)
            inner = rng.uniform(0.36, 0.65)
            sig = rng.uniform(0.07, 0.20)
            Y, X = np.mgrid[:side, :side]
            U = X - x
            V = Y - y
            mask = np.zeros_like(U)
            for xx, yy in rng.normal(0, sig * b, (24, 2)):
                rad = np.hypot(U - xx, V - yy) / b
                mask += ((rad > inner) & (rad < 1)) / 24
            mask = nd.gaussian_filter(mask, 0.8)
            for depth in (-0.03, -0.01, 0.01, 0.03):
                add = np.log1p(depth * mask)
                base = z[sub] + add
                out, h = process(base, valid[sub], rgb[:, sub[0], sub[1]] + add, w, cnn, model)
                err = add.copy()
                hit = 0
                for xx, yy, bb, amp, p, i in out:
                    if (
                        np.hypot(x - xx, y - yy) < b * 0.5
                        and amp * depth > 0
                        and 0.5 * b <= bb <= 1.6 * b
                    ):
                        hit += 1
                    err -= gain(xx, yy, bb, h[int(i)], X, Y)
                improvement = 1 - np.sum(abs(np.expm1(err))) / np.sum(abs(np.expm1(add)))
                results.append([key, sample, depth, hit, len(out), float(improvement)])
    Path(f"rings-{model}.json").write_text(json.dumps(results, indent=1))
    for d in [None, -0.03, -0.01, 0.01, 0.03]:
        rr = [q for q in results if d is None or d == q[2]]
        vals = [q[-1] for q in rr if q[3]]
        print(
            "amp",
            d,
            "cases",
            len(rr),
            "hit",
            len(vals),
            "better",
            sum(q[-1] > 0 for q in rr),
            "worse",
            sum(q[-1] < 0 for q in rr),
            "extra",
            sum(q[4] - q[3] for q in rr),
            "med/hit",
            round(float(np.median(vals)), 4) if vals else None,
        )


if __name__ == "__main__":
    run()
