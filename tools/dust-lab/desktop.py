"""Application de bureau autonome. Lancement par python desktop.py [image.fits]."""

import sys
from pathlib import Path

import numpy as np
from PySide6.QtCore import QEvent, Qt, QThread, QTimer, Signal
from PySide6.QtGui import QKeySequence, QShortcut
from PySide6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QFileDialog,
    QFrame,
    QHBoxLayout,
    QLabel,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QSplitter,
    QVBoxLayout,
    QWidget,
)

from canvas import Canvas
from session import Session, Source

NAME = "Poussières"
FITS = "Images FITS (*.fits *.fit *.fts *.FITS *.FIT *.FTS)"
STYLE = """
QWidget{background:#121923;color:#e5edf5;font-size:13px;font-family:"Helvetica Neue","Segoe UI",sans-serif}
QFrame#top{border-bottom:1px solid #293442}
QFrame#side{background:#171f2b;border-left:1px solid #2a3544}
QFrame#side QLabel, QCheckBox{background:transparent}
QLabel#brand{font-size:17px;font-weight:650;color:#85e6d5}
QLabel#title{font-weight:600;font-size:15px}
QLabel#quiet{color:#a7b6c8;font-size:12px}
QLabel#help{color:#ffda90;font-size:13px}
QLabel#error{color:#ffc795}
QPushButton, QComboBox{background:#222e3d;border:1px solid #354354;border-radius:6px;padding:7px 10px;font-weight:500;min-height:16px}
QCheckBox::indicator:unchecked,QListWidget::indicator:unchecked{border:1px solid #91a6b8;border-radius:3px;background:#0d1520;width:12px;height:12px}
QComboBox{padding-right:20px}
QComboBox QAbstractItemView{background:#202d3b;selection-background-color:#294b55}
QPushButton:hover, QComboBox:hover{background:#2c3d50}
QPushButton:checked{background:#163d42;border-color:#509d96;color:#97f2de}
QPushButton:focus,QComboBox:focus,QListWidget:focus,QCheckBox:focus{border:1px solid #90e7dd}
QPushButton#primary{background:#7bdfc9;color:#102729;font-weight:bold;padding:10px 12px;border:1px solid #7bdfc9}
QPushButton#primary:hover{background:#98eedc}
QPushButton#primary:focus{border:2px solid white;padding:9px 11px}
QPushButton#link{background:transparent;border:0;color:#8ce4d3;padding:4px 2px}
QPushButton#link:focus{border:1px solid #8ce4d3}
QPushButton:disabled,QPushButton#link:disabled,QCheckBox:disabled,QComboBox:disabled{color:#68798b}
QPushButton#primary:disabled{background:#2a3848;color:#899aab;border-color:#2a3848}
QListWidget{background:#111924;border-radius:7px;border:1px solid #324154;outline:0}
QListWidget::item{padding:10px 7px;border-bottom:1px solid #273444}
QListWidget::item:selected{background:#24404c;color:#f5fcfe}
QListWidget::item:hover{background:#213344}
QScrollBar:vertical{border:none;background:#111924;width:9px}
QScrollBar::handle:vertical{background:#465b71;min-height:20px;border-radius:4px}
QScrollBar::add-line:vertical,QScrollBar::sub-line:vertical{height:0}
QSplitter::handle{background:#2a3544}
QToolTip{color:#eef6fa;background:#273545;border:1px solid #566878;padding:5px}
"""


class Job(QThread):
    progress = Signal(str)

    def __init__(self, fn, parent):
        super().__init__(parent)
        self.fn = fn
        self.result = None
        self.error = None

    def run(self):
        try:
            self.result = self.fn(self.progress.emit)
        except FileExistsError:
            self.error = "Ce fichier existe déjà. Choisis un nouveau nom."
        except Exception as exc:  # noqa: BLE001 — transmettre toute erreur du calcul à la fenêtre.
            self.error = str(exc) or type(exc).__name__


