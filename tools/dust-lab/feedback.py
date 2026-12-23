"""Contributions facultatives. La session et les fichiers d'origine restent en lecture seule."""

import hashlib
import http.client
import json
import math
import os
import re
import sys
from dataclasses import dataclass, field
from functools import lru_cache
from pathlib import Path
from urllib.parse import urlsplit

import numpy as np

import dust
from branding import NAME, VERSION
from feedback_format import (
    CONSENT,
    MAX_BODY,
    MAX_SIDE,
    MAX_ZONES,
    RECIPE,
    ROUTE,
    ReplayMismatch,
    compress_pair,
    decision,
    encode,
    pack,
    pixel_size,
)


@lru_cache
def weights_id(model):
    files = [Path(dust.__file__).with_name("dust-v0.npz")]
    if model != "v1":
        files.append(dust.WEIGHTS)
    digest = hashlib.sha256()
    for path in files:
        digest.update(path.read_bytes())
    return digest.hexdigest()


def local_zone(candidate, left, top):
    # Liste fermée. Ne jamais sérialiser la session, ses marques ou son en-tête.
    if candidate is None:
        return None
    zone = {
        k: candidate[k]
        for k in (
            "radius",
            "sign",
            "score",
            "axis_ratio",
            "angle",
            "inner_radius",
            "log_profile",
            "log_harmonics",
            "halo_offset",
        )
        if k in candidate
    }
    zone.update(x=candidate["x"] - left, y=candidate["y"] - top)
    return zone


@dataclass
class Tile:
    metadata: dict
    left: int
    top: int

    def planes(self, session):
        """Le véritable résultat validé, même si le point est décoché."""
        x, y = self.left, self.top
        w, h = self.metadata["width"], self.metadata["height"]

        def crop(array):
            return (
                array[..., y : y + h, x : x + w]
                .squeeze()
                .astype("<f4", order="C", copy=True)
            )

        return crop(session.source.data), crop(session.result)


def tile(session, zone):
    """Prendre une seule zone et son voisinage, y compris si elle a été décochée."""
    h, w = session.source.data.shape[-2:]
    index = zone["id"]
    x, y = zone["x"], zone["y"]
    radius = max(48, 2 * zone["radius"], dust.support_radius(zone) + 4)
    origin = "automatic" if index <= session.automatic else "manual"
    marks = [m for m in session.marks if m["id"] == index]
    initial = next((m["previous"] for m in marks if "previous" in m), None)
    point = (marks[0]["x"], marks[0]["y"]) if origin == "manual" else None
    # Une origine multiple de quatre préserve à la fois la phase Bayer et la grille de fond.
    r = 4 * math.ceil(radius / 4)
    cx, cy = 4 * round(x / 4), 4 * round(y / 4)
    left, top = max(0, cx - r), max(0, cy - r)
    right, bottom = min(w, cx + r), min(h, cy + r)
    width, height = right - left, bottom - top
    if max(width, height) > MAX_SIDE or width * height * 4 > w * h:
        raise ValueError("Cette zone couvrirait trop de l’image pour être partagée.")
    if not (left <= x < right and top <= y < bottom):
        raise ValueError("La croix doit être dans le champ.")
    if point is not None:
        point = [point[0] - left, point[1] - top]
    metadata = {
        "origin": origin,
        "point": point,
        "selected": index in session.enabled,
        "width": width,
        "height": height,
        "zone": local_zone(zone, left, top),
        "initial": local_zone(initial, left, top),
    }
    metadata["decision"] = decision(metadata)
    return Tile(metadata, left, top)


def selection(session):
    """Toute la liste finale, dans son ordre. Aucune hypothèse sur une case intermédiaire."""
    if not 1 <= len(session.candidates) <= MAX_ZONES:
        raise ValueError(f"Le partage nécessite entre 1 et {MAX_ZONES} zones.")
    tiles = [tile(session, c) for c in session.candidates]
    area = sum(t.metadata["width"] * t.metadata["height"] for t in tiles)
    h, w = session.source.data.shape[-2:]
    if area * 2 > h * w:
        raise ValueError("Le cumul des extraits couvrirait trop de l’image.")
    if selection_size(session, tiles) > MAX_BODY:
        raise ValueError("Sélection trop volumineuse pour le partage.")
    return tiles


def channels(session):
    data = session.source.data
    return 3 if data.ndim == 3 and data.shape[0] == 3 else 1


def selection_size(session, tiles):
    return sum(pixel_size(t.metadata, channels(session)) for t in tiles)


def radial_recipe(item):
    if not item["selected"]:
        return True
    zone = item["zone"]
    left, top, right, bottom = dust.footprint(zone)
    return (
        "log_harmonics" not in zone
        and left >= 0
        and top >= 0
        and right <= item["width"]
        and bottom <= item["height"]
    )


