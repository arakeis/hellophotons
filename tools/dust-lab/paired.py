"""Grandes couronnes dédoublées par un flat décalé, sur les cartes logarithmiques."""

import numpy as np
from scipy import ndimage as nd
from scipy import signal
from scipy.optimize import least_squares
from scipy.special import ndtr


def _ring(d, outer, inner, blur):
    return ndtr((outer - d) / blur) - ndtr((inner - d) / blur)


def _peaks(response, mask, radius):
    maxima = nd.maximum_filter(response, int(0.7 * radius))
    y, x = np.where(mask & (response == maxima) & (response > 2.6))
    # Borner aussi le nombre de comparaisons dans les champs très structurés.
    return np.column_stack((x, y))[np.argsort(-response[y, x])[:64]]


def _seeds(z, valid):
    distance = nd.distance_transform_edt(np.pad(valid, 1))[1:-1, 1:-1]
    seeds = []
    for radius in (22, 27, 33, 40, 49, 56):
        if min(z.shape) < 3 * radius:
            break
        # Un filtre annulaire à somme nulle élimine une pente du ciel.
        n = int(1.6 * radius)
        y, x = np.mgrid[-n : n + 1, -n : n + 1]
        ring = _ring(np.hypot(x, y) / radius, 1, 0.36, 0.107)
        kernel = ring - nd.gaussian_filter(ring, 0.22 * radius)
        kernel /= np.sum(kernel * ring)
        response = signal.fftconvolve(z, kernel.astype("f"), mode="same")
        mask = (distance > 1.5 * radius) & (abs(response) > 0.006)
        if not mask.any():
            continue
        # Rapporter le pic à la texture locale avant d'apparier les deux signes.
        high = nd.gaussian_filter(z, 0.075 * radius) - nd.gaussian_filter(z, 0.245 * radius)
        power = nd.uniform_filter(high**2, round(2.4 * radius))
        score = response / np.sqrt(np.maximum(power, 1e-8))
        halos = _peaks(score, mask, radius)
        for x, y in _peaks(-score, mask, radius):
            gaps = np.linalg.norm(halos - [x, y], axis=1) / radius
            for hx, hy in halos[(gaps > 0.3) & (gaps < 1.3)]:
                seeds.append((score[hy, hx] - score[y, x], radius, x, y, hx, hy))
    return sorted(seeds, reverse=True)[:16]


