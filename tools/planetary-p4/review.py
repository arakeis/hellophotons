"""Contrôle séparé des UTC et de l'APNG, puis production de la maquette autonome."""
import base64
import hashlib
import json
import struct
import subprocess
import zlib
from datetime import datetime, timedelta
from pathlib import Path

here = Path(__file__).resolve().parent
diagnostics = here.parents[1] / "target/diagnostics"
output = diagnostics / "planetary-p4"


def utc(ticks):
    # Époque du calendrier grégorien proleptique, sans conversion Unix.
    dt = datetime.min + timedelta(microseconds=ticks // 10)
    return dt.isoformat(timespec="microseconds") + str(ticks % 10) + "Z"


def decode(data):
    source = str(data) if isinstance(data, Path) else "pipe:0"
    return subprocess.run(
        ["ffmpeg", "-v", "error", "-i", source, "-fps_mode", "passthrough",
         "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"],
        input=None if isinstance(data, Path) else data, capture_output=True, check=True,
    ).stdout


def verify(case):
    folder = output / case["folder"]
    rows = case["rows"]
    assert len(rows) == len(case["images"]) == 6
    with (diagnostics / "planetary-p0" / case["original"]).open("rb") as ser:
        ser.seek(-1200 * 8, 2)
        timestamps = struct.unpack("<1200Q", ser.read())
    verify_dates(folder, rows, timestamps, 200)
    verify_movie(folder / "animation.png", rows, case["images"])
    print(case["object"], rows[0]["dates"]["first"], rows[-1]["dates"]["last"], "UTC et 6 images vérifiées")


def verify_dates(folder, rows, timestamps, length):
    for i, row in enumerate(rows):
        archive = (folder / f"capture-{row['id']:03}.hellophotons").read_bytes()
        assert hashlib.sha256(archive).hexdigest() == row["projectSha256"]
        start = 12 + struct.unpack_from("<I", archive, 8)[0]
        size = struct.unpack_from("<I", archive, start)[0]
        proof = json.loads(archive[start + 4:start + 4 + size])
        assert all(0 <= c["index"] < length for c in proof["contributions"])
        ticks = [timestamps[length * i + c["index"]] for c in proof["contributions"]]
        assert all(c["weight"] == 1 for c in proof["contributions"])
        assert list(map(int, proof["utcTicks"])) == ticks
        dates = row["dates"]
        assert dates["first"] == utc(min(ticks)) and dates["last"] == utc(max(ticks))
        assert dates["mean"] == utc((sum(ticks) + len(ticks) // 2) // len(ticks))


def verify_metadata(path, rows):
    png = path.read_bytes()
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    width, height = struct.unpack_from(">II", png, 16)
    pos = 8
    delays = []
    frames = []
    declared = None
    metadata = None
    while pos < len(png):
        size, kind = struct.unpack_from(">I4s", png, pos)
        data = png[pos + 8:pos + 8 + size]
        assert zlib.crc32(kind + data) == struct.unpack_from(">I", png, pos + 8 + size)[0]
        if kind == b"acTL":
            declared = struct.unpack_from(">I", data)[0]
        if kind == b"fcTL":
            assert struct.unpack_from(">II", data, 4) == (width, height)
            frames.append(bytearray())
            delays.append(struct.unpack_from(">HH", data, 20))
        if kind in (b"IDAT", b"fdAT"):
            frames[-1].extend(data if kind == b"IDAT" else data[4:])
        if kind == b"iTXt" and data.startswith(b"HelloPhotons\0"):
            metadata = json.loads(data.split(b"\0", 5)[5])
        pos += size + 12
    assert kind == b"IEND" and declared == len(rows) and delays == [(1, 3)] * len(rows)
    for frame in frames:
        # Le contrat d’export impose des vues RVB 8 bits et un filtre par ligne.
        assert len(zlib.decompress(frame)) == height * (width * 3 + 1)
    for actual, expected in zip(metadata["captures"], rows, strict=True):
        # Le rayon f32 est sérialisé directement dans l'index, via un f64 dans json!().
        assert struct.pack(">f", actual["radius"]) == struct.pack(">f", expected["radius"])
        assert {**actual, "radius": expected["radius"]} == expected
    return width, height


def verify_movie(path, rows, images):
    width, height = verify_metadata(path, rows)
    movie = decode(path)
    stride = width * height * 3
    assert len(movie) == len(rows) * stride
    side = max(r["half"] for r in rows) * 2
    for i, preview in enumerate(images):
        pixels = decode(base64.b64decode(preview))
        assert len(pixels) == side * side * 3
        for line in range(side):
            start = i * stride + (line * width + (width - side) // 2) * 3
            assert movie[start:start + side * 3] == pixels[line * side * 3:(line + 1) * side * 3]


def verify_fits(path, rgb):
    import math
    raw = Path(path).read_bytes()
    header = {}
    for pos in range(0, len(raw), 80):
        key = raw[pos:pos+8].decode().strip()
        if key == "END":
            break
        header[key] = raw[pos+10:pos+80].decode().strip().strip("'")
    assert header["BITPIX"] == "-32" and header["TIMESYS"] == "UTC"
    assert header["HPGLOBE"] == header["HPRGB"] == ("T" if rgb else "F")
    proof = json.loads(base64.b64decode("".join(
        header[f"HP{i:06}"] for i in range(int(header["HPNREC"])))))
    assert proof["planetaryDerotation"] is rgb and proof["rawStacks"]
    frames = proof["recipe"]["frames"]
    assert len(frames) == len(proof["captures"]) == (3 if rgb else 5)
    for frame, row in zip(frames, proof["captures"], strict=True):
        assert frame["projectSha256"] == row["projectSha256"]
        assert frame["meanUtc"] == row["dates"]["mean"]
        if frame["id"] == proof["recipe"]["referenceId"]:
            assert header["HPREFUTC"] == frame["meanUtc"][:-1]
    count = int(header["NAXIS1"]) * int(header["NAXIS2"])
    channels = int(header.get("NAXIS3", 1))
    start = ((pos+80+2879)//2880)*2880
    values = struct.unpack_from(f">{count*channels}f", raw, start)
    assert 0 < proof["validPixels"] <= count
    for k in range(channels):
        assert sum(map(math.isfinite, values[k*count:(k+1)*count])) == proof["validPixels"]
    if rgb:
        assert channels == 3 and [r["group"]["filter"] for r in proof["captures"]] == list("RGB")
        center = count//2 + int(header["NAXIS1"])//2
        assert values[center] < values[center+count] < values[center+2*count]
        assert math.isnan(values[0])


def verify_exports(report):
    assert report["passed"] and set(report["seen"]) == {"0", "1", "3", "4", "5"}
    verify_fits(report["fits"], False)
    verify_fits(report["rgb"], True)
    index = json.loads(Path(report["index"]).read_text(encoding="utf-8"))
    assert len(index["rows"]) == 6 and len(index["errors"]) == 1
    return index["rows"]


def verify_native(case, report=None):
    if report is None:
        report = json.loads((output / f"native-{case['id']}.json").read_text())
    exported = verify_exports(report)
    assert [r["dates"] for r in exported] == [r["dates"] for r in case["rows"]]
    keep = [0, 2, 3, 4, 5]
    rows = [exported[i] for i in keep]
    images = [case["images"][i] for i in keep]
    assert max(r["half"] for r in rows) == max(r["half"] for r in case["rows"])
    verify_movie(Path(report["dest"]), rows, images)
    print(case["object"], "sélection, UTC et 5 vues exportées dans Tauri vérifiées")


def mono_fixtures(directory=output):
    """Disques synthétiques pour le contrat UI, distincts des mesures HST."""
    for channel, band in enumerate("RGB"):
        header = struct.pack("<14s7I", b"LUCAM-RECORDER", 0, 0, 0, 64, 64, 8, 24).ljust(178, b"\0")
        pixels = bytearray()
        for i in range(24):
            for y in range(64):
                for x in range(64):
                    r = (x - 32 - i % 3)**2 + (y - 32)**2
                    pixels.append(85 + channel * 30 + r // 4 if r < 225 else 4)
        ticks = [638713702242561773 + channel * 1000000000 + i * 10000 for i in range(24)]
        (directory / f"synthetic-{band}.ser").write_bytes(header + pixels + struct.pack("<24Q", *ticks))


if __name__ == "__main__":
    import sys
    mono_fixtures()
    cases = json.loads((output / "cases.json").read_text())
    for case in cases:
        verify(case)
        if "--native" in sys.argv:
            verify_native(case)
    template = (here / "review.html").read_text()
    styles = (here.parent / "planetary-p0/parcours.html").read_text().split("<style>")[1].split("</style>")[0]
    data = json.dumps(cases, separators=(",", ":")).replace("<", r"\u003c")
    (output / "review.html").write_text(template.replace("/*STYLE*/", styles).replace("/*DATA*/[]", data))