def can_replay(item, before, after):
    """Le moindre écart, même dû à un point voisin, conserve la paire complète."""
    if not item["selected"]:
        return before == after
    if not radial_recipe(item):
        return False
    source = np.frombuffer(before, "<f4").reshape(-1, item["height"], item["width"])
    if not np.isfinite(source).all():
        return False
    result = source.copy()
    dust.apply(result, item["zone"])
    return np.isfinite(result).all() and result.tobytes() == after


def estimated_transfer(session, tiles):
    # Échantillonner des lignes réparties sur les extraits. Aucune mise en réseau.
    total = selection_size(session, tiles)
    estimate = 0
    for t in tiles:
        m = t.metadata
        size = pixel_size(m, channels(session))
        step = min(m["height"], max(1, round(total / 1048576)))
        y, x = t.top + step // 2, t.left
        sample = (..., slice(y, t.top + m["height"], step), slice(x, x + m["width"]))
        before, after = (
            a[sample].astype("<f4", copy=False).tobytes()
            for a in (session.source.data, session.result)
        )
        estimate += min(
            size,
            size
            * len(compress_pair(before, None if radial_recipe(m) else after))
            / (2 * len(before)),
        )
    return estimate


def packet(session, *, integrated, consent):
    if consent is not True:
        raise ValueError("Partage non autorisé.")
    tiles = selection(session)
    meta = {
        "schema": 1,
        "consent": CONSENT,
        "client": "HelloPhotons" if integrated else "ByeByeDonut",
        "version": VERSION,
        "detector": session.model,
        "weights": weights_id(session.model),
        "mode": session.mode,
        "diffuse": session.diffuse,
        "paired": session.paired_flats,
        "channels": channels(session),
        "bayer": session.source.pattern,
        "items": [t.metadata for t in tiles],
    }
    return encode(meta, [p for t in tiles for p in t.planes(session)])


def config_path():
    if "BBD_FEEDBACK_CONFIG" in os.environ:
        return Path(os.environ["BBD_FEEDBACK_CONFIG"])
    if sys.platform == "darwin":
        base = Path.home() / "Library/Application Support"
    elif os.name == "nt":
        base = Path(os.environ["APPDATA"])
    else:
        base = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
    return base / "ByeByeDonut/feedback.json"


@dataclass(frozen=True)
class Destination:
    url: str
    token: str = field(repr=False)

    def __post_init__(self):
        if not isinstance(self.url, str) or not isinstance(self.token, str):
            raise TypeError("Configuration du serveur de contributions invalide.")
        addr = urlsplit(self.url)
        local = addr.scheme == "http" and addr.hostname in ("127.0.0.1", "::1")
        if not (
            (local or addr.scheme == "https")
            and addr.hostname
            and addr.username is None
            and addr.path == ROUTE
            and not addr.query
            and not addr.fragment
            and re.fullmatch(r"[a-zA-Z0-9._:\[\]-]+", addr.netloc)
            and addr.port != 0
            and re.fullmatch(r"[a-zA-Z0-9_-]{32,128}", self.token)
        ):
            raise ValueError("Configuration du serveur de contributions invalide.")

    @classmethod
    def configured(cls):
        try:
            config = json.loads(config_path().read_text(encoding="utf-8"))
            return cls(config["url"], config["token"])
        except FileNotFoundError:
            return None
        except (ValueError, KeyError, TypeError, AttributeError, OSError):
            raise ValueError(
                "Configuration du serveur de contributions invalide."
            ) from None

    def send(self, session, *, consent, integrated, recipe=True):
        media, payload = pack(
            packet(session, consent=consent, integrated=integrated),
            replay=can_replay if recipe else None,
        )
        addr = urlsplit(self.url)
        connection = (
            http.client.HTTPSConnection
            if addr.scheme == "https"
            else http.client.HTTPConnection
        )
        conn = connection(addr.hostname, addr.port, timeout=30)
        try:
            # Aucun suivi de redirection, aucun renvoi silencieux.
            conn.request(
                "POST",
                ROUTE,
                body=payload,
                headers={
                    "User-Agent": f"{NAME}/{VERSION}",
                    "Accept": "application/json",
                    "Content-Type": media,
                    "Authorization": "Bearer " + self.token,
                },
            )
            response = conn.getresponse()
            if media == RECIPE and response.status in (415, 422):
                raise ReplayMismatch(
                    "Recette refusée. Réessayer enverra les deux extraits compressés."
                )
            if response.status not in (200, 201):
                raise ValueError(
                    f"Partage refusé par le serveur (HTTP {response.status})."
                )
            receipt = json.loads(response.read(1024))
            if not isinstance(receipt, dict) or receipt.get("received") is not True:
                raise ValueError("Réception de la sélection non confirmée.")
            return (
                "Sélection reçue. Merci !"
                if response.status == 201
                else "Cette sélection a déjà été reçue."
            )
        except (http.client.HTTPException, OSError, json.JSONDecodeError, UnicodeError):
            raise ValueError(
                "Réception non confirmée. Tu peux réessayer manuellement."
            ) from None
        finally:
            conn.close()
