"""Comparer trois empilements sans accentuation sur les mêmes régions de contrôle."""
import hashlib
import json
from pathlib import Path
import sys

import cv2 as cv
import numpy as np

from selection import CASES, contrast


def compare(root, case):
    name = case.split('-')[0]
    out = root / 'bench' / name
    reference = root / 'corpus' / (case + '-reference')
    control = CASES[case][2]
    base = cv.imread(str(reference / 'translated.tif'), -1)
    raw = cv.imread(str(reference / 'unaligned.tif'), -1)
    pss, = (root / 'pss').glob(name + '_pss_f1200_ap*.png')
    image = cv.imread(str(pss), -1)
    assert image.dtype == np.uint16
    image = image.astype(np.float32) / 65535
    h, w = base.shape[:2]
    assert image.shape[0] >= h and image.shape[1] >= w
    quality, matrix = cv.findTransformECC(
        cv.cvtColor(base, cv.COLOR_BGR2GRAY), cv.cvtColor(image[:h, :w], cv.COLOR_BGR2GRAY),
        np.eye(2, 3, dtype=np.float32), cv.MOTION_TRANSLATION,
        (cv.TERM_CRITERIA_EPS | cv.TERM_CRITERIA_COUNT, 100, 1e-7))
    dx, dy = matrix[:, 2]
    assert quality > .98 and max(abs(dx), abs(dy)) < 20
    # Déplacer la fenêtre de mesure au pixel le plus proche. Seule la copie d'affichage est interpolée.
    x, y, rw, rh = control
    moved = (x + round(dx), y + round(dy), rw, rh)
    scores = dict(unaligned=contrast(raw, control), translated=contrast(base, control),
                  local=contrast(image, moved))
    result = dict(case=case, pss=pss.name, sha256=hashlib.sha256(pss.read_bytes()).hexdigest(),
                  dx=float(dx), dy=float(dy), correlation=quality, scores=scores)
    (out / 'comparison.json').write_text(json.dumps(result, indent=2)+'\n')
    display = cv.warpAffine(image, matrix, (w, h), flags=cv.INTER_LINEAR | cv.WARP_INVERSE_MAP)
    assert cv.imwrite(str(out / 'local-view.png'), np.rint(display * 65535).astype(np.uint16))
    print(result)


if __name__ == '__main__':
    for identifier in CASES:
        compare(Path(sys.argv[1]), identifier)
