"""Contrat v1 commun au client et au récepteur, sans dépendance de bureau.

Longueur JSON sur 4 octets (big-endian), JSON UTF-8 puis plans flottants
32 bits little-endian, dans l'ordre avant, après. Aucune pièce jointe libre.
"""

import hashlib
import json
import math
import re
import struct
import zlib

MAX_SIDE = 1024
MAX_ZONES = 200
MAX_META = 2 * 1024**2
MAX_BODY = 64 * 1024**2
MEDIA = "application/vnd.byebyedonut.feedback-v1"
PACKED = MEDIA + "-packed"
RECIPE = MEDIA + "-recipe"
BLOCK = 128 * 1024
ROUTE = "/v1/feedback"
CONSENT = "training-evaluation-v1"


def check(ok):
    if not ok:
        raise ValueError("Format de contribution invalide.")


def number(n, low, high):
    check(type(n) in (float, int) and low <= n <= high)


def vector(items, size, limit):
    check(type(items) is list and len(items) == size)
    for n in items:
        number(n, -limit, limit)


def validate_zone(zone, w, h):
    required = {"x", "y", "radius", "sign", "score", "log_profile"}
    optional = {"inner_radius", "axis_ratio", "angle", "log_harmonics", "halo_offset"}
    check(type(zone) is dict and required <= zone.keys() <= required | optional)
    number(zone["x"], 0, w - 1)
    number(zone["y"], 0, h - 1)
    number(zone["radius"], 1, MAX_SIDE)
    number(zone["score"], 0, 1)
    check(zone["sign"] in ("dark", "bright"))
    vector(zone["log_profile"], 15, 1)
    if zone.get("inner_radius") is not None:
        number(zone["inner_radius"], 0, zone["radius"])
    if "axis_ratio" in zone or "angle" in zone:
        number(zone.get("axis_ratio"), 0.1, 1)
        number(zone.get("angle"), -2 * math.pi, 2 * math.pi)
    if "halo_offset" in zone:
        check("log_harmonics" not in zone)
        vector(zone["halo_offset"], 2, MAX_SIDE)
    if "log_harmonics" in zone:
        rows = zone["log_harmonics"]
        check(type(rows) is list and len(rows) == 5)
        for row in rows:
            vector(row, 20, 1)


def decision(item):
    """Le geste observé, sans présumer de la qualité de la correction."""
    if not item["selected"]:
        return "invalidated"
    return "created" if item["origin"] == "manual" else "validated"


def pixel_size(item, channels):
    return item["width"] * item["height"] * channels * 4 * 2


def validate_item(item):
    check(
        type(item) is dict
        and set(item)
        == {
            "width",
            "height",
            "origin",
            "point",
            "initial",
            "zone",
            "selected",
            "decision",
        }
    )
    w, h = item["width"], item["height"]
    check(all(type(n) is int and 1 <= n <= MAX_SIDE for n in (w, h)))
    check(type(item["selected"]) is bool)
    origin = item["origin"]
    check(origin in ("automatic", "manual"))
    check(item["decision"] == decision(item))
    if origin == "automatic":
        check(item["point"] is None)
    else:
        vector(item["point"], 2, MAX_SIDE)
        x, y = item["point"]
        check(0 <= x < w and 0 <= y < h)
    validate_zone(item["zone"], w, h)
    if item["initial"] is not None:
        validate_zone(item["initial"], w, h)


def validate(m, length):
    check(
        type(m) is dict
        and set(m)
        == {
            "schema",
            "consent",
            "client",
            "version",
            "detector",
            "weights",
            "diffuse",
            "paired",
            "mode",
            "channels",
            "bayer",
            "items",
        }
    )
    check(type(m["schema"]) is int and m["schema"] == 1 and m["consent"] == CONSENT)
    check(m["client"] in ("HelloPhotons", "ByeByeDonut"))
    check(
        type(m["version"]) is str
        and re.fullmatch(r"[0-9]{1,3}(\.[0-9]{1,3}){1,2}", m["version"])
    )
    check(m["detector"] in ("v1", "v2", "v3", "v4", "v5"))
    check(type(m["weights"]) is str and re.fullmatch(r"[a-f0-9]{64}", m["weights"]))
    check(m["mode"] in ("auto", "missing", "residual"))
    check(type(m["diffuse"]) is bool and type(m["paired"]) is bool)
    c = m["channels"]
    check(type(c) is int and c in (1, 3))
    check(
        m["bayer"] is None
        or (c == 1 and m["bayer"] in ("RGGB", "GRBG", "GBRG", "BGGR"))
    )
    check(type(m["items"]) is list and 1 <= len(m["items"]) <= MAX_ZONES)
    for item in m["items"]:
        validate_item(item)
    check(length == sum(pixel_size(item, c) for item in m["items"]))


def encode(metadata, planes):
    validate(metadata, sum(p.nbytes for p in planes))
    header = json.dumps(
        metadata, allow_nan=False, sort_keys=True, separators=(",", ":")
    ).encode()
    check(len(header) <= MAX_META)
    if 4 + len(header) + sum(p.nbytes for p in planes) > MAX_BODY:
        raise ValueError("Sélection trop volumineuse pour le partage.")
    return b"".join([struct.pack(">I", len(header)), header, *planes])


def _xor(left, right):
    value = int.from_bytes(left, "little") ^ int.from_bytes(right, "little")
    return value.to_bytes(len(left), "little")


def compress_pair(before, after=None):
    """Réunir les octets de même poids des flottants, sans opération flottante."""
    parts = (before,) if after is None else (before, _xor(before, after))
    shuffled = b"".join(data[i::4] for data in parts for i in range(4))
    return zlib.compress(shuffled, level=1)


