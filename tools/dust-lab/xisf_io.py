"""XISF 1.0 monolithique. Pixels en plans, sans étirement ni écrêtage."""

import base64
import hashlib
import os
import struct
import zlib
from contextlib import nullcontext
from copy import deepcopy
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from xml.etree import ElementTree as ET

import numpy as np
from astropy.io import fits

import bayer
from branding import CREATOR

NS = "http://www.pixinsight.com/xisf"
ET.register_namespace("", NS)
ET.register_namespace("xsi", "http://www.w3.org/2001/XMLSchema-instance")
SIGNATURE = b"XISF0100"
FORMATS = {"Float32": "f4", "Float64": "f8", "UInt8": "u1", "UInt16": "u2", "UInt32": "u4"}
STRUCTURAL = {
    "SIMPLE",
    "BITPIX",
    "EXTEND",
    "BZERO",
    "BSCALE",
    "BLANK",
    "CHECKSUM",
    "DATASUM",
    "END",
}


def _structural(name):
    return name.upper() in STRUCTURAL or name.upper().startswith("NAXIS")


def _fingerprint(stream):
    st = os.fstat(stream.fileno())
    return st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns


def _attachment(location, first, end):
    parts = location.split(":")
    if len(parts) != 3 or parts[0] != "attachment":
        raise ValueError("Bloc XISF externe ou emplacement non pris en charge.")
    offset, size = map(int, parts[1:])
    if offset < first or size <= 0 or offset + size > end:
        raise ValueError("Bloc XISF hors du fichier.")
    return offset, size


def _check(node, data):
    if attr := node.get("checksum"):
        algorithm, _, expected = attr.partition(":")
        algorithm = algorithm.lower().replace("-", "")
        if algorithm not in ("sha1", "sha256", "sha512"):
            raise ValueError("Somme de contrôle XISF non prise en charge.")
        if hashlib.new(algorithm, data).hexdigest() != expected.strip().lower():
            raise ValueError("Somme de contrôle XISF incorrecte.")


def _inflate(codec, block, size):
    import lz4.block
    import zstandard as zstd

    try:
        if codec == "zlib":
            decoder = zlib.decompressobj()
            raw = decoder.decompress(block, size + 1)
            if not decoder.eof or decoder.unused_data:
                raise ValueError("Données zlib incomplètes.")
        elif codec in ("lz4", "lz4hc"):
            raw = lz4.block.decompress(block, uncompressed_size=size)
        else:
            declared = zstd.frame_content_size(block)
            if declared not in (-1, size):
                raise ValueError("Taille Zstandard incohérente.")
            raw = zstd.ZstdDecompressor().decompress(block, max_output_size=size)
        if len(raw) == size:
            return raw
    except (zlib.error, zstd.ZstdError, lz4.block.LZ4BlockError, ValueError):
        pass
    # XISF autorise un sous-bloc laissé brut si la compression ne réduit pas sa taille.
    if len(block) == size:
        return block
    raise ValueError("Impossible de décompresser un bloc XISF.")


def _unpack(data, node, size):
    fields = node.get("compression", "").split(":")
    name = fields[0]
    codec = name.removesuffix("+sh")
    if codec not in ("zlib", "lz4", "lz4hc", "zstd"):
        raise ValueError(f"Compression XISF non prise en charge : {name}")
    if len(fields) != (3 if codec != name else 2) or int(fields[1]) != size:
        raise ValueError("Taille décompressée XISF incohérente.")
    pieces = node.get("subblocks", "").strip(":")
    raw = bytearray()
    pos = 0
    for part in pieces.split(":") if pieces else [f"{len(data)},{size}"]:
        stored, count = map(int, part.split(","))
        if min(stored, count) < 1 or pos + stored > len(data) or len(raw) + count > size:
            raise ValueError("Sous-bloc XISF incohérent.")
        raw.extend(_inflate(codec, memoryview(data)[pos : pos + stored], count))
        pos += stored
    if len(raw) != size or pos != len(data):
        raise ValueError("Taille des sous-blocs XISF incohérente.")
    if name != codec:
        stride = int(fields[2])
        if not 1 <= stride <= 16:
            raise ValueError("Taille de brassage XISF invalide.")
        n = size - size % stride
        view = np.frombuffer(raw, dtype=np.uint8, count=n)
        view[:] = view.reshape(stride, -1).T.copy().ravel()
    return raw


