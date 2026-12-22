#!/usr/bin/env python3
"""Relever le contenu d'une AppImage et les versions disponibles sur sa machine de build."""

import argparse
from functools import lru_cache
import hashlib
import io
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import tarfile
import tempfile


def appimage_layout(image):
    with image.open("rb") as stream:
        header = stream.read(64)
        if len(header) != 64 or header[:6] != b"\x7fELF\x02\x01" or header[8:11] != b"AI\x02":
            raise ValueError("Le fichier doit être une AppImage type 2 ELF 64 bits little-endian.")
        machine = struct.unpack_from("<H", header, 18)[0]
        architecture = {62: "amd64", 183: "arm64"}.get(machine)
        if architecture is None:
            raise ValueError("L’architecture AppImage n’est pas prise en charge.")
        table = struct.unpack_from("<Q", header, 40)[0]
        entry_size, count = struct.unpack_from("<HH", header, 58)
        offset = table + entry_size * count
        stream.seek(offset)
        if stream.read(4) != b"hsqs":
            raise ValueError("Le système de fichiers SquashFS n’a pas été trouvé.")
    return offset, architecture


def package_versions(architecture):
    fields = "${Package}\t${Version}\t${Architecture}\t${source:Package}\t${source:Version}\t${db:Status-Status}\n"
    output = subprocess.check_output(["dpkg-query", "-W", "-f", fields], text=True)
    versions = {}
    for row in output.splitlines():
        name, version, arch, source, source_version, status = row.split("\t")
        if status == "installed" and arch in (architecture, "all"):
            versions.setdefault(name, []).append({
                "version": version,
                "architecture": arch,
                "source": source,
                "sourceVersion": source_version,
            })
    return versions


