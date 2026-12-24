"""Une image linéaire en mémoire. Les vues d'écran ne sont jamais exportées."""

from dataclasses import dataclass
from pathlib import Path

import numpy as np
from scipy import ndimage as nd

import bayer
import dust
import dust_native
import tuning
from image_io import Header, bayer_pattern, read_image, save_image
from dust_messages import DustValueError, message


@dataclass
class Source:
    path: Path
    data: np.ndarray
    header: Header
    maps: tuple
    pattern: str | None = None

    @property
    def original(self):
        return self.data, self.pattern

    @classmethod
    def load(cls, path, progress):
        progress(message("dust.progress.read"))
        im, header = read_image(path)
        progress(message("dust.progress.sky"))
        pattern = bayer_pattern(im, header)
        return cls(Path(path), im, header, dust.prepare(im, pattern), pattern)


class Session:
    def __init__(self, source, mode="auto", diffuse=False, progress=lambda _s: None, *, model="v4", paired_flats=True):
        if mode not in dust.MODES:
            raise DustValueError("dust.error.modeUnknown")
        dust_native.engine()  # Vérifier la bibliothèque avant la recherche et les éventuels clics.
        self.model = model
        self.paired_flats = paired_flats and model == "v4"
        self.source = source
        self.mode = mode
        self.diffuse = diffuse
        progress(message("dust.progress.search"))
        self.candidates = dust.detect(
            source.maps, mode, model, diffuse=diffuse, original=source.original, paired_flats=self.paired_flats
        )
        self.automatic = len(self.candidates)
        self.weights = dust.weights(model)
        self.marks = []
        self._preview_bounds = None
        self.enabled = {c["id"] for c in self.candidates}
        progress(message("dust.progress.preview"))
        self.result = dust_native.working_copy(source.data)
        for c in self.candidates:
            dust.apply(self.result, c)
        self.display = Display(source.data, self.result, source.pattern)

    def point(self, x, y):
        h, w = self.source.data.shape[-2:]
        if not (0 <= x < w and 0 <= y < h):
            raise DustValueError("dust.error.pointOutside")
        hit = dust.assist(
            *self.source.maps,
            *self.weights,
            self.mode,
            self.candidates,
            [(x, y)],
            self.diffuse,
            original=self.source.original,
            model=self.model,
        )[0]
        if hit["status"] == "added":
            self.marks.append(hit)
            self.select(self.enabled | {hit["id"]})
        return hit

    def measure_marker(self, x, y, radius, *, name=None, edge_gain=True, report=None):
        item = dust.measure_marker(
            self.source.original, self.candidates, self.mode, x, y, radius,
            edge_gain=edge_gain, report=report,
        )
        if item is None:
            return None
        mark = dict(id=item["id"], status="added", x=x, y=y, radius=radius)
        if edge_gain:
            mark["edge_gain"] = True
        if name:
            item["label"] = mark["label"] = name
        self.candidates.append(item)
        self.marks.append(mark)
        self.select(self.enabled | {item["id"]})
        return item["id"]

    def proposal(self, index, x, y, radius, *, method=None, report=None):
        """Mesurer une seule fois par géométrie. Le curseur réutilise cette base."""
        current = self.candidates[index - 1] if index else None
        number = index or len(self.candidates) + 1
        tuning.check(self, dict(id=number, x=x, y=y, radius=radius))
        base = None
        if method != "manual":
            if current:
                base = dust.refit(
                    self.source.maps, self.weights, self.mode, self.candidates,
                    current.get("proposal", current), x, y, self.diffuse,
                    original=self.source.original, radius=radius,
                )
            else:
                base = dust.measure_marker(
                    self.source.original, self.candidates, self.mode, x, y, radius, report=report,
                )
        if base is None:
            if method == "measured" or (current and "halo_offset" in current):
                raise DustValueError("dust.error.measurement")
            base = tuning.manual(self, number, x, y, radius)
            method = "manual"
        else:
            method = "measured"
        if current and "label" in current:
            base["label"] = current["label"]
        return base, method

    def preview(self, item=None):
        """Rafraîchir seulement l'écran. Restaurer les pixels validés même en cas d'erreur."""
        if item is None:
            if self._preview_bounds:
                self.display.refresh(self.result, *self._preview_bounds)
                self._preview_bounds = None
            return
        tuning.check(self, item)
        bounds = [dust.footprint(item)]
        previous = self.candidates[item["id"] - 1] if item["id"] in self.enabled else None
        if previous:
            bounds.append(dust.footprint(previous))
        h, w = self.result.shape[-2:]
        x0, y0, x1, y1 = (fn(coords) for fn, coords in zip((min, min, max, max), zip(*bounds)))
        rect = x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1), min(h, y1)
        if self._preview_bounds and self._preview_bounds != rect:
            self.preview()
        tile = self.result[..., y0:y1, x0:x1]
        backup = tile.copy()
        try:
            if previous:
                self._restore(previous)
            dust.apply(self.result, item)
            self.display.refresh(self.result, *rect)
            self._preview_bounds = rect
        finally:
            tile[...] = backup

    def keep(self, base, method, controls, *, name=None):
        if name:
            base = dict(base, label=name)
        item = tuning.adjust(base, **controls)
        tuning.check(self, item)
        self.preview()
        index = item["id"]
        mark = dict(id=index, x=item["x"], y=item["y"], radius=item["radius"],
                    status="tuned", method=method, controls=controls.copy())
        if name:
            mark["label"] = item["label"] = name
        if controls != tuning.settings(base):
            item.update(proposal=base, controls=controls.copy())
        if index <= len(self.candidates):
            mark["previous"] = self.candidates[index - 1]
            self._replace(item)
        else:
            self.candidates.append(item)
            self.select(self.enabled | {index})
        self.marks.append(mark)
        return index

    def _restore(self, c):
        # Les rectangles englobants peuvent se croiser, les disques jamais.
        x0, y0, x1, y1 = dust.footprint(c)
        h, w = self.result.shape[-2:]
        x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1), min(h, y1)
        yy, xx = np.ogrid[y0:y1, x0:x1]
        mask = np.hypot(xx - c["x"], yy - c["y"]) <= dust.support_radius(c)
        dest = self.result[..., y0:y1, x0:x1]
        np.copyto(dest, self.source.data[..., y0:y1, x0:x1], where=mask)

    def recenter(self, index, x, y, *, radius=None):
        if not 1 <= index <= len(self.candidates):
            raise DustValueError("dust.error.zoneUnknown")
        old = self.candidates[index - 1]
        item = dust.refit(
            self.source.maps,
            self.weights,
            self.mode,
            self.candidates,
            old.get("proposal", old),
            x,
            y,
            self.diffuse,
            original=self.source.original,
            radius=radius,
        )
        if item is None:
            return False
        if "label" in old:
            item["label"] = old["label"]
        self._replace(item)
        mark = {"id": index, "x": x, "y": y, "status": "recentered", "previous": old}
        if radius is not None:
            mark.update(status="resized", radius=radius)
        self.marks.append(mark)
        return True

    def _replace(self, item):
        # Effacer toute l'ancienne empreinte avant d'appliquer le gain sur l'original.
        index = item["id"]
        enabled = self.enabled
        self.select(enabled - {index})
        self.candidates[index - 1] = item
        self.select(enabled)

    def replay_marks(self, marks):
        """Les numéros automatiques peuvent changer avec le mode de recherche."""
        for mark in marks:
            previous = mark.get("previous")
            if previous is None:
                name = mark.get("label")
                if name is not None and not (
                    isinstance(name, str) and 1 <= len(name) <= 6 and all("A" <= c <= "Z" for c in name)
                ):
                    raise DustValueError("dust.error.pointId")
                if "controls" in mark:
                    base, method = self.proposal(
                        None, mark["x"], mark["y"], mark["radius"], method=mark["method"],
                    )
                    self.keep(base, method, mark["controls"], name=name)
                elif "radius" in mark:
                    self.measure_marker(
                        mark["x"], mark["y"], mark["radius"],
                        name=name, edge_gain=mark.get("edge_gain", False),
                    )
                else:
                    hit = self.point(mark["x"], mark["y"])
                    if hit["status"] == "added" and name:
                        self.candidates[hit["id"] - 1]["label"] = hit["label"] = name
                continue
            for c in self.candidates:
                if (
                    c["sign"] == previous["sign"]
                    and abs(c["radius"] - previous["radius"]) < 0.001
                    and np.hypot(c["x"] - previous["x"], c["y"] - previous["y"])
                    <= 0.5 * c["radius"]
                ):
                    if "controls" in mark:
                        method = mark["method"]
                        if method == "current":
                            base = c.get("proposal", c)
                        else:
                            base, method = self.proposal(
                                c["id"], mark["x"], mark["y"], mark["radius"], method=method,
                            )
                        self.keep(base, method, mark["controls"], name=c.get("label"))
                    else:
                        self.recenter(c["id"], mark["x"], mark["y"], radius=mark.get("radius"))
                    break

    def undo_point(self):
        if self.marks:
            mark = self.marks.pop()
            if "previous" in mark:
                self._replace(mark["previous"])
            else:
                self.select(self.enabled - {mark["id"]})
                self.candidates.pop()
            return mark

    def select(self, ids):
        self.preview()
        ids = set(ids)
        if not ids.issubset({c["id"] for c in self.candidates}):
            raise DustValueError("dust.error.zoneUnknown")
        for c in self.candidates:
            if c["id"] not in ids ^ self.enabled:
                continue
            x0, y0, x1, y1 = dust.footprint(c)
            h, w = self.result.shape[-2:]
            x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1), min(h, y1)
            if c["id"] in ids:
                dust.apply(self.result, c)
            else:
                self._restore(c)
            self.display.refresh(self.result, x0, y0, x1, y1)
        self.enabled = ids

    def selection(self):
        """Recette autonome, dans le référentiel de l'image reçue de HelloPhotons."""
        data = self.source.data
        h, w = data.shape[-2:]
        zones = [c for c in self.candidates if c["id"] in self.enabled]
        version = 2 if self.model == "v4" or any("axis_ratio" in c for c in zones) else 1
        if any("halo_offset" in c for c in zones):
            version = 3
        return {
            "version": version,
            "pairedFlats": self.paired_flats,
            "detector": self.model,
            "width": w,
            "height": h,
            "channels": 1 if data.ndim == 2 else data.shape[0],
            "diffuse": self.diffuse,
            "zones": zones,
            "marks": self.marks,
        }

    def save(self, path):
        save_image(
            path,
            self.source.header,
            self.result,
            self.selection()["zones"],
            self.mode,
            self.diffuse,
            self.model,
        )


