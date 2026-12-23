"""Application de bureau autonome. Lancement par python desktop.py [image.fits ou image.xisf]."""

import json
import sys
from pathlib import Path

import numpy as np
from PySide6.QtCore import QEvent, Qt, QThread, QTimer, Signal
from PySide6.QtGui import QKeySequence, QShortcut
from PySide6.QtWidgets import (
    QApplication,
    QButtonGroup,
    QCheckBox,
    QFileDialog,
    QFrame,
    QGridLayout,
    QHBoxLayout,
    QLabel,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QSizePolicy,
    QSlider,
    QSplitter,
    QVBoxLayout,
    QWidget,
)

from branding import NAME
from canvas import Canvas
from image_io import FITS_SUFFIXES
from session import Session, Source

FITS = "Images FITS (*.fits *.fit *.fts *.FITS *.FIT *.FTS)"
XISF = "Images PixInsight (*.xisf *.XISF)"
IMAGES = "Images FITS et XISF (*.fits *.fit *.fts *.xisf *.FITS *.FIT *.FTS *.XISF)"
STYLE = """
QWidget{background:#121923;color:#e5edf5;font-size:13px;font-family:"Helvetica Neue","Segoe UI",sans-serif}
QFrame#top{border-bottom:1px solid #293442}
QFrame#side{background:#171f2b;border-left:1px solid #2a3544}
QFrame#side QLabel, QCheckBox{background:transparent}
QLabel#brand{font-size:17px;font-weight:650;color:#85e6d5}
QLabel#title{font-weight:600;font-size:15px}
QLabel#findings{color:#81e0d4;font-size:14px}
QLabel#quiet{color:#a7b6c8;font-size:12px}
QLabel#help{color:#ffda90;font-size:13px}
QLabel#error{color:#ffc795}
QPushButton{background:#222e3d;border:1px solid #354354;border-radius:6px;padding:7px 10px;font-weight:500;min-height:16px}
QCheckBox::indicator:unchecked,QListWidget::indicator:unchecked{border:1px solid #91a6b8;border-radius:3px;background:#0d1520;width:12px;height:12px}
QPushButton:hover{background:#2c3d50}
QPushButton:checked{background:#163d42;border-color:#509d96;color:#97f2de}
QPushButton#color{border-top-right-radius:0;border-bottom-right-radius:0}
QPushButton#mono{border-radius:0}
QPushButton#background{border-top-left-radius:0;border-bottom-left-radius:0}
QPushButton#level{padding:7px 5px;color:#a6f1e2}
QSlider::groove:horizontal{height:5px;border-radius:2px;background:#485768}
QSlider::sub-page:horizontal{background:#7bdfc9;border-radius:2px}
QSlider::handle:horizontal{width:14px;margin:-5px 0;background:#7bdfc9;border-radius:7px}
QSlider::handle:horizontal:focus{border:2px solid white}
QSlider::handle:horizontal:disabled,QSlider::sub-page:horizontal:disabled{background:#465b71}
QPushButton:focus,QListWidget:focus,QCheckBox:focus{border:1px solid #90e7dd}
QPushButton#primary{background:#7bdfc9;color:#102729;font-weight:bold;padding:10px 12px;border:1px solid #7bdfc9}
QPushButton#primary:hover{background:#98eedc}
QPushButton#primary:focus{border:2px solid white;padding:9px 11px}
QPushButton#link{background:transparent;border:0;color:#8ce4d3;padding:4px 2px}
QPushButton#link:focus{border:1px solid #8ce4d3}
QPushButton:disabled,QPushButton#link:disabled,QCheckBox:disabled{color:#68798b}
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


def findings_text(candidates):
    """Compter toutes les zones proposées, indépendamment des cases d'export."""
    shadows = sum(c["sign"] == "dark" for c in candidates)
    halos = len(candidates) - shadows
    parts = []
    if shadows:
        parts.append("1 ombre" if shadows == 1 else f"{shadows} ombres")
    if halos:
        parts.append("1 halo clair" if halos == 1 else f"{halos} halos clairs")
    return " · ".join(parts) or "Aucune zone confirmée"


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