def _pixels(stream, node, first, end, size):
    location = node.get("location", "")
    if location.startswith("attachment:"):
        offset, count = _attachment(location, first, end)
        if count > 2**31 - 1 or (count != size and not node.get("compression")):
            raise ValueError("Taille du bloc XISF incohérente.")
        stream.seek(offset)
        data = stream.read(count)
    else:
        if location == "embedded":
            node = node.find("{*}Data")
            if node is None:
                raise ValueError("Bloc de pixels XISF absent.")
            encoding = node.get("encoding", "base64")
        elif location.startswith("inline:"):
            encoding = location.split(":")[1]
        else:
            raise ValueError("Utilise un XISF monolithique.")
        text = "".join((node.text or "").split())
        if encoding not in ("hex", "base64"):
            raise ValueError("Encodage XISF inconnu.")
        data = bytes.fromhex(text) if encoding == "hex" else base64.b64decode(text, validate=True)
    _check(node, data)
    if node.get("compression"):
        data = _unpack(data, node, size)
    if len(data) != size:
        raise ValueError("Taille de l’image XISF incohérente.")
    return data


@dataclass
class Document:
    path: Path
    fingerprint: tuple
    root: ET.Element
    first: int
    pattern: str | None = None

    @property
    def image(self):
        return self.root.find("{*}Image")

    def keywords(self):
        for k in self.image.findall("{*}FITSKeyword"):
            name = k.get("name", "").strip().upper()
            if name and not _structural(name):
                yield name, k.get("value", ""), k.get("comment", "")

    def fits_header(self):
        header = fits.Header()
        for name, value, comment in self.keywords():
            if name in ("COMMENT", "HISTORY"):
                header.append((name, (comment or value).encode("ascii", "replace").decode()))
                continue
            if len(name) > 8:
                continue
            text = f"{name:<8}= {value}".encode("ascii", "replace").decode()
            comment = comment.encode("ascii", "replace").decode()
            try:
                card = fits.Card(name, fits.Card.fromstring(text).value)
                # Une carte FITS ne fait que 80 colonnes. Garder les longs
                # commentaires sur une carte COMMENT séparée au lieu de les tronquer.
                if comment and max(30, len(card.image.rstrip())) + 3 + len(comment) > 80:
                    header.append(card)
                    header.add_comment(f"{name} {comment}")
                else:
                    card.comment = comment
                    header.append(card)
            except (ValueError, fits.verify.VerifyError):
                header.append((name, value.encode("ascii", "replace").decode()))
        if self.pattern and not header.get("BAYERPAT"):
            # Reconstituer le motif capteur sans perdre les décalages de fenêtre.
            header["BAYERPAT"] = bayer.shifted(self.pattern, header)
        return header


