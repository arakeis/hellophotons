"""Compare les déplacements au banc P0 et prépare la revue locale du tri P2."""
import base64
import json
from pathlib import Path

import cv2 as cv
import numpy as np

from measurements import experiment

HERE = Path(__file__).parent
P0 = Path("target/diagnostics/planetary-p0")
P2 = P0.with_name("planetary-p2")


def png(image):
    ok, buf = cv.imencode(".png", image)
    assert ok
    return "data:image/png;base64," + base64.b64encode(buf).decode()


def ranked_previews(path, w, h, ranked, offsets, center, radius):
    """Lecture séquentielle du SER. Un cadrage réel pour chaque rang, sans rééchantillonnage."""
    frames = [None] * len(ranked)
    ranks = {row["index"]: rank for rank, row in enumerate(ranked)}
    with path.open("rb") as stream:
        stream.seek(178)
        for index in range(len(ranked)):
            rank = ranks[index]
            raw = np.frombuffer(stream.read(w*h), np.uint8).reshape(h, w)
            x, y = center + np.rint(offsets[rank] - offsets[0]).astype(int)
            assert radius <= x <= w-radius and radius <= y <= h-radius
            # Dématricer avant de recadrer pour conserver la phase RGGB.
            bgr = cv.cvtColor(raw, cv.COLOR_BayerRGGB2BGR)
            crop = bgr[y-radius:y+radius, x-radius:x+radius]
            ok, buf = cv.imencode(".jpg", crop, [cv.IMWRITE_JPEG_QUALITY, 96])
            assert ok
            frames[rank] = dict(index=index+1, image="data:image/jpeg;base64," + base64.b64encode(buf).decode())
    return frames


def review(case, name, filename, author):
    folder = P2 / case
    analysis = json.loads((folder / "analysis.json").read_text())
    w, h = analysis["width"], analysis["height"]
    ranked = analysis["ranked"]
    assert analysis["anchor"] == 0 and len(ranked) == 1200
    ref = P0 / "corpus" / (case + "-01-reference")
    shifts = np.loadtxt(ref / "offsets.csv", delimiter=",", skiprows=1, usecols=(1, 2))
    offsets = np.array([[r["shift"]["dx"], r["shift"]["dy"]] for r in ranked])
    error = np.linalg.norm(offsets - shifts[[r["index"] for r in ranked]], axis=1)
    print(case, "écart médian, p95, max", np.percentile(error, [50, 95, 100]))
    disk = ranked[0]["disk"]
    x, y = round(disk["x"]), round(disk["y"])
    # Même cadrage pour toutes les piles, centré sur la référence du moteur.
    size = min(165, x, y, w-x, h-y)
    crop = np.s_[y-size:y+size, x-size:x+size]
    radius = {"JUP": 128, "SAT": 136, "MARS": 84}[case]
    frames = ranked_previews(P0 / filename, w, h, ranked, offsets, (x, y), radius)
    stacks = {}
    for path in sorted(folder.glob("*.f32")):
        meta = json.loads(path.with_suffix(".json").read_text())
        data = np.fromfile(path, "<f4").reshape(3, h, w)[::-1].transpose(1, 2, 0)
        assert np.isfinite(data).all() and data.min() >= 0 and data.max() <= 1
        assert meta["reference"] == ranked[0]["index"]
        used = meta["contributions"]
        percent = meta["options"]["selection"]["percent"]
        assert [c["index"] for c in used] == sorted(r["index"] for r in ranked[:12*percent])
        assert all(0 < c["weight"] <= 1 for c in used)
        stacks[path.stem] = dict(image=png(np.rint(data[crop]*255).astype(np.uint8)),
                                 count=len(used), coverage=round(100*meta["fullCoverage"]/(w*h), 1),
                                 fallback=meta["fallback"], seconds=round(meta["seconds"], 2))
    trial = experiment(P0, folder, P0/filename, analysis)
    print(case, "taux, netteté relative, réduction du grain", [
        (r["rate"], round(r["sharpness"], 2), round(r["reduction"], 2)) for r in trial["samples"]
    ], "suggestion", trial["suggested"], flush=True)
    return dict(trial=trial, name=name, author=author, frames=frames, stacks=stacks, scores=[r["score"] for r in ranked],
                rejected=len(analysis["rejected"]), reference=ranked[0]["index"]+1)


if __name__ == "__main__":
    cv.setNumThreads(1)
    cases = [review("JUP", "Jupiter", "jupiter-robin-1200.ser", "Robin Glover"),
             review("SAT", "Saturne", "corpus/saturn-borodog-1200.ser", "Borodog"),
             review("MARS", "Mars", "corpus/mars-borodog-1200.ser", "Borodog")]
    styles = (HERE.parent / "planetary-p0/parcours.html").read_text().split("<style>")[1].split("</style>")[0]
    page = (HERE / "review.html").read_text().replace("/*STYLE*/", styles).replace("/*DATA*/[]", json.dumps(cases))
    (P2 / "review.html").write_text(page)
