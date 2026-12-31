"""Mesures comparables sur les empilements globaux du corpus P2."""
import json

import cv2 as cv
import numpy as np


RATES = (5, 10, 25, 50, 75, 100)


def warp(rgb, m, x, y):
    def offset(axis):
        global_value = np.float32(m["shift"][axis])
        field = m["field"]
        if field is None:
            return global_value
        step = field["step"]
        grid = np.array([(node or m["shift"])[axis] for node in field["nodes"]],
                        dtype=np.float32).reshape(-1, field["cols"])
        i, j = x // step, y // step
        u, v = (x % step).astype("f")/step, (y % step).astype("f")/step
        a, b = grid[j, i], grid[j, i+1]
        c, d = grid[j+1, i], grid[j+1, i+1]
        return (a+(b-a)*u)*(1-v)+(c+(d-c)*u)*v

    sx, sy = x.astype("f")+offset("dx"), y.astype("f")+offset("dy")
    ix, iy = sx.astype(int), sy.astype(int)
    assert ix.min() >= 0 and iy.min() >= 0 and ix.max()+1 < rgb.shape[1] and iy.max()+1 < rgb.shape[0]
    tx, ty = (sx-ix)[..., None], (sy-iy)[..., None]
    return ((1-tx)*rgb[iy, ix]+tx*rgb[iy, ix+1])*(1-ty)+((1-tx)*rgb[iy+1, ix]+tx*rgb[iy+1, ix+1])*ty


def control(p0, case, ranked):
    x, y, cw, ch = json.loads((p0/"bench"/case/"selection.json").read_text())["control_xywh"]
    left, top, *_ = json.loads((p0/"corpus"/(case+"-01-reference")/"report.json").read_text())["common_xywh"]
    x += left + round(ranked[0]["shift"]["dx"])
    y += top + round(ranked[0]["shift"]["dy"])
    return x, y, cw, ch


def measure(a, b):
    """Contraste des contours communs et variations fines entre deux demi-piles."""
    def luminance(rgb):
        return cv.cvtColor(rgb.astype("f"), cv.COLOR_RGB2GRAY).astype(float)

    a, b = luminance(a), luminance(b)
    light = (a.mean()+b.mean())/2
    if light <= 0:
        raise ValueError("Zone de mesure sans signal")
    def smooth(signal):
        return cv.GaussianBlur(signal, (0, 0), 1.5)

    # Le produit des gradients limite la contribution du bruit non corrélé.
    ay, ax = np.gradient(smooth(a))
    by, bx = np.gradient(smooth(b))
    detail = np.sqrt(max(0., np.mean(ax*bx+ay*by)))/light
    residual = (a-b)/2
    grain = np.sqrt(np.mean((residual-smooth(residual))**2))/light
    return float(detail), float(grain)


def recommend(samples):
    """Compromis à poids égaux, uniquement parmi les essais réellement calculés."""
    peak = max(item["detail"] for item in samples)
    floor = min(item["detail"] for item in samples)
    rough = max(item["grain"] for item in samples)
    clean = min(item["grain"] for item in samples)
    if not peak or not samples[0]["grain"]:
        raise ValueError("Contraste ou grain insuffisant pour comparer les essais")

    def position(value, worst, best):
        # Un critère constant ne doit pas pénaliser les autres.
        return 1.0 if np.isclose(best, worst, atol=0, rtol=1e-6) else (value-worst)/(best-worst)

    for item in samples:
        item["sharpness"] = 100*(item["detail"]/peak)
        item["reduction"] = 100*(1-item["grain"]/samples[0]["grain"])
        item["sharpPosition"] = position(item["detail"], floor, peak)
        item["cleanPosition"] = position(item["grain"], rough, clean)

    def balance(item):
        a, b = item["sharpPosition"], item["cleanPosition"]
        return min(a, b), a+b, -item["grain"], item["detail"], item["rate"]

    choice = max(samples, key=balance)
    return dict(samples=samples, suggested=choice["rate"])


def experiment(p0, folder, source, analysis):
    """Une lecture séquentielle. Vérifier les six moyennes contre les pixels du moteur."""
    w, h = analysis["width"], analysis["height"]
    ranked = analysis["ranked"]
    x, y, cw, ch = control(p0, folder.name, ranked)
    yy, xx = np.mgrid[y:y+ch, x:x+cw]
    rows = json.loads((folder/"100-global-mean.json").read_text())["contributions"]
    ranks = {row["index"]: i for i, row in enumerate(ranked)}
    counts = [len(ranked)*rate//100 for rate in RATES]
    assert all(n > 0 and n%2 == 0 for n in counts)
    # Chaque groupe n'ajoute que les rangs absents de l'essai précédent.
    groups = np.zeros((len(counts), 2, ch, cw, 3))
    with source.open("rb") as stream:
        stream.seek(178)
        for i, row in enumerate(rows):
            assert row["index"] == i and row["weight"] == 1 and row["field"] is None
            raw = np.frombuffer(stream.read(w*h), np.uint8).reshape(h, w)
            rgb = cv.cvtColor(raw.astype(np.uint16)*4, cv.COLOR_BayerRGGB2RGB).astype("f")/1020
            rank = ranks[i]
            groups[np.searchsorted(counts, rank+1), rank%2] += warp(rgb, row, xx, yy)
    assert len(rows) == len(ranked)
    samples = []
    for rate, n, sums in zip(RATES, counts, groups.cumsum(axis=0), strict=True):
        expected = np.memmap(folder/f"{rate}-global-mean.f32", "<f4", "r", shape=(3, h, w))
        reference = expected[:, y:y+ch, x:x+cw].transpose(1, 2, 0)
        error = np.max(np.abs(sums.sum(axis=0)/n-reference))
        assert error < 1e-6, (folder, rate, error)
        detail, grain = measure(*(sums/(n//2)))
        samples.append(dict(rate=rate, detail=detail, grain=grain))
    return recommend(samples)