class ViewBar(QWidget):
    """Garder la photo aussi grande que possible, même dans une fenêtre étroite."""

    def __init__(self, zoom, display, compare):
        super().__init__()
        self.setSizePolicy(QSizePolicy.Ignored, QSizePolicy.Fixed)
        self.grid = QGridLayout(self)
        self.grid.setContentsMargins(10, 9, 10, 9)
        self.grid.setSpacing(7)
        self.grid.setColumnStretch(1, 1)
        self.grid.addLayout(zoom, 1, 0)
        self.grid.addLayout(compare, 1, 2)
        self.display = display
        self.grid.addLayout(display, 0, 0, 1, 3)
        self.setMinimumWidth(
            max(
                display.minimumSize().width(),
                zoom.minimumSize().width() + compare.minimumSize().width() + 14,
            )
            + 20
        )
        self.wide = False

    def resizeEvent(self, event):
        needed = sum(self.grid.itemAt(i).sizeHint().width() for i in range(self.grid.count())) + 56
        wide = self.width() >= needed
        if self.wide != wide:
            self.wide = wide
            self.grid.setHorizontalSpacing(18 if wide else 7)
            self.grid.removeItem(self.display)
            if wide:
                self.grid.addLayout(self.display, 1, 1)
            else:
                self.grid.addLayout(self.display, 0, 0, 1, 3)
            self.updateGeometry()


def pixels(value):
    return f"{value:.1f} px".replace(".", ",")


