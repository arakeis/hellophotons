"""Evaluate independent half-stacks. No sharpening enters the measurements.

Run with NumPy and OpenCV. Comparisons use the same coordinates, masks,
normalization and display mapping, fixed from the current global stack.
"""
import argparse
import base64
import json
from pathlib import Path

import cv2 as cv
import numpy as np
from geometry import zones, groups

MODES = ("global", "align", "quality", "both")
LABELS = {"global": "Global", "align": "Alignement local", "quality": "Sélection locale", "both": "Sélection + alignement locaux"}


def load(folder, name, a):
    w, h = a["width"], a["height"]
    channels = 1 if a["format"].startswith("mono") else 3
    rgb = np.fromfile(folder / (name + ".f32"), "<f4").reshape(channels, h, w).transpose(1, 2, 0)
    return np.repeat(rgb, 3, 2) if channels == 1 else rgb


def grey(rgb):
    return cv.cvtColor(rgb.astype("f"), cv.COLOR_RGB2GRAY).astype(float)


def blur(a, sigma):
    return cv.GaussianBlur(a, (0, 0), sigma)


def scores(a, b, mask):
    """Cross-power measures reproducible structure, not single-stack sharpness.

    The high-pass difference of half-stacks estimates instability (noise AND
    selection/registration differences), expressed for their mean stack.
    """
    a, b = grey(a), grey(b)
    assert np.isfinite(a[mask]).all() and np.isfinite(b[mask]).all()
    light = ((a + b) / 2)[mask].mean()
    result = {}
    for label, small, large in (("fine", 0.6, 1.4), ("medium", 1.4, 3.0), ("broad", 3.0, 6.0)):
        ah = blur(a, small) - blur(a, large)
        bh = blur(b, small) - blur(b, large)
        cross = float(np.mean(ah[mask] * bh[mask]))
        energy = float(np.sqrt(np.mean(ah[mask] ** 2) * np.mean(bh[mask] ** 2)))
        result[label] = {"detail": float(np.sqrt(max(0, cross)) / light),
                         "correlation": cross / energy if energy else 0.0,
                         "instability": float(np.sqrt(np.mean(((ah - bh)[mask] / 2) ** 2)) / light)}
    residual = (a - b) / 2
    result["grain"] = float(np.sqrt(np.mean((residual - blur(residual, 1.5))[mask] ** 2)) / light)
    result["mean"] = float(light)
    return result


def png(rgb):
    ok, buf = cv.imencode(".png", rgb[..., ::-1])
    assert ok
    return "data:image/png;base64," + base64.b64encode(buf).decode()


def display(rgb, scale, sharpen=False):
    # One fixed, linear display exposure for every image of this capture.
    data = np.nan_to_num(rgb) * scale
    if sharpen:
        data = data + 1.5 * (data - blur(data, 1.0))
    return np.rint(np.clip(data, 0, 1) * 255).astype("uint8")


