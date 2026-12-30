"""Exporte un réseau pour l'application, et de quoi vérifier le portage Rust.

Usage : export.py RÉSEAU [--check EMPILEMENT ...]

Écrit crates/hp-dust-detect/data/lost-v5.bin : poids f32 petit-boutistes, dans l'ordre
des couches. La normalisation, fixe hors entraînement, est fondue dans chaque convolution.
--check compare ensuite les vues et les cartes calculées par Rust
(`cargo build --release -p hp-dust-detect --example lost`).
"""

import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from astropy.io import fits

from bank import views
from flats import OUT
from judge import load
from paste import prepare
from prepare import ROOT, reduce
from sky import look, zones
from whole import BUILT, covered

TARGET = ROOT / "crates/hp-dust-detect/data/lost-v5.bin"


def folded(block):
    """Deux convolutions sans normalisation séparée : noyaux, puis biais."""
    for conv, norm in ((block[0], block[1]), (block[3], block[4])):
        gain = norm.weight / (norm.running_var + norm.eps).sqrt()
        yield conv.weight * gain[:, None, None, None]
        yield norm.bias - norm.running_mean * gain


def export(name):
    network = load(name)
    parts = [p for block in (*network.down, *network.up) for p in folded(block)]
    parts += [network.last.weight, network.last.bias]
    TARGET.write_bytes(b"".join(p.detach().numpy().astype("<f4").tobytes() for p in parts))
    print(TARGET.name, TARGET.stat().st_size, "octets")


def check(name, stack):
    image = fits.getdata(OUT.parent / f"{stack}.fits").astype("<f4")
    light = reduce(image)
    light = light[:, *covered(light)]
    # Comme dans l'application, un trou isolé prend le niveau médian.
    holes = ~(np.isfinite(light) & (light > 0)).all(0)
    z = np.log(np.where(holes, 1, light))
    z[:, holes] = np.median(z[:, ~holes], 1, keepdims=True)
    seen = views(prepare(z))
    expected = np.stack([*seen, *look(load(name), seen)])
    with tempfile.TemporaryDirectory() as out:
        pixels, request = Path(out) / "pixels.bin", Path(out) / "request.json"
        image.tofile(pixels)
        request.write_text(json.dumps(dict(pixels=str(pixels), width=image.shape[2], height=image.shape[1], out=out)))
        done = subprocess.run([BUILT / "lost", request], check=True, capture_output=True).stdout
        found = np.fromfile(Path(out) / "maps.bin", "<f4").reshape(expected.shape)
    gaps = [float(np.abs(a - b).max()) for a, b in zip(found, expected)]
    same = [np.array_equal(a > 0.5, b > 0.5) for a, b in zip(found[3:], expected[3:])]
    counts = [len(zones(m[3], 0.95)) for m in (found, expected)]
    print(stack, "écarts max gris, mélange, perte, ombre, halo", [f"{g:.1e}" for g in gaps], "mêmes taches", same, "zones", counts, json.loads(done))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("--check", nargs="*", default=[])
    args = parser.parse_args()
    if args.check:
        for stack in args.check:
            check(args.name, stack)
    else:
        export(args.name)


if __name__ == "__main__":
    main()
