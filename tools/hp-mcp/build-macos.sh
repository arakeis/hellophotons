#!/bin/sh
# Reconstruire les deux exécutables locaux. Aucun client MCP n'est configuré ici.
set -eu
cd "$(dirname "$0")/../.."
work="$PWD/target/hp-mcp-build"
out="$work/HelloPhotons-MCP"
dust="$PWD/tools/dust-lab"
mkdir -p "$out"
cargo build --locked --release -p hp-mcp
cp "${CARGO_TARGET_DIR:-target}/release/hp-mcp" "$out/"
codesign --force -s - "$out/hp-mcp"
"${PYTHON:-python3}" -m PyInstaller --noconfirm --onedir -n hp-dust-detect \
  --exclude-module PySide6 --exclude-module matplotlib --exclude-module tkinter \
  --exclude-module pytest --exclude-module IPython \
  --add-data "$dust/dust-v0.npz:." --add-data "$dust/context-v2.npz:." \
  --distpath "$out" --workpath "$work/build" --specpath "$work" "$dust/mcp_dust.py"
# Le collecteur de données Astropy ajoute des jeux FITS de test inutiles au détecteur.
find "$out/hp-dust-detect/_internal/astropy" -type d -name tests -prune -exec rm -r {} +
codesign --verify --strict "$out/hp-mcp"
codesign --verify --strict "$out/hp-dust-detect/hp-dust-detect"
cp tools/hp-mcp/README.md "$out/LIRE-MOI.md"
cp LICENSE CREDITS.md "$out/"
printf 'Serveur local prêt dans %s\n' "$out"
