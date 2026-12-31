"""Contrôle du lecteur SER sous macOS, sur un volume APFS à fichiers clairsemés."""
import json
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

START = 638713702242561773
PERIOD = 200000
LIMIT = 128 * 1024**2


def check(probe, side):
    stride = side**2
    count = 64 * 1024**3 // stride
    indices = [0, count // 2, count - 1] + [(337 * i) % count for i in range(1, 41)]
    with tempfile.TemporaryDirectory(dir=probe.parent) as directory:
        path = Path(directory) / "large.ser"
        with path.open("xb") as stream:
            stream.write(struct.pack("<14s7I120xQQ", b"LUCAM-RECORDER", 0, 0, 0, side, side, 8, count, 0, START))
            for index in indices:
                stream.seek(178 + index * stride)
                stream.write(bytes([index % 251 + 1]))
            stream.seek(178 + count * stride)
            for index in range(count):
                stream.write(struct.pack("<Q", START + PERIOD * index))
        result = subprocess.run(["/usr/bin/time", "-l", probe, path], capture_output=True, text=True, check=True)
        header, *rows = result.stdout.splitlines()
        assert json.loads(header)["readable"] == count
        assert len(rows) == len(indices)
        for index, row in zip(indices, rows):
            assert tuple(map(int, row.split())) == (index, START + PERIOD * index, index % 251 + 1)
        peak = int(re.search(r"(\d+)\s+maximum resident set size", result.stderr)[1])
        print(f"{count} images de {side} × {side}, {len(rows)} accès, pic de {peak / 1024**2:.2f} Mio")
        assert peak < LIMIT


if __name__ == "__main__":
    if sys.platform != "darwin" or len(sys.argv) != 2:
        sys.exit("Sous macOS sur APFS, lancer check_large.py <chemin vers inspect_ser>")
    for size in (1024, 8192):
        check(Path(sys.argv[1]).resolve(strict=True), size)
