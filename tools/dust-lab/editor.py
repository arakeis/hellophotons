"""Entrée privée de l'éditeur livré avec HelloPhotons, sans choix de fichier."""

import json
import sys
from pathlib import Path

from desktop import NAME, Application, Window
from qt_language import configure_language
from session import Session, Source
from dust_messages import DustValueError


def read_request(folder):
    try:
        request = json.loads((folder / "input.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        raise DustValueError("dust.error.request") from None
    if not isinstance(request, dict) or not isinstance(request.get("name"), str):
        raise DustValueError("dust.error.request")
    return request


def load_project(folder, progress, *, request=None):
    if request is None:
        request = read_request(folder)
    source = Source.load(folder / "image.fits", progress)
    # Aucune ouverture à partir du nom du projet ni d'une ancienne recette.
    source.path = Path(Path(request["name"]).name or "HelloPhotons")
    previous = request.get("previous")
    model = "v4"
    if previous:
        model = "v3" if previous["version"] == 1 else previous.get("detector", "v4")
        if model not in ("v3", "v4"):
            raise DustValueError("dust.error.detectorVersion")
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
            raise DustValueError("dust.error.previousSelection")
    return session, request.get("notifyApplied") is True


def main():
    if len(sys.argv) != 2:
        return 2
    folder = Path(sys.argv[1])
    app = Application(sys.argv[:1])
    app.setApplicationName(NAME)
    app.setStyle("Fusion")
    try:
        request = read_request(folder)
    except DustValueError as exc:
        request = None
        request_error = exc
    configure_language(app, parent_language=request.get("uiLanguage") if request else None)
    win = Window(project=folder)

    def loaded(result):
        session, win.notify_applied = result
        win.loaded(session)

    win.show()
    win.raise_()
    win.activateWindow()
    def run(progress):
        if request is None:
            raise request_error
        return load_project(folder, progress, request=request)

    win.start(run, loaded)
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
