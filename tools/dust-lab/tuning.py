"""Propositions de l'éditeur. Le gain final est toujours appliqué par hp-dust."""

import numpy as np
from scipy.special import ndtr

import dust
import geometry


def check(session, zone):
    """Les contraintes géométriques restent valables même sans détection."""
    h, w = session.source.data.shape[-2:]
    x, y, r = zone["x"], zone["y"], zone["radius"]
    lo, hi = geometry.MANUAL_RADII
    if not (0 <= x < w and 0 <= y < h and lo <= r <= hi):
        raise ValueError("Place la croix dans l’image et règle le rayon entre 21 et 336 px.")
    for other in session.candidates:
        if dust._overlaps(zone, [other]):
            raise ValueError(f"Chevauchement avec le point {other.get('label', other['id'])}.")
    if zone["id"] > len(session.candidates) and len(session.candidates) >= h * w // 6400:
        raise ValueError("Trop de points pour cette image.")


def ring(inner, softness):
    # Même grille radiale que hp-dust. Une tache pleine a un gain central non nul.
    u = np.arange(15) * 0.1 + 0.05
    blur = 0.04 + softness * 0.004
    band = ndtr((1 - u) / blur)
    if inner:
        band *= ndtr((u - inner) / blur)
    band *= np.clip((1.45 - u) / 0.28, 0, 1)
    return band / band.max()


def manual(session, index, x, y, radius):
    """Estimation de départ sans score du détecteur sur la luminance logarithmique."""
    z = dict(id=index, x=x, y=y, radius=radius, angle=0., axis_ratio=1.,
             manual=True, guided="user", score=0.)
    check(session, z)
    d = session.display
    margins = (x, y, d.w - x, d.h - y)
    if min(margins) <= 1.45 * radius:
        if min(margins) <= 0.5 * radius and sum(m >= radius for m in margins) < 3:
            raise ValueError("Deux bords coupent le donut. Réduis le cercle ou déplace la croix.")
        z["clipped"] = True

    # Utiliser les médianes de couronnes concentriques pour limiter l'effet des étoiles.
    b = d.block
    x0, y0 = (max(0, int((v - radius * 1.7) / b)) for v in (x, y))
    sky = d.field[y0:int((y + radius * 1.7) / b), x0:int((x + radius * 1.7) / b)]
    yy, xx = np.ogrid[:sky.shape[0], :sky.shape[1]]
    dist = np.hypot((xx + x0 + .5) * b - .5 - x, (yy + y0 + .5) * b - .5 - y) / radius

    def median(lo, hi):
        values = sky[(dist >= lo) & (dist < hi) & np.isfinite(sky)]
        return np.median(values) if values.size >= 6 else None

    center, band, outer = median(0, .35), median(.5, .95), median(1.25, 1.65)
    if band is None:
        raise ValueError("Trop peu de pixels exploitables dans le cercle.")
    reference = outer if outer is not None else center
    delta = float(band - reference) if reference is not None else 0.
    z["sign"] = "bright" if delta > .001 else "dark"
    # Faute de contraste fiable, proposer un réglage faible, jamais appliqué sans accord.
    level = np.clip(abs(delta), .015, .04)
    inner = 0. if center is not None and abs(delta) > .003 and abs(center - band) < abs(delta) * .4 else .35
    z["inner_radius"] = inner * radius or None
    z["log_profile"] = ((level if z["sign"] == "bright" else -level) * ring(inner, 25)).tolist()
    return z


def settings(base):
    return dict(power=100, soft=25, inner=base.get("inner_radius") or 0., sign=base["sign"])


def limit_for(base, sign):
    # Plafonds de hp_dust::Zone::valid_for, en logarithme.
    return .18 if base.get("clipped") and base.get("manual") and sign == "dark" else .05


def max_power(base, sign):
    peak = max(map(abs, base["log_profile"]))
    # Changer de signe peut imposer de normaliser le profil à une limite plus basse.
    return max(100, min(150, int(100 * limit_for(base, sign) / max(peak, 1e-12))))


def adjust(base, power, soft, inner, sign):
    """Redoser à partir de la proposition, jamais du dernier passage du curseur."""
    if not (1 <= power <= 150 and 0 <= soft <= 75 and 0 <= inner < base["radius"]
            and sign in ("dark", "bright")):
        raise ValueError("Réglage de correction invalide.")
    item = dict(base, sign=sign)
    level = np.abs(base["log_profile"])
    reshape = inner != (base.get("inner_radius") or 0.) or soft != 25
    if reshape:
        if "halo_offset" in base:
            raise ValueError("Une ombre et son halo se règlent ensemble.")
        item.setdefault("axis_ratio", 1.)
        item.setdefault("angle", 0.)
        item["inner_radius"] = inner or None
        item.pop("log_harmonics", None)
        level = level.max() * ring(inner / base["radius"], soft)
    if "halo_offset" in base and sign != "dark":
        raise ValueError("Le sens de la paire est fixe.")
    limit = limit_for(item, sign)
    factor = min(power / 100, limit / max(float(level.max()), 1e-12))
    profile = np.minimum(level * factor, limit)
    item["log_profile"] = (-profile if sign == "dark" else profile).tolist()
    if "log_harmonics" in item:
        item["log_harmonics"] = (np.asarray(base["log_harmonics"]) * factor).clip(-2, 2).tolist()
    return item
