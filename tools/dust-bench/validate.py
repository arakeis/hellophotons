"""Page locale de validation : un morceau d'image, une question.

Usage : validate.py [--sky] [--port 8741] [--no-open]

Les réponses vont dans validation/crops.json. Si validation/review.json liste des
morceaux à revoir, la page ne montre qu'eux, sans rappeler la première réponse. Le serveur n'écoute que ce Mac et
ne sert que la page et les morceaux préparés par crops.py.

--sky montre les morceaux de vrais ciels préparés par skycrops.py. Ses réponses
vont dans validation/sky.json, sans toucher aux autres.
"""

import argparse
import errno
import json
import os
import tempfile
import threading
import webbrowser
from datetime import datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import skycrops
from crops import ANSWERS, TARGET
from flats import HERE

REPLIES = ("yes", "no", "unsure")


def check(answer, crop):
    """La réponse garde sa position : elle reste lisible si les morceaux changent."""
    if answer["reply"] not in REPLIES:
        raise ValueError("réponse refusée")
    where = {k: crop[k] for k in ("flat", "stack", "x", "y", "r") if k in crop}
    return dict(**where, reply=answer["reply"], saved=datetime.now().isoformat(timespec="seconds"))


class Store:
    def __init__(self, path=ANSWERS):
        self.path, self.lock = path, threading.Lock()
        self.doubts = path.with_name("review.json")

    def read(self):
        return json.loads(self.path.read_text()) if self.path.exists() else {}

    def review(self):
        """Morceaux à revoir : ceux de la liste sans réponse plus récente qu'elle."""
        if not self.doubts.exists():
            return []
        asked, answers = json.loads(self.doubts.read_text()), self.read()
        return [k for k in asked["crops"] if answers.get(k, {}).get("saved", "") <= asked["since"]]

    def save(self, key, answer):
        with self.lock:
            answers = self.read() | {key: answer}
            self.path.parent.mkdir(parents=True, exist_ok=True)
            # Remplacement en une fois : une coupure laisse l'ancien fichier intact.
            handle, temporary = tempfile.mkstemp(dir=self.path.parent, suffix=".tmp")
            with os.fdopen(handle, "w") as f:
                json.dump(answers, f, ensure_ascii=False, indent=1)
                f.flush()
                os.fsync(f.fileno())
            os.replace(temporary, self.path)


def handler(store, port, crops, command="valider.command"):
    hosts = {f"127.0.0.1:{port}", f"localhost:{port}"}
    known = {c["id"]: c for c in crops}
    # Ni la date ni le télescope : rien qui puisse souffler la réponse.
    review = [k for k in store.review() if k in known]
    shown = [{k: c[k] for k in ("id", "r", "field", "image", "reach", "around")} for c in crops if not review or c["id"] in review]

    class Handler(BaseHTTPRequestHandler):
        def reply(self, status, body=b"", kind="application/json"):
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def allowed(self):
            # Une autre page ouverte dans le navigateur ne doit rien lire ni écrire.
            origin = self.headers.get("Origin")
            return self.headers.get("Host") in hosts and (origin is None or origin.removeprefix("http://") in hosts)

        def do_GET(self):
            if not self.allowed():
                return self.reply(403)
            if self.path == "/":
                return self.reply(200, (HERE / "validate.html").read_bytes(), "text/html; charset=utf-8")
            if self.path == "/crops":
                doubts = store.review()
                answers = {k: a["reply"] for k, a in store.read().items() if k not in doubts}
                return self.reply(200, json.dumps(dict(crops=shown, answers=answers, command=command)).encode())
            self.reply(404)

        def do_POST(self):
            if not self.allowed() or self.headers.get("Content-Type") != "application/json":
                return self.reply(403)
            key = self.path.removeprefix("/crops/")
            if key not in known:
                return self.reply(404)
            try:
                size = int(self.headers["Content-Length"])
                if size > 1000:
                    raise ValueError("réponse trop longue")
                store.save(key, check(json.loads(self.rfile.read(size)), known[key]))
            except (KeyError, TypeError, ValueError):
                return self.reply(400)
            self.reply(204)

        def log_message(self, *_):
            pass

    return Handler


def serve(store, crops, port, command="valider.command"):
    """Une page restée ouverte garde son port : prendre le suivant."""
    for candidate in range(port, port + 10):
        try:
            return ThreadingHTTPServer(("127.0.0.1", candidate), handler(store, candidate, crops, command)), candidate
        except OSError as error:
            if error.errno != errno.EADDRINUSE:
                raise
    raise SystemExit(f"Trop de pages ouvertes : ferme les fenêtres de Terminal de {command}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int)
    parser.add_argument("--sky", action="store_true")
    parser.add_argument("--no-open", action="store_true")
    args = parser.parse_args()
    # Un port à part : le navigateur garde les réponses en attente par adresse.
    target, answers, port, command = (
        (skycrops.TARGET, skycrops.ANSWERS, 8761, "valider-ciels.command") if args.sky else (TARGET, ANSWERS, 8741, "valider.command")
    )
    if not target.exists():
        raise SystemExit("Aucun morceau prêt : lance " + ("skycrops.py" if args.sky else "flats.py puis crops.py"))
    crops = json.loads(target.read_text())
    store = Store(answers)
    known = {c["id"] for c in crops}
    count = len(known.intersection(store.review())) or len(known - set(store.read()))
    server, port = serve(store, crops, args.port or port, command)
    address = f"http://127.0.0.1:{port}/"
    print(f"{count} morceaux à valider · {address}\nCtrl+C pour arrêter. Tout est déjà enregistré.")
    if not args.no_open:
        webbrowser.open(address)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