def read_xisf(path, *, source=None):
    with (open(path, "rb") if source is None else nullcontext(source)) as stream:
        identity = _fingerprint(stream)
        prefix = stream.read(16)
        if len(prefix) != 16 or prefix[:8] != SIGNATURE:
            raise ValueError("Signature XISF 1.0 absente.")
        length = int.from_bytes(prefix[8:12], "little")
        if not 0 < length <= min(64 << 20, identity[2] - 16):
            raise ValueError("Taille d’en-tête XISF invalide.")
        xml = stream.read(length).rstrip(b"\0")
        if b"<!DOCTYPE" in xml:
            raise ValueError("Déclaration de document XISF non prise en charge.")
        try:
            root = ET.fromstring(xml.decode("utf-8"))
        except ET.ParseError as exc:
            raise ValueError("En-tête XML XISF illisible.") from exc
        doc = Document(Path(path).absolute(), identity, root, length + 16)
        images = root.findall("{*}Image")
        if root.tag.split("}")[-1] != "xisf" or not images:
            raise ValueError("Ce fichier ne contient aucune image XISF.")
        node = images[0]
        # Les cartes d’ImageIntegration accompagnent l’empilement mais ne se corrigent pas.
        auxiliary = ("rejection_", "slope_map", "crop_mask")
        if node.get("id", "").lower().startswith(auxiliary) or any(
            not im.get("id", "").lower().startswith(auxiliary) for im in images[1:]
        ):
            raise ValueError(
                "Enregistre l’empilement à traiter en premier, suivi uniquement de ses cartes annexes."
            )
        w, h, c = map(int, node.get("geometry", "").split(":"))
        fmt = node.get("sampleFormat")
        if fmt not in FORMATS or min(w, h) <= 0:
            raise ValueError("Échantillons XISF non pris en charge.")
        space = "Gray" if c == 1 else "RGB"
        if c not in (1, 3) or node.get("colorSpace", space) != space:
            raise ValueError("Choisis un XISF mono ou RVB sans couche alpha.")
        if c == 1:
            keys = {k: v for k, v, _ in doc.keywords() if k in bayer.KEYS}
            doc.pattern = bayer.pattern_for(keys, node.find("{*}ColorFilterArray"))
        order = node.get("byteOrder", "little")
        layout = node.get("pixelStorage", "Planar")
        if order not in ("big", "little") or layout not in ("Planar", "Normal"):
            raise ValueError("Organisation des pixels XISF inconnue.")
        dtype = np.dtype((">" if order == "big" else "<") + FORMATS[fmt])
        size = w * h * c * dtype.itemsize
        if size > 2**31 - 1:
            raise ValueError("Image XISF trop grande pour cette version.")
        raw = _pixels(stream, node, doc.first, identity[2], size)
        pixels = np.frombuffer(raw, dtype=dtype)
        if layout == "Normal":
            pixels = pixels.reshape(h, w, c).transpose(2, 0, 1)
        else:
            pixels = pixels.reshape(c, h, w)
        if c == 1:
            pixels = pixels[0]
        if dtype.kind == "u":
            pixels = pixels.astype("d" if dtype.itemsize == 4 else "f") / float(np.iinfo(dtype).max)
        if float(node.get("offset", "0")) != 0:
            raise ValueError("XISF avec piédestal. Enregistre une image sans décalage de niveau.")
        return pixels, doc


def _new_document(header):
    root = ET.Element(f"{{{NS}}}xisf", version="1.0")
    image = ET.SubElement(root, f"{{{NS}}}Image")
    for card in header.cards:
        if not card.keyword or _structural(card.keyword):
            continue
        if card.keyword in ("HISTORY", "COMMENT"):
            value, comment = "", str(card.value)
        else:
            v = card.value
            value = (
                ("'" + v.replace("'", "''") + "'")
                if isinstance(v, str)
                else ("T" if v else "F")
                if isinstance(v, bool)
                else str(v)
            )
            comment = card.comment
        ET.SubElement(
            image, f"{{{NS}}}FITSKeyword", name=card.keyword, value=value, comment=comment
        )
    return root


def _align(n):
    return (n + 4095) // 4096 * 4096