def measure_case(folder, p0, case):
    a = json.loads((folder / "analysis.json").read_text())
    base = load(folder, "current-global", a)
    origin = a["ranked"][0]
    disk = origin["disk"]
    h, w = base.shape[:2]
    yy, xx = np.mgrid[:h, :w]
    radial = np.hypot(xx - disk["x"], yy - disk["y"])
    lum = grey(base)
    lit = cv.erode((lum > np.nanmax(lum) * 0.12).astype("uint8"), np.ones((13, 13), "uint8")) > 0
    # Fixed mask includes the rings when they have usable signal; excludes limb.
    regions = {"surface": lit & (radial < disk["radius"] * 0.8), "objet": lit}
    if case != "SYNTH":
        ctrl = json.loads((p0 / "bench" / case / "selection.json").read_text())["control_xywh"]
        left, top, *_ = json.loads((p0 / "corpus" / (case + "-01-reference") / "report.json").read_text())["common_xywh"]
        x, y, cw, ch = ctrl
        x += left + round(origin["shift"]["dx"])
        y += top + round(origin["shift"]["dy"])
        control = (xx >= x) & (xx < x + cw) & (yy >= y) & (yy < y + ch)
        regions["contrôle P0"] = control
    report = {"case": case, "width": w, "height": h, "reference": origin["index"], "regions": {}, "checks": {}}
    experimental_global = load(folder, "all-global", a)
    common = np.isfinite(base) & np.isfinite(experimental_global)
    delta = float(np.max(np.abs(base[common] - experimental_global[common])))
    assert delta == 0, (case, "global baseline differs", delta)
    report["checks"]["global_engine_max_error"] = delta
    halves = [json.loads((folder / f"{name}.json").read_text())["report"] for name in ("even", "odd")]
    assert set(halves[0]["indices"]).isdisjoint(halves[1]["indices"])
    assert set(halves[0]["reference_indices"]).isdisjoint(halves[1]["reference_indices"])
    for half in halves:
        assert all(len(indices) == half["selected_per_node"] for indices in half["local_selected"])
        assert all(set(indices) <= set(half["indices"]) for indices in half["local_selected"])
    report["checks"].update(disjoint_candidates=True, disjoint_reference_pixels=True, equal_node_counts=True)
    modes = {mode: (load(folder, "even-" + mode, a), load(folder, "odd-" + mode, a)) for mode in MODES}
    for name, mask in regions.items():
        assert mask.sum() >= 32, (case, name, int(mask.sum()))
        report["regions"][name] = {"pixels": int(mask.sum()), "modes": {mode: scores(*pair, mask) for mode, pair in modes.items()}}
    meta = json.loads((folder / "all.json").read_text())
    report["run"] = {key: meta["report"][key] for key in ("settings", "candidates", "selected_per_node", "fallback_fraction", "changed_fraction")}
    report["run"]["seconds_four_modes"] = meta["seconds"]
    report["run"]["active_nodes"] = sum(meta["report"]["active_nodes"])
    report["run"]["layers"] = groups(meta["report"])
    report["run"]["automatic"] = meta["report"].get("automatic")
    report["run"]["reference_ms"] = meta["report"].get("reference_ms")
    half_size = min(int(disk["previewHalf"]) + 20, int(disk["x"]), int(disk["y"]), w - int(disk["x"]), h - int(disk["y"]))
    x, y = round(disk["x"]), round(disk["y"])
    crop = np.s_[y-half_size:y+half_size, x-half_size:x+half_size]
    scale = 0.9 / np.nanpercentile(base[crop], 99.5)
    views = []
    for name, rgb in [("Moteur actuel · global", base), ("Moteur actuel · local", load(folder, "current-local", a))] + [(LABELS[m], load(folder, "all-" + m, a)) for m in MODES[1:]]:
        view = display(rgb[crop], scale)
        sharpened = display(rgb[crop], scale, True)
        outname = name.replace(" · ", "-").replace(" ", "_")
        cv.imwrite(str(folder / (outname + ".png")), view[..., ::-1])
        # Linear 16-bit crop, no display exposure or sharpening baked in.
        cv.imwrite(str(folder / (outname + "-linear.tiff")), np.rint(np.clip(np.nan_to_num(rgb[crop]), 0, 1) * 65535).astype("uint16")[..., ::-1])
        detail_mask = regions.get("contrôle P0", regions["surface"])
        py, px = np.nonzero(detail_mask)
        detail_crop = np.s_[py.min():py.max()+1, px.min():px.max()+1]
        views.append({"label": name, "raw": png(view), "sharp": png(sharpened),
                      "detail": png(display(rgb[detail_crop], scale)), "detailSharp": png(display(rgb[detail_crop], scale, True))})
    overlay = np.ascontiguousarray(display(base, scale))
    sizes = [g["size"] for g in report["run"]["layers"]]
    for z in zones(meta["report"]):
        color = [(90, 225, 160), (205, 145, 245), (125, 185, 255), (240, 190, 140)][sizes.index(z["size"]) % 4]
        cx, cy, rad = z["x"], z["y"], z["size"]//2
        cv.rectangle(overlay, (cx-rad,cy-rad), (cx+rad,cy+rad), color, 1)
    cv.imwrite(str(folder / "zones.png"),overlay[crop][..., ::-1])
    (folder / "views.json").write_text(json.dumps({"images": views, "zones": png(overlay[crop])}))
    if case == "SYNTH":
        truth = np.load(folder.parent / "synthetic-truth.npy")
        for mode in MODES:
            rgb = load(folder, "all-" + mode, a)
            # Generated truth is in the source coordinate system; source has no motion.
            mask = regions["surface"]
            report.setdefault("truth", {})[mode] = float(np.sqrt(np.mean((grey(rgb)[mask] - truth[mask]) ** 2)))
    (folder / "metrics.json").write_text(json.dumps(report, indent=2, allow_nan=False))
    return report, views


