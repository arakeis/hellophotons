#!/usr/bin/env python3
"""P0 reference for RGGB8 clips: matched unaligned/translated means using OpenCV."""
import argparse
import csv
import json
import math
import struct
from pathlib import Path

import cv2 as cv
import numpy as np

MARGIN = 32
MIN_CORRELATION = 0.65


def filtered(bgr):
    mono = cv.cvtColor(bgr, cv.COLOR_BGR2GRAY)
    return cv.GaussianBlur(mono, (0, 0), 2)


def peak_offset(low, mid, high):
    curve = low - 2 * mid + high
    return float(np.clip((low - high) / (2 * curve), -0.5, 0.5)) if curve < -1e-8 else 0.0


def shift(image, template):
    scores = cv.matchTemplate(image, template, cv.TM_CCOEFF_NORMED)
    _, value, _, (x, y) = cv.minMaxLoc(scores)
    if not (0 < x < scores.shape[1] - 1 and 0 < y < scores.shape[0] - 1):
        return x - MARGIN, y - MARGIN, value, False
    dx = x - MARGIN + peak_offset(scores[y, x-1], scores[y, x], scores[y, x+1])
    dy = y - MARGIN + peak_offset(scores[y-1, x], scores[y, x], scores[y+1, x])
    return dx, dy, value, value >= MIN_CORRELATION


def write_float(path, data):
    data = data.astype(np.float32)
    if not cv.imwrite(str(path), data, [cv.IMWRITE_TIFF_COMPRESSION, 1]):
        raise OSError(f'Unable to write {path}')
    if not np.array_equal(data, cv.imread(str(path), cv.IMREAD_UNCHANGED)):
        raise ValueError(f'TIFF is not lossless: {path}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    cv.setNumThreads(1)
    # Known orientation and channel values, independent of any capture metadata.
    raw_test = np.tile(np.array([[120, 80], [80, 40]], dtype=np.uint8), (8, 8))
    assert tuple(cv.cvtColor(raw_test, cv.COLOR_BayerRGGB2BGR)[8, 8]) == (40, 80, 120)
    _, source_test, _ = cv.split(np.random.default_rng(42).integers(0, 255, (100, 100, 3), dtype=np.uint8))
    shifted_test = cv.warpAffine(source_test, np.array([[1, 0, 7], [0, 1, -3]], dtype=float), (100, 100))
    dx_test, dy_test, _, ok_test = shift(shifted_test, source_test[MARGIN:-MARGIN, MARGIN:-MARGIN].copy())
    assert ok_test and abs(dx_test - 7) < 0.05 and abs(dy_test + 3) < 0.05
    rows = []
    with args.source.open('rb') as stream:
        header = stream.read(178)
        assert header[:14] == b'LUCAM-RECORDER'
        _, color, _, width, height, bits, count = struct.unpack_from('<7I', header, 14)
        assert (color, bits) == (8, 8) and min(width, height) >= 128 and count > 0
        assert args.source.stat().st_size == 178 + count * (width * height + 8)
        # Central patch and ±32 px search, shared by all three comparisons.
        region_width, region_height = min(width, 384), min(height, 384)
        rx, ry = (width-region_width)//2, (height-region_height)//2
        region = np.s_[ry:ry+region_height, rx:rx+region_width]
        baseline = np.zeros((height, width, 3), dtype=np.float64)
        aligned = np.zeros_like(baseline)
        for index in range(count):
            mosaic = np.frombuffer(stream.read(width * height), np.uint8).reshape(height, width)
            bgr = cv.cvtColor(mosaic, cv.COLOR_BayerRGGB2BGR)
            if index == 0:
                template = filtered(bgr)[region][MARGIN:-MARGIN, MARGIN:-MARGIN].copy()
                cv.imwrite(str(args.output / 'first-frame.png'), bgr)
            dx, dy, score, keep = shift(filtered(bgr)[region], template)
            rows.append((index, dx, dy, score, keep))
            if not keep:
                continue
            frame = bgr.astype(np.float32) / 255.0
            transform = np.array([[1, 0, -dx], [0, 1, -dy]], dtype=np.float64)
            baseline += frame
            aligned += cv.warpAffine(frame, transform, (width, height), flags=cv.INTER_LINEAR)
        timestamps = struct.unpack(f'<{count}Q', stream.read(8 * count))
        assert all(a < b for a, b in zip(timestamps, timestamps[1:]))
    kept = [row for row in rows if row[-1]]
    if not kept:
        raise ValueError('No valid offsets')
    _, dx, dy, scores, _ = np.array(kept).T
    left, top = math.ceil(max(0, -dx.min())), math.ceil(max(0, -dy.min()))
    right, bottom = width-math.ceil(max(0, dx.max())), height-math.ceil(max(0, dy.max()))
    common = np.s_[top:bottom, left:right]
    for name, result in [('unaligned', baseline), ('translated', aligned)]:
        output = result[common] / len(kept)
        write_float(args.output / f'{name}.tif', output)
        cv.imwrite(str(args.output / f'{name}.png'), np.rint(output * 65535).astype(np.uint16))
    with (args.output / 'offsets.csv').open('w', newline='') as f:
        writer = csv.writer(f)
        writer.writerow(['index_zero_based', 'dx', 'dy', 'correlation', 'included'])
        writer.writerows(rows)
    report = {
        'opencv': cv.__version__, 'numpy': np.__version__, 'source': args.source.name,
        'input_images': count, 'used_for_both': len(kept), 'common_xywh': [left, top, right-left, bottom-top],
        'reference_index': 0, 'minimum_correlation': MIN_CORRELATION, 'search_radius_px': MARGIN,
        'dx_min_max_px': [float(dx.min()), float(dx.max())],
        'dy_min_max_px': [float(dy.min()), float(dy.max())],
        'median_correlation': float(np.median(scores)),
    }
    (args.output / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