def _fit(rgb, radius, x, y, hx, hy, *, locked=False):
    """Ajuster les deux bords de chaque anneau sur les gradients du ciel.

    On estime un seul profil de transmission. Dans le logarithme de l'image
    l'empreinte d'un flat déplacé est la différence de ses deux translations.
    """
    ox, oy = (x + hx) / 2, (y + hy) / 2
    grid = np.linspace(-1.6, 1.6, 39)
    u, v = np.meshgrid(grid, grid)
    disc = np.hypot(u, v) < 1.55
    u, v = u[disc], v[disc]
    smoothing = 0.055
    left, top = int(ox - 2 * radius), int(oy - 2 * radius)
    bottom, right = int(oy + 2 * radius + 1), int(ox + 2 * radius + 1)
    if min(left, top) < 0 or bottom > rgb.shape[1] or right > rgb.shape[2]:
        return None
    coords = [v * radius + oy - top, u * radius + ox - left]
    data = np.array(
        [
            [
                nd.map_coordinates(
                    nd.gaussian_filter(patch, smoothing * radius, order=order), coords, order=1
                )
                * radius
                for order in [(0, 1), (1, 0)]
            ]
            for patch in rgb[:, top:bottom, left:right]
        ]
    )
    observed = np.median(data, axis=0)
    # Dérivée d'un disque évidé aux bords flous. Les distances sont en rayons.
    initial = np.array([x - ox, y - oy, hx - ox, hy - oy]) / radius

    def model(params):
        cx, cy, bx, by, outer, inner, blur, depth = params
        sigma = np.hypot(smoothing, blur)

        def edge(dx, dy):
            d = np.maximum(np.hypot(dx, dy), 1e-6)
            slope = np.exp(-0.5 * ((d - inner) / sigma) ** 2) - np.exp(
                -0.5 * ((d - outer) / sigma) ** 2
            )
            return np.array([dx, dy]) * (slope * depth / (np.sqrt(2 * np.pi) * sigma * d))

        return edge(u - bx, v - by) - edge(u - cx, v - cy)

    start = np.r_[initial, 1.0, 0.36, 0.105, 0.017]
    lower = np.r_[initial - 0.19, 0.76, 0.19, 0.05, 0.004]
    upper = np.r_[initial + 0.19, 1.24, 0.60, 0.21, 0.05]
    # En édition, imposer la croix, le rayon et le déplacement du flat.
    first = 5 if locked else 0

    def residual(free):
        return (model(np.concatenate((start[:first], free))) - observed).ravel()

    fit = least_squares(
        residual,
        start[first:],
        bounds=(lower[first:], upper[first:]),
        loss="soft_l1",
        f_scale=0.008,
        max_nfev=24,
    )
    params = np.concatenate((start[:first], fit.x))
    cx, cy, bx, by, outer, inner, blur, depth = params
    gap = np.hypot(cx - bx, cy - by) / outer
    if not fit.success or not (
        0.25 <= gap <= 1.35 and 0.2 < inner / outer < 0.65 and depth >= 0.006
    ):
        return None

    # Les deux moitiés doivent porter le motif. Une ombre seule ou un
    # filament présent dans une seule bande ne justifie pas un second gain.
    prediction = model(params)
    length = np.linalg.norm(prediction, axis=0)
    edge = length > 0.24 * length.max()
    side = (u - (cx + bx) / 2) * (bx - cx) + (v - (cy + by) / 2) * (by - cy)
    agreement = np.linalg.norm(observed - prediction, axis=0) < length
    halves = (edge & (side >= 0), edge & (side < 0))
    if any(half.sum() < 24 for half in halves):
        return None
    score = min(agreement[half].mean() for half in halves)
    aligned = (data * prediction).sum(axis=1)[:, edge] / length[edge] ** 2
    if not (
        score >= 0.72
        and (np.mean(aligned > 0, axis=1) >= 0.80).all()
        and (np.abs(np.median(aligned, axis=1) - 1) <= 0.35).all()
    ):
        return None
    return (
        cx * radius + ox,
        cy * radius + oy,
        (bx - cx) * radius,
        (by - cy) * radius,
        outer * radius,
        inner * radius,
        blur * radius,
        depth,
        score,
    )


def _zone(params, step):
    x, y, dx, dy, outer, inner, blur, depth, score = map(float, params)
    distances = np.arange(0.05, 1.5, 0.1)
    profile = -0.90 * depth * _ring(distances * outer, outer, inner, blur)
    profile *= np.clip((1.45 - distances) / 0.2, 0, 1)
    return {
        "x": (x + 0.5) * step - 0.5,
        "y": (y + 0.5) * step - 0.5,
        "radius": outer * step,
        "inner_radius": inner * step,
        "axis_ratio": 1.0,
        "angle": 0.0,
        "halo_offset": [dx * step, dy * step],
        "score": score,
        "sign": "dark",
        "log_profile": profile.tolist(),
    }


def detect(z, valid, rgb, step):
    for _, radius, x, y, hx, hy in _seeds(z, valid):
        fit = _fit(rgb, radius, x, y, hx, hy)
        if fit is not None:
            yield _zone(fit, step)


def refit(rgb, zone, step):
    x, y = (np.array([zone["x"], zone["y"]]) + 0.5) / step - 0.5
    dx, dy = np.array(zone["halo_offset"]) / step
    fit = _fit(rgb, zone["radius"] / step, x, y, x + dx, y + dy, locked=True)
    if fit is None:
        return None
    updated = _zone(fit, step)
    return dict(
        zone,
        inner_radius=updated["inner_radius"],
        score=updated["score"],
        log_profile=updated["log_profile"],
    )
