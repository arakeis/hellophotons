"""Entrées et sorties communes à l’application et à la ligne de commande."""

import os
from pathlib import Path

import numpy as np
from astropy.io import fits

import bayer
from branding import CREATOR
from xisf_io import Document, read_xisf, write_xisf
from dust_messages import DustIOError, DustValueError

FITS_SUFFIXES = (".fit", ".fits", ".fts")
IMAGE_SUFFIXES = (*FITS_SUFFIXES, ".xisf")
Header = fits.Header | Document


def _read_fits(path):
    # Détacher les pixels du fichier. Garder la précision et la géométrie d'origine.
    with fits.open(path, mode="readonly", memmap=False) as hd:
        if len(hd) != 1 or hd[0].data is None:
            raise DustValueError("dust.error.fitsSingle")
        image = hd[0].data
        header = hd[0].header.copy()
        if image.ndim != 2 and not (image.ndim == 3 and image.shape[0] in (1, 3)):
            raise DustValueError("dust.error.imageChannels")
        if image.dtype.kind != "f" and image.dtype.itemsize not in (2, 4):
            raise DustValueError("dust.error.fitsPrecision")
        if image.dtype.kind != "f":
            # 32 bits entiers ont besoin de 64 bits flottants pour conserver leurs valeurs.
            image = image.astype("f" if image.dtype.itemsize == 2 else "d")
        for key in ("BSCALE", "BZERO", "BLANK", "CHECKSUM", "DATASUM"):
            header.remove(key, ignore_missing=True, remove_all=True)
        return image, header


def bayer_pattern(image, header):
    # Un empilement RVB peut garder les mots-clés du capteur après dématriçage.
    if image.ndim == 3 and image.shape[0] == 3:
        return None
    return header.pattern if isinstance(header, Document) else bayer.pattern_for(header)


def read_image(path, *, source=None):
    suffix = Path(path).suffix.lower()
    if suffix == ".xisf":
        image, header = read_xisf(path, source=source)
    elif suffix in FITS_SUFFIXES:
        image, header = _read_fits(path if source is None else source)
    else:
        raise DustValueError("dust.error.imageFormat")
    if min(image.shape[-2:]) < 180:
        raise DustValueError("dust.error.sourceSize", minPixels=180)
    pattern = bayer_pattern(image, header)
    if pattern:
        # Contrôler chaque phase séparément, sans masquer un canal vide.
        planes = (image[..., y::2, x::2] for y in range(2) for x in range(2))
    else:
        planes = image.reshape(-1, *image.shape[-2:])
    for channel in planes:
        med = np.nanmedian(channel)
        if not np.isfinite(med) or med <= 0:
            raise DustValueError("dust.error.positiveSky")
    image.flags.writeable = False
    return image, header


def save_image(target, header, data, selected, mode, diffuse, model="v4"):
    """Écriture exclusive, puis relecture de la copie. Ne jamais écraser une autre image."""
    target = Path(target)
    suffix = target.suffix.lower()
    if suffix not in IMAGE_SUFFIXES:
        raise DustValueError("dust.error.copySuffix")
    if not selected:
        raise DustValueError("dust.error.emptySelection")
    pattern = bayer_pattern(data, header)
    history = [f"hp-dust {model} mode={mode} diffuse={diffuse} n={len(selected)}"]
    if pattern:
        history.append(f"hp-dust Bayer {pattern} mosaic preserved")
    for c in selected:
        history.append(
            f"hp-dust {c['id']} {c['sign']} {c.get('guided', 'auto')} x={c['x']:.2f} y={c['y']:.2f} R={c['radius']:.2f}"
        )
        if "axis_ratio" in c:
            inner = c.get("inner_radius")
            inner_text = "-" if inner is None else f"{inner:.2f}"
            history.append(
                f"hp-dust {c['id']} Rin={inner_text} q={c['axis_ratio']:.4f} theta={c['angle']:.5f} rad"
            )
        if "log_harmonics" in c:
            history.append(f"hp-dust {c['id']} directional profile (1.95 R)")
        if "halo_offset" in c:
            dx, dy = c["halo_offset"]
            history.append(f"hp-dust {c['id']} paired halo dx={dx:.2f} dy={dy:.2f} px")
    # L'ouverture exclusive protège aussi les liens, y compris si un fichier vient d'apparaître.
    with os.fdopen(os.open(target, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as stream:
        identity = os.fstat(stream.fileno())
        try:
            if suffix == ".xisf":
                write_xisf(stream, header, data, history)
                stream.flush()
                # La relecture contrôle aussi le SHA-256 du bloc de pixels.
                pixels, doc = read_xisf(target)
                if doc.pattern != pattern:
                    raise DustIOError("dust.error.xisfBayerChanged")
                if (
                    pixels.shape != data.squeeze().shape
                    or pixels.dtype.itemsize != data.dtype.itemsize
                ):
                    raise DustIOError("dust.error.xisfCopyShape")
            else:
                h = header.fits_header() if isinstance(header, Document) else header.copy()
                if pattern and (not h.get("BAYERPAT") or bayer.pattern_for(h) != pattern):
                    h["BAYERPAT"] = bayer.shifted(pattern, h)
                h.add_history(CREATOR)
                for line in history:
                    h.add_history(line)
                fits.PrimaryHDU(data=data, header=h).writeto(stream, checksum=True)
                stream.flush()
                with fits.open(target, mode="readonly") as check:
                    if bayer_pattern(data, check[0].header) != pattern:
                        raise DustIOError("dust.error.fitsBayerChanged")
                    if check[0].verify_checksum() != 1 or check[0].verify_datasum() != 1:
                        raise DustIOError("dust.error.copyVerification")
        except Exception:
            stream.close()
            if target.exists() and os.path.samestat(identity, target.stat()):
                target.unlink()
            raise
