#!/usr/bin/env python3
"""Tester l’archive web sous Apache macOS, en boucle locale, avec un certificat jetable."""

import http.client
from pathlib import Path
import re
import socket
import ssl
import subprocess
import sys
import tempfile
import time
from zipfile import ZipFile


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def verify(root):
    web = root / "site"
    subprocess.run([sys.executable, Path(__file__).with_name("stage-website.py"), root / "site.zip"], check=True)
    with ZipFile(root / "site.zip") as archive:
        archive.extractall(web)
    page = (web / "index.html").read_text(encoding="utf-8")
    package, = re.findall(r'<a\b[^>]*\bid="intel"[^>]*\bhref="(/downloads/[^"]+\.dmg)"', page)
    sample = web / package[1:]
    sample.parent.mkdir()
    sample.write_bytes(b"test dmg")
    (web / "compteur").mkdir()
    (web / "compteur/telechargement.php").write_bytes(b"compteur")
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1,DNS:www.hellophotons.org,DNS:hellophotons.org",
                    "-keyout", "test.key", "-out", "test.pem"], cwd=root, check=True, stderr=subprocess.PIPE)
    plain, tls = port(), port()
    modules = "mpm_event unixd authz_core dir mime rewrite headers socache_shmcb ssl".split()
    config = root / "httpd.conf"
    config.write_text("\n".join(f"LoadModule {m}_module /usr/libexec/apache2/mod_{m}.so" for m in modules) + f"""
ServerName www.hellophotons.org
Listen 127.0.0.1:{plain}
Listen 127.0.0.1:{tls}
DefaultRuntimeDir {root}
Mutex file:{root}
PidFile {root}/httpd.pid
ErrorLog {root}/apache.log
DocumentRoot {web}
DirectoryIndex index.html
TypesConfig /etc/apache2/mime.types
<Directory {web}>
    Options FollowSymLinks
    AllowOverride All
    Require all granted
</Directory>
<VirtualHost 127.0.0.1:{tls}>
    ServerName www.hellophotons.org
    ServerAlias hellophotons.org
    SSLEngine on
    SSLCertificateFile {root}/test.pem
    SSLCertificateKeyFile {root}/test.key
</VirtualHost>
""")
    context = ssl.create_default_context(cafile=str(root / "test.pem"))
    context.maximum_version = ssl.TLSVersion.TLSv1_2  # LibreSSL de l’Apache livré avec macOS.
    server = subprocess.Popen(["/usr/sbin/httpd", "-DFOREGROUND", "-f", config])
    try:
        for _ in range(60):
            try:
                with socket.create_connection(("127.0.0.1", plain), timeout=1):
                    break
            except OSError:
                if server.poll() is not None:
                    raise RuntimeError((root / "apache.log").read_text())
                time.sleep(0.1)
        for host in ("hellophotons.org", "www.hellophotons.org"):
            for path in ("/", "/app-versions.json", "/absent", package, package + "?fichier=1"):
                headers = {"Host": host, "X-Forwarded-Proto": "https"}
                conn = http.client.HTTPConnection("127.0.0.1", plain, timeout=5)
                conn.request("GET", path, headers=headers)
                response = conn.getresponse()
                assert response.status == 308, (path, response.status, response.read()[:100])
                assert response.getheader("Location") == "https://" + host + path
                assert not response.getheader("Strict-Transport-Security")
                conn.close()
                conn = http.client.HTTPSConnection("127.0.0.1", tls, context=context, timeout=5)
                conn.request("GET", path, headers=headers)
                response = conn.getresponse()
                data = response.read()
                assert response.status == (404 if path == "/absent" else 200), (path, response.status)
                assert response.getheader("Strict-Transport-Security") == "max-age=31536000"
                if path in ("/", "/app-versions.json"):
                    assert response.getheader("Cache-Control") == "no-cache"
                if path == "/app-versions.json":
                    assert response.getheader("Content-Type").startswith("application/json")
                if path.startswith(package):
                    assert data == (b"compteur" if path == package else b"test dmg")
                conn.close()
    except Exception:
        if (root / "apache.log").exists():
            print((root / "apache.log").read_text(), file=sys.stderr)
        raise
    finally:
        server.terminate()
        server.wait(timeout=10)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="hp-apache-") as directory:
        verify(Path(directory))
    print("Apache local, 20 réponses HTTP et HTTPS validées sur les deux hôtes.")