class Window(QMainWindow):
    def __init__(self, project=None):
        super().__init__()
        self.project = project
        self.setWindowTitle(NAME)
        self.setMinimumSize(876, 590)
        screen = self.screen().availableGeometry()
        self.resize(int(screen.width() * 0.80), int(screen.height() * 0.80))
        self.move(screen.center() - self.rect().center())
        self.setAcceptDrops(project is None)
        self.session = None
        self.worker = None
        self.canvas = Canvas()
        if project:
            self.canvas.empty_text = "Image du projet HelloPhotons"
        self.canvas.clicked.connect(self.point)
        self.canvas.picked.connect(self.focus_zone)
        self.canvas.adjustment_changed.connect(self.adjustment_changed)
        self.setStyleSheet(STYLE)
        root = QWidget()
        self.setCentralWidget(root)
        layout = QVBoxLayout(root)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(0)
        head = QFrame()
        head.setObjectName("top")
        self.open_file = button("Ouvrir une image…", self.choose)
        self.open_file.setVisible(project is None)
        self.name = label("Image linéaire")
        self.name.setTextFormat(Qt.PlainText)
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
        self.views = QButtonGroup(self)
        self.color = QPushButton("Couleur")
        self.mono = QPushButton("N&&B")
        self.background = QPushButton("Fond de ciel")
        self.photo_view = self.color
        for view, key in [
            (self.color, "color"),
            (self.mono, "mono"),
            (self.background, "background"),
        ]:
            view.setObjectName(key)
            view.setCheckable(True)
            self.views.addButton(view)
        self.views.buttonToggled.connect(self.select_view)
        self.color.setChecked(True)
        self.mono.setAccessibleName("Noir et blanc")
        self.mono.setToolTip("N · Affiche la luminance sans modifier les couleurs de la copie.")
        self.color.setToolTip("N · Retrouve l’image en couleur.")
        self.brightness = QSlider(Qt.Horizontal)
        self.brightness.setRange(40, 160)
        self.brightness.setValue(100)
        self.brightness.setFixedSize(111, 32)
        self.brightness.setAccessibleName("Luminosité de l’aperçu en pourcentage")
        self.brightness.setToolTip(
            "Agit sur les deux côtés de la comparaison. La copie reste inchangée."
        )
        self.brightness.valueChanged.connect(self.set_brightness)
        self.level = button("100 %", lambda: self.brightness.setValue(100), "level")
        self.level.setFixedWidth(55)
        self.level.setAccessibleName("Rétablir la luminosité à 100 %")
        self.level.setToolTip("Rétablir la luminosité à 100 %")
        self.guides = button("Repères", lambda on: self.layer("guides", on), toggle=True)
        self.guides.setChecked(True)
        self.compare.setToolTip(
            "C · Déplace la séparation pour comparer. Alt + flèches pour la régler au clavier."
        )
        self.background.setToolTip(
            "B · Renforce le contraste local du canal vert ou de l’image mono pour repérer les poussières."
        )
        self.guides.setToolTip("H · Affiche ou masque les cercles et les croix.")
        modes = row(self.color, self.mono, self.background)
        modes.setSpacing(0)
        controls = QHBoxLayout()
        controls.setSpacing(8)
        controls.addStretch()
        controls.addLayout(modes)
        controls.addStretch(2)
        controls.addWidget(label("Luminosité"))
        controls.addWidget(self.brightness)
        controls.addWidget(self.level)
        controls.addStretch()
        image.addWidget(
            ViewBar(row(self.fit, self.actual, self.zoom), controls, row(self.guides, self.compare))
        )
        split.addWidget(left)
        panel = QFrame()
        panel.setObjectName("side")
        panel.setMinimumWidth(281)
        panel.setMaximumWidth(440)
        side = QVBoxLayout(panel)
        side.setContentsMargins(16, 15, 16, 15)
        side.setSpacing(10)
        side.addWidget(label("Recherche automatique", "title"))
        self.findings = label("Ombres et halos clairs", "findings", True)
        side.addWidget(self.findings)
        self.diffuse = QCheckBox("Inclure les taches diffuses")
        self.diffuse.setToolTip(
            "Recherche aussi les taches presque pleines, automatiquement et au pointage. Vérifie les nébuleuses et les halos d’étoiles."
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
        self.dimensions = label("", "quiet", True)
        side.addWidget(self.dimensions)
        self.guide_label = label("", "help", True)
        self.guides.toggled.connect(self.update_guide)
        side.addWidget(self.guide_label)
        self.undo = button("Retirer la dernière croix", self.undo_point, "link")
        self.undo.setStyleSheet("text-align: left")
        side.addWidget(self.undo)
        self.info = label(
            "FITS ou XISF mono, RVB ou Bayer, avant retrait du gradient et étirement.",
            "quiet",
            True,
        )
        self.info.setMinimumHeight(48)
        side.addWidget(self.info)
        self.export = button(
            "Appliquer à HelloPhotons" if project else "Enregistrer une copie…",
            self.choose_output,
            "primary",
        )
        side.addWidget(self.export)
        if project:
            side.addWidget(button("Annuler", self.close))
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
            (
                "B",
                lambda: (
                    self.photo_view if self.background.isChecked() else self.background
                ).click(),
            ),
            ("N", lambda: (self.color if self.mono.isChecked() else self.mono).click()),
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

    def select_view(self, view, checked):
        if checked:
            if view is not self.background:
                self.photo_view = view
            self.layer("view", view.objectName())

    def set_brightness(self, value):
        self.level.setText(f"{value} %")
        self.layer("brightness", value)

    def message(self, txt, warning=False):
        self.info.setObjectName("error" if warning else "quiet")
        self.info.setText(txt)
        self.info.style().unpolish(self.info)
        self.info.style().polish(self.info)

    def update_guide(self):
        active = self.canvas.active
        self.dimensions.setVisible(bool(active))
        if active:
            c = self.session.candidates[active - 1]
            inner = c.get("inner_radius")
            if self.canvas.pending_radius is not None:
                detail = f"Rayon extérieur proposé  {pixels(self.canvas.pending_radius)}"
            elif "axis_ratio" not in c:
                detail = "Rayon estimé par le détecteur. Les bords restent incertains."
            else:
                detail = (
                    f"Rayon intérieur  {pixels(inner)}\nÉpaisseur  {pixels(c['radius'] - inner)}"
                    if inner
                    else "Bord intérieur indéterminé"
                )
                detail += f"\nAplatissement  {(1 - c['axis_ratio']) * 100:.0f} %"
            self.dimensions.setText(detail)
            self.dimensions.setToolTip("Les rayons et l’épaisseur sont estimés sur le grand axe.")
        if not self.canvas.guides:
            text = "Appuie sur H pour retrouver les contours et les croix."
        elif self.canvas.active:
            text = "Glisse le point blanc pour régler le rayon. Clique dans la zone pour déplacer la croix."
        else:
            text = "Clique au centre d’un anneau manqué pour placer une croix."
        self.guide_label.setText(text)

    def sync(self):
        ready = self.session is not None and not self.worker
        self.open_file.setEnabled(not self.worker and self.project is None)
        for w in [
            self.canvas,
            self.zones,
            self.fit,
            self.actual,
            self.guides,
            self.compare,
            self.mono,
            self.background,
            self.brightness,
            self.level,
        ]:
            w.setEnabled(ready)
        self.color.setEnabled(bool(ready and len(self.session.display.curves) == 3))
        pending = self.canvas.adjusting is not None
        self.diffuse.setEnabled(not self.worker and not pending)
        self.undo.setEnabled(bool(ready and (pending or self.session.marks)))
        self.export.setEnabled(bool(ready and self.session.enabled and not pending))
        self.all.setEnabled(bool(ready and self.session.candidates))
        self.update_guide()
        if pending:
            self.undo.setText("Annuler le réglage")
        elif self.session and self.session.marks and "previous" in self.session.marks[-1]:
            self.undo.setText("Rétablir la mesure précédente")
        else:
            self.undo.setText("Retirer la dernière croix")
        if self.session:
            total = len(self.session.candidates)
            n = len(self.session.enabled)
            self.count.setText(f"Zones · {n} / {total}")
            self.all.setText("Tout décocher" if total and n == total else "Tout cocher")
            if self.project:
                self.export.setText(f"Appliquer à HelloPhotons ({n})")
            else:
                self.export.setText(
                    f"Enregistrer la copie ({n})…" if n else "Enregistrer une copie…"
                )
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
            self.diffuse.blockSignals(True)
            self.diffuse.setChecked(self.session.diffuse)
            self.diffuse.blockSignals(False)

    def choose(self):
        name, _ = QFileDialog.getOpenFileName(self, "Choisir une image linéaire", "", IMAGES)
        if name:
            self.open_path(Path(name))

    def open_path(self, path):
        if self.worker or self.project:
            return
        diffuse = self.diffuse.isChecked()
        self.start(
            lambda progress: Session(
                Source.load(path, progress), diffuse=diffuse, progress=progress
            ),
            self.loaded,
        )

    def reanalyze(self):
        if not self.session or self.worker:
            return
        old = self.session
        diffuse = self.diffuse.isChecked()
        # Seule une croix déjà testée et laissée en place peut être reprise.
        retry = (
            self.unconfirmed_cross
            if diffuse and self.canvas.cross == self.unconfirmed_cross
            else None
        )

        def run(progress):
            new = Session(old.source, diffuse=diffuse, progress=progress, model=old.model)
            new.replay_marks(old.marks)
            if retry is not None:
                new.point(*retry)
            rejected = [c for c in old.candidates if c["id"] not in old.enabled]
            new.select(
                {
                    c["id"]
                    for c in new.candidates
                    if not any(
                        c["sign"] == r["sign"]
                        and np.hypot(c["x"] - r["x"], c["y"] - r["y"])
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
        self.unconfirmed_cross = None
        title = session.source.path.name
        self.name.setText(f"{title} · Projet HelloPhotons" if self.project else title)
        self.name.setToolTip(title if self.project else str(session.source.path))
        self.restore_options()
        self.setWindowTitle(session.source.path.name + " — " + NAME)
        d = session.display
        kind = "RVB" if len(d.curves) == 3 else "Mono"
        if session.source.pattern:
            kind = f"Bayer {session.source.pattern}"
        self.dimensions.setText(f"{d.w} × {d.h} · {kind}")
        self.dimensions.setToolTip(
            "Aperçu dématricé. La copie garde la matrice de Bayer."
            if session.source.pattern
            else ""
        )
        self.export.setToolTip(
            "La copie conserve la matrice de Bayer et ses dimensions."
            if session.source.pattern
            else ""
        )
        if same:
            self.canvas.session = session
            self.canvas.active = self.canvas.cross = self.canvas.adjusting = (
                self.canvas.pending_radius
            ) = None
        else:
            self.canvas.attach(session)
            self.compare.setChecked(False)
            (self.color if len(d.curves) == 3 else self.mono).setChecked(True)
            self.brightness.setValue(100)
            self.guides.setChecked(True)
        self.populate()
        self.message(
            (
                "Seules les zones cochées seront corrigées dans HelloPhotons."
                if self.project
                else "Décoche les zones à préserver. Seules les zones cochées seront corrigées dans la copie."
            )
            if session.candidates
            else "Tu peux pointer un anneau sur l’image."
        )
        self.canvas.setFocus()

    def populate(self, selected=None):
        self.findings.setText(findings_text(self.session.candidates))
        self.zones.blockSignals(True)
        self.zones.clear()
        for c in self.session.candidates:
            sign = "Ombre" if c["sign"] == "dark" else "Halo clair"
            size = (
                f"R ext. {pixels(c['radius'])}"
                if "axis_ratio" in c
                else f"R ≈ {c['radius']:.0f} px"
            )
            title = f"{c['id']}    {sign}  ·  {size}"
            if c.get("guided") == "diffuse":
                title += "  ·  diffuse"
            elif c.get("guided") in ("recentered", "resized"):
                title += "  ·  ajusté" if c["sign"] == "bright" else "  ·  ajustée"
            elif "guided" in c:
                title += "  ·  croix"
            item = QListWidgetItem(title, self.zones)
            item.setData(Qt.UserRole, c["id"])
            item.setToolTip(f"Centre ({c['x']:.1f}, {c['y']:.1f}) · rayon {pixels(c['radius'])}")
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
        if self.canvas.adjusting and self.canvas.adjusting != index + 1:
            self.canvas.cancel_adjustment()
        self.canvas.active = index + 1 if index >= 0 else None
        self.sync()

    def open_zone(self, item):
        if not self.worker:
            self.focus_zone(item.data(Qt.UserRole))

    def focus_zone(self, index):
        c = self.session.candidates[index - 1]
        self.zones.setCurrentRow(index - 1)
        self.canvas.detail(c)
        self.canvas.setFocus()
        self.sync()
        self.message(f"Zone {index} · Compare avec C et masque les repères avec H.")

    def toggle_all(self):
        s = self.session
        s.select(set() if len(s.enabled) == len(s.candidates) else {c["id"] for c in s.candidates})
        self.populate(self.canvas.active)

    def point(self, x, y):
        if self.worker or not self.session:
            return
        if self.canvas.adjusting:
            self.recenter(self.canvas.adjusting, x, y)
            return
        hit = self.session.point(x, y)
        status = hit["status"]
        self.unconfirmed_cross = (x, y) if status == "unconfirmed" else None
        self.canvas.cross = None
        if status == "added":
            self.guides.setChecked(True)
            self.canvas.active = hit["id"]
            self.populate(hit["id"])
            if self.session.candidates[hit["id"] - 1].get("guided") == "diffuse":
                self.message(
                    f"Tache diffuse proposée. Clique sur la zone {hit['id']}, puis appuie sur C pour comparer."
                )
            else:
                self.message(f"Zone {hit['id']} ajoutée. La croix indique le centre retenu.")
        elif status == "matched":
            self.focus_zone(hit["id"])
            self.message(f"Déjà repéré dans la zone {hit['id']}.")
        else:
            self.canvas.cross = (x, y)
            if status == "overlap":
                message = "La zone recoupe une autre correction."
            elif not self.session.diffuse:
                message = "Anneau non confirmé. Coche « Inclure les taches diffuses » pour réexaminer cette croix."
            else:
                message = "Aucune zone ajoutée. Déplace la croix avec les flèches, puis appuie sur Entrée pour réessayer."
            self.message(message, True)
        self.canvas.update()

    def adjustment_changed(self):
        self.unconfirmed_cross = None
        if self.canvas.adjusting:
            self.message(
                f"Zone {self.canvas.adjusting} · Entrée pour recalculer, Échap pour annuler."
            )
        else:
            self.message("Réglage annulé. La zone reste inchangée.")
        self.sync()

    def recenter(self, index, x, y):
        if not self.session.recenter(index, x, y, radius=self.canvas.pending_radius):
            self.message(
                "Profil non confirmé. Ajuste le rayon ou le centre puis appuie sur Entrée, ou annule avec Échap.",
                True,
            )
            return
        self.canvas.cross = self.canvas.adjusting = self.canvas.pending_radius = None
        self.populate(index)
        if index in self.session.enabled:
            self.message(f"Zone {index} recalculée. Compare avec C et masque les repères avec H.")
        else:
            self.message(f"Zone {index} recalculée. Coche-la pour voir la correction.")

    def undo_point(self):
        if self.canvas.adjusting:
            self.canvas.cancel_adjustment()
            return
        mark = self.session.undo_point()
        if mark:
            self.canvas.cross = None
            if "previous" in mark:
                self.canvas.active = mark["id"]
                self.populate(mark["id"])
                self.message(f"Zone {mark['id']} · Mesure précédente rétablie.")
            else:
                self.canvas.active = None
                self.populate()
                self.message("Dernière croix retirée.")

    def choose_output(self):
        if self.project:
            if (
                self.worker
                or not self.session
                or not self.session.enabled
                or self.canvas.adjusting is not None
            ):
                return
            try:
                selection = json.dumps(self.session.selection(), allow_nan=False)
                temp = self.project / "selection.tmp"
                temp.write_text(selection, encoding="utf-8")
                temp.replace(self.project / "selection.json")
            except (OSError, ValueError) as error:
                QMessageBox.warning(self, NAME, str(error))
                return
            self.close()
            return
        path = self.session.source.path
        xisf = path.suffix.lower() == ".xisf"
        suffix = ".xisf" if xisf else ".fits"
        filters = [XISF, FITS] if xisf else [FITS, XISF]
        proposed = path.with_name(path.stem + "-corrige" + suffix)
        i = 2
        while proposed.exists():
            proposed = path.with_name(f"{path.stem}-corrige-{i}{suffix}")
            i += 1
        name, picked = QFileDialog.getSaveFileName(
            self,
            "Enregistrer une nouvelle image",
            str(proposed),
            ";;".join(filters),
            options=QFileDialog.DontConfirmOverwrite,
        )
        if not name:
            return
        target = Path(name)
        # macOS peut laisser l’extension proposée après un changement de filtre.
        chosen = ".xisf" if (picked or filters[0]) == XISF else ".fits"
        if not target.suffix or (target.suffix.lower() == suffix and chosen != suffix):
            target = target.with_suffix(chosen)
        if xisf and target.suffix.lower() in FITS_SUFFIXES:
            answer = QMessageBox.question(
                self,
                "Exporter en FITS ?",
                "La copie FITS contiendra l’image corrigée et ses mots-clés FITS. "
                "Pour conserver les propriétés PixInsight et les cartes annexes, choisis XISF. "
                "Continuer en FITS ?",
                QMessageBox.Yes | QMessageBox.No,
                QMessageBox.No,
            )
            if answer != QMessageBox.Yes:
                return
        self.write(target)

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
