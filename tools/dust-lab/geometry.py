"""Mesure locale d'une ombre ou d'un halo proposé par le détecteur ou pointé à la main."""

import math

import numpy as np
from scipy import ndimage as nd
from scipy.optimize import least_squares
from scipy.special import ndtr

import bayer
from dust_messages import message


MANUAL_RADII = (21.0, 336.0)


def limits(zone, *, manual=False):
    if manual and "halo_offset" not in zone:
        # Plage des recettes mesurées du moteur Rust, indépendante de la grille.
        return MANUAL_RADII
    base = zone.get("seed_radius", zone["radius"])
    return 0.70 * base, 1.40 * base


def axes(zone, x, y):
    """Coordonnées dans le repère du grand axe, le petit axe ramené à la même échelle."""
    if "angle" not in zone:
        return x, y
    angle = zone["angle"]
    c, s = math.cos(angle), math.sin(angle)
    return c * x + s * y, (c * y - s * x) / zone.get("axis_ratio", 1)


def _patch(original, x, y, radius, *, smooth=0.0):
    image, pattern = original
    # Coin pair pour ne pas décaler la matrice de Bayer.
    x0, y0 = (max(0, int(v - radius - 3) // 2 * 2) for v in (x, y))
    roi = image[..., y0 : int(y + radius + 4), x0 : int(x + radius + 4)]
    planes = bayer.demosaic(roi, pattern).reshape(-1, *roi.shape[-2:]).astype(float)
    planes[~np.isfinite(planes) | (planes <= 0)] = np.nan
    if np.isnan(planes).mean() > 0.12:
        return None
    scale = np.nanmedian(planes, axis=(1, 2), keepdims=True)
    signal = np.median(np.log(planes / scale), axis=0)
    # Une petite médiane élimine les pixels chauds sans réduire la résolution.
    filtered = nd.median_filter(signal, 3)
    filtered[~np.isfinite(signal)] = np.nan
    if smooth:
        # Sur une couronne tronquée, stabiliser les secteurs visibles sur
        # quelques pixels. Ne prendre aucune référence hors du capteur.
        valid = np.isfinite(filtered)
        weight = nd.gaussian_filter(valid.astype(float), smooth, mode="constant")
        total = nd.gaussian_filter(np.where(valid, filtered, 0), smooth, mode="constant")
        filtered = total / weight.clip(0.01)
        filtered[~valid | (weight < 0.5)] = np.nan

    def sample(dx, dy):
        return nd.map_coordinates(filtered, [y - y0 + dy, x - x0 + dx], order=1, cval=np.nan)

    return sample


def _ring(distance, outer, inner, blur):
    return ndtr((outer - distance) / blur) - ndtr((inner - distance) / blur)


def _manual_samples(sample, zone, report=None):
    """Remesurer la couronne désignée, même si le petit disque initial était son creux."""
    # Médianes locales en coordonnées polaires. Ne pas prolonger le ciel
    # manquant par symétrie ni utiliser les pixels déjà corrigés.
    r = (np.arange(120)[:, None] + 0.5) * 1.8 / 120
    a = np.arange(120) * (2 * np.pi / 120)
    u, v = r * np.cos(a), r * np.sin(a) * zone.get("axis_ratio", 1)
    angle = zone.get("angle", 0)
    c, s = math.cos(angle), math.sin(angle)
    x, y = c * u - s * v, s * u + c * v
    values = sample(x * zone["radius"], y * zone["radius"])
    cells = values.reshape(24, 5, 24, 5).transpose(0, 2, 1, 3).reshape(24, 24, 25)
    # Comparer dans chaque direction le centre, la couronne et le ciel.
    # L'interpolation entre les deux références élimine un gradient linéaire.
    valid = np.isfinite(cells).sum(axis=2) >= 15
    complete = valid.all(axis=0)
    if complete.sum() < 12:
        if report is not None:
            report.append(message("dust.reason.skySectors", visible=int(complete.sum())))
        return None
    grid = np.full(valid.shape, np.nan)
    grid[valid] = np.nanmedian(cells[valid], axis=1)
    rays = grid[:, complete]
    center, ring, sky = (np.median(part, axis=0) for part in (rays[1:4], rays[7:12], rays[17:22]))
    # Centres des trois bandes en indices de cellule, 2, 9 et 19.
    contrast = ring - (center + (sky - center) * (7 / 17))
    level = np.median(contrast)
    agreement = float(np.mean(contrast * np.sign(level) > 0.25 * abs(level)))
    if abs(level) < 1e-4 or agreement < 0.75:
        if report is not None:
            report.append(message("dust.reason.lowContrast"))
        return None
    return x[2::5, 2::5], y[2::5, 2::5], grid, level, agreement


def measure(original, zone, *, locked=False, rescale=False, report=None):
    """Ajuster le ciel incliné, les deux bords flous et le contraste en log.

    En édition, le centre et l'ellipse sont imposés. Les autres paramètres sont
    toujours mesurés sur l'image d'entrée, jamais sur une correction précédente.
    """
    base = zone["radius"]
    h, w = original[0].shape[-2:]
    x, y = zone["x"], zone["y"]
    near_edge = rescale and zone.get("manual") and min(x, y, w - x, h - y) <= 0.5 * base
    smooth = 0.03 * base if near_edge else 0.0
    sample = _patch(original, x, y, 1.8 * base + 4 * smooth, smooth=smooth)
    if sample is None:
        if report is not None:
            report.append(message("dust.reason.signal"))
        return None
    if rescale:
        samples = _manual_samples(sample, zone, report)
        if samples is None:
            return None
        X, Y, grid, level, agreement = samples
        magnitude, sign = abs(level), np.sign(level)
        values = grid / level
        valid = np.isfinite(values)
    else:
        magnitude = max(map(abs, zone.get("seed_profile", zone["log_profile"])))
        if magnitude < 1e-5:
            return None
        sign = 1 if zone["sign"] == "bright" else -1
        angles = np.arange(80) * np.pi / 40
        radial = np.linspace(0.025, 1.79, 78)[:, None]
        X, Y = radial * np.cos(angles), radial * np.sin(angles)
        values = sample(X * base, Y * base) * (sign / magnitude)
        valid = np.isfinite(values)
        if valid.mean() < 0.94 or valid[:60].mean() < 0.99:
            return None
    # Sur un fond structuré, limiter les déformations que le bruit seul
    # pourrait expliquer. Le poids dépend des écarts entre rayons voisins
    # rapportés au contraste détecté. Aucun rappel sur un anneau net.
    noise = np.nanmedian(abs(np.diff(values, axis=1)))
    weight = np.clip((noise - 0.25) / 0.30, 0, 1) * np.sqrt(valid.sum() / 20)
    X, Y, values = X[valid], Y[valid], values[valid]
    if locked:
        distance = np.hypot(*axes(zone, X, Y))

    def error(t, *, raw=False):
        inner, blur, amp, bg, sx, sy = t[:6]
        if locked:
            d, outer = distance, 1.0
        else:
            dx, dy, outer, u, v = t[6:]
            # Les composantes de l'ellipticité restent définies pour un cercle.
            xx, yy = X - dx, Y - dy
            d = np.sqrt((1 - u) * xx**2 + (1 + u) * yy**2 - 2 * v * xx * yy)
        residual = amp * _ring(d, outer, inner, blur) + bg + sx * X + sy * Y - values
        if raw:
            return residual
        # Coût soft-L1 sur les pixels (étoiles), quadratique sur les écarts
        # géométriques. Le ciel et le contraste restent libres.
        robust = residual * np.sqrt(2 / (1 + np.hypot(1, residual / 0.14)))
        prior = [0.33 * (inner - 0.32), 0.85 * (blur - 0.15)]
        if not locked:
            prior += [dx, dy, 0.7 * (outer - 1), u, v]
        return np.r_[robust, weight * np.array(prior)]

    start = [0.34, 0.14, 1, 0, 0, 0]
    low = [-0.3, 0.04, 0.2, -6, -6, -6]
    high = [0.74, 0.38, 7, 6, 6, 6]
    if not locked:
        start += [0, 0, 1, 0, 0]
        low += [-0.37, -0.37, 0.62, -0.24, -0.24]
        high += [0.37, 0.37, 1.4, 0.24, 0.24]
    fit = least_squares(error, start, bounds=(low, high), max_nfev=40)
    inner, blur, amp = fit.x[:3]
    scatter = np.median(abs(error(fit.x, raw=True)))
    item = dict(zone)
    if rescale:
        item["sign"] = "bright" if sign > 0 else "dark"
        item.pop("log_harmonics", None)
        if zone.get("manual"):
            # Aucun score du détecteur pour une création à la main.
            item["score"] = agreement
    if locked:
        outer = 1.0
        item.setdefault("angle", 0.0)
        item.setdefault("axis_ratio", 1.0)
    else:
        dx, dy, outer, u, v = fit.x[6:]
        e = np.hypot(u, v)
        if e > 0.28 or np.hypot(dx, dy) > 0.38:
            return None
        if e < 0.02:
            e = u = v = 0.0
        item.update(
            x=float(zone["x"] + base * dx),
            y=float(zone["y"] + base * dy),
            radius=float(base * outer / np.sqrt(1 - e)),
            axis_ratio=float(np.sqrt((1 - e) / (1 + e))),
            angle=float(np.arctan2(v, u) / 2),
        )
    lo, hi = limits(zone, manual=locked)
    # Un ajustement instable, un bord mal séparé ou un contraste insuffisant
    # ne doivent pas transformer la proposition en fausse mesure précise.
    if (
        not fit.success
        or not lo <= item["radius"] <= hi
        or inner > outer - 0.20
        or amp < 0.38
        or scatter > 0.48 * amp
    ):
        return None
    radii = np.arange(0.05, 1.5, 0.1)
    ring = _ring(radii * outer, outer, inner, blur)
    peak = amp * ring.max()
    if not 0.52 < peak < 3.5:
        return None
    item["inner_radius"] = (
        float(item["radius"] * inner / outer) if inner > max(0.08, 0.85 * blur) else None
    )
    if "log_profile" in zone:
        item.setdefault("seed_profile", zone["log_profile"])
    item.setdefault("seed_radius", base)
    # Même signe et même gain achromatique partout. Extinction douce avant 1,45 R.
    taper = np.clip((1.45 - radii) / 0.28, 0, 1)
    gain = 0.9 * magnitude * amp * ring
    if rescale:
        # Conserver le creux et la pente des bords des anneaux très marqués.
        gain *= min(1.0, 0.04 / gain.max())
    item["log_profile"] = (sign * taper * np.minimum(0.04, gain)).tolist()
    return item


def edge_strength(original, zone):
    """Recaler un profil saturé sur le contraste mesuré dans chaque canal."""
    s = 1 if zone["sign"] == "bright" else -1
    profile = s * np.asarray(zone["log_profile"])
    if profile.max() < 0.03999 or zone["radius"] < 60:
        return
    image, pattern = original
    x, y, radius = zone["x"], zone["y"], zone["radius"]
    x0, y0 = (max(0, int(v - 1.7 * radius) // 2 * 2) for v in (x, y))
    roi = image[..., y0 : int(y + 1.7 * radius), x0 : int(x + 1.7 * radius)]
    planes = bayer.demosaic(roi, pattern).reshape(-1, *roi.shape[-2:])
    yy, xx = np.ogrid[:roi.shape[-2], :roi.shape[-1]]
    r = np.hypot(xx + x0 - x, yy + y0 - y) / radius
    # Estimation indépendante du centre et des pics stellaires. Le canal
    # le moins touché limite le gain commun pour préserver les couleurs.
    levels = []
    for band in ((r >= 0.5) & (r < 0.95), (r >= 1.35) & (r < 1.6)):
        pixels = planes[:, band]
        valid = np.isfinite(pixels).all(axis=0) & (pixels > 0).all(axis=0)
        if valid.sum() < 0.85 * np.count_nonzero(band) or valid.sum() < 200:
            return
        levels.append(np.median(pixels[:, valid], axis=1).astype(float))
    depth = s * np.log(levels[0] / levels[1])
    if depth.min() < 0.06 or depth.max() > 1.5 * depth.min():
        return
    nominal = np.median(profile[5:10])
    if nominal < 0.5 * profile.max():
        return
    factor = min(0.9 * depth.min() / nominal, 0.18 / profile.max())
    zone["log_profile"] = (s * np.minimum(profile * factor, 0.18)).tolist()


def sample_ellipse(original, zone, dx, dy):
    """Prélever la couronne forte dans son repère elliptique à pleine résolution."""
    radius, angle = zone["radius"], zone["angle"]
    sample = _patch(original, zone["x"], zone["y"], 2 * radius)
    if sample is None:
        return None
    c, s = math.cos(angle), math.sin(angle)
    # Médiane de cinq directions voisines dans chaque secteur de 7,5°.
    # Une étoile sur un rayon ne doit pas relever tout le fond extérieur.
    step = np.linspace(-np.pi / 60, np.pi / 60, 5)[:, None, None]
    u = dx * np.cos(step) - dy * np.sin(step)
    v = zone["axis_ratio"] * (dy * np.cos(step) + dx * np.sin(step))
    values = np.median(sample(radius * (c * u - s * v), radius * (s * u + c * v)), axis=0)
    return values if np.isfinite(values).all() else None
