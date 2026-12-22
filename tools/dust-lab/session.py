"""Une image linéaire en mémoire. Les vues d'écran ne sont jamais exportées."""

import os
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from astropy.io import fits
from scipy import ndimage as nd

import dust


def read_image(path):
    # Détacher les pixels du fichier. Garder la précision et la géométrie d'origine.
    with fits.open(path, mode="readonly", memmap=False) as hd:
        if len(hd) != 1 or hd[0].data is None:
            raise ValueError("Choisis un FITS contenant une seule image.")
        image = hd[0].data
        header = hd[0].header.copy()
        if image.ndim != 2 and not (image.ndim == 3 and image.shape[0] in (1, 3)):
            raise ValueError("Un empilement mono ou RVB est nécessaire.")
        if (image.ndim == 2 or image.shape[0] == 1) and header.get("BAYERPAT", "").strip():
            raise ValueError(
                "Cette image porte une matrice de Bayer. Ouvre l’empilement dématricé."
            )
        if min(image.shape[-2:]) < 180:
            raise ValueError("L’image doit mesurer au moins 180 pixels de côté.")
        if image.dtype.kind != "f" and image.dtype.itemsize not in (2, 4):
            raise ValueError(
                "Choisis un FITS linéaire en 16 ou 32 bits entiers, ou en virgule flottante."
            )
        if image.dtype.kind != "f":
            # 32 bits entiers ont besoin de 64 bits flottants pour conserver leurs valeurs.
            image = image.astype("f" if image.dtype.itemsize == 2 else "d")
        for key in ("BSCALE", "BZERO", "BLANK", "CHECKSUM", "DATASUM"):
            header.remove(key, ignore_missing=True, remove_all=True)
        for channel in image.reshape(-1, *image.shape[-2:]):
            med = np.nanmedian(channel)
            if not np.isfinite(med) or med <= 0:
                raise ValueError(
                    "Le fond doit être positif. Utilise le FITS linéaire avant retrait du gradient."
                )
        image.flags.writeable = False
        return image, header


