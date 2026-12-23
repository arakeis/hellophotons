"""Liaison locale au moteur de correction hp-dust, sans lancement de processus."""

import ctypes
import json
import os
import sys
from functools import cache
from pathlib import Path

import numpy as np


def library_path():
    name = {"darwin": "libhp_dust.dylib", "win32": "hp_dust.dll"}.get(sys.platform, "libhp_dust.so")
    if getattr(sys, "frozen", False):
        # Dans les deux applications, charger exclusivement le binaire embarqué.
        return Path(sys._MEIPASS) / name
    root = Path(__file__).resolve().parents[2]
    return Path(os.environ.get("CARGO_TARGET_DIR", root / "target")).resolve() / "release" / name


@cache
def engine():
    try:
        native = ctypes.CDLL(str(library_path())).hp_dust_apply_v1
    except (OSError, AttributeError) as exc:
        message = "Le moteur de correction ByeByeDonut est absent ou incompatible."
        if not getattr(sys, "frozen", False):
            message += " Exécute cargo build --locked --release -p hp-dust."
        raise OSError(message) from exc
    native.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, *([ctypes.c_size_t] * 4)]
    native.restype = ctypes.c_bool
    return native


def working_copy(image):
    """Les FITS sont souvent en grand-boutiste. Convertir une fois au chargement."""
    return image.astype(image.dtype.newbyteorder("="), order="C", copy=True)


def apply(data, zone):
    """Modifier uniquement le résultat privé de l'appelant, jamais la source."""
    if (
        data.ndim not in (2, 3)
        or (data.ndim == 3 and data.shape[0] not in (1, 3))
        or data.dtype.kind != "f"
        or data.itemsize not in (4, 8)
        or not data.flags.writeable
    ):
        raise ValueError("La correction nécessite des plans mono ou RVB en flottants 32 ou 64 bits modifiables.")
    recipe = json.dumps(zone, allow_nan=False, separators=(",", ":")).encode()
    # La session fournit déjà un tampon natif contigu. Les vues des scripts du
    # laboratoire peuvent être inversées, non alignées ou d'un autre boutisme.
    pixels = np.require(data, dtype=data.dtype.newbyteorder("="), requirements=["C", "A", "W"])
    h, w = pixels.shape[-2:]
    if not engine()(recipe, len(recipe), pixels.ctypes.data, pixels.nbytes, w, h, pixels.itemsize):
        raise ValueError("Profil de correction invalide ou trop proche du bord.")
    if pixels is not data:
        np.copyto(data, pixels)
