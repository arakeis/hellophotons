"""Construit la maquette locale hors Git à partir des mesures terminées."""
import base64
import csv
from datetime import datetime, timedelta
import json
from pathlib import Path
import struct

import cv2 as cv
import numpy as np

ROOT = Path('target/diagnostics/planetary-p0')
FILES = [
    ('JUP', 'Jupiter', 'Robin Glover', 'AA26CTEC', 'jupiter-robin-1200.ser'),
    ('SAT', 'Saturne', 'Borodog', 'ASI183MC', 'corpus/saturn-borodog-1200.ser'),
    ('MARS', 'Mars', 'Borodog', 'ASI678MC', 'corpus/mars-borodog-1200.ser'),
    ('MOON', 'Lune · 16 bits', 'PlanetarySystemStacker', 'ASI174MM-Cool', 'corpus/ser-tests/16bit_mono.ser'),
    ('EDGE', 'Mars · fichier tronqué', 'Borodog · extrait de test', 'ASI678MC', 'corpus/EDGE-01/partial-frame.ser')
]


def display(image):
    if image.dtype == np.uint16:
        image = np.rint(image / 257).astype(np.uint8)
    elif image.dtype == np.float32:
        image = np.rint(np.clip(image, 0, 1) * 255).astype(np.uint8)
    ok, encoded = cv.imencode('.jpg', image, [cv.IMWRITE_JPEG_QUALITY, 93])
    assert ok
    return 'data:image/jpeg;base64,' + base64.b64encode(encoded).decode()


def source(key, name, author, camera, filename):
    path = ROOT / filename
    bench = ROOT / 'bench' / key
    with path.open('rb') as f:
        _, color, _, w, h, depth, declared = struct.unpack_from('<7I', f.read(178), 14)
        size = w * h * (depth // 8)
        count = min(declared, (path.stat().st_size - 178) // size)
        times = [None] * count
        if path.stat().st_size == 178 + count * (size + 8):
            f.seek(178 + count * size)
            times = [(datetime(1, 1, 1) + timedelta(microseconds=t // 10))
                     for t in struct.unpack(f'<{count}Q', f.read(8 * count))]

        def sample(i):
            f.seek(178 + size * i)
            frame = np.frombuffer(f.read(size), '<u2' if depth == 16 else 'u1').reshape(h, w)
            if color == 8:
                frame = cv.cvtColor(frame, cv.COLOR_BayerRGGB2BGR)
            return dict(n=i+1, img=display(frame), utc=times[i].strftime('%H:%M:%S,%f')[:12] if times[i] else None)

        result = dict(name=name, file=path.name, author=author, camera=camera, count=count,
                      declared=declared, shape=f'{w} × {h}', date=times[0].strftime('%d/%m/%Y') if times[0] else None,
                      fmt='Mono 16 bits' if color == 0 else 'RGGB 8 bits',
                      samples=[sample(i) for i in [0, count//4-1, count//2-1, 3*count//4-1, count-1]]
                      if count > 10 else [sample(i) for i in (0, 1, 3, 5, 6)])
        if key in ('JUP', 'SAT', 'MARS'):
            ref = ROOT / 'corpus' / (key + '-01-reference')
            with (bench / 'rank.csv').open() as ranks:
                rows = list(csv.DictReader(ranks))
            assert len(rows) == count
            result['witness'] = [sample(int(rows[i]['index_zero_based'])) for i in (0, -1)]
            result['ranks'] = [round(float(r['score']), 8) for r in rows]
            result['stacks'] = {n: display(cv.imread(str(bench / f'top-{n}.tif'), -1))
                                for n in (120, 300, 600, 1200)}
            result['before'] = display(cv.imread(str(ref / 'unaligned.tif'), -1))
            result['local'] = display(cv.imread(str(bench / 'local-view.png'), -1))
            result['area'] = ' × '.join(map(str, json.loads((ref / 'report.json').read_text())['common_xywh'][2:]))
    return result


if __name__ == '__main__':
    data = [source(*args) for args in FILES]
    page = Path(__file__).with_name('parcours.html').read_text()
    out = Path('mockups/planetary-p0-parcours.html')
    out.parent.mkdir(exist_ok=True)
    out.write_text(page.replace('/*SER_DATA*/[]', json.dumps(data, ensure_ascii=False)))
    print(out, out.stat().st_size)
