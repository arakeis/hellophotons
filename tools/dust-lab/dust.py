"""Moteur V4 de ByeByeDonut. Le calcul se fait localement. Voir README.md."""

import argparse
import json
from pathlib import Path

import numpy as np
from scipy import ndimage as nd
from scipy import signal
from scipy.special import softmax

import bayer
import geometry
import paired
from context_cnn import WEIGHTS, context, predict
from dust_native import apply, working_copy
from image_io import IMAGE_SUFFIXES, bayer_pattern, read_image, save_image
from dust_messages import DustValueError, message

STEP = 6
GUIDE_SCALE = 1.17
MODES = ("auto", "missing", "residual")


def _include_halos(mode):
    """Le signe est local à chaque zone. « residual » est le nom historique du mode mixte."""
    if mode not in MODES:
        raise DustValueError("dust.error.modeUnknown")
    return mode != "missing"


# Coordonnées sur 20 anneaux et 48 rayons, jusqu'à deux fois le rayon estimé.
r = np.arange(0.05, 2, 0.1, dtype=float)[:, None]
a = np.arange(48) * np.pi / 24
dx = r * np.cos(a)
dy = r * np.sin(a)
# Rayons de l'entraînement, gardés pour le rendre reproductible, et ceux de la recherche.
# Entre 28 et 40, un anneau de 204 px était refusé des deux côtés par le contrôle de couleur.
scales = (5, 7, 10, 14, 20, 28, 40)
SEARCH_SCALES = (5, 7, 10, 14, 20, 28, 34, 40)
GUIDED_RADII = (5, 6, 7, 8, 9, 10, 12, 14, 17, 20, 24, 28, 34, 40)


