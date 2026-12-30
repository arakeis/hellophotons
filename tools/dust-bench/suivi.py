"""Suit les entraînements en direct dans le Terminal. Ctrl+C pour quitter.

Usage : suivi.py [--once]

Lit les journaux de target/diagnostics/dust-train. Un journal reçoit une mesure
tous les dixièmes : entre deux, l'avancement est estimé d'après la vitesse.
"""

import re
import sys
import time
from pathlib import Path

LOGS = Path(__file__).resolve().parents[2] / "target/diagnostics/dust-train"
LINE = re.compile(r"^ *(\d+) écart ([\d.]+)  (\d+) s$", re.M)
RECENT = 12 * 3600


def state(text, age):
    """Avancement d'un journal modifié il y a `age` secondes, ou None avant la première mesure."""
    points = [(int(a), float(b), int(c)) for a, b, c in LINE.findall(text)]
    if not points:
        return None
    total, (step, gap, spent) = 10 * points[0][0], points[-1]
    pace = spent / step
    done = step >= total or "paramètres" in text
    guess = total if done else min(step + age / pace, step + total / 10, total)
    late = not done and age > 2.5 * total / 10 * pace
    return dict(total=total, step=step, gap=gap, first=points[0][1], done=done, late=late, share=guess / total, left=(total - guess) * pace)


def bar(share, width=30):
    full = int(share * width)
    return "█" * full + "░" * (width - full)


def screen(now):
    rows = []
    for path in sorted(LOGS.glob("*.log"), key=lambda p: p.stat().st_mtime, reverse=True):
        age = now - path.stat().st_mtime
        if age > RECENT:
            continue
        text = path.read_text(errors="replace")
        s = state(text, age)
        if s is None:
            if " ciels" in text:
                rows.append(f"  {path.stem:6} démarre, première mesure à 10 %")
            continue
        end = "terminé" if s["done"] else "ne donne plus de nouvelles" if s["late"] else f"environ {max(1, round(s['left'] / 60))} min"
        rows.append(f"  {path.stem:6} {bar(s['share'])} {s['share']:4.0%}  {end:27} écart {s['first']:.2f} → {s['gap']:.2f}")
    head = f"Entraînements HelloPhotons · {time.strftime('%H:%M:%S', time.localtime(now))}"
    foot = "L'écart doit baisser. Il ne dit pas si les poussières sont trouvées : seule la note le dit."
    return "\n".join([head, "", *(rows or ["  Aucun entraînement récent."]), "", foot])


if __name__ == "__main__":
    if "--once" in sys.argv:
        print(screen(time.time()))
    else:
        try:
            while True:
                print("\033[2J\033[H" + screen(time.time()), flush=True)
                time.sleep(2)
        except KeyboardInterrupt:
            print()