def save_image(target, header, data, selected, mode, diffuse):
    """Écriture exclusive, puis relecture du FITS. Ne jamais écraser une autre image."""
    target = Path(target)
    if target.suffix.lower() not in (".fit", ".fits", ".fts"):
        raise ValueError("Utilise l’extension .fits pour la copie.")
    if not selected:
        raise ValueError("Sélectionne au moins une correction.")
    h = header.copy()
    h.add_history(f"hp-dust v3 mode={mode} diffuse={diffuse} n={len(selected)}")
    for c in selected:
        h.add_history(
            f"hp-dust {c['id']} {c['sign']} {c.get('guided', 'auto')} x={c['x']:.2f} y={c['y']:.2f} R={c['radius']:.2f}"
        )
    # L'ouverture exclusive protège aussi les liens, y compris si un fichier vient d'apparaître.
    with os.fdopen(os.open(target, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "wb") as stream:
        identity = os.fstat(stream.fileno())
        try:
            fits.PrimaryHDU(data=data, header=h).writeto(stream, checksum=True)
            stream.flush()
            with fits.open(target, mode="readonly") as check:
                if check[0].verify_checksum() != 1 or check[0].verify_datasum() != 1:
                    raise OSError("La relecture de la copie a échoué.")
        except Exception:
            stream.close()
            if target.exists() and os.path.samestat(identity, target.stat()):
                target.unlink()
            raise


@dataclass
class Source:
    path: Path
    data: np.ndarray
    header: fits.Header
    maps: tuple

    @classmethod
    def load(cls, path, progress):
        progress("Lecture du FITS…")
        im, header = read_image(path)
        progress("Mesure du fond de ciel…")
        return cls(Path(path), im, header, dust.prepare(im))


class Session:
    def __init__(self, source, mode, diffuse, progress=lambda _s: None):
        if mode not in ("missing", "residual"):
            raise ValueError("Mode inconnu.")
        self.source = source
        self.mode = mode
        self.diffuse = diffuse
        progress("Recherche des poussières…")
        self.candidates = dust.detect(source.maps, mode, diffuse=diffuse)
        self.automatic = len(self.candidates)
        self.weights = dust.weights("v3")
        self.marks = []
        self.enabled = {c["id"] for c in self.candidates}
        progress("Calcul de l’aperçu…")
        self.result = source.data.copy()
        for c in self.candidates:
            dust.apply(self.result, c)
        self.display = Display(source.data, self.result)

    def point(self, x, y):
        h, w = self.source.data.shape[-2:]
        if not (0 <= x < w and 0 <= y < h):
            raise ValueError("La croix doit être dans le champ.")
        hit = dust.assist(*self.source.maps, *self.weights, self.mode, self.candidates, [(x, y)])[0]
        if hit["status"] == "added":
            self.marks.append(hit)
            self.select(self.enabled | {hit["id"]})
        return hit

    def undo_point(self):
        if self.marks:
            mark = self.marks.pop()
            self.select(self.enabled - {mark["id"]})
            self.candidates.pop()
            return mark

    def select(self, ids):
        ids = set(ids)
        if not ids.issubset({c["id"] for c in self.candidates}):
            raise ValueError("Zone inconnue.")
        for c in self.candidates:
            if c["id"] not in ids ^ self.enabled:
                continue
            x0, y0, x1, y1 = dust.footprint(c)
            if c["id"] in ids:
                dust.apply(self.result, c)
            else:
                # Ne retirer que le gain de cette zone, même si les rectangles se croisent.
                yy, xx = np.ogrid[y0:y1, x0:x1]
                mask = np.hypot(xx - c["x"], yy - c["y"]) <= 1.45 * c["radius"]
                dest = self.result[..., y0:y1, x0:x1]
                np.copyto(dest, self.source.data[..., y0:y1, x0:x1], where=mask)
            self.display.refresh(self.result, x0, y0, x1, y1)
        self.enabled = ids

    def save(self, path):
        save_image(
            path,
            self.source.header,
            self.result,
            [c for c in self.candidates if c["id"] in self.enabled],
            self.mode,
            self.diffuse,
        )


# Une courbe par canal, déterminée une fois sur la source. Seuls les pixels de
# l'écran passent en 8 bits. La vue du fond utilise les vrais pixels de l'aperçu.
class Display:
    block = 4

    def __init__(self, original, result):
        h, w = original.shape[-2:]
        self.h = h
        self.w = w
        self.curves = []
        for plane in original.reshape(-1, h, w):
            sample = plane[::4, ::4]
            sample = sample[np.isfinite(sample) & (sample > 0)]
            lo, mid, hi = np.percentile(sample, [1, 50, 99.9]) if sample.size else (0, 1, 1)
            width = max(mid - lo, mid * 0.001)
            self.curves.append((mid - 1.6 * width, width, max(hi - mid, 10 * width)))
        self.before = self.photo(original)
        self.after = self.photo(result)
        self.field = self.reduced(original)
        self.changed = self.reduced(result)
        valid = np.isfinite(self.field)
        self.plane = nd.gaussian_filter(np.where(valid, self.field, 0), 32) / nd.gaussian_filter(
            valid.astype("f"), 32
        ).clip(0.001)
        self.background = self.contrast(self.field)
        self._corrected = None

    def photo(self, image):
        h, w = image.shape[-2:]
        view = np.empty((h, w, 3), np.uint8)
        for i, (plane, (black, width, span)) in enumerate(
            zip(image.reshape(-1, h, w), self.curves)
        ):
            # Travailler par bandes pour limiter la mémoire sur les grandes mosaïques.
            for j in range(0, h, 512):
                u = plane[j : j + 512].astype("f")
                u -= black
                u /= width
                np.arcsinh(u, out=u)
                u *= 255 / np.arcsinh(span / width + 1.6)
                view[j : j + 512, :, i] = np.nan_to_num(u).clip(0, 255).astype("u1")
        if len(self.curves) == 1:
            view[:, :, 1:] = view[:, :, :1]
        return view

    def reduced(self, image):
        plane = image if image.ndim == 2 else image[1 if image.shape[0] == 3 else 0]
        b = self.block
        h, w = plane.shape
        # Prolonger seulement la toute dernière cellule incomplète.
        if h % b or w % b:
            plane = np.pad(plane, ((0, -h % b), (0, -w % b)), mode="edge")
        blocks = plane.reshape(plane.shape[0] // b, b, -1, b).transpose(0, 2, 1, 3)
        v = np.partition(blocks.reshape(*blocks.shape[:2], -1), 4, axis=2)[:, :, 4].astype("f")
        v[(v <= 0) | ~np.isfinite(v)] = np.nan
        return np.log(v)

    def contrast(self, z):
        valid = np.isfinite(z)
        q = np.where(valid, z, self.plane)
        q = np.minimum(q, nd.percentile_filter(q, 30, 5) + 0.002)
        tone = (nd.gaussian_filter(q, 1.4) - self.plane) * 8500 + 132
        return np.where(valid, tone, 0).clip(0, 255).astype("u1")

    def refresh(self, result, x0, y0, x1, y1):
        self.after[y0:y1, x0:x1] = self.photo(result[..., y0:y1, x0:x1])
        b = self.block
        x, y, u, v = x0 // b, y0 // b, (x1 + b - 1) // b, (y1 + b - 1) // b
        self.changed[y:v, x:u] = self.reduced(result[..., y * b : v * b, x * b : u * b])
        self._corrected = None

    def pixels(self, background):
        if not background:
            return self.before, self.after, 1
        if self._corrected is None:
            self._corrected = self.contrast(self.changed)
        return self.background, self._corrected, self.block