def _reduce(im, pattern=None):
    """Un même échantillonnage pour la luminance et pour les mesures chromatiques."""
    # L’image de mesure garde les coordonnées des photosites de la mosaïque.
    im = bayer.demosaic(im, pattern)
    if im.ndim == 2:
        im = im[None]
    h, w = im.shape[-2:]
    s = STEP
    result = []
    for b in im:
        v = (
            b[: h // s * s, : w // s * s]
            .astype("f", copy=False)
            .reshape(h // s, s, w // s, s)
            .transpose(0, 2, 1, 3)
            .reshape(h // s, w // s, -1)
        )
        # La tranche est une vue du tableau partitionné. N'en conserver que le quantile.
        q = np.partition(v, 9, axis=-1)[..., 9].copy()
        q[~np.isfinite(v).all(-1)] = np.nan
        result.append(q / np.nanmedian(q))
    return np.array(result)


def _background(q):
    valid = np.isfinite(q) & (q > 0)
    q = np.log(np.where(valid, q, 1))
    low = nd.percentile_filter(q, 30, 3)
    return nd.gaussian_filter(np.minimum(q, low + 0.002), 0.65), valid


def _channels(reduced):
    maps, masks = zip(*(_background(b) for b in reduced))
    return np.array(maps), np.logical_and.reduce(masks)


def _reduced_file(f):
    image, header = read_image(f)
    return _reduce(image, bayer_pattern(image, header))


def sky(f):
    return _background(np.median(_reduced_file(f), axis=0))


def channels(f):
    return _channels(_reduced_file(f))


def prepare(im, pattern=None):
    """Cartes légères réutilisées à chaque nouvelle croix sur le même original."""
    reduced = _reduce(im, pattern)
    z, v = _background(np.median(reduced, axis=0))
    rgb, ok = _channels(reduced)
    return z, v & ok, rgb


def proposals(z, valid, threshold=0.002, radii=scales):
    dist = nd.distance_transform_edt(np.pad(valid, 1))[1:-1, 1:-1]
    out = []
    for rad in radii:
        n = int(np.ceil(rad * 1.6))
        y, x = np.mgrid[-n : n + 1, -n : n + 1]
        u = np.hypot(x, y) / rad
        for inner in (0.0, 0.52):
            p = ((u < 1) & (u >= inner)).astype("f")
            q = ((u > 1.12) & (u < 1.53)).astype("f")
            t = signal.fftconvolve(z, p / p.sum() - q / q.sum(), mode="same")
            v = np.abs(t)
            loc = np.argwhere(
                (dist > rad * 2 + 2)
                & (v > threshold)
                & (nd.maximum_filter(v, 2 * int(rad * 0.8) + 1) == v)
            )
            out.extend((float(x), float(y), float(rad), float(t[y, x])) for y, x in loc)
    return np.array(out).reshape(-1, 4)


def polar(z, c):
    x, y, b = c.T[:3, :, None, None]
    return nd.map_coordinates(z, [y + b * dy, x + b * dx], order=1, mode="nearest").astype(float)


def measure(v):
    # Une pente linéaire s'annule entre deux secteurs opposés.
    p = (v[:, :, :24] + v[:, :, 24:]) * 0.5
    p -= np.median(p[:, 14:], axis=(1, 2), keepdims=True)
    m = np.median(p, axis=2)
    scatter = np.median(np.abs(p - m[:, :, None]), axis=2)
    level = np.sqrt(np.mean(m[:, :10] ** 2, axis=1)) + 0.0007
    scale = level[:, None]
    f = np.hstack(
        (
            m / scale,
            scatter / scale,
            np.median(np.abs(p[:, 3:9] - m[:, 3:9, None]), axis=1) / scale,
            np.diff(m, axis=1) / scale,
            np.log(scale / 0.01),
        )
    )
    return np.clip(f, -5, 5), m, scatter


def score(f, weights):
    x = (f - weights["mean"]) / weights["std"]
    for k in range(3):
        x = x @ weights["w" + str(k)] + weights["b" + str(k)]
        if k < 2:
            x = np.maximum(0, x)
    return softmax(x, axis=1)


def evaluate(z, c, w):
    if not len(c):
        return np.empty((0, 3)), np.empty((0, 20))
    m = []
    pr = []
    for v in np.array_split(c, (len(c) + 255) // 256):
        f, h, _ = measure(polar(z, v))
        m.extend(h)
        pr.extend(score(f, w))
    return np.array(pr), np.array(m)


def profile(m):
    # Profil limité au voisinage. Même gain RVB, aucun remplacement de texture.
    return nd.gaussian_filter1d(m[:, :15], 0.85, axis=1) * np.clip((1.45 - r[:15, 0]) / 0.32, 0, 1)


def features(z, rgb, out):
    vv = polar(z, out)
    _, m, st = measure(vv)
    m3 = np.stack([measure(polar(b, out))[1] for b in rgb], 1)
    co = m[:, 2:10]
    amp = np.sqrt(np.mean(co**2, axis=1)).clip(0.0005)
    color = np.max(np.sqrt(np.mean((m3[:, :, 2:10] - co[:, None, :]) ** 2, axis=2)), axis=1) / amp
    err = np.mean(st[:, 2:12], axis=1) / amp
    ring = (np.mean(m[:, 4:8], axis=1) - np.mean(m[:, :2], axis=1)) * np.sign(out[:, 3]) / amp
    # Mesure indépendante de la symétrie sur chaque secteur après retrait du plan.
    vc = vv - vv[:, 14:].mean((1, 2), keepdims=True)
    u = np.median(vc[:, 14:] / r[14:], axis=1)
    cx = np.median(u * np.cos(a), axis=1)
    cy = np.median(u * np.sin(a), axis=1)
    vc = vc - 2 * (cx[:, None, None] * dx + cy[:, None, None] * dy)
    prof = np.median(vc[:, 2:10], axis=1) - np.median(vc[:, 14:], axis=1)
    agree = np.mean(prof * np.sign(out[:, 3, None]) > 0.25 * amp[:, None], axis=1)
    return np.column_stack((amp, color, err, ring, agree))


def outer_reference(z, valid, candidates, *, near_edge=False):
    """Distinguer une tache du centre de signe opposé d'une couronne plus large."""
    # Une tache doit garder son contraste face au ciel mesuré plus loin.
    # Les directions opposées annulent la pente et les secteurs sans ciel sont écartés.
    verdict = []
    for x, y, b, contrast in candidates:
        # Rapprocher la référence uniquement si le ciel à quatre rayons
        # manque, jamais pour inverser une mesure défavorable.
        for extent in (4.0, 3.0) if near_edge else (4.0,):
            far_radii = extent * np.array([0.7, 0.8, 0.9, 1.0])
            pos = np.array([0.15, 0.35, 0.55, 1.45, 1.65, 1.85, *far_radii])[:, None]
            coords = [y + b * pos * np.sin(a), x + b * pos * np.cos(a)]
            ok = nd.map_coordinates(
                valid.astype(np.uint8, copy=False), coords, order=0, mode="constant", cval=0
            ).astype(bool)
            usable = np.all(ok[:, :24] & ok[:, 24:], axis=0)
            if usable.sum() >= 10:
                break
        else:
            verdict.append(False)
            continue
        patches = nd.map_coordinates(z, coords, order=1, mode="constant", cval=0.0)
        measure = (patches[:, :24] + patches[:, 24:])[:, usable] * 0.5
        inside, near, far = (np.median(part) for part in np.split(measure, [3, 6]))
        local = (inside - near) * np.sign(contrast)
        distant = (inside - far) * np.sign(contrast)
        verdict.append(distant >= 0.45 * local and local > 0)
    return np.array(verdict, dtype=bool)


def consistent_color(rgb, candidates):
    """Refuser une variation de couleur cohérente au passage de la couronne."""
    if len(rgb) == 1 or not len(candidates):
        return np.ones(len(candidates), dtype=bool)
    # En logarithme, la différence de deux canaux annule un gain commun.
    q = np.stack([polar(b, candidates) for b in rgb], axis=1)
    q -= q.mean(axis=1, keepdims=True)
    colors = q[:, :, 4:9].mean(2) - q[:, :, 12:17].mean(2)
    pairs = (colors[:, :, :24] + colors[:, :, 24:]) * 0.5
    med = np.median(pairs, 2)
    k = np.arange(len(candidates))
    delta = pairs[k, med.argmax(1)] - pairs[k, med.argmin(1)]
    shift = np.median(delta, 1)
    mad = np.median(abs(delta - shift[:, None]), 1)
    return ~((shift > 0.25 * abs(candidates[:, 3])) & (shift > 3 * mad) & (shift > 0.0007))


def continuous_ring(z, candidates):
    """Vérifier le relief des anneaux faibles sur douze secteurs de 30 degrés."""
    if not len(candidates):
        return np.zeros(0, dtype=bool)
    q = polar(z, candidates)
    sign = np.sign(candidates[:, 3, None])
    inside = q[:, :2].mean(1)
    ring = q[:, 4:9].mean(1)
    outer = q[:, 12:17].mean(1)
    # Interpolation entre le centre et l'extérieur pour soustraire la pente locale.
    fraction = (0.65 - 0.10) / (1.45 - 0.10)
    relief = (ring - inside - fraction * (outer - inside)) * sign
    sectors = np.median(relief.reshape(-1, 12, 4), axis=2)
    contrast = (ring - outer) * sign
    pairs = (contrast[:, :24] + contrast[:, 24:]) * 0.5
    level = np.median(pairs, axis=1)
    return (
        (level >= 0.00125)
        & ((pairs > 0).sum(1) >= 22)
        & ((sectors > 0).sum(1) >= 11)
        & (np.percentile(sectors, 25, axis=1) > 0.30 * level)
        & (np.median(sectors, axis=1) > 0.55 * level)
    )


def filter_candidates(z, v, rgb, w, allow_bright=True, cnn=None, refine=False, diffuse=False, radii=scales):
    if diffuse and not refine:
        raise DustValueError("dust.error.detectorDiffuse")
    if refine and cnn is None:
        raise DustValueError("dust.error.contextMissing")
    c = proposals(z, v, 0.0012 if refine else 0.002, radii)
    pr, m = evaluate(z, c, w)
    p = pr[:, 1:].max(1)
    minimum = 0.50 if cnn is not None else 0.90
    eligible = ((pr[:, 1] > pr[:, 2]) == (c[:, 3] < 0)) & ((c[:, 3] < 0) | allow_bright)
    base = (p >= minimum) & (abs(c[:, 3]) > 0.002)
    weak = refine & (p >= 0.01) & (abs(c[:, 3]) < 0.006)
    idx = np.flatnonzero(eligible & (base | weak))
    if not len(idx):
        return np.empty((0, 6)), m
    f = features(z, rgb, c[idx])
    amp, col, err, ring, agree = f.T
    keep = (amp >= 0.003) & (col < 0.30) & (err < 0.20) & (ring >= 0.10) & (agree >= 0.75)
    if cnn is not None:
        # Deux lectures complémentaires. Le score radial seul confond parfois
        # un filament long avec une poussière lorsqu'il traverse plusieurs secteurs.
        scores = []
        for batch in np.array_split(idx, (len(idx) + 127) // 128):
            patches = context(polar(z, c[batch]), np.sign(c[batch, 3]))
            scores.append(predict(patches, cnn))
        spatial = np.concatenate(scores)
        standard = keep & (p[idx] >= 0.90) & (spatial >= 0.80)
        # Rattraper une couronne peu contrastée si elle se prolonge dans les directions voisines.
        annular = (
            (spatial >= 0.95)
            & (amp >= 0.003)
            & (col < 0.30)
            & (err < 0.25)
            & (ring >= 0.10)
            & (agree >= 0.70)
        )
        # Un centre plein peut aussi être une étoile. Exiger deux scores forts et une forme régulière.
        smooth = (
            (spatial >= 0.97)
            & (p[idx] >= 0.97)
            & (amp >= 0.004)
            & (col < 0.17)
            & (err < 0.12)
            & (agree >= 0.90)
        )
        keep = base[idx] & (standard | annular | smooth)
        if refine:
            retry = (
                ~keep
                & weak[idx]
                & (spatial >= 0.88)
                & (amp >= 0.00135)
                & (col < 0.40)
                & (err < 0.22)
                & (ring >= 0.30)
            )
            retry[retry] = continuous_ring(z, c[idx[retry]])
            if diffuse:
                # Ombres presque pleines. Le ciel de référence reste obligatoire.
                retry |= (
                    ~keep
                    & (c[idx, 2] >= 10)
                    & (p[idx] >= 0.97)
                    & (spatial >= 0.90)
                    & (amp >= 0.0035)
                    & (col < 0.30)
                    & (err < 0.20)
                    & (ring >= -0.60)
                    & (ring < 0.10)
                    & (agree >= 0.95)
                )
            keep |= retry
        check = keep & (ring < 0.5)
        keep[check] = outer_reference(z, v, c[idx[check]])
        p[idx] = np.sqrt(p[idx] * spatial)
    out = []
    # Les candidats rattrapés en seconde lecture restent derrière ceux du premier passage.
    order = np.argsort(-p[idx])
    if refine:
        order = np.r_[order[~retry[order]], order[retry[order]]]
    for j in order:
        if not keep[j]:
            continue
        i = idx[j]
        x, y, b, t = c[i]
        if any(np.hypot(x - xx, y - yy) < 1.5 * (bb + b) for xx, yy, bb, *_ in out):
            continue
        out.append((x, y, b, t, p[i], i))
    out = np.array(out).reshape(-1, 6)
    if refine:
        # Un centre voisin moins précis ne doit pas repêcher une structure colorée.
        out = out[consistent_color(rgb, out)]
    return out, m


def guarded(m, out):
    h = profile(m)
    if len(out) == 0:
        return h
    for x, y, b, t, p, i in out:
        i = int(i)
        # On ne corrige jamais avec le signe inverse du défaut mesuré.
        h[i] = np.sign(t) * np.clip(h[i] * np.sign(t), 0, 0.05)
        # Si le contraste est nettement annulaire, ancrer une part du fond au centre.
        central = np.mean(h[i, :2])
        curvature = np.clip(1 - abs(central) / max(1e-6, abs(h[i, 3:9]).max()), 0, 1)
        h[i] -= curvature * central * np.maximum(0, 1 - (r[:15, 0] / 1.3) ** 2)
        h[i] = 0.8 * np.sign(t) * np.maximum(0, h[i] * np.sign(t))
    return h


def gain(x, y, b, h, X, Y):
    return np.interp(np.hypot(X - x, Y - y) / b, r[:15, 0], h, right=0)


def _ring_contrast(samples):
    """Estimer la pente du ciel hors couronne, en écartant les pics stellaires."""
    basis = np.stack((np.ones_like(dx), dx, dy), axis=-1)
    outer = basis[-3:].reshape(-1, 3)
    sky = samples[-3:].ravel()
    keep = np.ones(len(sky), bool)
    for _ in range(3):
        plane = np.linalg.lstsq(outer[keep], sky[keep], rcond=None)[0]
        error = abs(sky - outer @ plane)
        keep = error <= max(0.0005, 3.8 * np.median(error))
    return samples - basis @ plane


def _measure_ring(original, c):
    """Reprendre les médianes de la zone sans le filtre anti-étoiles de détection."""
    image, pattern = original
    x, y, b, _ = c[0]
    # Même grille de six pixels que le détecteur, avec une bordure pour
    # l'interpolation. Le pas pair conserve la phase d'une éventuelle mosaïque.
    x0, y0 = np.floor(np.array([x, y]) - 2 * b - 1).astype(int)
    x1, y1 = np.ceil(np.array([x, y]) + 2 * b + 2).astype(int)
    h, w = image.shape[-2:]
    if x0 < 0 or y0 < 0 or x1 * STEP > w or y1 * STEP > h:
        return None
    patch = image[..., y0 * STEP : y1 * STEP, x0 * STEP : x1 * STEP]
    planes = bayer.demosaic(patch, pattern).reshape(-1, y1 - y0, STEP, x1 - x0, STEP)
    levels = np.median(planes, axis=(2, 4))
    local = np.array([[x - x0, y - y0, b, 0]])
    contrasts = []
    for level in levels:
        samples = polar(np.log(np.where(level > 0, level, np.nan)), local)[0]
        if not np.isfinite(samples).all():
            return None
        contrasts.append(_ring_contrast(samples))
    return np.median(contrasts, axis=0)


def _strong_ring(original, z, rgb, item, candidates):
    """Réserver la correction étendue aux couronnes fortes, continues et isolées."""
    if (
        original is None
        or item.get("guided") == "diffuse"
        or item["score"] < 0.85
        or max(map(abs, item["log_profile"])) < 0.03
    ):
        return
    sign = 1 if item["sign"] == "bright" else -1
    x, y = ((item[k] + 0.5) / STEP - 0.5 for k in ("x", "y"))
    c = np.array([[x, y, item["radius"] / STEP, sign]])
    amplitude, color, scatter, relief, agreement = features(z, rgb, c)[0]
    if (
        amplitude < 0.04
        or color > 0.25
        or scatter > 0.18
        or relief < 0.25
        or agreement < 0.85
        or not continuous_ring(z, c)[0]
    ):
        return
    # Travailler dans le sens du défaut. La référence à 1,75–1,95 rayon
    # doit être nettement plus régulière que le signal à corriger.
    contrast = _measure_ring(original, c)
    if contrast is None:
        return
    contrast *= sign
    coefficients = _harmonics(contrast)
    if coefficients is None:
        return
    extended = dict(item, log_harmonics=coefficients)
    if not _overlaps(extended, candidates):
        item.update(extended)


def _harmonics(contrast):
    median = np.median(contrast, axis=1, keepdims=True)
    peak = median[3:10].max()
    if peak < 0.05 or np.percentile(abs(contrast[-3:]), 85) > 0.25 * peak:
        return None
    # Ne conserver que les variations larges autour de la croix. Les deux
    # premières harmoniques décrivent une dissymétrie et un allongement.
    bounded = median + np.clip(contrast - median, -0.4 * peak, 0.4 * peak)
    smooth = nd.median_filter(bounded, (1, 3), mode="wrap")
    modes = np.array([np.cos(a), np.sin(a), np.cos(2 * a), np.sin(2 * a)])
    coeff = np.vstack((smooth.mean(1), 2 * modes @ smooth.T / len(a)))
    coeff = nd.gaussian_filter1d(coeff, 0.55, axis=1)
    coeff *= 0.98 * np.clip((1.95 - r[:, 0]) / 0.32, 0, 1)
    # Le profil de base reste la référence commune aux familles de traces.
    return coeff.tolist()


def _adjust(original, zone, candidates, *, locked=False, report=None):
    h, w = original[0].shape[-2:]
    if not (0 <= zone["x"] < w and 0 <= zone["y"] < h):
        return None
    lo, hi = geometry.limits(zone)
    margins = (zone["x"], zone["y"], w - zone["x"], h - zone["y"])
    margin = min(margins)
    rescale = locked and (
        zone.get("manual", False) or not lo <= zone["radius"] <= hi or margin < support_radius(zone)
    )
    item = geometry.measure(original, zone, locked=locked, rescale=rescale, report=report)
    if item is None or _overlaps(item, candidates):
        return None
    extent = support_radius(item)
    item.pop("clipped", None)
    if not (extent <= item["x"] < w - extent and extent <= item["y"] < h - extent):
        # Une croix manuelle impose le centre et le rayon. La mesure exige
        # déjà 12 secteurs complets, du centre jusqu'au ciel extérieur.
        single_edge = item.get("manual") and sum(m >= item["radius"] for m in margins) >= 3
        if not rescale or (margin <= 0.5 * item["radius"] and not single_edge):
            if report is not None:
                report.append(message("dust.reason.twoEdges"))
            return None
        item["clipped"] = True
        if item.get("edge_gain"):
            geometry.edge_strength(original, item)
    if "log_harmonics" in item:
        samples = geometry.sample_ellipse(original, item, dx, dy)
        if samples is None:
            return None
        contrast = _ring_contrast(samples) * (1 if item["sign"] == "bright" else -1)
        item["log_harmonics"] = _harmonics(contrast)
        if item["log_harmonics"] is None:
            return None
    return item


def weights(model):
    """Retourner les poids flottants, sans charger PyTorch ni désérialiser de code."""
    if model not in ("v1", "v2", "v3", "v4"):
        raise DustValueError("dust.error.modelUnknown", version=str(model))
    with np.load(Path(__file__).with_name("dust-v0.npz")) as data:
        radial = dict(data)
    if model == "v1":
        return radial, None
    with np.load(WEIGHTS) as data:
        return radial, dict(data)


def diffuse_support(rgb, candidates, amplitude):
    """Compter les canaux qui confirment la tache sur des directions opposées."""
    # Une tache presque pleine a peu de relief entre le centre et la couronne.
    # Comparer la partie intérieure au ciel proche, paire de directions par paire.
    samples = np.stack([polar(channel, candidates) for channel in rgb], axis=1)
    pairs = (samples[..., :24] + samples[..., 24:]) * 0.5
    delta = np.median(pairs[:, :, 3:9], axis=2) - np.median(pairs[:, :, 13:17], axis=2)
    delta *= np.sign(candidates[:, 3, None, None])
    level = np.median(delta, axis=2)
    scatter = np.median(abs(delta - level[..., None]), axis=2)
    scale = amplitude[:, None]
    coherent = ((delta > 0.25 * scale[..., None]).sum(axis=2) >= 20) & (
        abs(level - scale) < 0.45 * scale
    )
    # Un canal bruité peut être indécis. Une couleur qui contredit franchement
    # l'ombre, ou un canal plat mesuré avec précision, interdit la correction.
    uncertain = (level >= 0) & (abs(level - scale) <= 1.5 * scatter)
    count = coherent.sum(axis=1)
    return np.where((coherent | uncertain).all(axis=1) & (count >= min(2, len(rgb))), count, 0)


def local_search(z, rgb, distance, point, w, cnn, mode, templates, diffuse=False):
    """Mesurer les deux signes à 30 pixels de la croix au plus, avec priorité aux ombres sans flat."""
    x, y = (np.asarray(point, dtype=float) + 0.5) / STEP - 0.5
    # Même voisinage à chaque essai, quel que soit l'ordre des clics.
    iy, ix = np.mgrid[-4:5, -4:5]
    offsets = np.column_stack([ix.ravel(), iy.ravel()])
    offsets = offsets[np.linalg.norm(offsets, axis=1) <= 4]
    c = np.array(
        [(x + u, y + v, b, 0) for b in GUIDED_RADII for u, v in offsets * min(1.25, b * 0.10)]
    )
    if diffuse:
        # Des centres fixes à l’échelle des cartes rendent les grands rayons
        # reproductibles quand la croix se déplace légèrement à faible zoom.
        yy, xx = np.mgrid[-5:6, -5:6]
        xx, yy = xx + round(x), yy + round(y)
        nearby = np.hypot(xx - x, yy - y) <= 5
        extra = [(u, v, b, 0) for b in (22, 26, 31, 37) for u, v in zip(xx[nearby], yy[nearby])]
        c = np.vstack([c, extra])
    return _measure_local(z, rgb, distance, c, w, cnn, mode, templates, diffuse)


def _measure_local(z, rgb, distance, c, w, cnn, mode, templates, diffuse):
    room = nd.map_coordinates(distance, c[:, :2].T[::-1], order=1)
    c = c[room > 2 * c[:, 2] + 2]
    pr, m = evaluate(z, c, w)
    c[:, 3] = m[:, 4:9].mean(1)
    p = pr[:, 1:].max(1)
    eligible = (p >= 0.03) & (abs(c[:, 3]) >= 0.00125) & ((pr[:, 1] > pr[:, 2]) == (c[:, 3] < 0))
    # Partager la mesure radiale. Sans flat, ne tester les halos pour le
    # diagnostic qu'après un échec de la recherche habituelle des ombres.
    groups = (
        (eligible,)
        if _include_halos(mode)
        else (eligible & (c[:, 3] < 0), eligible & (c[:, 3] > 0))
    )
    for mask in groups:
        if mask.any():
            match = _match_local(
                z, rgb, distance, c[mask], m[mask], p[mask], cnn, templates, diffuse
            )
            if match is not None:
                return match
    return None


def _match_local(z, rgb, distance, c, m, p, cnn, templates, diffuse):
    q = polar(z, c)
    cnn_score = np.concatenate(
        [
            predict(context(q[i : i + 128], np.sign(c[i : i + 128, 3])), cnn)
            for i in range(0, len(q), 128)
        ]
    )
    amp, col, err, ring, agree = features(z, rgb, c).T
    # Avec un seul repère, exiger un anneau continu. Les clics ne suffisent jamais.
    regular = (cnn_score >= 0.80) & (col < 0.40) & (err < 0.24) & (ring > 0.25) & (agree >= 0.70)
    regular[regular] = continuous_ring(z, c[regular])
    # Une famille d'au moins trois traces indépendantes fournit un profil de référence.
    # Mesurer sa corrélation sur les 24 paires de directions pour éviter un arc isolé.
    family = np.zeros(len(c), bool)
    for (radius, sign), template in templates.items():
        ids = np.flatnonzero((c[:, 2] == radius) & (np.sign(c[:, 3]) == sign))
        if not len(ids):
            continue
        profiles = (q[ids, :, :24] + q[ids, :, 24:]) * 0.5
        profiles -= profiles.mean(1, keepdims=True)
        similarity = (template @ profiles) / np.linalg.norm(profiles, axis=1).clip(1e-8)
        family[ids] = (np.median(similarity, axis=1) > 0.80) & (
            np.percentile(similarity, 25, axis=1) > 0.65
        )
    family &= (
        (p >= 0.50)
        & (cnn_score >= 0.50)
        & (col < 0.60)
        & (err < 0.22)
        & (agree >= 0.80)
        & (ring >= 0.10)
    )
    keep = (regular | family) & (amp >= 0.0015) & np.isin(c[:, 2], GUIDED_RADII)
    score = np.sqrt(p * cnn_score)
    rank = score * agree / (1 + err + col * 0.25)
    for i in np.argsort(-rank):
        if not keep[i]:
            continue
        if ring[i] < 0.5 and not outer_reference(z, distance > 0, c[i : i + 1])[0]:
            continue
        if not consistent_color(rgb, c[i : i + 1])[0]:
            return None
        return c[i], m[i], score[i], "ring" if regular[i] else "family"
    if not diffuse:
        return None

    # Seconde lecture réservée aux croix et explicitement activée. Le centre
    # peut être plein, mais les deux réseaux et les secteurs doivent s’accorder.
    ids = np.flatnonzero(
        (c[:, 2] >= 10)
        & (p >= 0.90)
        & (cnn_score >= 0.90)
        & (amp >= 0.0035)
        & (err < 0.30)
        & (abs(ring) < 0.55)
        & (agree >= 0.90)
    )
    if not len(ids):
        return None
    support = diffuse_support(rgb, c[ids], amp[ids])
    if not support.any():
        return None
    # Conserver au moins dix paires de directions pour le ciel lointain,
    # même si la prise de vue s'arrête à proximité du cercle.
    quality = score[ids] * agree[ids] * support / (1 + err[ids])
    best = np.argmax(quality)
    i = ids[best]
    candidate = c[i : i + 1]
    if (
        not consistent_color(rgb, candidate)[0]
        or not outer_reference(z, distance > 0, candidate, near_edge=True)[0]
    ):
        return None
    # Un gain commun préserve les rapports de couleur. Réduire sa force si
    # l'une des couleurs ne permet pas de confirmer la tache.
    return c[i], m[i] * (support[best] / len(rgb)), score[i], "diffuse"


def _templates(candidates):
    groups = {}
    for item in candidates:
        if "guided" in item:
            continue
        key = (item.get("seed_radius", item["radius"]) / STEP, -1 if item["sign"] == "dark" else 1)
        h = np.array(item.get("seed_profile", item["log_profile"]))
        groups.setdefault(key, []).append(h / max(abs(h).max(), 1e-8))
    templates = {}
    for key, group in groups.items():
        if len(group) >= 3:
            h = np.pad(np.median(group, axis=0), (0, 5))
            h -= h.mean()
            templates[key] = h / max(np.linalg.norm(h), 1e-8)
    return templates


def _guided_candidate(index, match):
    (u, v, b, t), m, score, method = match
    h = guarded(m[None], np.array([[u, v, b, t, score, 0]]))[0]
    return {
        "id": index,
        "x": float((u + 0.5) * STEP - 0.5),
        "y": float((v + 0.5) * STEP - 0.5),
        "radius": float(b * STEP),
        "sign": "dark" if t < 0 else "bright",
        "score": float(score),
        "log_profile": h.tolist(),
        "guided": method,
    }


def _reach(c):
    return (1.95 if "log_harmonics" in c else 1.45) * c["radius"]


def centers(c):
    """Une paire compte pour deux disques, comme dans hp-dust."""
    x, y = c["x"], c["y"]
    dx, dy = c.get("halo_offset", (0, 0))
    return [(x, y), (x + dx, y + dy)]


def covers(c, x, y):
    return np.any([np.hypot(x - u, y - v) <= _reach(c) for u, v in centers(c)], axis=0)


def support_radius(c):
    radius = _reach(c)
    if "halo_offset" in c:
        radius += np.hypot(*c["halo_offset"])
    return radius


def _pair_fits(item, candidates, valid):
    # La sélection, le rejeu Rust et l'annulation utilisent le même disque
    # englobant. Les deux anneaux doivent rester à l'écart des autres zones.
    radius = item["radius"]
    extent = support_radius(item)
    x, y = item["x"], item["y"]
    h, w = valid.shape
    if not (
        21 <= radius <= 336
        and extent <= x < w * STEP - extent
        and extent <= y < h * STEP - extent
    ):
        return False
    x0, y0, x1, y1 = footprint(item)
    region = valid[y0 // STEP : y1 // STEP + 1, x0 // STEP : x1 // STEP + 1]
    return region.all() and not _overlaps(item, candidates)


def _merge_pair(item, candidates, valid):
    # Une des deux empreintes peut déjà avoir été retenue seule. Conserver
    # son numéro si le centre ET le rayon concordent. Toute autre collision
    # interdit cette correction, y compris une paire à une autre échelle.
    item["id"] = len(candidates) + 1
    for zone in candidates:
        if "halo_offset" in zone or abs(zone["radius"] / item["radius"] - 1) > 0.3:
            continue
        dx, dy = item["halo_offset"] if zone["sign"] == "bright" else (0, 0)
        if np.hypot(zone["x"] - item["x"] - dx, zone["y"] - item["y"] - dy) < 0.2 * item["radius"]:
            item["id"] = zone["id"]
            break
    if _pair_fits(item, candidates, valid):
        i = item["id"] - 1
        candidates[i : i + 1] = [item]


def _overlaps(item, candidates):
    return any(
        d["id"] != item["id"]
        and np.hypot(x - u, y - v)
        < _reach(item) + _reach(d) + 0.05 * (item["radius"] + d["radius"])
        for d in candidates
        for x, y in centers(item)
        for u, v in centers(d)
    )


def measure_marker(original, candidates, mode, x, y, radius, *, edge_gain=True, report=None):
    """Mesurer au centre et au rayon imposés, sans inventer de détection initiale."""
    h, w = original[0].shape[-2:]
    lo, hi = geometry.MANUAL_RADII
    if not (0 <= x < w and 0 <= y < h and lo <= radius <= hi):
        return None
    zone = dict(id=len(candidates) + 1, x=x, y=y, radius=radius, guided="manual", manual=True)
    if edge_gain:
        zone["edge_gain"] = True
    for other in candidates:
        if _overlaps(zone, [other]):
            if report is not None:
                report.append(message("dust.reason.overlap", point=str(other.get("label", other["id"]))))
            return None
    item = _adjust(original, zone, candidates, locked=True, report=report)
    if item and item["sign"] == "bright" and not _include_halos(mode):
        return None
    return item


def refit(
    maps, weights, mode, candidates, current, x, y, diffuse=False, *, original=None, radius=None
):
    """Remesurer à centre imposé, en gardant le rayon choisi."""
    z, valid, rgb = maps
    if (
        not np.isfinite([x, y]).all()
        or np.hypot(x - current["x"], y - current["y"]) > GUIDE_SCALE * current["radius"]
    ):
        return None
    proposed = dict(current, x=x, y=y)
    if radius is not None or "axis_ratio" in current:
        if original is None:
            return None
        proposed.setdefault("seed_radius", current["radius"])
        if radius is not None:
            lo, hi = geometry.limits(current, manual=True)
            if not lo <= radius <= hi:
                return None
            proposed["radius"] = float(radius)
        scale = max(current["radius"], proposed["radius"])
        if np.hypot(x - current["x"], y - current["y"]) > 0.45 * scale:
            return None
        proposed["guided"] = "resized" if radius is not None else "recentered"
        if "halo_offset" in current:
            if not _pair_fits(proposed, candidates, valid):
                return None
            return paired.refit(rgb, proposed, STEP)
        item = _adjust(original, proposed, candidates, locked=True)
        if item and item["sign"] == "bright" and not _include_halos(mode):
            return None
        return item
    if _overlaps(proposed, candidates):
        return None
    u, v = (np.array([x, y]) + 0.5) / STEP - 0.5
    grid = np.array([[u, v, current["radius"] / STEP, 0.0]])
    distance = nd.distance_transform_edt(np.pad(valid, 1))[1:-1, 1:-1]
    match = _measure_local(z, rgb, distance, grid, *weights, mode, _templates(candidates), diffuse)
    if match is None:
        return None
    item = _guided_candidate(current["id"], match)
    if item["sign"] != current["sign"] or (not _include_halos(mode) and item["sign"] == "bright"):
        return None
    item.update(x=x, y=y, guided="recentered")
    _strong_ring(original, z, rgb, item, candidates)
    return item


def assist(
    z, valid, rgb, w, cnn, mode, candidates, points, diffuse=False, *, original=None, model="v4"
):
    """Conserver les identifiants automatiques. Une zone ne reçoit qu'une correction."""
    templates = _templates(candidates)
    distance = nd.distance_transform_edt(np.pad(valid, 1))[1:-1, 1:-1]
    feedback = []
    for x, y in points:
        mark = {"x": float(x), "y": float(y), "status": "unconfirmed", "id": None}
        feedback.append(mark)
        near = next(
            (d for d in candidates if np.hypot(d["x"] - x, d["y"] - y) <= 0.5 * d["radius"]), None
        )
        if near:
            mark.update(status="matched", id=near["id"])
            continue
        match = local_search(z, rgb, distance, (x, y), w, cnn, mode, templates, diffuse)
        if match is None:
            continue
        item = _guided_candidate(len(candidates) + 1, match)
        if _overlaps(item, candidates):
            mark.update(status="overlap")
            continue
        if item["sign"] == "bright" and not _include_halos(mode):
            # Un diagnostic n'ajoute aucune zone et ne donne aucun droit d'export.
            mark["reason"] = "bright"
            continue
        _strong_ring(original, z, rgb, item, candidates)
        if model == "v4" and original is not None:
            item = _adjust(original, item, candidates) or item
        candidates.append(item)
        mark.update(status="added", id=item["id"])
    return feedback


def analyze(f, mode="auto", model="v4", diffuse=False):
    return inspect_image(f, mode, model, diffuse)["candidates"]


def inspect_image(f, mode="auto", model="v4", diffuse=False, points=()):
    image, header = read_image(f)
    return inspect_pixels(image, mode, model, diffuse, points, bayer_pattern(image, header))


def inspect_pixels(image, mode="auto", model="v4", diffuse=False, points=(), pattern=None):
    points = list(points)
    if points:
        if model not in ("v3", "v4"):
            raise DustValueError("dust.error.detectorMarks")
        h, w = image.shape[-2:]
        if any(not (0 <= x < w and 0 <= y < h) for x, y in points):
            raise DustValueError("dust.error.crossOutside")
    maps = prepare(image, pattern)
    original = (image, pattern)
    candidates = detect(maps, mode, model, diffuse, original=original)
    feedback = (
        assist(
            *maps,
            *weights(model),
            mode,
            candidates,
            points,
            diffuse,
            original=original,
            model=model,
        )
        if points
        else []
    )
    return {"candidates": candidates, "points": feedback}


def detect(maps, mode="auto", model="v4", diffuse=False, *, original=None, paired_flats=True):
    z, valid, rgb = maps
    w, cnn = weights(model)
    out, m = filter_candidates(
        z,
        valid,
        rgb,
        w,
        allow_bright=_include_halos(mode),
        cnn=cnn,
        refine=model in ("v3", "v4"),
        diffuse=diffuse,
        radii=SEARCH_SCALES if model == "v4" else scales,
    )
    h = guarded(m, out)
    candidates = [
        {
            "id": k + 1,
            "x": float((x + 0.5) * STEP - 0.5),
            "y": float((y + 0.5) * STEP - 0.5),
            "radius": float(b * STEP),
            "sign": "dark" if t < 0 else "bright",
            "score": float(p),
            "log_profile": h[int(i)].tolist(),
        }
        for k, (x, y, b, t, p, i) in enumerate(out)
    ]
    if model in ("v3", "v4"):
        for item in candidates:
            _strong_ring(original, z, rgb, item, candidates)
    if model == "v4" and original is not None:
        for i, item in enumerate(candidates):
            candidates[i] = _adjust(original, item, candidates) or item
    if model == "v4" and paired_flats and _include_halos(mode):
        for item in paired.detect(z, valid, rgb, STEP):
            _merge_pair(item, candidates, valid)
    return candidates


def footprint(c):
    """Rectangle englobant utilisé pour écrire et rafraîchir la même zone."""
    x, y, radius = c["x"], c["y"], support_radius(c)
    return (int(x - radius), int(y - radius), int(x + radius) + 1, int(y + radius) + 1)


if __name__ == "__main__":
    import sys

    from branding import CREATOR
    from dust_messages import MessageError, command_language

    language = command_language()

    def cli(key, **args):
        return message("dust.cli." + key, **args).render(language)

    class Parser(argparse.ArgumentParser):
        def format_usage(self):
            invocation = (
                f"{self.prog} [-h] [--mode {{auto,missing,residual}}] [--model {{v1,v2,v3,v4}}] "
                "[--diffuse] [--point X Y] [--accept ID ... --output FILE] FILE"
            )
            return cli("usage", invocation=invocation) + "\n"

        def format_help(self):
            return self.format_usage() + "\n" + super().format_help()

        def error(self, reason):
            self.print_usage(sys.stderr)
            self.exit(2, cli("error", program=self.prog, reason=reason) + "\n")

    p = Parser(description=cli("description", creator=CREATOR), usage=argparse.SUPPRESS, add_help=False)
    inputs = p.add_argument_group(cli("positionals"))
    inputs.add_argument("file", type=Path, metavar="FILE", help=cli("input"))
    options = p.add_argument_group(cli("options"))
    options.add_argument("-h", "--help", action="help", help=cli("help"))
    options.add_argument(
        "--mode",
        choices=MODES,
        default="auto",
        help=cli("mode"),
    )
    options.add_argument("--model", choices=["v1", "v2", "v3", "v4"], default="v4", help=cli("model"))
    options.add_argument(
        "--diffuse",
        action="store_true",
        help=cli("diffuse"),
    )
    options.add_argument(
        "--point",
        action="append",
        nargs=2,
        type=float,
        metavar=("X", "Y"),
        help=cli("point"),
    )
    options.add_argument("--accept", type=int, nargs="+", metavar="ID", help=cli("accept"))
    options.add_argument("--output", type=Path, metavar="FILE", help=cli("output"))
    args = p.parse_args()
    if args.diffuse and args.model not in ("v3", "v4"):
        p.error(cli("diffuseModel"))
    if bool(args.accept) != bool(args.output):
        p.error(cli("exportPair"))
    if args.output and args.output.suffix.lower() not in IMAGE_SUFFIXES:
        p.error(cli("exportFormat"))
    if args.output and (args.output.exists() or args.output.resolve() == args.file.resolve()):
        p.error(cli("exportExists"))
    try:
        image, header = read_image(args.file)
        report = inspect_pixels(
            image,
            args.mode,
            args.model,
            args.diffuse,
            args.point or [],
            bayer_pattern(image, header),
        )
        cs = report["candidates"]
        print(json.dumps(report if args.point else cs, indent=2, allow_nan=False))
        if args.accept:
            if not set(args.accept) <= {item["id"] for item in cs}:
                p.error(cli("unknownId"))
            selected = [c for c in cs if c["id"] in args.accept]
            result = working_copy(image)
            for c in selected:
                apply(result, c)
            save_image(args.output, header, result, selected, args.mode, args.diffuse, args.model)
    except (OSError, ValueError) as exc:
        p.error(exc.message.render(language) if isinstance(exc, MessageError) else str(exc))