def pack(body, *, replay=None):
    """Convertir un lot v1 valide. Garder le lot brut si la compression coûte plus."""
    meta, pixels = decode(body)
    start = len(body) - len(pixels)
    modes = []
    offset = 0
    if replay:
        for item in meta["items"]:
            size = pixel_size(item, meta["channels"]) // 2
            modes.append(
                replay(
                    item,
                    pixels[offset : offset + size],
                    pixels[offset + size : offset + 2 * size],
                )
            )
            offset += 2 * size
    mixed = any(modes)
    result = bytearray(body[:start])
    result.extend(struct.pack(">I", len(pixels)))
    offset = 0
    for index, item in enumerate(meta["items"]):
        plane = pixel_size(item, meta["channels"]) // 2
        single = mixed and modes[index]
        if mixed:
            result.append(int(single))
            if single:
                result.extend(
                    hashlib.sha256(pixels[offset + plane : offset + 2 * plane]).digest()
                )
        for pos in range(0, plane, BLOCK):
            lo = offset + pos
            hi = lo + min(BLOCK, plane - pos)
            block = compress_pair(
                bytes(pixels[lo:hi]),
                None if single else bytes(pixels[lo + plane : hi + plane]),
            )
            result.extend(struct.pack(">I", len(block)))
            result.extend(block)
            if len(result) >= len(body):
                return MEDIA, body
        offset += 2 * plane
    return (RECIPE if mixed else PACKED), result


class ReplayMismatch(ValueError):
    """Le client peut proposer une reprise manuelle avec les deux plans."""


def _replay(item, before):
    """Recette radiale v1 du récepteur local, sans dépendance NumPy."""
    if not item["selected"]:
        return before
    zone = item["zone"]
    check("log_harmonics" not in zone)
    w, h = item["width"], item["height"]
    angle = zone.get("angle", 0)
    c, s = math.cos(angle), math.sin(angle)
    ratio = zone.get("axis_ratio", 1)
    halo = zone.get("halo_offset")
    profile = zone["log_profile"]

    def radial(u, v):
        distance = math.hypot(u, v) / zone["radius"]
        if distance > 1.4500000000000002:
            return 0
        position = min(14, max(0, (distance - 0.05) * 10))
        i = min(13, int(position))
        return profile[i] + (position - i) * (profile[i + 1] - profile[i])

    output = bytearray(before)
    for y in range(h):
        dy = y - zone["y"]
        for x in range(w):
            dx = x - zone["x"]
            u, v = c * dx + s * dy, (c * dy - s * dx) / ratio
            gain = radial(u, v)
            if halo:
                gain -= radial(u - halo[0], v - halo[1])
            if not gain:
                continue
            factor = math.exp(-gain)
            for pos in range(4 * (y * w + x), len(before), 4 * h * w):
                value = struct.unpack_from("<f", before, pos)[0]
                try:
                    struct.pack_into("<f", output, pos, value * factor)
                except OverflowError as exc:
                    raise ReplayMismatch from exc
    return output


def _unpack(meta, data, length, mixed):
    pixels = bytearray(length)
    offset = cursor = 0
    for item in meta["items"]:
        plane = pixel_size(item, meta["channels"]) // 2
        single = False
        if mixed:
            check(cursor < len(data) and data[cursor] in (0, 1))
            single = data[cursor] == 1
            cursor += 1
            if single:
                expected = data[cursor : cursor + 32]
                cursor += 32
        for pos in range(0, plane, BLOCK):
            size = min(BLOCK, plane - pos)
            expanded = size if single else 2 * size
            count = int.from_bytes(data[cursor : cursor + 4], "big")
            cursor += 4
            check(0 < count <= expanded + 256 and cursor + count <= len(data))
            stream = zlib.decompressobj()
            try:
                block = stream.decompress(data[cursor : cursor + count], expanded + 1)
            except zlib.error as exc:
                raise ValueError("Bloc compressé invalide.") from exc
            check(len(block) == expanded and stream.eof and not stream.unused_data)
            cursor += count
            raw = bytearray(expanded)
            stride = size // 4
            for i in range(4 if single else 8):
                begin = (i // 4) * size
                raw[begin + i % 4 : begin + size : 4] = block[
                    i * stride : (i + 1) * stride
                ]
            before = raw[:size]
            lo = offset + pos
            pixels[lo : lo + size] = before
            if not single:
                pixels[lo + plane : lo + plane + size] = _xor(before, raw[size:])
        if single:
            after = _replay(item, memoryview(pixels)[offset : offset + plane])
            if hashlib.sha256(after).digest() != expected:
                raise ReplayMismatch
            pixels[offset + plane : offset + plane * 2] = after
        offset += 2 * plane
    check(cursor == len(data))
    return memoryview(pixels)


def decode(body, media=MEDIA):
    check(media in (MEDIA, PACKED, RECIPE) and 4 <= len(body) <= MAX_BODY)
    size = int.from_bytes(body[:4], "big")
    check(0 < size <= MAX_META and size + 4 < len(body))
    metadata = json.loads(body[4 : 4 + size].decode("utf-8"))
    pixels = memoryview(body)[4 + size :]
    if media in (PACKED, RECIPE):
        length = int.from_bytes(pixels[:4], "big")
        check(len(pixels) < length and 4 + size + length <= MAX_BODY)
        validate(metadata, length)
        return metadata, _unpack(metadata, pixels[4:], length, media == RECIPE)
    validate(metadata, len(pixels))
    return metadata, pixels
