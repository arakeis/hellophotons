#!/bin/sh
# Double-clic depuis le Finder : ouvre la page de validation.
cd "$(dirname "$0")" || exit 1
python="${DUST_PYTHON:-../../target/diagnostics/dust-desktop/env/bin/python3}"
# Ajoute les morceaux des flats arrivés depuis la dernière fois.
"$python" crops.py && exec "$python" validate.py