@lru_cache(maxsize=None)
def file_hash(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


@lru_cache(maxsize=None)
def build_id(path):
    with path.open("rb") as stream:
        if stream.read(4) != b"\x7fELF":
            return None
    result = subprocess.run(
        ["readelf", "-n", str(path)], capture_output=True, text=True,
        env={**os.environ, "LC_ALL": "C"},
    )
    match = re.search(r"Build ID: ([0-9a-f]+)", result.stdout)
    return match[1] if result.returncode == 0 and match else None


def build_files(names, versions):
    output = subprocess.check_output(
        ["dpkg-query", "-S", "/*"], text=True, env={**os.environ, "LC_ALL": "C"},
    )
    by_name = {}
    for row in output.splitlines():
        owners, separator, absolute = row.partition(": /")
        if not separator or owners.startswith("diversion "):
            continue
        path = Path("/") / absolute
        if path.name not in names or not path.is_file():
            continue
        for owner in owners.split(", "):
            package, _, arch = owner.partition(":")
            for version in versions.get(package, []):
                if not arch or arch == version["architecture"]:
                    by_name.setdefault(path.name, []).append((path, package, version))
    return by_name


def payload_origin(root, relative, candidates):
    path = root / relative
    if not path.parent.resolve().is_relative_to(root):
        raise ValueError(f"Chemin hors de l’AppDir : {relative}")
    if path.is_symlink():
        return {"path": relative, "linkTarget": os.readlink(path)}
    if path.is_dir():
        return {"path": relative, "directory": True}
    if not path.is_file():
        raise ValueError(f"Type de fichier inattendu dans l’AppDir : {relative}")
    digest = file_hash(path)
    elf_id = build_id(path)
    matches = []
    for build_path, package, version in candidates.get(path.name, []):
        if digest == file_hash(build_path):
            method = "sha256"
        elif elf_id and elf_id == build_id(build_path):
            method = "elf-build-id"
        else:
            continue
        matches.append({"package": package, **version, "path": str(build_path), "match": method})
    return {"path": relative, "sha256": digest, "elfBuildId": elf_id, "matches": matches}


def add_common_licenses(archive, notices):
    root = Path("/usr/share/common-licenses")
    aliases = {"GPL-2.0": "GPL-2", "GPL-3.0": "GPL-3"}
    references = {
        reference.rstrip(".")
        for notice in notices
        for reference in re.findall(
            r"/usr/share/common-licenses/([A-Za-z0-9][A-Za-z0-9.+-]*)",
            notice.read_text(encoding="utf-8", errors="replace"),
        )
    }
    found = []
    for reference in sorted(references):
        source = root / aliases.get(reference, reference)
        if not source.is_file() or not source.resolve().is_relative_to(root):
            raise ValueError(f"Texte de licence Ubuntu introuvable : {reference}")
        member = f"usr/share/common-licenses/{reference}"
        archive.add(source, arcname=member, recursive=False)
        found.append({"archiveMember": member, "sha256": file_hash(source)})
    return found


def add_appimage_notices(archive, image, offset, origins):
    root = Path(__file__).resolve().with_name("appimage-notices")
    known = json.loads((root / "components.json").read_text(encoding="utf-8"))
    runtime = known["runtime"]
    runtime_matches = False
    if offset == runtime["size"]:
        with image.open("rb") as stream:
            data = bytearray(stream.read(offset))
        # L’empaquetage renseigne cette section, vide dans le runtime publié.
        start = runtime["digestMd5Offset"]
        data[start:start + 16] = bytes(16)
        runtime_matches = hashlib.sha256(data).hexdigest() == runtime["sha256"]
    matches = {
        "runtime": runtime_matches,
        "apprun": any(
            origin["path"] == "AppRun.wrapped" and origin.get("sha256") == known["apprun"]["sha256"]
            for origin in origins
        ),
    }
    components = {}
    for kind, matched in matches.items():
        notices = []
        if matched:
            for notice in known[kind]["notices"]:
                path = root / notice["file"]
                member = f"appimage-components/{path.name}"
                archive.add(path, arcname=member, recursive=False)
                notices.append({**notice, "archiveMember": member, "sha256": file_hash(path)})
        components[kind] = {"matched": matched, "notices": notices}
    document = (json.dumps(components, indent=2) + "\n").encode()
    entry = tarfile.TarInfo("appimage-components/origins.json")
    entry.size = len(document)
    archive.addfile(entry, io.BytesIO(document))
    return components


def inventory(image, output):
    offset, architecture = appimage_layout(image)
    squashfs = ["unsquashfs", "-no-progress", "-offset", str(offset)]
    with tempfile.TemporaryDirectory() as work:
        extracted = Path(work) / "appdir"
        subprocess.run(
            squashfs + ["-strict-errors", "-dest", str(extracted), str(image)],
            check=True,
        )
        notices = sorted(
            path for path in extracted.glob("usr/share/doc/*/copyright")
            if path.is_file() and path.resolve().is_relative_to(extracted)
        )
        if not notices:
            raise ValueError("Aucune notice de paquet n’a été trouvée dans l’AppImage.")
        versions = package_versions(architecture)
        packages = [
            {"package": path.parent.name, "notice": str(path.relative_to(extracted)),
             "buildSystemPackages": versions.get(path.parent.name, [])}
            for path in notices
        ]
        files = subprocess.check_output(squashfs + ["-lc", str(image)], text=True).splitlines()
        paths = [line.removeprefix("squashfs-root/") for line in files]
        notice_paths = {str(path.relative_to(extracted)) for path in notices}
        payload = [path for path in paths if path not in notice_paths]
        candidates = build_files({Path(path).name for path in payload}, versions)
        origins = [payload_origin(extracted, path, candidates) for path in payload]
        package_notices = {package["package"] for package in packages}
        additional_packages = sorted({
            match["package"] for origin in origins for match in origin.get("matches", [])
            if match["package"] not in package_notices
        })
        extra_notices = []
        runtime = hashlib.sha256()
        with image.open("rb") as stream:
            remaining = offset
            while remaining:
                block = stream.read(min(remaining, 1024 * 1024))
                if not block:
                    raise ValueError("Le fichier AppImage est tronqué.")
                runtime.update(block)
                remaining -= len(block)

        output.mkdir(parents=True, exist_ok=True)
        notice_archive = output / "appimage-notices.tar.gz"
        notice_files = list(notices)
        with tarfile.open(notice_archive, "w:gz", dereference=True) as archive:
            for path in notices:
                archive.add(path, arcname=str(path.relative_to(extracted)), recursive=False)
            for package in additional_packages:
                docs = Path("/usr/share/doc")
                path = docs / package / "copyright"
                member = None
                if path.is_file() and path.resolve().is_relative_to(docs):
                    member = f"build-system/{package}/copyright"
                    archive.add(path, arcname=member, recursive=False)
                    notice_files.append(path)
                extra_notices.append({"package": package, "archiveMember": member})
            common_licenses = add_common_licenses(archive, notice_files)
            appimage_notices = add_appimage_notices(archive, image, offset, origins)
        document = {
            "appImage": image.name,
            "architecture": architecture,
            "sha256": file_hash(image),
            "runtime": {"sha256": runtime.hexdigest(), "size": offset, "elfBuildId": build_id(image)},
            "packages": packages,
            "payloadOrigins": origins,
            "buildSystemNotices": extra_notices,
            "commonLicenseNotices": common_licenses,
            "appImageComponents": appimage_notices,
            "noticeArchiveSha256": file_hash(notice_archive),
        }
        (output / "appimage-inventory.json").write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("appimage", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    inventory(args.appimage.resolve(strict=True), args.output)


if __name__ == "__main__":
    main()
