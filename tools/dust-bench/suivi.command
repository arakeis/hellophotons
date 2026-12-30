#!/bin/sh
# Double-clic depuis le Finder : suit les entraînements en direct.
cd "$(dirname "$0")" || exit 1
exec python3 suivi.py
