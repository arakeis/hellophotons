"""Cartes réduites et repérage des poussières dans un flat ou un corrigé.

Tout est en blocs de STEP pixels et en logarithme : une ombre de 2 % vaut -0,02.
Ce repérage prépare la validation humaine. Il ne lit jamais une image du ciel et
n'a aucun lien avec le détecteur que l'on veut noter.
"""

import numpy as np
from scipy import fft as sfft
from scipy import ndimage as nd

STEP = 6
RADII = 4 * 1.18 ** np.arange(17)  # 24 à 340 px
HOLES = (0, 0.35, 0.5)


def blocks(z, step=STEP):
    h, w = (s // step * step for s in z.shape)
    return z[:h, :w].reshape(h // step, step, w // step, step).mean((1, 3))


def vignette(z, degree=6):
    """Surface lisse ajustée au champ entier. Les poussières, minoritaires, pèsent peu."""
    y, x = (np.linspace(-1, 1, n) for n in z.shape)

    def terms(y, x):
        y, x = (np.polynomial.legendre.legvander(v, degree) for v in (y, x))
        return [np.outer(y[:, i], x[:, j]) for i in range(degree + 1) for j in range(degree + 1 - i)]

    basis = np.stack([t.ravel() for t in terms(y[::4], x[::4])], 1)
    seen, weight = z[::4, ::4].ravel(), np.ones(basis.shape[0])
    for _ in range(8):
        fit = np.linalg.lstsq(basis * weight[:, None], seen * weight, rcond=None)[0]
        gap = seen - basis @ fit
        scale = 2 * 1.4826 * np.median(np.abs(gap)) + 1e-9
        weight = 1 / np.sqrt(1 + (gap / scale) ** 2)
    return sum(c * t for c, t in zip(fit, terms(y, x)))


def flatten(z, size=60):
    """Retire le vignetage, puis ce qui reste de plus large que la plus grande poussière."""
    z = z - vignette(z)
    small = nd.median_filter(z, 5)[::4, ::4]
    n = size // 4
    padded = np.pad(small, 2 * n, mode="reflect")
    wide = nd.gaussian_filter(nd.median_filter(padded, 2 * n + 1), 4)[2 * n : -2 * n, 2 * n : -2 * n]
    y, x = np.indices(z.shape) / 4
    return z - nd.map_coordinates(wide, [y, x], order=1, mode="nearest")


def stamp(r, hole):
    """Disque ou anneau à bords doux, de profondeur 1, et la zone où on l'ajuste."""
    n = int(np.ceil(1.6 * r))
    y, x = np.mgrid[-n : n + 1, -n : n + 1]
    d = np.hypot(x, y)
    soft = max(0.7, 0.05 * r)

    def disc(edge):
        return 1 / (1 + np.exp(np.clip((d - edge) / soft, -50, 50)))

    area = d <= 1.5 * r
    return np.where(area, disc(r) - (disc(hole * r) if hole else 0), 0), area


def correlate(z, k):
    n = k.shape[0] // 2
    padded = np.pad(z, n, mode="reflect")
    shape = [sfft.next_fast_len(s + 2 * n, real=True) for s in padded.shape]
    f = sfft.irfft2(sfft.rfft2(padded, shape) * np.conj(sfft.rfft2(k, shape)), shape)
    return f[: z.shape[0], : z.shape[1]]


def matched(z, r, hole, noise):
    """En chaque point : profondeur ajustée, part expliquée du relief, rapport au bruit."""
    k, area = stamp(r, hole)
    centred = np.where(area, k - k[area].mean(), 0)
    energy = (centred**2).sum()
    depth = -correlate(z, centred) / energy
    mean = correlate(z, area / area.sum())
    relief = correlate(z**2, area.astype(float)) - area.sum() * (mean**2 + noise**2)
    signal = depth**2 * energy
    return depth, signal / np.maximum(relief, signal), depth * np.sqrt(energy) / noise


def grain(z):
    """Bruit d'un bloc à l'autre, insensible aux structures larges."""
    d = (z[1:, 1:] - z[1:, :-1] - z[:-1, 1:] + z[:-1, :-1]) / 2
    return max(1e-6, 1.4826 * np.median(np.abs(d - np.median(d))))


def spots(z, depth=0.002, share=0.4, sure=18, limit=80):
    """La poussière la mieux ajustée d'abord, puis on la retire et on recommence."""
    rest, noise, kept = z.copy(), grain(z), []
    shapes = {(r, hole): matched(rest, r, hole, noise) for r in RADII for hole in HOLES}
    for _ in range(limit):
        best = None
        for (r, hole), (d, fit, ratio) in shapes.items():
            value = np.where((d > depth) & (fit > share) & (ratio > sure), ratio * fit, 0)
            y, x = np.unravel_index(value.argmax(), value.shape)
            if value[y, x] and (best is None or value[y, x] > best[0]):
                best = value[y, x], d[y, x], x, y, r, hole
        if best is None:
            break
        _, d, x, y, r, hole = best
        k, _ = stamp(r, hole)
        n = k.shape[0] // 2
        ys, xs = slice(max(0, y - n), y + n + 1), slice(max(0, x - n), x + n + 1)
        part = rest[ys, xs]
        rest[ys, xs] = part + d * k[ys.start - y + n :, xs.start - x + n :][: part.shape[0], : part.shape[1]]
        # Le même anneau s'ajuste souvent en deux fois : ne garder que le premier cercle.
        if all(np.hypot(x - a, y - b) > 0.4 * max(r, q) for _, a, b, q in kept):
            kept.append((d, x, y, r))
        for (q, h), layers in shapes.items():  # Seul le voisinage a changé.
            m = n + int(np.ceil(1.6 * q))
            outer = tuple(slice(max(0, p - 2 * m), p + 2 * m + 1) for p in (y, x))
            inner = tuple(slice(max(0, p - m), p + m + 1) for p in (y, x))
            for layer, new in zip(layers, matched(rest[outer], q, h, noise)):
                target = layer[inner]
                a, b = inner[0].start - outer[0].start, inner[1].start - outer[1].start
                target[:] = new[a : a + target.shape[0], b : b + target.shape[1]]
    return kept
