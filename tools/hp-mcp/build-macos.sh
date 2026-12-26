#!/bin/sh
# Reconstruire le serveur local. Aucun client MCP n'est configuré ici.
set -eu
cd "$(dirname "$0")/../.."
work="$PWD/target/hp-mcp-build"
out="$work/HelloPhotons-MCP"
rm -rf "$out"
mkdir -p "$out"
cargo build --locked --release -p hp-mcp
cp "${CARGO_TARGET_DIR:-target}/release/hp-mcp" "$out/"
codesign --force -s - "$out/hp-mcp"
codesign --verify --strict "$out/hp-mcp"
cp tools/hp-mcp/README.md "$out/LIRE-MOI.md"
cp LICENSE CREDITS.md crates/hp-dust-detect/LICENSE-SCIPY.txt "$out/"
printf 'Serveur local prêt dans %s\n' "$out"
