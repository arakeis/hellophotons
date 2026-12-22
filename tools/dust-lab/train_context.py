"""Entraîner le classifieur de contexte V2 sur M8 et le champ de Sadr."""

import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import torch
from scipy.special import expit
from torch import nn
from torch.nn import functional as F

from context_cnn import context, predict
from dust import dx, dy, polar, proposals, r, scales, sky

HERE = Path(__file__).resolve().parent


class Detector(nn.Module):
    def __init__(self):
        super().__init__()
        self.layers = nn.ModuleList(
            [nn.Conv2d(2, 8, 3), nn.Conv2d(8, 12, 3, 2), nn.Conv2d(12, 16, 3, 2), nn.Linear(80, 1)]
        )

    def forward(self, x):
        for layer in self.layers[:-1]:
            x = F.pad(x, (0, 0, 1, 1), mode="replicate")
            x = F.pad(x, (1, 1, 0, 0), mode="circular")
            x = F.relu(layer(x))
        return self.layers[-1](x.mean(3).flatten(1))[:, 0]


def draw(rng, v, labels, signs, profiles):
    """Ombres de poussière et contre-exemples sur des mesures de vrais ciels."""
    rand = rng.uniform
    for i, yes in enumerate(labels):
        a = rand(0, 2 * np.pi)
        x = dx * np.cos(a) + dy * np.sin(a)
        y = dy * np.cos(a) - dx * np.sin(a)
        x = x + rand(-0.14, 0.14)
        y = y + rand(-0.14, 0.14)
        rho = np.hypot(x, y * rand(0.88, 1.14)) / rand(0.83, 1.19)
        amp = np.exp(rand(np.log(0.0035), np.log(0.065)))
        if yes:
            if rand() < 0.32:
                profile = profiles[rng.integers(len(profiles))]
                shape = -np.interp(rho, r[:15, 0], profile, right=0)
            else:
                edge = rand(0.05, 0.2)
                inner = rand(0.25, 0.68)
                shape = expit((1 - rho) / edge) * (1 - rand(0.45, 1) * expit((inner - rho) / edge))
                shape /= shape.max()
            if rand() < 0.35:
                # Filament ou étoile dans une partie de la couronne.
                v[i] += (
                    amp * rand(0.2, 3) * np.exp(-(((x - rand(-1.9, 1.9)) / rand(0.08, 0.4)) ** 2))
                )
        else:
            kind = rng.integers(7)
            if kind == 0:
                shape = np.exp(-((rho / rand(0.09, 0.42)) ** 2))
            elif kind == 1:
                shape = np.exp(-(((rho - 0.7) / 0.24) ** 2)) * expit(9 * (x + rand(-0.5, 0.4)))
            elif kind == 2:
                shape = expit(9 * (x + rand(-0.8, 0.8)))
            elif kind == 3:
                shape = np.exp(-(((rho - rand(1.7, 2.7)) / 0.45) ** 2)) * -1
            elif kind == 4:
                shape = np.exp(-((np.hypot(x - rand(0.45, 1.4), y) / rand(0.25, 0.9)) ** 2))
            elif kind == 5:
                shape = np.exp(
                    -(((x + rand(-0.6, 0.6) + rand(-0.8, 0.8) * y**2) / rand(0.08, 0.85)) ** 2)
                )
            else:
                shape = np.zeros_like(x)
        v[i] += signs[i] * amp * shape


def samples(f, profiles, seed, n=7000):
    z, valid = sky(f)
    c = proposals(z, valid)
    rng = np.random.default_rng(seed)
    xx = []
    yy = []
    for start in range(0, n, 128):
        k = min(128, n - start)
        b = rng.choice(scales, k)
        x = rng.uniform(2 * b + 1, z.shape[1] - 2 * b - 1)
        y = rng.uniform(2 * b + 1, z.shape[0] - 2 * b - 1)
        v = polar(z, np.column_stack((x, y, b)))
        v *= np.exp(rng.uniform(-0.35, 1.3, (k, 1, 1)))
        v += rng.normal(size=v.shape) * rng.uniform(0, 0.0013, (k, 1, 1))
        labels = rng.random(k) < 0.6
        signs = rng.choice([-1, 1], k)
        draw(rng, v, labels, signs, profiles)
        xx.append(context(v, signs))
        yy.append(labels)
    # Pics naturels sans injection. Les étiquettes négatives sont présumées.
    for block in np.array_split(c, max(1, len(c) // 128)):
        if len(block):
            xx.append(context(polar(z, block), np.sign(block[:, 3])))
            yy.append(np.zeros(len(block), bool))
    return np.concatenate(xx), np.concatenate(yy)


def train(folder, path):
    torch.manual_seed(261222)
    torch.set_num_threads(4)
    torch.use_deterministic_algorithms(True)
    with np.load(HERE / "profils.npz") as data:
        profiles = data["Bath"]
    manifest = json.loads((HERE / "nocturne.json").read_text())
    inputs = []
    for i, name in enumerate(("M8_460x10s_77min.fits", "SH2-108_238x10s_40min.fits")):
        f = folder / name
        if hashlib.sha256(f.read_bytes()).hexdigest() != manifest[name]:
            raise ValueError(f"{name} ne correspond pas au corpus.")
        inputs.append(samples(f, profiles, 8431 + i))
        print(name, len(inputs[-1][1]), flush=True)
    xx = np.concatenate([x for x, y in inputs])
    yy = np.concatenate([y for x, y in inputs])
    print("Exemples positifs", int(yy.sum()), "sur", len(yy), flush=True)
    x = torch.from_numpy(xx)
    y = torch.from_numpy(yy.astype("f"))
    net = Detector()
    opt = torch.optim.AdamW(net.parameters(), lr=0.003)
    for epoch in range(15):
        total = 0.0
        net.train()
        for ids in torch.randperm(len(x)).split(128):
            opt.zero_grad(set_to_none=True)
            out = net(x[ids])
            loss = F.binary_cross_entropy_with_logits(out, y[ids])
            loss.backward()
            opt.step()
            total += loss.item() * len(ids)
        print(epoch + 1, round(total / len(x), 6), flush=True)
    weights = {}
    for i, layer in enumerate(net.layers):
        weights["w" + str(i)] = layer.weight.detach().numpy()
        weights["b" + str(i)] = layer.bias.detach().numpy()
    with torch.no_grad():
        pred = net.eval()(x[:256]).sigmoid().numpy()
    err = np.max(abs(pred - predict(xx[:256], weights)))
    print("Écart maximal NumPy / PyTorch", err, "paramètres", sum(v.size for v in weights.values()))
    if err > 1e-5:
        raise ValueError("Échec du contrôle d'export")
    with path.open("xb") as f:
        np.savez(f, **weights)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    train(args.folder, args.output)