def write_xisf(stream, header, pixels, history):
    doc = header if isinstance(header, Document) else None
    root = deepcopy(doc.root) if doc else _new_document(header)
    image = root.find("{*}Image")
    ns = image.tag[: -len("Image")]
    for item in list(image):
        local = item.tag.split("}")[-1]
        if local in ("Thumbnail", "Data") or (
            local == "FITSKeyword" and _structural(item.get("name", ""))
        ):
            image.remove(item)
    image.text = None
    for attr in ("compression", "subblocks", "byteOrder", "pixelStorage", "offset"):
        image.attrib.pop(attr, None)
    for line in history:
        ET.SubElement(image, ns + "FITSKeyword", name="HISTORY", value="", comment=line)
    h, w = pixels.shape[-2:]
    c = pixels.size // (h * w)
    if c == 1 and image.find("{*}ColorFilterArray") is None:
        pattern = doc.pattern if doc else bayer.pattern_for(header)
        if pattern:
            ET.SubElement(image, ns + "ColorFilterArray", width="2", height="2", pattern=pattern)
    raw = memoryview(np.ascontiguousarray(pixels, dtype=f"<f{pixels.dtype.itemsize}")).cast("B")
    image.set("geometry", f"{w}:{h}:{c}")
    image.set("sampleFormat", f"Float{pixels.dtype.itemsize * 8}")
    image.set("colorSpace", "Gray" if c == 1 else "RGB")
    # Les FITS en ADU gardent leurs valeurs. Décrire leur échelle pour éviter
    # de saturer toute l’image dans les lecteurs qui normalisent selon bounds.
    if not doc and header.get("BITPIX") in (16, 32):
        image.set("bounds", f"0:{2 ** header['BITPIX'] - 1}")
    elif not doc and np.nanmedian(pixels[..., ::16, ::16]) > 1:
        image.set("bounds", f"0:{max(65535, float(np.nanmax(pixels)))}")
    elif (
        not doc
        or doc.image.get("sampleFormat", "").startswith("UInt")
        or "bounds" not in image.attrib
    ):
        image.set("bounds", "0:1")
    image.set("checksum", "sha256:" + hashlib.sha256(raw).hexdigest())
    meta = root.find("{*}Metadata")
    if meta is None:
        meta = ET.SubElement(root, ns + "Metadata")
    for item in list(meta):
        if item.get("id", "").startswith("XISF:"):
            meta.remove(item)
    ET.SubElement(
        meta, ns + "Property", id="XISF:CreatorApplication", type="String"
    ).text = CREATOR
    ET.SubElement(
        meta,
        ns + "Property",
        id="XISF:CreationTime",
        type="TimePoint",
        value=datetime.now(UTC).isoformat(timespec="seconds").replace("+00:00", "Z"),
    )

    # Repositionner toutes les pièces jointes après le nouvel en-tête, y compris
    # les profils ICC, les solutions astrométriques et les cartes de rejet.
    blocks = [(image, None, len(raw))]
    if doc:
        for node in root.iter():
            location = node.get("location", "")
            if (
                node is image
                or not location
                or location.startswith("inline:")
                or location == "embedded"
            ):
                continue
            pos, count = _attachment(location, doc.first, doc.fingerprint[2])
            blocks.append((node, pos, count))
    start = 4096
    while True:
        pos = start
        for node, _, count in blocks:
            node.set("location", f"attachment:{pos}:{count}")
            pos = _align(pos + count)
        xml = ET.tostring(root, encoding="utf-8", xml_declaration=True)
        if len(xml) + 16 <= start:
            break
        start = _align(len(xml) + 16)
    stream.write(SIGNATURE + struct.pack("<II", len(xml), 0) + xml)
    stream.seek(start)
    stream.write(raw)
    if len(blocks) > 1:
        with doc.path.open("rb") as source:
            if _fingerprint(source) != doc.fingerprint:
                raise ValueError("Le fichier XISF d’origine a changé. Rouvre-le avant d’exporter.")
            for node, pos, count in blocks[1:]:
                stream.seek(_align(stream.tell()))
                source.seek(pos)
                while count:
                    chunk = source.read(min(1 << 20, count))
                    if not chunk:
                        raise ValueError("Bloc annexe XISF tronqué.")
                    stream.write(chunk)
                    count -= len(chunk)
            if _fingerprint(source) != doc.fingerprint:
                raise ValueError("Le fichier XISF d’origine a changé pendant l’export.")
