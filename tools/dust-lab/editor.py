"""Entrée privée de l'éditeur livré avec HelloPhotons, sans choix de fichier."""

import json
import sys
from pathlib import Path

from desktop import NAME, Application, Window
from session import Session, Source


def load_project(folder, progress):
    request = json.loads((folder / "input.json").read_text(encoding="utf-8"))
    source = Source.load(folder / "image.fits", progress)
    # Aucune ouverture à partir du nom du projet ni d'une ancienne recette.
    source.path = Path(Path(request["name"]).name or "HelloPhotons")
    previous = request.get("previous")
    model = "v4"
    if previous:
        model = "v3" if previous["version"] == 1 else previous.get("detector", "v4")
        if model not in ("v3", "v4"):
            raise ValueError("Version de détection inconnue.")
    # Une ancienne croix doit retrouver la même détection individuelle.
    session = Session(
        source, diffuse=bool(previous and previous.get("diffuse")), progress=progress, model=model,
        paired_flats=not previous or previous.get("pairedFlats", previous["version"] == 3),
    )
    if previous:
        session.replay_marks(previous.get("marks", []))
        session.select(
            c["id"]
            for c in session.candidates
            if any(
                c["sign"] == z["sign"]
                and abs(c["radius"] - z["radius"]) < 0.001
                and abs(c["x"] - z["x"]) < 0.001
                and abs(c["y"] - z["y"]) < 0.001
                for z in previous["zones"]
            )
        )
        if len(session.enabled) != len(previous["zones"]):
            raise ValueError("Impossible de retrouver la sélection précédente sur cette image.")
    return session, request.get("notifyApplied") is True


def main():
    if len(sys.argv) != 2:
        return 2
    folder = Path(sys.argv[1])
    app = Application(sys.argv[:1])
    app.setApplicationName(NAME)
    app.setStyle("Fusion")
    win = Window(project=folder)

    def loaded(result):
        session, win.notify_applied = result
        win.loaded(session)

    win.show()
    win.raise_()
    win.activateWindow()
    win.start(lambda progress: load_project(folder, progress), loaded)
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
