"""Lecture d'un seul fichier dans une archive ZIP distante, sans tout télécharger."""

import copy
import io
import struct
import subprocess
import tempfile
import time
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor

AGENT = {"User-Agent": "dust-bench"}


def fetch(url, start=None, end=None, tries=4):
    """Octets [start, end[ d'une adresse. Reprend là où une réponse s'est arrêtée."""
    got = b""
    for attempt in range(tries):
        headers = dict(AGENT)
        if start is not None:
            headers["Range"] = f"bytes={start + len(got)}-{end - 1}"
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as r:
                if start is not None and r.status != 206:
                    raise OSError("lecture partielle refusée par le serveur")
                while chunk := r.read(1 << 20):
                    got += chunk
            if start is None or len(got) == end - start:
                return got
        except OSError:
            if attempt == tries - 1:
                raise
        if start is None:
            got = b""
        time.sleep(2 * (attempt + 1))
    raise OSError(f"lecture incomplète : {url}")


class Remote(io.RawIOBase):
    def __init__(self, url):
        request = urllib.request.Request(url, headers=AGENT, method="HEAD")
        for attempt in range(4):
            try:
                with urllib.request.urlopen(request, timeout=60) as r:
                    self.url, self.size = r.url, int(r.headers["Content-Length"])
                break
            except OSError:
                if attempt == 3:
                    raise
                time.sleep(2 * (attempt + 1))
        self.at, self.start, self.block = 0, 0, b""

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, offset, whence=0):
        self.at = (0, self.at, self.size)[whence] + offset
        return self.at

    def load(self, start, length):
        self.start = max(0, start)
        self.block = fetch(self.url, self.start, min(self.size, self.start + length))

    def read(self, n=-1):
        n = self.size - self.at if n < 0 else min(n, self.size - self.at)
        if n <= 0:
            return b""
        if not (self.start <= self.at and self.at + n <= self.start + len(self.block)):
            self.load(self.at, max(n, 1 << 18))
        i = self.at - self.start
        self.at += n
        return self.block[i : i + n]


def deflate64(block, info):
    """zipfile ignore cette compression, l'outil unzip la connaît et contrôle le CRC."""
    start = 30 + sum(struct.unpack("<HH", block[26:30]))
    sizes = (info.CRC, info.compress_size, info.file_size)
    local = struct.pack("<4s5H3L2H", b"PK\3\4", 21, 0, 9, 0, 33, *sizes, 1, 0) + b"a"
    data = local + block[start : start + info.compress_size]
    table = struct.pack("<4s6H3L5H2L", b"PK\1\2", 21, 21, 0, 9, 0, 33, *sizes, 1, 0, 0, 0, 0, 0, 0) + b"a"
    end = struct.pack("<4s4H2LH", b"PK\5\6", 0, 0, 1, 1, len(table), len(data), 0)
    with tempfile.NamedTemporaryFile(suffix=".zip") as file:
        file.write(data + table + end)
        file.flush()
        return subprocess.run(["unzip", "-p", file.name], capture_output=True, check=True).stdout


class RemoteZip:
    def __init__(self, url):
        self.file = Remote(url)
        self.file.load(self.file.size - (1 << 20), 1 << 20)  # La table est à la fin.

    def names(self):
        return zipfile.ZipFile(copy.copy(self.file)).namelist()

    def read(self, name):
        """Un seul échange par fichier. Le CRC est contrôlé par zipfile."""
        file = copy.copy(self.file)
        archive = zipfile.ZipFile(file)
        info = archive.getinfo(name)
        file.load(info.header_offset, info.compress_size + 4096)
        return deflate64(file.block, info) if info.compress_type == 9 else archive.read(name)

    def read_all(self, names, workers=4):
        """Quelques lectures à la fois : le débit est limité par connexion."""
        with ThreadPoolExecutor(workers) as pool:
            return list(pool.map(self.read, names))
