#!/bin/sh
# Double-clic depuis le Finder : quelles poussières se voient dans de vrais ciels ?
cd "$(dirname "$0")" || exit 1
python="${DUST_PYTHON:-../../target/diagnostics/dust-desktop/env/bin/python3}"
exec "$python" validate.py --sky
