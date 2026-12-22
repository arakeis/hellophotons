"""Lecture du voisinage des poussières. L'inférence ne dépend que de NumPy et SciPy."""

from pathlib import Path

import numpy as np
from scipy.special import expit

WEIGHTS = Path(__file__).with_name("context-v2.npz")
ANGLES = np.arange(48) * np.pi / 24
RADII = np.arange(0.05, 2, 0.1)[:, None]


def context(patches, signs):
    """Déroule le voisinage en 20 rayons × 24 directions. Un anneau devient une bande."""
    v = patches * np.asarray(signs)[:, None, None]
    opposite = (v + np.roll(v, 24, axis=2)) * 0.5
    background = np.median(opposite[:, 14:], axis=(1, 2), keepdims=True)
    # Estimation robuste de la pente sur les directions opposées du bord.
    s = np.median((v[:, 14:] - opposite[:, 14:]) / RADII[14:], axis=1)
    co, si = np.cos(ANGLES), np.sin(ANGLES)
    # Chaque paire à angle droit fournit une estimation du vecteur pente.
    orth = np.roll(s, -12, axis=1)
    gx = np.median(s * co - orth * si, axis=1)
    gy = np.median(s * si + orth * co, axis=1)
    slope = RADII * (gx[:, None, None] * co + gy[:, None, None] * si)
    ref = np.median(opposite[:, :10] - background, axis=2)
    scale = np.sqrt(np.mean(ref**2, axis=1))[:, None, None] + 0.0007
    a = (v - background - slope) / scale
    b = (opposite - background) / scale
    # Lisser deux directions voisines après limitation de l'influence des étoiles.
    x = np.stack((a, b), axis=1).clip(-3, 3)
    return x.reshape(len(x), 2, 20, 24, 2).mean(-1).astype(np.float32)


def predict(x, weights):
    """Trois convolutions 3 × 3. Périodicité sur l'angle, bord prolongé sur le rayon."""
    for k, stride in enumerate((1, 2, 2)):
        x = np.pad(x, ((0, 0), (0, 0), (1, 1), (0, 0)), mode="edge")
        x = np.concatenate((x[:, :, :, -1:], x, x[:, :, :, :1]), axis=3)
        blocks = np.lib.stride_tricks.sliding_window_view(x, (3, 3), axis=(2, 3))
        blocks = blocks[:, :, ::stride, ::stride].transpose(0, 2, 3, 1, 4, 5)
        batch, height, width = blocks.shape[:3]
        kernel = weights[f"w{k}"]
        out = blocks.reshape(batch * height * width, -1) @ kernel.reshape(len(kernel), -1).T
        x = (
            np.maximum(out + weights[f"b{k}"], 0)
            .reshape(batch, height, width, -1)
            .transpose(0, 3, 1, 2)
        )
    features = x.mean(3).reshape(len(x), -1)
    return expit((features @ weights["w3"].T + weights["b3"])[:, 0])
