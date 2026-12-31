"""Comparer les pixels produits par le test Rust aux repères HST indépendants."""
from base64 import b64encode
import io
import json
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage

here = Path(__file__).resolve().parent
folder = here.parents[1] / "target/diagnostics/planetary-p4/reference"
pictures = {}
y, x = np.mgrid[-160:160, -160:160]


def read(name, ext="bin"):
    data = np.fromfile(folder / f"{name}.{ext}", "<f4").reshape(-1, 320, 320)
    rgb = np.nan_to_num(data).clip(0, 1).transpose(1, 2, 0).squeeze()
    buf = io.BytesIO()
    Image.fromarray((rgb * 255).astype("uint8")).save(buf, "PNG")
    if not name.endswith(("-start", "-end")):
        pictures[name + ext] = "data:image/png;base64," + b64encode(buf.getvalue()).decode()
    return data


def axis(view):
    rings = (view > .1) & (np.hypot(x, y) > 68)
    u, v = x[rings], y[rings]
    assert len(u) > 3000
    return np.degrees(np.arctan2(2*np.mean(u*v), np.mean(u*u-v*v))) / 2


def detail(view):
    a = np.nan_to_num(view)
    return a - ndimage.gaussian_filter(a, 3)


def shift(red, channel):
    a, b = detail(red), detail(channel)
    return max((np.corrcoef(a[104:216, 104:216].ravel(), b[104+j:216+j, 104+i:216+i].ravel())[0, 1], i, j)
               for i in range(-14, 15) for j in range(-2, 3))[1:]


before = axis(read("saturn", "raw")[0])
after = axis(read("saturn")[0])
assert abs(before - float((folder / "saturn.angle").read_text())) < .1 and abs(after) < .1
print("Saturne, axe des anneaux", before, after)
raw, corrected = read("field-rgb"), read("globe-rgb")
offsets = [[shift(view[0], channel) for channel in view[1:]] for view in (raw, corrected)]
print("Décalages V et B relativement à R", offsets)
assert all(abs(i) >= 4 for i, j in offsets[0])
assert all(max(abs(i), abs(j)) <= 1 for i, j in offsets[1])
a, b, c = raw[0], read("field-end")[0], read("globe-end")[0]
radius = np.hypot(x, y * 71492/66854) / 148
for low, high in [(0, .6), (.6, .9), (.9, .98)]:
    ok = (radius > low) & (radius < high) & ndimage.binary_erosion(np.isfinite(c), iterations=5)
    assert ok.sum() > 6000
    corr = [np.corrcoef(detail(a)[ok], detail(v)[ok])[0, 1] for v in (b, c)]
    print("Rayon", low, high, "pixels", ok.sum(), "corrélations", *corr)
    if high <= .9:
        assert corr[1] > .8 and corr[1] > corr[0] + .5
    else:
        assert corr[1] < corr[0]  # Ne pas masquer la limite constatée au limbe.
for mode in ("field", "globe"):
    mean = read(mode + "-mean")[0]
    end = read(mode + "-end")[0]
    first = read(mode + "-start")[0]
    measured = np.isfinite(mean)
    assert np.array_equal(measured, np.isfinite(first) & np.isfinite(end))
    np.testing.assert_allclose(mean[measured], ((first + end)/2)[measured], atol=1e-6)
template = (here / "projection.html").read_text()
(folder.parent / "projection.html").write_text(template.replace("/*DATA*/{}", json.dumps(pictures)))
