"""hp-dust, expérience V3. Le calcul se fait localement. Voir README.md."""

import argparse
import json
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd
from scipy import signal
from scipy.special import softmax

from context_cnn import WEIGHTS, context, predict

STEP = 6
# Coordonnées sur 20 anneaux et 48 rayons, jusqu'à deux fois le rayon estimé.
r = np.arange(0.05, 2, 0.1, dtype=float)[:, None]
a = np.arange(48) * np.pi / 24
dx = r * np.cos(a)
dy = r * np.sin(a)
scales = (5, 7, 10, 14, 20, 28, 40)


def _reduce(im):
    """Un même échantillonnage pour la luminance et pour les mesures chromatiques."""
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


def sky(f):
    return _background(np.median(_reduce(fits.getdata(f)), axis=0))


def channels(f):
    return _channels(_reduce(fits.getdata(f)))


def prepare(im):
    """Cartes légères réutilisées à chaque nouvelle croix sur le même original."""
    reduced = _reduce(im)
    z, v = _background(np.median(reduced, axis=0))
    rgb, ok = _channels(reduced)
    return z, v & ok, rgb


def proposals(z, valid, threshold=0.002):
    dist = nd.distance_transform_edt(np.pad(valid, 1))[1:-1, 1:-1]
    out = []
    for rad in scales:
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


def outer_reference(z, valid, candidates):
    """Distinguer une tache du centre de signe opposé d'une couronne plus large."""
    # Une tache doit garder son contraste face au ciel mesuré plus loin.
    # Les directions opposées annulent la pente et les secteurs sans ciel sont écartés.
    verdict = []
    for x, y, b, contrast in candidates:
        pos = np.array([0.15, 0.35, 0.55, 1.45, 1.65, 1.85, 2.8, 3.2, 3.6, 4.0])[:, None]
        coords = [y + b * pos * np.sin(a), x + b * pos * np.cos(a)]
        ok = nd.map_coordinates(
            valid.astype(np.uint8, copy=False), coords, order=0, mode="constant", cval=0
        ).astype(bool)
        patches = nd.map_coordinates(z, coords, order=1, mode="constant", cval=0.0)
        usable = np.all(ok[:, :24] & ok[:, 24:], axis=0)
        if usable.sum() < 10:
            verdict.append(False)
            continue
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


def filter_candidates(z, v, rgb, w, allow_bright=True, cnn=None, refine=False, diffuse=False):
    if diffuse and not refine:
        raise ValueError("Les taches diffuses nécessitent la V3.")
    if refine and cnn is None:
        raise ValueError("La sélection V3 requiert le réseau de contexte.")
    c = proposals(z, v, 0.0012 if refine else 0.002)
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


def weights(model):
    """Retourner les poids flottants, sans charger PyTorch ni désérialiser de code."""
    if model not in ("v1", "v2", "v3"):
        raise ValueError(f"Modèle inconnu {model}")
    with np.load(Path(__file__).with_name("dust-v0.npz")) as data:
        radial = dict(data)
    if model == "v1":
        return radial, None
    with np.load(WEIGHTS) as data:
        return radial, dict(data)


def local_search(z, rgb, distance, point, w, cnn, mode, templates):
    """Tester des centres proches de la croix, sans dépasser 30 pixels de déplacement."""
    x, y = (np.asarray(point, dtype=float) + 0.5) / STEP - 0.5
    radii = [5, 6, 7, 8, 9, 10, 12, 14, 17, 20, 24, 28, 34, 40]
    # Même voisinage à chaque essai, quel que soit l'ordre des clics.
    iy, ix = np.mgrid[-4:5, -4:5]
    offsets = np.column_stack([ix.ravel(), iy.ravel()])
    offsets = offsets[np.linalg.norm(offsets, axis=1) <= 4]
    c = np.array([(x + u, y + v, b, 0) for b in radii for u, v in offsets * min(1.25, b * 0.10)])
    room = nd.map_coordinates(distance, c[:, :2].T[::-1], order=1)
    c = c[room > 2 * c[:, 2] + 2]
    pr, m = evaluate(z, c, w)
    c[:, 3] = m[:, 4:9].mean(1)
    p = pr[:, 1:].max(1)
    eligible = (
        (p >= 0.03)
        & (abs(c[:, 3]) >= 0.00125)
        & ((pr[:, 1] > pr[:, 2]) == (c[:, 3] < 0))
        & ((c[:, 3] < 0) | (mode == "residual"))
    )
    if not eligible.any():
        return None
    c, m, p = c[eligible], m[eligible], p[eligible]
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
    keep = (regular | family) & (amp >= 0.0015)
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
    return None


