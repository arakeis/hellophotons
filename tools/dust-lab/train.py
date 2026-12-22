from pathlib import Path

import numpy as np
from scipy.special import expit
from sklearn.neural_network import MLPClassifier

from dust import dx, dy, measure, polar, proposals, r, scales, score, sky


def shape(R, template):
    return np.interp(R, np.r_[r[:15, 0], 1.55], np.r_[template, 0])


def dataset(name, templates, seed, n):
    rng = np.random.default_rng(seed)
    d = np.load(name + ".npz")
    z = d["z"]
    c = d["c"]
    rand = rng.uniform

    def randloc(n):
        b = rng.choice(scales, n)
        x = rand(2 * b + 1, z.shape[1] - 2 * b - 1)
        y = rand(2 * b + 1, z.shape[0] - 2 * b - 1)
        return np.stack((x, y, b), axis=1)

    F = []
    Y = []
    for i in range(0, n, 128):
        k = min(128, n - i)
        v = polar(z, randloc(k))
        v *= np.exp(rand(-0.3, 1.3, (k, 1, 1)))
        v += rng.normal(0, 1, (k, 20, 48)) * rand(0, 0.002, (k, 1, 1))
        labels = rng.choice([0, 1, 2], size=k, p=[0.35, 0.35, 0.30])
        for j, label in enumerate(labels):
            u = dx + rand(-0.14, 0.14)
            w = dy + rand(-0.14, 0.14)
            angle = rand(0, 2 * np.pi)
            p = u * np.cos(angle) + w * np.sin(angle)
            q = w * np.cos(angle) - u * np.sin(angle)
            size = rand(0.83, 1.18)
            R = np.hypot(p * rand(0.88, 1.17), q) / size
            amp = np.exp(rand(np.log(0.004), np.log(0.075)))
            if label == 0:
                # Vrais fonds sans injection, halos, filaments, arcs incomplets et gradients.
                typ = rng.integers(0, 5)
                if typ == 0:
                    v[j] += amp * np.exp(-((R / rand(0.09, 0.43)) ** 2))
                if typ == 1:
                    v[j] += (
                        amp
                        * rng.choice([-1, 1])
                        * np.exp(
                            -(
                                (
                                    (q + rand(-0.5, 0.5) + rand(-0.75, 0.75) * p**2)
                                    / rand(0.08, 0.75)
                                )
                                ** 2
                            )
                        )
                    )
                if typ == 2:
                    v[j] += (
                        amp
                        * rng.choice([-1, 1])
                        * np.exp(-(((R - 0.77) / 0.24) ** 2))
                        * expit(8 * (p + rand(-0.4, 0.4)))
                    )
                if typ == 3:
                    v[j] += amp * rng.choice([-1, 1]) * expit(8 * (p + rand(-0.8, 0.8)))
            else:
                if rand() < 0.5:
                    dust = shape(R, templates[rng.integers(len(templates))])
                else:
                    inner = rand(0.22, 0.72)
                    edge = rand(0.05, 0.2)
                    dust = -expit((1 - R) / edge) * (1 - rand(0.1, 1.0) * expit((inner - R) / edge))
                    dust /= max(0.1, -dust.min())
                v[j] += amp * (1 if label == 1 else -1) * dust
        F.append(measure(v)[0])
        Y.append(labels)
    for chunk in np.array_split(c, max(1, len(c) // 200)):
        F.append(measure(polar(z, chunk))[0])
        Y.append(np.zeros(len(chunk), int))
    return np.vstack(F), np.hstack(Y)


if __name__ == "__main__":
    templates = np.load("profils.npz")["Bath"]
    for name in ["M8", "SH2"]:
        f = next(Path(".").glob("M8_460*.fits" if name == "M8" else "SH2-108_238*.fits"))
        z, v = sky(f)
        np.savez(name + ".npz", z=z, v=v, c=proposals(z, v))
    print("Bath", templates.shape, flush=True)
    a, b = dataset("M8", templates, 1123, 7000)
    c, d = dataset("SH2", templates, 1124, 7000)
    x = np.vstack((a, c))
    y = np.hstack((b, d))
    mean = x.mean(0)
    std = x.std(0).clip(0.05)
    net = MLPClassifier(
        (32, 12),
        alpha=0.05,
        random_state=2026,
        max_iter=70,
        early_stopping=True,
        n_iter_no_change=9,
        batch_size=128,
    )
    net.fit((x - mean) / std, y)
    w = {"mean": mean, "std": std}
    for i, (l, k) in enumerate(zip(net.coefs_, net.intercepts_)):
        w["w" + str(i)] = l
        w["b" + str(i)] = k
    w = {k: v.astype("f") for k, v in w.items()}
    np.savez("apprentissage.npz", **w)
    print(
        "train",
        x.shape,
        np.bincount(y),
        "n_weights",
        sum(v.size for k, v in w.items() if k[0] in "bw"),
        "epochs",
        net.n_iter_,
        "max error",
        abs(net.predict_proba((x - mean) / std) - score(x, w)).max(),
    )