def render_page(reports, panels):
    sections = []
    for report, views in zip(reports, panels):
        scores_ = report["regions"]["surface"]["modes"]
        baseline = scores_["global"]
        rows = []
        for mode in MODES:
            row = scores_[mode]
            detail = 100 * (row["fine"]["detail"] / baseline["fine"]["detail"] - 1)
            grain = 100 * (row["grain"] / baseline["grain"] - 1)
            bar = f'<div class="track"><i style="width:{min(abs(detail)*12,95)}%;background:var({"--success" if detail>0 else "--warning"})"></i></div>'
            rows.append(f'<tr><td>{LABELS[mode]}</td><td>{detail:+.2f} %{bar}</td><td>{grain:+.2f} %</td><td>{row["fine"]["correlation"]:.3f}</td></tr>')
        images = ''.join(f'<figure><img src="{v["raw"]}" data-raw="{v["raw"]}" data-sharp="{v["sharp"]}" alt="{report["case"]} — {v["label"]}"><figcaption>{v["label"]}</figcaption></figure>' for v in views)
        sections.append(f'<section><h2>{report["case"]} · {report["run"]["selected_per_node"]} images par zone</h2><table><thead><tr><th>Méthode</th><th>Détail fin reproductible</th><th>Résidu entre demi-piles</th><th>Corrélation fine</th></tr></thead><tbody>{"".join(rows)}</tbody></table><div class="images">{images}</div></section>')
    return '''<!doctype html><html lang="fr"><meta charset="utf-8"><style>
    :root{font-family:var(--font-sans,system-ui);color:var(--foreground,#ddd);--success:#63b998;--warning:#d2a062;--border:#53545b}body{margin:0}h2{font-size:17px;margin:20px 0 10px}p,label{font-size:13px;line-height:1.5}button{font:inherit;padding:5px 12px}table{width:100%;border-collapse:collapse;font-size:12px}td,th{text-align:left;padding:7px;border-bottom:1px solid var(--border)}.track{width:85px;height:3px;margin-top:3px}.track i{display:block;height:3px}.images{display:flex;gap:12px;overflow-x:auto;margin-top:12px}figure{margin:0;flex:0 0 210px}img{width:210px;height:210px;object-fit:contain;image-rendering:pixelated;background:#080808}figcaption{font-size:12px;margin-top:4px}section{margin-bottom:20px}a{color:inherit}
    </style><body><p>25 % des images par zone, sauf indication contraire. Mesures sur deux demi-piles disjointes, sans accentuation. Les barres indiquent l’écart de détail fin au global. Un résidu plus élevé signifie davantage de bruit ou d’instabilité. Le contraste seul ne prouve pas un détail réel.</p><label><input id="sharp" type="checkbox"> Accentuation de lecture identique pour toutes les images (mesures inchangées)</label>''' + ''.join(sections) + '''<script>document.getElementById('sharp').onchange=e=>document.querySelectorAll('img').forEach(i=>i.src=e.target.checked?i.dataset.sharp:i.dataset.raw)</script></body></html>'''


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("p0", type=Path)
    parser.add_argument("--cases", nargs="+", default=["JUP", "SAT", "MARS"])
    args = parser.parse_args()
    cv.setNumThreads(1)
    results = [measure_case(args.root / case, args.p0, case) for case in args.cases]
    reports, panels = zip(*results)
    (args.root / "metrics.json").write_text(json.dumps(reports, indent=2, allow_nan=False))
    (args.root / "comparison.html").write_text(render_page(reports, panels))
    for report in reports:
        base = report["regions"]["surface"]["modes"]["global"]
        for mode in MODES:
            row = report["regions"]["surface"]["modes"][mode]
            print(report["case"], mode, "detail fine", round(100*(row["fine"]["detail"]/base["fine"]["detail"]-1),3), "grain", round(100*(row["grain"]/base["grain"]-1),3), flush=True)
