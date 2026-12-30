"""Télécharge les flats sans poussière de Moana, pour servir de vrais fonds.

Usage : clean.py

Moana Project, Erellaz, CC BY 4.0. Seule la carte réduite est gardée.
"""

from io import BytesIO

import numpy as np

from flats import OUT, STEP, pixels, relief
from remote import RemoteZip

BASE = "https://erellaz.com/wp-content/uploads/"
ARCHIVES = {"2022": "2022/12/Calibration_Masters_G90.zip", "2023": "2023/10/2023-10-01_Calibration.zip"}
TARGET = OUT.parent / "clean.npz"


def main():
    maps = dict(np.load(TARGET)) if TARGET.exists() else {}
    for year, path in ARCHIVES.items():
        archive = RemoteZip(BASE + path)
        for name in archive.names():
            key = f"{year}-{name.split('FILTER-')[-1].split('_')[0]}"
            if "masterFlat" not in name or key in maps:
                continue
            maps[key] = relief(pixels(BytesIO(archive.read(name))), STEP).astype("f4")
            np.savez(TARGET, **maps)
            print(key, maps[key].shape, f"relief {100 * maps[key].std():.3f} %", flush=True)


if __name__ == "__main__":
    main()
