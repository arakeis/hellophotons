"""Diagnostic indépendant P0.1. Trois extraits RGGB8 et leurs translations de référence."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct
import time

import cv2 as cv
import numpy as np

from reference_translation import write_float

# x, y, largeur, hauteur dans le champ commun. La zone de contrôle est distincte du tri.
CASES = {
    'JUP-01': ('48b090d70b83f3830d574d68f24938cd2236df5658f616fce5d427b62b89501d',
               (229, 198, 140, 84), (374, 202, 62, 64)),
    'SAT-01': ('477797aa5a878bb3a0d9bea1a189dba0e7c9a3bae2fab293f80b39668dd59237',
               (299, 249, 70, 54), (260, 164, 96, 80)),
    'MARS-01': ('59fa436631f71a33da9d3521a36e9bf3a4ea7a591541431ae58487acda4bb5e0',
                (145, 145, 60, 60), (209, 137, 40, 74)),
}


def contrast(frame, box):
    x, y, w, h = box
    grey = cv.cvtColor(frame[y:y+h, x:x+w].astype(np.float32), cv.COLOR_BGR2GRAY)
    smooth = cv.GaussianBlur(grey, (0, 0), 1.5)
    dy, dx = np.gradient(smooth)
    return float(np.sqrt(np.mean(dx*dx + dy*dy)) / smooth.mean())


def run(case, source, ref, out):
    start = time.perf_counter()
    cv.setNumThreads(1)
    digest, region, control = CASES[case]
    with source.open('rb') as stream:
        assert hashlib.file_digest(stream, 'sha256').hexdigest() == digest
        stream.seek(14)
        _, color, _, w, h, depth, count = struct.unpack('<7I', stream.read(28))
    assert (color, depth, count) == (8, 8, 1200)
    x, y, cw, ch = json.loads((ref / 'report.json').read_text())['common_xywh']
    with (ref / 'offsets.csv').open() as f:
        rows = list(csv.DictReader(f))
    assert len(rows) == count
    out.mkdir(exist_ok=True, parents=True)
    scores = []
    with source.open('rb') as stream:
        stream.seek(178)
        for i, row in enumerate(rows):
            assert int(row['index_zero_based']) == i and row['included'] == 'True'
            raw = np.frombuffer(stream.read(w*h), np.uint8).reshape(h, w)
            bgr = cv.cvtColor(raw, cv.COLOR_BayerRGGB2BGR)
            # Mesure avant interpolation, sur la zone suivie au pixel près.
            rx, ry, rw, rh = region
            box = (rx+x+round(float(row['dx'])), ry+y+round(float(row['dy'])), rw, rh)
            scores.append(contrast(bgr, box))
    order = np.argsort(-np.array(scores), kind='stable')
    assert np.isfinite(scores).all()
    with (out / 'rank.csv').open('w', newline='') as f:
        writer = csv.writer(f)
        writer.writerow(['index_zero_based', 'score'])
        writer.writerows((i, scores[i]) for i in order)
    ranked = time.perf_counter()
    sums = np.zeros((2, ch, cw, 3), np.float64)
    stats = {}
    with source.open('rb') as stream:
        for rank, i in enumerate(order, 1):
            stream.seek(178+int(i)*w*h)
            raw = np.frombuffer(stream.read(w*h), np.uint8).reshape(h, w)
            frame = cv.cvtColor(raw, cv.COLOR_BayerRGGB2BGR).astype(np.float32) / 255
            dx, dy = float(rows[i]['dx']), float(rows[i]['dy'])
            transform = np.array([[1., 0, -dx], [0, 1., -dy]])
            aligned = cv.warpAffine(frame, transform, (w, h))[y:y+ch, x:x+cw]
            sums[rank % 2] += aligned
            if rank not in (120, 300, 600, 1200):
                continue
            mean = (sums.sum(axis=0) / rank).astype(np.float32)
            write_float(out / f'top-{rank}.tif', mean)
            halves = sums / (rank // 2)
            ax, ay, aw, ah = control
            diff = (halves[0]-halves[1])[ay:ay+ah, ax:ax+aw]
            stats[rank] = dict(control=contrast(mean, control),
                               split_rms=float(np.sqrt(np.mean(diff**2))),
                               sky_sd=float(mean[24:72, 24:72].mean(axis=2).std()))
    check = cv.imread(str(ref / 'translated.tif'), cv.IMREAD_UNCHANGED)
    assert np.max(np.abs(mean - check)) < 1e-7
    report = dict(case=case, selection_xywh=region, control_xywh=control, results=stats,
                  best_worst_zero_based=[int(order[0]), int(order[-1])],
                  ranking_seconds=ranked-start, stacking_seconds=time.perf_counter()-ranked)
    (out / 'selection.json').write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('case', choices=CASES)
    parser.add_argument('source', type=Path)
    parser.add_argument('reference', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    run(args.case, args.source, args.reference, args.output)
