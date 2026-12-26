"""Comparer les réglages et les sessions Rust (hp-dust-detect) à l'éditeur Python.

cargo build --release -p hp-dust-detect --example session
python compare_session.py image.fits
python compare_session.py --project projet.hellophotons   # rouvrir une sélection enregistrée
"""

import argparse
import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

import tuning
from feedback import can_replay, packet
from feedback_format import decode, pack
from image_io import read_image
from session import Session, Source

ROOT = Path(__file__).resolve().parents[2]
CONTROLS = [
    {}, dict(power=1), dict(power=60), dict(power=150), dict(soft=0), dict(soft=75, inner=0.0),
    dict(inner=0.5), dict(power=130, soft=40, inner=0.9), dict(sign="dark"), dict(sign="bright", power=80),
    dict(sign="bright", inner=0.3, soft=10), dict(power=151), dict(soft=76), dict(inner=1.0),
]


def settings(base, change):
    """Le bord intérieur est donné en part du rayon, comme dans le banc Rust."""
    controls = tuning.settings(base) | change
    if "inner" in change:
        controls["inner"] = change["inner"] * base["radius"]
    return controls


def attempt(action):
    try:
        return action()
    except ValueError:
        return None


def rust(image, pattern, **request):
    """Le banc Rust relit les mêmes pixels et rend ses mesures et ses images corrigées."""
    h, w = image.shape[-2:]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        np.ascontiguousarray(image, dtype="<f4").tofile(tmp / "pixels.bin")
        request |= dict(pixels=str(tmp / "pixels.bin"), out=str(tmp), width=w, height=h, pattern=pattern)
        (tmp / "request.json").write_text(json.dumps(request))
        program = ROOT / "target/release/examples/session"
        run = subprocess.run([program, tmp / "request.json"], check=True, stdout=subprocess.PIPE)
        images = {p.stem: np.fromfile(p, "<f4").reshape(image.shape)
                  for p in tmp.glob("*-*.bin")}
        found = json.loads(run.stdout)
        for lot in [lot for saved in found["reopened"] for lot in saved.get("lots", [])]:
            if "file" in lot:
                lot["body"] = Path(lot["file"]).read_bytes()
        return found, images


def gap(a, b, path=""):
    """Plus grand écart entre deux recettes. Un champ absent vaut nul, faux ou vide."""
    if isinstance(a, dict) or isinstance(b, dict):
        a, b = a or {}, b or {}
        return max((gap(a.get(k), b.get(k), f"{path}.{k}") for k in a | b), default=(0.0, ""))
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return max((gap(u, v, f"{path}[{i}]") for i, (u, v) in enumerate(zip(a, b))), default=(0.0, ""))
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return float(abs(a - b)), path
    return (0.0 if a == b or not (a or b) else float("inf")), f"{path} {a!r} / {b!r}"