def assist(z, valid, rgb, w, cnn, mode, candidates, points):
    """Conserver les identifiants automatiques. Une zone ne reçoit qu'une correction."""
    groups = {}
    for item in candidates:
        if "guided" in item:
            continue
        key = (item["radius"] / STEP, -1 if item["sign"] == "dark" else 1)
        h = np.array(item["log_profile"])
        groups.setdefault(key, []).append(h / max(abs(h).max(), 1e-8))
    templates = {}
    for key, group in groups.items():
        if len(group) >= 3:
            h = np.pad(np.median(group, axis=0), (0, 5))
            h -= h.mean()
            templates[key] = h / max(np.linalg.norm(h), 1e-8)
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
        match = local_search(z, rgb, distance, (x, y), w, cnn, mode, templates)
        if match is None:
            continue
        (u, v, b, t), m, score, method = match
        cx, cy, radius = (u + 0.5) * STEP - 0.5, (v + 0.5) * STEP - 0.5, b * STEP
        if any(
            np.hypot(d["x"] - cx, d["y"] - cy) < 1.5 * (radius + d["radius"]) for d in candidates
        ):
            mark.update(status="overlap")
            continue
        h = guarded(m[None], np.array([[u, v, b, t, score, 0]]))[0]
        item = {
            "id": len(candidates) + 1,
            "x": float(cx),
            "y": float(cy),
            "radius": float(radius),
            "sign": "dark" if t < 0 else "bright",
            "score": float(score),
            "log_profile": h.tolist(),
            "guided": method,
        }
        candidates.append(item)
        mark.update(status="added", id=item["id"])
    return feedback


def analyze(f, mode, model="v3", diffuse=False):
    return inspect_image(f, mode, model, diffuse)["candidates"]


def inspect_image(f, mode, model="v3", diffuse=False, points=()):
    points = list(points)
    if points:
        if model != "v3":
            raise ValueError("Le pointage nécessite la V3.")
        header = fits.getheader(f)
        if any(not (0 <= x < header["NAXIS1"] and 0 <= y < header["NAXIS2"]) for x, y in points):
            raise ValueError("Chaque croix doit être à l’intérieur de l’image.")
    maps = prepare(fits.getdata(f))
    candidates = detect(maps, mode, model, diffuse)
    feedback = assist(*maps, *weights(model), mode, candidates, points) if points else []
    return {"candidates": candidates, "points": feedback}


def detect(maps, mode, model="v3", diffuse=False):
    z, valid, rgb = maps
    w, cnn = weights(model)
    out, m = filter_candidates(
        z,
        valid,
        rgb,
        w,
        allow_bright=mode == "residual",
        cnn=cnn,
        refine=model == "v3",
        diffuse=diffuse,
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
    return candidates


def footprint(c):
    """Rectangle englobant utilisé pour écrire et rafraîchir la même zone."""
    x, y, b = c["x"], c["y"], c["radius"]
    return (int(x - 1.6 * b), int(y - 1.6 * b), int(x + 1.6 * b) + 1, int(y + 1.6 * b) + 1)


def apply(data, c):
    x, y, b = c["x"], c["y"], c["radius"]
    i0, j0, i1, j1 = footprint(c)
    Y, X = np.mgrid[j0:j1, i0:i1]
    g = gain(x, y, b, c["log_profile"], X, Y)
    view = data[..., j0:j1, i0:i1]
    np.multiply(view, np.exp(-g), out=view, where=(g != 0) & np.isfinite(view))


if __name__ == "__main__":
    p = argparse.ArgumentParser(
        description="Étude de poussières sur image astronomique linéaire FITS."
    )
    p.add_argument("file", type=Path)
    p.add_argument("--mode", choices=["missing", "residual"], default="missing")
    p.add_argument("--model", choices=["v1", "v2", "v3"], default="v3")
    p.add_argument(
        "--diffuse", action="store_true", help="Inclure les taches diffuses en V3 (expérimental)."
    )
    p.add_argument(
        "--point",
        action="append",
        nargs=2,
        type=float,
        metavar=("X", "Y"),
        help="Croix en pixels sur le FITS, origine zéro. Option répétable en V3.",
    )
    p.add_argument("--accept", type=int, nargs="+")
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    if args.diffuse and args.model != "v3":
        p.error("--diffuse nécessite --model v3.")
    if bool(args.accept) != bool(args.output):
        p.error("Préciser les identifiants des zones et la nouvelle sortie ensemble.")
    if args.output and args.output.suffix.lower() not in (".fit", ".fits", ".fts"):
        p.error("La sortie doit être un fichier FITS.")
    if args.output and (args.output.exists() or args.output.resolve() == args.file.resolve()):
        p.error("La sortie doit être un nouveau fichier.")
    with fits.open(args.file) as hd:
        im = hd[0].data
        if (
            len(hd) != 1
            or im is None
            or im.dtype.kind != "f"
            or not (im.ndim == 2 or (im.ndim == 3 and im.shape[0] in (1, 3)))
        ):
            p.error("FITS à une seule image flottante, mono ou RVB, attendu.")
        if not all(k > 0 for k in im.shape) or min(im.shape[-2:]) < 180:
            p.error("Image trop petite pour rechercher les anneaux.")
        if not np.all(np.nanmedian(im, axis=(-1, -2)) > 0):
            p.error("Le fond doit être positif sur chaque canal.")
        try:
            report = inspect_image(args.file, args.mode, args.model, args.diffuse, args.point or [])
        except ValueError as exc:
            p.error(str(exc))
        cs = report["candidates"]
        print(json.dumps(report if args.point else cs, indent=2, allow_nan=False))
        if args.accept:
            if not set(args.accept) <= {item["id"] for item in cs}:
                p.error("Identifiant inconnu.")
            for c in cs:
                if c["id"] in args.accept:
                    apply(im, c)
                    if "guided" in c:
                        hd[0].header.add_history(f"hp-dust guided {c['guided']} id={c['id']}")
                    hd[0].header.add_history(
                        f"hp-dust {args.model} {args.mode} diffuse={args.diffuse} x={c['x']} y={c['y']} R={c['radius']}"
                    )
            hd.writeto(args.output, overwrite=False, checksum=True)
