#!/usr/bin/env python3
"""Associer un inventaire d’AppImage aux sources d’un instantané Ubuntu signé."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import http.client
import json
import lzma
from pathlib import Path, PurePosixPath
import re
import subprocess
import time
from urllib.parse import quote
from urllib.error import URLError
from urllib.request import urlopen


def fetch(url):
    with urlopen(url, timeout=30) as response:
        return response.read()


def records(document):
    for paragraph in document.split("\n\n"):
        fields = {}
        for line in paragraph.splitlines():
            if line[:1].isspace():
                fields[key] += "\n" + line.strip()
            else:
                key, _, value = line.partition(":")
                fields[key] = value.lstrip()
        if fields:
            yield fields


def checksums(field):
    return {
        name: (digest, int(size))
        for digest, size, name in (line.split() for line in field.splitlines() if line)
    }


def source_index(base, suite, keyring, wanted, evidence):
    url = f"{base}/dists/{suite}"
    release_file = evidence / f"{suite}.InRelease"
    release_file.write_bytes(fetch(f"{url}/InRelease"))
    verified = subprocess.check_output(
        ["gpgv", "--keyring", str(keyring), "--output", "-", str(release_file)],
    )
    release = next(records(verified.decode("utf-8")))
    if release["Suite"] != suite:
        raise ValueError(f"Suite inattendue dans {release_file.name}.")
    signed_indexes = checksums(release["SHA256"])
    result = {}
    for component in ("main", "universe", "restricted", "multiverse"):
        path = f"{component}/source/Sources.xz"
        digest, size = signed_indexes[path]
        data = fetch(f"{url}/{path}")
        if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"L’index {suite}/{path} diffère de l’index signé.")
        for source in records(lzma.decompress(data).decode("utf-8")):
            key = source["Package"], source["Version"]
            if key not in wanted:
                continue
            directory = PurePosixPath(source["Directory"])
            if directory.parts[0] != "pool" or ".." in directory.parts:
                raise ValueError(f"Chemin de source inattendu pour {key}.")
            files = []
            for name, (file_digest, file_size) in checksums(source["Checksums-Sha256"]).items():
                if PurePosixPath(name).name != name or name in (".", ".."):
                    raise ValueError(f"Nom de fichier source inattendu pour {key}.")
                files.append({
                    "name": name, "size": file_size, "sha256": file_digest,
                    "url": f"{base}/{quote(str(directory))}/{quote(name)}",
                })
            if not any(item["name"].endswith(".dsc") for item in files):
                raise ValueError(f"Descripteur .dsc absent pour {key}.")
            result[key] = {
                "source": key[0], "version": key[1], "suite": suite,
                "indexPath": path, "indexSha256": digest, "files": files,
            }
    return result


def verify_source_file(item):
    for delay in (0, 1, 3):
        if delay:
            time.sleep(delay)
        digest = hashlib.sha256()
        size = 0
        try:
            with urlopen(item["url"], timeout=45) as response:
                while block := response.read(1024 * 1024):
                    size += len(block)
                    if size > item["size"]:
                        break
                    digest.update(block)
        except (URLError, OSError, http.client.HTTPException) as error:
            reason = str(error)
            continue
        if size == item["size"] and digest.hexdigest() == item["sha256"]:
            return {**item, "verified": True}
        reason = "La taille ou l’empreinte SHA-256 diffère de l’index signé."
    return {**item, "verified": False, "error": reason}


def verify_downloads(result, output):
    files = {}
    for source in result["sources"]:
        for item in source["files"]:
            if item["url"] in files and item != files[item["url"]]:
                raise ValueError(f"Empreintes contradictoires pour {item['url']}.")
            files[item["url"]] = item
    with ThreadPoolExecutor(max_workers=8) as executor:
        checked = list(executor.map(verify_source_file, (files[url] for url in sorted(files))))
    count = sum(item["verified"] for item in checked)
    evidence = {key: result[key] for key in ("appImage", "sha256", "series", "snapshot", "missing")}
    evidence["files"] = checked
    (output / "appimage-source-downloads.json").write_text(
        json.dumps(evidence, indent=2, ensure_ascii=False) + "\n", encoding="utf-8",
    )
    print(f"{count}/{len(checked)} fichiers sources téléchargés et vérifiés.", flush=True)
    return count == len(checked)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inventory", type=Path)
    parser.add_argument("series")
    parser.add_argument("snapshot")
    parser.add_argument("output", type=Path)
    parser.add_argument("--keyring", type=Path, default=Path("/usr/share/keyrings/ubuntu-archive-keyring.gpg"))
    parser.add_argument(
        "--verify-downloads", action="store_true",
        help="Vérifier le contenu de chaque URL contre son empreinte signée, sans extraire les archives.",
    )
    args = parser.parse_args()
    if not re.fullmatch(r"[a-z]+", args.series) or not re.fullmatch(r"\d{8}T\d{6}Z", args.snapshot):
        parser.error("Indiquer une série Ubuntu et un instantané au format AAAAMMJJThhmmssZ.")
    inventory = json.loads(args.inventory.read_text(encoding="utf-8"))
    wanted = {
        (match["source"], match["sourceVersion"])
        for origin in inventory["payloadOrigins"] for match in origin.get("matches", [])
    }
    if not wanted:
        parser.error("L’inventaire ne contient aucune correspondance avec un paquet de build.")
    base = f"https://snapshot.ubuntu.com/ubuntu/{args.snapshot}"
    keyring = args.keyring.resolve(strict=True)
    args.output.mkdir(parents=True, exist_ok=True)
    suites = (args.series, f"{args.series}-updates", f"{args.series}-security", f"{args.series}-backports")
    with ThreadPoolExecutor(max_workers=len(suites)) as executor:
        jobs = [executor.submit(source_index, base, suite, keyring, wanted, args.output) for suite in suites]
        indexes = [job.result() for job in jobs]
    sources = {}
    for index in indexes:
        for key, source in index.items():
            if key in sources and sources[key]["files"] != source["files"]:
                raise ValueError(f"Plusieurs contenus signés ont été trouvés pour {key}.")
            sources.setdefault(key, source)
    missing = [{"source": name, "version": version} for name, version in sorted(wanted - sources.keys())]
    result = {
        "appImage": inventory["appImage"], "sha256": inventory["sha256"],
        "series": args.series, "snapshot": args.snapshot,
        "sources": [sources[key] for key in sorted(sources)], "missing": missing,
    }
    (args.output / "appimage-ubuntu-sources.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"{len(sources)}/{len(wanted)} versions sources trouvées dans les index signés.", flush=True)
    checked = not args.verify_downloads or verify_downloads(result, args.output)
    return bool(missing) or not checked


if __name__ == "__main__":
    raise SystemExit(main())
