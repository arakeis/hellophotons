"""Contrôle HST GO-17495. Dépendances locales : numpy scipy astropy pillow."""
import json
from pathlib import Path
import subprocess
from astropy.io import fits
from astropy.time import Time
import numpy as np
from scipy import ndimage, optimize

folder = Path(__file__).resolve().parents[2] / "target/diagnostics/planetary-p4/reference"
folder.mkdir(parents=True, exist_ok=True)
ids = ["if9i04k" + c + "q" for c in "bcdj"]


def fetch(path, url, *args):
    if not path.exists():
        tmp = path.with_suffix(".part")
        subprocess.run(["curl", "-fsSL", "--retry", "2", "-o", tmp, url, *args], check=True)
        tmp.replace(path)


def prepare():
    times, paths = [], []
    for name in ids:
        path = folder / (name + ".fits")
        fetch(path, "https://mast.stsci.edu/api/v0.1/Download/file?uri=mast:HST/product/" + name + "_drz.fits")
        h = fits.getheader(path)
        assert h["PROPOSID"] == 17495 and h["TARGNAME"] == "JUPITER"
        times.append(Time((h["EXPSTART"] + h["EXPEND"]) / 2, format="mjd", scale="utc"))
        paths.append(path)
    lines = horizons(times, 599, 'horizons.txt')
    shots = []
    for i, (path, line, time) in enumerate(zip(paths, lines, times, strict=True)):
        stamp, _, _, diameter, west, lat, pole, *_ = line.split(",")
        assert abs((Time(stamp.strip().replace("Dec", "12")) - time).sec) < 0.002
        with fits.open(path) as hdus:
            hdr = hdus[1].header
            img = hdus[1].data[::-1].astype(float)
            band = hdus[0].header["FILTER"]
        scale = np.hypot(hdr["CD1_1"], hdr["CD2_1"]) * 3600
        radius = float(diameter) / (2 * scale)
        angle = (hdr["ORIENTAT"] - float(pole) + 180) % 360 - 180
        # Ajuster le centre au limbe, indépendamment des déplacements internes.
        img /= np.nanpercentile(img, 99.5)
        disk = ndimage.binary_opening(img > .12, iterations=4)
        y, x = np.where(disk ^ ndimage.binary_erosion(disk))
        c, s = np.cos(np.radians(angle)), np.sin(np.radians(angle))
        def residual(center):
            u, v = x - center[0], y - center[1]
            return np.hypot(u*c + v*s, (v*c - u*s) * 71492/66854) - radius
        cx, cy = optimize.least_squares(residual, [x.mean(), y.mean()], loss="soft_l1").x
        assert np.median(np.abs(residual([cx, cy]))) < 8
        # Pixels 4x4 moyennés. Les valeurs sont normalisées par filtre pour l'essai.
        h, w = np.array(img.shape) // 4
        img[:h*4, :w*4].reshape(h, 4, w, 4).mean((1, 3)).astype("<f4").tofile(folder / f"{i}.raw")
        geo = dict(x=(cx-1.5)/4, y=(cy-1.5)/4, equatorialPx=radius/4, northDeg=angle,
                   jupiter=dict(westDeg=float(west), latitudeDeg=float(lat)))
        shots.append(dict(geometry=geo, width=int(w), height=int(h), utc=time.isot, band=band))
    assert [s["band"] for s in shots] == ["F631N", "F502N", "F395N", "F631N"]
    (folder / "views.json").write_text(json.dumps(shots, indent=2))


def horizons(times, target, name):
    params = dict(COMMAND=str(target), CENTER="500@-48", TLIST=",".join(str(t.jd) for t in times),
                  QUANTITIES="13,14,17", CSV_FORMAT="YES")
    args = [a for k, v in params.items() for a in ("--data-urlencode", f"{k}='{v}'")]
    eph = folder / name
    fetch(eph, "https://ssd.jpl.nasa.gov/api/horizons.api", "-G", "-d", "format=text", *args)
    result = eph.read_text()
    assert "Hubble Space Telescope" in result and ("IAU_JUPITER" if target == 599 else "IAU_SATURN") in result
    lines = result.split("$$SOE")[1].split("$$EOE")[0].strip().splitlines()
    return lines


def saturn():
    path = folder / "iew634f2q.fits"
    fetch(path, "https://mast.stsci.edu/api/v0.1/Download/file?uri=mast:HST/product/iew634f2q_drz.fits")
    with fits.open(path) as hdus:
        h = hdus[0].header
        assert h["PROPOSID"] == 16995 and h["FILTER"] == "F631N"
        time = Time((h["EXPSTART"] + h["EXPEND"]) / 2, format="mjd", scale="utc")
        line, = horizons([time], 699, "saturn.txt")
        assert abs((Time(line.split(",")[0].strip().replace("Oct", "10")) - time).sec) < .002
        angle = hdus[1].header["ORIENTAT"] - float(line.split(",")[6])
        a = hdus[1].data[::-1].astype(float)
    a /= np.nanpercentile(a, 99.95)
    y, x = np.where(ndimage.binary_opening(a > .10, iterations=4))
    # Le centre approximatif ne sert qu'au cadrage. L'angle vient des éphémérides.
    x0, y0 = int(x.mean()) - 640, int(y.mean()) - 640
    frame = a[y0:y0+1280, x0:x0+1280].reshape(320, 4, 320, 4).mean((1, 3))
    frame.astype("<f4").tofile(folder / "saturn.raw")
    (folder / "saturn.angle").write_text(str(angle))


if __name__ == "__main__":
    prepare()
    saturn()