def label(text, name="quiet", wrap=False):
    item = QLabel(text)
    item.setTextFormat(Qt.PlainText)
    item.setObjectName(name)
    item.setWordWrap(wrap)
    return item


def button(text, slot, name="", toggle=False):
    b = QPushButton(text)
    b.setObjectName(name)
    b.setCheckable(toggle)
    if toggle:
        b.toggled.connect(slot)
    else:
        b.clicked.connect(lambda: slot())
    return b


def row(*items):
    layout = QHBoxLayout()
    layout.setSpacing(7)
    for item in items:
        if item is None:
            layout.addStretch(1)
        else:
            layout.addWidget(item)
    return layout


class Window(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle(NAME)
        self.setMinimumSize(876, 590)
        screen = self.screen().availableGeometry()
        self.resize(int(screen.width() * 0.80), int(screen.height() * 0.80))
        self.move(screen.center() - self.rect().center())
        self.setAcceptDrops(True)
        self.session = None
        self.worker = None
        self.canvas = Canvas()
        self.canvas.clicked.connect(self.point)
        self.canvas.picked.connect(self.focus_zone)
        self.setStyleSheet(STYLE)
        root = QWidget()
        self.setCentralWidget(root)
        layout = QVBoxLayout(root)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        head = QFrame()
        head.setObjectName("top")
        self.open_file = button("Ouvrir un FITS…", self.choose)
        self.name = label("Empilement linéaire")
        self.name.setMinimumWidth(40)
        self.name.setSizePolicy(
            self.name.sizePolicy().Policy.Ignored, self.name.sizePolicy().Policy.Preferred
        )
        self.dimensions = label("")
        header = row(label(NAME, "brand"), self.open_file, self.name, self.dimensions)
        header.setStretch(2, 1)
        header.setContentsMargins(16, 12, 16, 12)
        head.setLayout(header)
        layout.addWidget(head)
        split = QSplitter()
        split.setHandleWidth(3)
        split.setChildrenCollapsible(False)
        layout.addWidget(split, 1)
        left = QWidget()
        image = QVBoxLayout(left)
        image.setContentsMargins(0, 0, 0, 0)
        image.setSpacing(0)
        image.addWidget(self.canvas, 1)
        self.zoom = label("100 %")
        self.zoom.setMinimumWidth(46)
        self.canvas.zoomed.connect(self.zoom.setText)
        self.fit = button("Ajuster", self.canvas.fit)
        self.actual = button("100 %", lambda: self.canvas.zoom(1))
        self.compare = button("Avant / après", lambda on: self.layer("compare", on), toggle=True)
        self.background = button(
            "Fond de ciel", lambda on: self.layer("background", on), toggle=True
        )
        self.guides = button("Repères", lambda on: self.layer("guides", on), toggle=True)
        self.guides.setChecked(True)
        self.compare.setToolTip(
            "C · Déplace la séparation pour comparer. Alt + flèches pour la régler au clavier."
        )
        self.background.setToolTip(
            "B · Renforce le contraste local du canal vert ou de l’image mono pour repérer les poussières."
        )
        self.guides.setToolTip("H · Affiche ou masque les cercles et les croix.")
        bar = row(
            self.fit, self.actual, self.zoom, None, self.background, self.guides, self.compare
        )
        bar.setContentsMargins(10, 10, 10, 10)
        image.addLayout(bar)
        split.addWidget(left)
        panel = QFrame()
        panel.setObjectName("side")
        panel.setMinimumWidth(281)
        panel.setMaximumWidth(440)
        side = QVBoxLayout(panel)
        side.setContentsMargins(16, 15, 16, 15)
        side.setSpacing(10)
        side.addWidget(label("Recherche", "title"))
        self.mode = QComboBox()
        self.mode.setAccessibleName("Type de défaut")
        self.mode.addItem("Sans flat · ombres", "missing")
        self.mode.addItem("Flat imparfait · ombres et halos", "residual")
        self.mode.currentIndexChanged.connect(self.reanalyze)
        side.addWidget(self.mode)
        self.diffuse = QCheckBox("Inclure les taches diffuses")
        self.diffuse.setToolTip(
            "Étend la recherche aux ombres presque pleines. Vérifie les nébuleuses et les halos d’étoiles."
        )
        self.diffuse.toggled.connect(self.reanalyze)
        side.addWidget(self.diffuse)
        self.count = label("Zones", "title")
        self.all = button("Tout cocher", self.toggle_all, "link")
        side.addLayout(row(self.count, None, self.all))
        self.zones = QListWidget()
        self.zones.setAccessibleName("Zones à corriger. Entrée pour agrandir, espace pour cocher.")
        self.zones.setMinimumHeight(98)
        self.zones.itemChanged.connect(self.checked)
        self.zones.itemClicked.connect(self.open_zone)
        self.zones.itemActivated.connect(self.open_zone)
        self.zones.currentRowChanged.connect(self.highlight)
        side.addWidget(self.zones, 1)
        self.guide_label = label(
            "Clique au centre d’un anneau manqué pour placer une croix.", "help", True
        )
        side.addWidget(self.guide_label)
        self.undo = button("Retirer la dernière croix", self.undo_point, "link")
        side.addWidget(self.undo, 0, Qt.AlignLeft)
        self.info = label(
            "FITS mono ou RVB avant retrait du gradient et stretching.", "quiet", True
        )
        self.info.setMinimumHeight(48)
        side.addWidget(self.info)
        self.export = button("Enregistrer une copie…", self.choose_output, "primary")
        side.addWidget(self.export)
        split.addWidget(panel)
        split.setStretchFactor(0, 1)
        split.setSizes([max(580, self.width() - 305), 305])
        self.splitter = split
        self.sync()
        actions = [
            (QKeySequence.Open, self.open_file.click),
            (QKeySequence.Save, self.export.click),
            (QKeySequence.Undo, self.undo.click),
            ("C", self.compare.click),
            ("B", self.background.click),
            ("H", self.guides.click),
            ("0", self.fit.click),
            ("1", self.actual.click),
            ("+", lambda: self.zoom_by(1.3)),
            ("-", lambda: self.zoom_by(1 / 1.3)),
            ("F", self.fullscreen),
        ]
        for key, fn in actions:
            QShortcut(QKeySequence(key), self, activated=fn)

    def zoom_by(self, factor):
        if self.session:
            self.canvas.zoom(self.canvas.scale * factor)

    def fullscreen(self):
        if self.isFullScreen():
            self.showNormal()
        else:
            self.showFullScreen()

    def layer(self, key, on):
        setattr(self.canvas, key, on)
        self.canvas.update()

    def message(self, txt, warning=False):
        self.info.setObjectName("error" if warning else "quiet")
        self.info.setText(txt)
        self.info.style().unpolish(self.info)
        self.info.style().polish(self.info)

    def sync(self):
        ready = self.session is not None and not self.worker
        self.open_file.setEnabled(not self.worker)
        for w in [
            self.canvas,
            self.zones,
            self.fit,
            self.actual,
            self.guides,
            self.compare,
            self.background,
        ]:
            w.setEnabled(ready)
        self.mode.setEnabled(not self.worker)
        self.diffuse.setEnabled(not self.worker)
        self.undo.setEnabled(bool(ready and self.session.marks))
        self.export.setEnabled(bool(ready and self.session.enabled))
        self.all.setEnabled(bool(ready and self.session.candidates))
        if self.session:
            total = len(self.session.candidates)
            n = len(self.session.enabled)
            self.count.setText(f"Zones · {n} / {total}")
            self.all.setText("Tout décocher" if total and n == total else "Tout cocher")
            self.export.setText(f"Enregistrer la copie ({n})…" if n else "Enregistrer une copie…")
        self.canvas.update()

    def start(self, fn, done):
        if self.worker:
            return
        self.worker = Job(fn, self)
        self.sync()
        self.worker.progress.connect(self.message)
        self.finish = done
        self.worker.finished.connect(self.finished)
        self.worker.start()

    def finished(self):
        worker = self.worker
        self.worker = None
        worker.deleteLater()
        done, self.finish = self.finish, None
        if worker.error is not None:
            self.restore_options()
            self.message("Opération interrompue. " + worker.error[:125], True)
            QMessageBox.warning(self, NAME, worker.error)
        else:
            done(worker.result)
        self.sync()

    def restore_options(self):
        if self.session:
            self.mode.blockSignals(True)
            self.diffuse.blockSignals(True)
            self.mode.setCurrentIndex(self.mode.findData(self.session.mode))
            self.diffuse.setChecked(self.session.diffuse)
            self.mode.blockSignals(False)
            self.diffuse.blockSignals(False)

    def choose(self):
        name, _ = QFileDialog.getOpenFileName(self, "Choisir un empilement linéaire", "", FITS)
        if name:
            self.open_path(Path(name))

    def open_path(self, path):
        if self.worker:
            return
        mode = self.mode.currentData()
        diffuse = self.diffuse.isChecked()
        self.start(
            lambda progress: Session(Source.load(path, progress), mode, diffuse, progress),
            self.loaded,
        )

    def reanalyze(self):
        if not self.session or self.worker:
            return
        old = self.session
        mode = self.mode.currentData()
        diffuse = self.diffuse.isChecked()

        def run(progress):
            new = Session(old.source, mode, diffuse, progress)
            for mark in old.marks:
                new.point(mark["x"], mark["y"])
            rejected = [c for c in old.candidates if c["id"] not in old.enabled]
            new.select(
                {
                    c["id"]
                    for c in new.candidates
                    if not any(
                        np.hypot(c["x"] - r["x"], c["y"] - r["y"])
                        < 0.5 * max(c["radius"], r["radius"])
                        for r in rejected
                    )
                }
            )
            return new

        self.start(run, self.loaded)

    def loaded(self, session):
        same = self.session is not None and self.session.source is session.source
        self.session = session
        self.name.setText(session.source.path.name)
        self.name.setToolTip(str(session.source.path))
        self.setWindowTitle(session.source.path.name + " — " + NAME)
        d = session.display
        self.dimensions.setText(f"{d.w} × {d.h} · " + ("RVB" if len(d.curves) == 3 else "Mono"))
        if same:
            self.canvas.session = session
            self.canvas.active = self.canvas.cross = None
        else:
            self.canvas.attach(session)
            self.compare.setChecked(False)
            self.background.setChecked(False)
            self.guides.setChecked(True)
        self.populate()
        self.message(
            "Vérifie chaque cercle. Seules les zones cochées seront corrigées dans la copie."
            if session.candidates
            else "Aucune zone confirmée. Tu peux pointer un anneau sur l’image."
        )
        self.canvas.setFocus()

    def populate(self, selected=None):
        self.zones.blockSignals(True)
        self.zones.clear()
        for c in self.session.candidates:
            sign = "Ombre" if c["sign"] == "dark" else "Halo clair"
            title = f"{c['id']}    {sign}  ·  {c['radius']:.0f} px"
            if "guided" in c:
                title += "  ·  croix"
            item = QListWidgetItem(title, self.zones)
            item.setData(Qt.UserRole, c["id"])
            item.setToolTip(
                f"Centre ({c['x']:.1f}, {c['y']:.1f}) · rayon de {c['radius']:.0f} pixels"
            )
            item.setCheckState(Qt.Checked if c["id"] in self.session.enabled else Qt.Unchecked)
        if selected is not None:
            self.zones.setCurrentRow(selected - 1)
        self.zones.blockSignals(False)
        self.sync()

    def checked(self, item):
        if self.worker:
            return
        ids = self.session.enabled.copy()
        (ids.add if item.checkState() == Qt.Checked else ids.discard)(item.data(Qt.UserRole))
        self.session.select(ids)
        self.sync()

    def highlight(self, index):
        self.canvas.active = index + 1 if index >= 0 else None
        self.canvas.update()

    def open_zone(self, item):
        if not self.worker:
            self.focus_zone(item.data(Qt.UserRole))

    def focus_zone(self, index):
        c = self.session.candidates[index - 1]
        self.zones.setCurrentRow(index - 1)
        self.canvas.detail(c)
        self.message(
            f"Zone {index} · rayon de {c['radius']:.0f} px. Masque les repères avec H pour examiner le fond."
        )

    def toggle_all(self):
        s = self.session
        s.select(set() if len(s.enabled) == len(s.candidates) else {c["id"] for c in s.candidates})
        self.populate(self.canvas.active)

    def point(self, x, y):
        if self.worker or not self.session:
            return
        hit = self.session.point(x, y)
        status = hit["status"]
        self.canvas.cross = None
        if status == "added":
            self.guides.setChecked(True)
            self.canvas.active = hit["id"]
            self.populate(hit["id"])
            self.message(
                f"Zone {hit['id']} ajoutée. La croix indique ton clic, le cercle suit le profil mesuré."
            )
        elif status == "matched":
            self.focus_zone(hit["id"])
            self.message(f"Déjà repéré dans la zone {hit['id']}.")
        else:
            self.canvas.cross = (x, y)
            self.message(
                "La zone recoupe une autre correction."
                if status == "overlap"
                else "Anneau non confirmé ici. Aucune correction ajoutée.",
                True,
            )
        self.canvas.update()

    def undo_point(self):
        if self.session.undo_point():
            self.canvas.cross = self.canvas.active = None
            self.populate()
            self.message("Dernière croix retirée.")

    def choose_output(self):
        path = self.session.source.path
        proposed = path.with_name(path.stem + "-corrige.fits")
        i = 2
        while proposed.exists():
            proposed = path.with_name(f"{path.stem}-corrige-{i}.fits")
            i += 1
        name, _ = QFileDialog.getSaveFileName(
            self,
            "Enregistrer une nouvelle image",
            str(proposed),
            FITS,
            options=QFileDialog.DontConfirmOverwrite,
        )
        if name:
            self.write(Path(name) if Path(name).suffix else Path(name + ".fits"))

    def write(self, path):
        def run(progress):
            progress("Écriture et vérification de la copie…")
            self.session.save(path)
            return path

        self.start(run, lambda f: self.message("Copie vérifiée et enregistrée. " + f.name))

    def dragEnterEvent(self, event):
        urls = event.mimeData().urls()
        if not self.worker and len(urls) == 1 and urls[0].isLocalFile():
            event.acceptProposedAction()

    def dropEvent(self, event):
        self.open_path(Path(event.mimeData().urls()[0].toLocalFile()))
        event.acceptProposedAction()

    def closeEvent(self, event):
        if self.worker:
            event.ignore()
            self.message("Le calcul est en cours. Ferme la fenêtre après la fin de l’opération.")
        else:
            event.accept()


class Application(QApplication):
    window = None
    pending = None

    def event(self, e):
        if e.type() == QEvent.FileOpen and e.file():
            path = Path(e.file())
            if self.window:
                self.window.open_path(path)
            else:
                self.pending = path
            return True
        return super().event(e)


def main():
    app = Application(sys.argv)
    app.setApplicationName(NAME)
    app.setStyle("Fusion")
    win = Window()
    app.window = win
    win.show()

    def initial():
        if win.session or win.worker:
            return
        path = app.pending or next((Path(p) for p in sys.argv[1:] if not p.startswith("-")), None)
        if path:
            win.open_path(path)
        else:
            win.choose()

    QTimer.singleShot(100, initial)
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