def scenario(session):
    """Gestes d'une vraie séance : régler, déplacer, agrandir, pointer, décocher, annuler."""
    h, w = session.source.data.shape[-2:]
    steps = []
    for z in session.candidates[:4]:
        i, x, y, r = z["id"], z["x"], z["y"], z["radius"]
        steps += [
            dict(do="tune", id=i, at=[x, y, r], method="measured", controls=dict(power=60)),
            dict(do="recenter", id=i, at=[x + 0.05 * r, y, 0]),
            dict(do="tune", id=i, at=[x, y, r], controls=dict(power=120, soft=40, inner=0.5)),
            dict(do="resize", id=i, at=[x, y, 1.1 * r]),
            dict(do="undo"),
            dict(do="enable", id=i, on=i % 2 == 1),
        ]
    for n, (u, v) in enumerate([(0.31, 0.62), (0.5, 0.45), (0.72, 0.2), (0.15, 0.85)]):
        at = [round(u * w), round(v * h), 60 + 15 * n]
        steps += [
            dict(do="point", at=at),
            dict(do="measure", at=at, name="ABCD"[n]),
            dict(do="tune", at=at, name="EFGH"[n], controls=dict(power=80, sign="bright")),
        ]
    # Au bord de l'image, avec un seul côté manquant.
    steps += [dict(do="tune", at=[w - 40, h // 2, 70], method="manual", name="Z", controls={}), dict(do="undo"),
              dict(do="tune", at=[w - 40, h // 2, 70], method="manual", name="Z", controls=dict(soft=60))]
    return steps


def play(session, step):
    at, i = step.get("at"), step.get("id")
    kind = step["do"]
    if kind == "point":
        return session.point(*at[:2])["id"]
    if kind == "measure":
        return session.measure_marker(*at, name=step["name"])
    if kind == "recenter":
        return session.recenter(i, *at[:2])
    if kind == "resize":
        return session.recenter(i, *at[:2], radius=at[2])
    if kind == "tune":
        def tune():
            base, method = session.proposal(i, *at, method=step.get("method"))
            return session.keep(base, method, settings(base, step["controls"]), name=step.get("name"))
        return attempt(tune)
    if kind == "enable":
        session.select(session.enabled | {i} if step["on"] else session.enabled - {i})
        return True
    return session.undo_point() is not None


class Report:
    failed = False

    def line(self, name, values, limit, unit=""):
        worst = max(values, default=(0.0, ""))
        wrong = worst[0] > limit
        self.failed |= wrong
        print(f"  {'DIFFÉRENT' if wrong else 'identique'} · {name} : {len(values)} contrôles, "
              f"écart max {worst[0]:.2e}{unit}{' ' + worst[1] if wrong else ''}")


def compare_image(path, report):
    source = Source.load(path, lambda _m: None)
    session = Session(source)
    h, w = source.data.shape[-2:]
    print(f"{path.name} · {w} × {h} · {len(session.candidates)} zones")
    places = [[w * u, h * v, r] for u, v, r in
              [(0.31, 0.62, 60), (0.5, 0.45, 120), (0.72, 0.2, 21), (0.02, 0.5, 90), (0.5, 0.99, 80), (0.01, 0.01, 60)]]
    manual = [attempt(lambda at=at: tuning.manual(Empty(session), 1, *at)) for at in places]
    bases = session.candidates + [z for z in manual if z]
    cases = [dict(base=b, controls=c) for b in bases for c in CONTROLS]
    steps = scenario(session)
    expected, selections = [], []
    for step in steps:
        answer = play(session, step)
        # Copier maintenant : la suite du scénario modifie les mêmes dictionnaires.
        expected.append(json.loads(json.dumps(dict(answer=answer, selection=session.selection()))))
    selections.append(expected[-1]["selection"])
    found, images = rust(source.data, source.pattern, adjust=cases, manual=places, steps=steps, selections=selections)
    report.line("propositions manuelles", [gap(a, b) for a, b in zip(manual, found["manual"])], 1e-6)
    adjusted = [dict(zone=attempt(lambda c=c: tuning.adjust(c["base"], **settings(c["base"], c["controls"]))),
                     max=tuning.max_power(c["base"])) for c in cases]
    report.line("réglages", [gap(a, b) for a, b in zip(adjusted, found["adjust"])], 1e-12)
    refused = sum(e["answer"] in (None, False) for e in expected)
    report.line(f"séance de {len(steps)} gestes dont {refused} refusés",
                [gap(a, b) for a, b in zip(expected, found["steps"])], 1e-3)
    # Un repère posé sur un cœur de galaxie arrête l'ajustement sur sa borne, à 0,01 % près.
    report.line("pixels de la séance", [pixels(session.result, images["steps-0"])], 2e-4)
    report.line("séance Python rouverte en Rust", [pixels(session.result, images["reopen-0"])], 0)
    share = Session(source)
    share.select(share.enabled - {1})
    again, _ = rust(source.data, source.pattern, selections=[share.selection()])
    for name, chosen, lots in [("séance", session, found["reopened"][0]["lots"]),
                               ("proposition, point 1 décoché", share, again["reopened"][0]["lots"])]:
        compare_lots(name, chosen, lots, report)
    # Sans ces gestes, l'annulation serait perdue à la réouverture.
    report.line("ses gestes", [gap(session.marks, found["reopened"][0]["selection"]["marks"])], 1e-3)


def compare_lots(name, session, lots, report):
    """Le lot Rust, relu par le récepteur, contre celui du client Python."""
    expected = attempt(lambda: packet(session, integrated=True, consent=True))
    if expected is None or "refused" in lots[0]:
        report.failed |= expected is not None or "refused" not in lots[0]
        print(f"  partage · {name} : {lots[0].get('refused')} en Rust, {'accepté' if expected else 'refusé'} en Python")
        return
    meta, planes = decode(expected)
    for lot, replay in zip(lots, (can_replay, None)):
        media, body = pack(expected, replay=replay)
        found, sent = decode(lot["body"], lot["media"])
        report.failed |= media != lot["media"]
        kind = lot["media"].rpartition("-")[2]
        report.line(f"partage · {name} · {kind}, {len(lot['body']) / 1e6:.2f} Mo en {lot['ms']} ms "
                    f"(Python {len(body) / 1e6:.2f} Mo) · mesures", [gap(meta, found)], 1e-3)
        report.line("  pixels reçus", [(0.0 if sent == planes else float("inf"), "octets")], 0)


class Empty:
    """Une session sans zone, pour comparer les seules propositions manuelles."""

    def __init__(self, session):
        self.source, self.display, self.candidates = session.source, session.display, []


def pixels(a, b):
    """Écart relatif. Deux pixels non numériques au même endroit sont identiques."""
    if np.array_equal(a, b, equal_nan=True):
        return 0.0, ""
    return float(np.nanmax(np.abs(a - b) / np.maximum(np.abs(a), 1e-6))), "pixels"


def project(path):
    """Dernière correction des poussières d'un projet, avec les images d'avant et d'après."""
    with open(path, "rb") as f:
        manifest = json.loads(f.read(struct.unpack("<Q", f.read(16)[8:])[0]))
        blobs = []
        while size := f.read(8):
            blobs.append((f.tell(), struct.unpack("<Q", size)[0]))
            f.seek(blobs[-1][1], 1)

        def image(state):
            at, size = blobs[state["image"]["index"]]
            f.seek(at)
            with tempfile.TemporaryDirectory() as tmp:
                file = Path(tmp) / "image.xisf"
                file.write_bytes(f.read(size))
                return read_image(file)[0]

        before = None
        for state in manifest["states"]:
            saved = next((e["params"] for e in state["recipe"]["entries"] if e["process"] == "dust.v1"), None)
            if saved and before:
                return saved, image(before), image(state)
            if not state["stretched"]:
                before = state
    raise SystemExit(f"{path} : aucune correction des poussières avec son image d'origine.")


def compare_project(path, report):
    saved, before, after = project(path)
    found, images = rust(before, None, selections=[saved])
    result = found["reopened"][0]
    print(f"{path.name} · recette {saved['version']} · {len(saved['zones'])} zones, {len(saved.get('marks', []))} gestes")
    if "refused" in result:
        report.failed = True
        print("  REFUSÉ", result["refused"])
        return
    fresh = result["selection"]
    print(f"  rouvert en {result['ms']} ms, {result['found']} zones dans la liste")
    report.line("zones", [gap(saved["zones"], fresh["zones"])], 0)
    report.line("gestes", [gap(saved.get("marks", []), fresh["marks"])], 1e-3)
    report.line("pixels du projet", [pixels(after, images["reopen-0"])], 0)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("files", type=Path, nargs="+")
    p.add_argument("--project", action="store_true")
    args = p.parse_args()
    report = Report()
    for file in args.files:
        (compare_project if args.project else compare_image)(file, report)
    sys.exit(report.failed)


if __name__ == "__main__":
    main()
