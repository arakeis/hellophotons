#!/usr/bin/env python3
"""Ajoute les sélections HYG 4.1 et OpenNGC aux fiches des constellations."""

import argparse
import csv
import json
import math
import re
from collections import defaultdict
from pathlib import Path

GREEK = dict(zip(
    "Alp Bet Gam Del Eps Zet Eta The Iot Kap Lam Mu Nu Xi Omi Pi Rho Sig Tau Ups Phi Chi Psi Ome".split(),
    "αβγδεζηθικλμνξοπρστυφχψω",
))
SUPERSCRIPTS = str.maketrans("0123456789", "⁰¹²³⁴⁵⁶⁷⁸⁹")
OBJECT_TYPES = {"G", "OCl", "GCl", "PN", "HII", "Neb", "EmN", "RfN", "SNR"}
# Compléments de la liste de Messier pour les entrées absentes de la colonne M d’OpenNGC.
MESSIER_COMPLEMENTS = {"UMa": {40}, "Tau": {45}, "Dra": {102}}


def magnitude(value):
    try:
        number = float(value)
    except ValueError:
        return None
    return number if math.isfinite(number) else None


def star_name(row):
    if row["proper"].strip():
        return row["proper"].strip()
    bayer, _, index = row["bayer"].partition("-")
    if bayer:
        return f"{GREEK[bayer]}{index.translate(SUPERSCRIPTS)} {row['con']}"
    if row["flam"]:
        return f"{row['flam']} {row['con']}"
    return f"HIP {row['hip']}" if row["hip"] else f"HYG {row['id']}"


def brightest_stars(source, keys):
    systems = defaultdict(dict)
    with source.open(encoding="utf-8-sig", newline="") as file:
        for row in csv.DictReader(file):
            key = row["con"]
            mag = magnitude(row["mag"])
            if key not in keys or mag is None:
                continue
            system = row["comp_primary"] or row["id"]
            item = (mag, star_name(row))
            if system not in systems[key] or item < systems[key][system]:
                systems[key][system] = item
    return {
        key: [{"name": name, "mag": mag} for mag, name in sorted(systems[key].values())[:3]]
        for key in keys
    }


def deep_sky_objects(source, keys):
    messier = {key: set(MESSIER_COMPLEMENTS.get(key, ())) for key in keys}
    deep_sky = defaultdict(list)
    with source.open(encoding="utf-8-sig", newline="") as file:
        for row in csv.DictReader(file, delimiter=";"):
            key = "Ser" if row["Const"] in {"Se1", "Se2"} else row["Const"]
            if key not in keys:
                continue
            if row["M"]:
                messier[key].add(int(row["M"]))
                continue
            # NGC 5866 figure déjà comme M 102 dans le Dragon.
            mag = magnitude(row["V-Mag"])
            match = re.fullmatch(r"(NGC|IC)0*(\d+)([A-Z]*)", row["Name"])
            if mag is None or not match or row["Type"] not in OBJECT_TYPES or row["Name"] == "NGC5866":
                continue
            prefix, number, suffix = match.groups()
            deep_sky[key].append((mag, f"{prefix} {number}{suffix}"))
    return messier, {
        key: [{"name": name, "mag": mag} for mag, name in sorted(deep_sky[key])[:2]]
        for key in keys
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("hyg", type=Path, help="Fichier CSV de HYG 4.1")
    parser.add_argument("openngc", type=Path, help="Fichier NGC.csv d’OpenNGC")
    args = parser.parse_args()
    path = Path(__file__).resolve().parents[1] / "app/wiki/constellations.json"
    constellations = json.loads(path.read_text(encoding="utf8"))
    keys = {item["key"] for item in constellations}
    stars = brightest_stars(args.hyg, keys)
    messier, deep_sky = deep_sky_objects(args.openngc, keys)
    if sorted(number for numbers in messier.values() for number in numbers) != list(range(1, 111)):
        parser.error("Le catalogue de Messier doit contenir exactement les numéros 1 à 110.")
    if any(len(stars[key]) != 3 or not deep_sky[key] for key in keys) or len(keys) != 88:
        parser.error("Sélection incomplète pour les 88 constellations.")
    for item in constellations:
        key = item["key"]
        item["objects"] = [f"M {number}" for number in sorted(messier[key])]
        item["stars"] = stars[key]
        item["deepSky"] = deep_sky[key]
    path.write_text(json.dumps(constellations, indent=2, ensure_ascii=False) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