# Une courbe par canal, déterminée une fois sur la source. Seuls les pixels de
# l'écran passent en 8 bits. La vue du fond utilise les vrais pixels de l'aperçu.
class Display:
    block = 4

    def __init__(self, original, result, pattern=None):
        self.pattern = pattern
        original = bayer.demosaic(original, pattern)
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
        self.field = self.reduced(original)
        del original
        result = bayer.demosaic(result, pattern)
        self.after = self.photo(result)
        self.changed = self.reduced(result)
        valid = np.isfinite(self.field)
        self.plane = nd.gaussian_filter(np.where(valid, self.field, 0), 32) / nd.gaussian_filter(
            valid.astype("f"), 32
        ).clip(0.001)
        # Échelle commune avant/après. Sur une pile bruitée, le contraste
        # fixe des images profondes brûlerait presque tout le fond de ciel.
        residual = nd.gaussian_filter(np.where(valid, self.field, self.plane), 1.4) - self.plane
        spread = np.percentile(np.abs(residual[valid]), 90) if valid.any() else 0
        self.sky_scale = min(8500., 75. / max(.001, float(spread)))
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
        q = np.minimum(q, nd.percentile_filter(q, 30, 5) + 17 / self.sky_scale)
        tone = (nd.gaussian_filter(q, 1.4) - self.plane) * self.sky_scale + 132
        return np.where(valid, tone, 0).clip(0, 255).astype("u1")

    def refresh(self, result, x0, y0, x1, y1):
        # Le dématriçage dépend des voisins immédiats. Aligner la tuile sur
        # les blocs du fond et conserver une bordure paire pour la phase Bayer.
        b = self.block
        margin = 1 if self.pattern else 0
        left = max(0, (x0 - margin) // b * b)
        top = max(0, (y0 - margin) // b * b)
        right = min(self.w, (x1 + margin + b - 1) // b * b)
        bottom = min(self.h, (y1 + margin + b - 1) // b * b)
        if self.pattern:
            x, y = max(0, left - 2), max(0, top - 2)
            patch = bayer.demosaic(result[..., y : bottom + 2, x : right + 2], self.pattern)
            tile = patch[:, top - y : bottom - y, left - x : right - x]
        else:
            tile = result[..., top:bottom, left:right]
        self.after[top:bottom, left:right] = self.photo(tile)
        reduced = self.reduced(tile)
        y, x = top // b, left // b
        self.changed[y : y + reduced.shape[0], x : x + reduced.shape[1]] = reduced
        self._corrected = None

    def pixels(self, background):
        if not background:
            return self.before, self.after, 1
        if self._corrected is None:
            self._corrected = self.contrast(self.changed)
        return self.background, self._corrected, self.block
