"""Recompose indépendamment la région de contrôle P0 dans le repère P2."""
import json
import cv2 as cv
import numpy as np
from review import P0, P2
from measurements import control, warp


def check(case, source):
    folder = P2 / case
    analysis = json.loads((folder/"analysis.json").read_text())
    w, h = analysis["width"], analysis["height"]
    ranked = analysis["ranked"]
    x, y, cw, ch = control(P0, case, ranked)
    yy, xx = np.mgrid[y:y+ch, x:x+cw]
    halves = {m["index"]: i % 2 for i, m in enumerate(ranked[:300])}
    versions = sorted(folder.glob("25-*.json"))
    indices = [json.loads(p.read_text())["contributions"] for p in versions]
    sums = np.zeros((len(versions), 2, ch, cw, 3))
    weights = np.zeros((len(versions), 2))
    with (P0/source).open("rb") as stream:
        for rows in zip(*indices, strict=True):
            i = rows[0]["index"]
            stream.seek(178+i*w*h)
            raw = np.frombuffer(stream.read(w*h), np.uint8).reshape(h, w)
            # Quatre niveaux par unité pour garder les moyennes Bayer exactes.
            rgb = cv.cvtColor(raw.astype(np.uint16)*4, cv.COLOR_BayerRGGB2RGB).astype("f")/1020
            for k, row in enumerate(rows):
                assert row["index"] == i
                sums[k, halves[i]] += warp(rgb, row, xx, yy)*row["weight"]
                weights[k, halves[i]] += row["weight"]
    for k, path in enumerate(versions):
        expected = np.fromfile(path.with_suffix(".f32"), "<f4").reshape(3, h, w).transpose(1, 2, 0)
        mean = sums[k].sum(axis=0)/weights[k].sum()
        delta = np.abs(mean-expected[y:y+ch, x:x+cw]).max()
        a, b = sums[k]/weights[k, :, None, None, None]
        grey = cv.cvtColor(mean.astype("f"), cv.COLOR_RGB2GRAY)
        dy, dx = np.gradient(cv.GaussianBlur(grey, (0, 0), 1.5))
        contrast = np.sqrt(np.mean(dx*dx+dy*dy))/grey.mean()
        print(case, path.stem, f"écart max {delta:.3g}, RMS moitiés {np.sqrt(np.mean((a-b)**2)):.6f}, contraste {contrast:.6f}", flush=True)
        assert delta < 1e-6


if __name__ == "__main__":
    cv.setNumThreads(1)
    check("JUP", "jupiter-robin-1200.ser")
    check("SAT", "corpus/saturn-borodog-1200.ser")
    check("MARS", "corpus/mars-borodog-1200.ser")
