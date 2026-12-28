"""Simulation #6 avec un FITS RVB flottant, sans modifier l'acquisition."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile


def scenarios(source, folder):
    # HDU primaire FITS, trois plans float32 non mis à l'échelle.
    with source.open("rb") as f:
        cards = []
        while True:
            card = f.read(80)
            if len(card) != 80:
                raise ValueError("En-tête FITS incomplet")
            key = card[:8].strip()
            if key == b"END":
                break
            if key not in (b"FILTER", b"CHECKSUM", b"DATASUM"):
                cards.append(card)
        fields = {c[:8].strip(): c[10:].split(b"/")[0].strip() for c in cards}
        if (fields.get(b"SIMPLE") != b"T" or fields.get(b"BITPIX") != b"-32"
                or fields.get(b"NAXIS") != b"3" or fields.get(b"NAXIS3") != b"3"
                or float(fields.get(b"BSCALE", 1)) != 1 or float(fields.get(b"BZERO", 0)) != 0):
            raise ValueError("FITS RVB float32 sans mise à l'échelle requis")
        width, height = int(fields[b"NAXIS1"]), int(fields[b"NAXIS2"])
        f.seek((-f.tell()) % 2880, 1)
        size = width * height * 3 * 4
        pixels = f.read(size)
        if len(pixels) != size:
            raise ValueError("Données FITS incomplètes")

    cards.extend([b"FILTER  = 'Antlia Tri-Band' / Simulation #6".ljust(80), b"END".ljust(80)])
    header = b"".join(cards)
    fits = folder / "simulation.fits"
    with fits.open("xb") as f:
        f.write(header + b" " * (-len(header) % 2880))
        f.write(pixels)
        f.write(bytes(-size % 2880))

    # Métadonnée native XISF seule, sans mot-clé FITS de secours.
    xml = f"""<xisf version="1.0" xmlns="http://www.pixinsight.com/xisf">
<Image geometry="{width}:{height}:3" sampleFormat="Float32" colorSpace="RGB"
       bounds="0:1" byteOrder="big" location="attachment:4096:{size}">
<Property id="Instrument:Filter:Name" type="String">ANTLIA_tri band</Property>
</Image></xisf>""".encode()
    xisf = folder / "simulation.xisf"
    with xisf.open("xb") as f:
        f.write((b"XISF0100" + struct.pack("<II", len(xml), 0) + xml).ljust(4096, b"\0"))
        f.write(pixels)
    return fits, xisf


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--app", type=Path, default=Path("target/debug/hellophotons"))
    args = parser.parse_args()
    base = Path("target/diagnostics/filters")
    base.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="antlia-", dir=base)).resolve()
    print(folder, flush=True)
    original = digest(args.source)
    for image in scenarios(args.source, folder):
        report = folder / (image.suffix[1:] + ".json")
        before = digest(image)
        env = dict(os.environ, HP_AUTOTEST=str(report), HP_UI_FILTERS="1", HP_FILE=str(image))
        subprocess.run([args.app.resolve()], env=env, timeout=180, check=True)
        result = json.loads(report.read_text())
        if not result["passed"] or result.get("file") != str(image) or digest(image) != before:
            raise RuntimeError(f"Vérifier le scénario et le fichier {image}")
        print(image.name, len(result["checks"]), "contrôles réussis, copie intacte", flush=True)
    if digest(args.source) != original:
        raise RuntimeError("Le fichier source a changé pendant le test")


if __name__ == "__main__":
    main()
