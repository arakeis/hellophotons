#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
system="$(uname -s)"
target_dir="${CARGO_TARGET_DIR:-target}"
case "$system" in
  Darwin)
    current="${1:-target/debug/bundle/macos/HelloPhotons - V1 candidate.app}"
    test -x "$current/Contents/MacOS/hellophotons"
    ;;
  Linux)
    current="${1:?Indiquer l’AppImage installée de version 0.1.0}"
    update="${2:?Indiquer l’AppImage de mise à jour de version 0.1.1}"
    test -x "$current"
    test -x "$update"
    ;;
  *) echo "Ce scénario couvre les bundles macOS et AppImage." >&2; exit 1 ;;
esac
fixture="$(mktemp -d "${TMPDIR:-/tmp}/hp-signed-update.XXXXXXXX")"
server_pid=""
cleanup() {
  if [[ -n "$server_pid" ]]; then kill "$server_pid" 2>/dev/null || true; fi
  rm -r -- "$fixture"
}
trap cleanup EXIT

name="HelloPhotons - Update smoke"
mkdir -p "$fixture/installed"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj '/CN=HelloPhotons Update Test CA' \
  -keyout "$fixture/ca.key" -out "$fixture/ca.pem" >/dev/null 2>&1
openssl req -new -newkey rsa:2048 -nodes -subj '/CN=127.0.0.1' \
  -keyout "$fixture/server.key" -out "$fixture/server.csr" >/dev/null 2>&1
printf '%s\n' 'subjectAltName=IP:127.0.0.1' 'extendedKeyUsage=serverAuth' > "$fixture/leaf.ext"
openssl x509 -req -days 1 -in "$fixture/server.csr" -CA "$fixture/ca.pem" -CAkey "$fixture/ca.key" \
  -CAcreateserial -extfile "$fixture/leaf.ext" -out "$fixture/server.pem" >/dev/null 2>&1

npm --prefix app run tauri signer generate -- --ci --password "" --write-keys "$fixture/updater.key" >/dev/null
if [[ "$system" == Darwin ]]; then
  ditto "$current" "$fixture/installed/$name.app"
  python3 - "$fixture" "$name" <<'PY'
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
(root / "tauri-smoke.json").write_text(json.dumps({
    "version": "0.1.1",
    "productName": sys.argv[2],
    "identifier": "fr.boostedminds.hellophotons.updatetest",
    "bundle": {"macOS": {"signingIdentity": "-"}, "createUpdaterArtifacts": True},
    "plugins": {"updater": {
        "pubkey": (root / "updater.key.pub").read_text().strip(),
        "endpoints": ["https://127.0.0.1/valid.json"],
        "requireSignedVersion": True,
    }},
}))
PY
  TAURI_SIGNING_PRIVATE_KEY="$fixture/updater.key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
    npm --prefix app run tauri build -- --debug --bundles app \
    --config "$fixture/tauri-smoke.json"
  artifact=update.tar.gz
  cp "$target_dir/debug/bundle/macos/$name.app.tar.gz" "$fixture/$artifact"
  cp "$target_dir/debug/bundle/macos/$name.app.tar.gz.sig" "$fixture/$artifact.sig"
  profile=()
else
  artifact=update.AppImage
  cp -p "$current" "$fixture/installed/HelloPhotons.AppImage"
  cp -p "$update" "$fixture/$artifact"
  npm --prefix app run tauri signer sign -- --private-key-path "$fixture/updater.key" \
    --password "" --app-version 0.1.1 "$fixture/$artifact" >/dev/null
  profile=(--release)
fi

python3 - "$fixture" "$artifact" <<'PY' &
import functools
import http.server
import json
import platform
import shutil
import ssl
import sys
from pathlib import Path

root = Path(sys.argv[1])
artifact = sys.argv[2]
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=root)
with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(root / "server.pem", root / "server.key")
    server.socket = tls.wrap_socket(server.socket, server_side=True)
    endpoint = f"https://127.0.0.1:{server.server_port}"
    arch = "aarch64" if platform.machine() in ("arm64", "aarch64") else "x86_64"
    target = f"{platform.system().lower()}-{arch}"
    signature = (root / f"{artifact}.sig").read_text().strip()
    tampered = f"tampered-{artifact}"
    shutil.copyfile(root / artifact, root / tampered)
    with (root / tampered).open("r+b") as output:
        output.seek(-1, 2)
        original = output.read(1)
        output.seek(-1, 2)
        output.write(bytes([original[0] ^ 1]))
    for channel, version, payload in [
        ("valid", "0.1.1", artifact),
        ("old", "0.1.0", artifact),
        ("wrong-version", "0.1.2", artifact),
        ("tampered", "0.1.1", tampered),
    ]:
        (root / f"{channel}.json").write_text(json.dumps({
            "version": version,
            "platforms": {target: {
                "signature": signature,
                "url": f"{endpoint}/{payload}",
            }},
        }))
    (root / "ready").write_text(endpoint)
    server.serve_forever()
PY
server_pid=$!
for ((attempt=0; attempt<50; attempt++)); do
  [[ -s "$fixture/ready" ]] && break
  kill -0 "$server_pid"
  sleep 0.1
done
HP_UPDATE_TEST_DIR="$fixture" HP_UPDATE_TEST_ENDPOINT="$(cat "$fixture/ready")" \
  cargo test --locked -p hellophotons --test signed_update "${profile[@]}" -- --ignored --nocapture
if [[ "$system" == Darwin ]]; then
  codesign --verify --deep --strict "$fixture/installed/$name.app"
fi
