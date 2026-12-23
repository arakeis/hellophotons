"""Application de bureau autonome. Lancement par python desktop.py [image.fits ou image.xisf]."""

import json
import sys
import time
from pathlib import Path

import numpy as np
import tuning
from PySide6.QtCore import QEvent, QSignalBlocker, Qt, QThread, QTimer, Signal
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
    QMainWindow,
    QMessageBox,
    QPushButton,
    QSizePolicy,
    QSlider,
    QScrollArea,
    QSplitter,
    QVBoxLayout,
    QWidget,
)

from branding import NAME
from canvas import Canvas, Marker
from feedback import Destination, selection
from feedback_dialog import ShareDialog
from feedback_format import ReplayMismatch
from image_io import FITS_SUFFIXES
from session import Session, Source
from point_list import DETAIL, MARKER, PointList

FITS = "Images FITS (*.fits *.fit *.fts *.FITS *.FIT *.FTS)"
XISF = "Images PixInsight (*.xisf *.XISF)"
IMAGES = "Images FITS et XISF (*.fits *.fit *.fts *.xisf *.FITS *.FIT *.FTS *.XISF)"
STYLE = """
QWidget{background:#121923;color:#e5edf5;font-size:13px;font-family:"Helvetica Neue","Segoe UI",sans-serif}
QFrame#top{border-bottom:1px solid #293442}
QFrame#side{background:#171f2b;border-left:1px solid #2a3544}
QWidget#correction, QWidget#correction QWidget#fine, QFrame#side QLabel, QCheckBox{background:transparent}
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
        self.error = None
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


class CorrectionPanel(QWidget):
    """Une seule proposition active, indépendante des points déjà validés."""

    def __init__(self, window):
        super().__init__()
        self.win = window
        self.key = self.base = self.controls = None
        self.dirty = False
        self.overrides = {}
        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.timeout.connect(self.prepare)
        self.redraw = QTimer(self)
        self.redraw.setSingleShot(True)
        self.redraw.timeout.connect(self.preview)
        self.setObjectName("correction")
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 3, 0, 3)
        layout.setSpacing(5)
        self.sliders = {}
        self.values = {}

        def slider(parent, key, title, low, high):
            value = label("", "findings")
            control = QSlider(Qt.Horizontal)
            control.setAccessibleName(title)
            control.setRange(low, high)
            control.setMinimumHeight(20)
            control.valueChanged.connect(lambda n: self.change(key, n))
            self.sliders[key] = control
            self.values[key] = value
            parent.addLayout(row(label(title, "title" if key == "power" else "quiet"), None, value))
            parent.addWidget(control)

        slider(layout, "power", "Intensité", 1, 150)
        self.fine = button("▸ Réglages fins", self.expand, "link", toggle=True)
        self.reset = button("↺ Rétablir", self.restore, "link")
        self.reset.setToolTip("Rétablir la proposition du moteur")
        layout.addLayout(row(self.fine, None, self.reset))
        self.details = QWidget()
        self.details.setObjectName("fine")
        options = QVBoxLayout(self.details)
        options.setContentsMargins(0, 0, 0, 4)
        options.setSpacing(3)
        self.dark = button("Ombre", lambda on: on and self.change("sign", "dark"), toggle=True)
        self.bright = button("Halo clair", lambda on: on and self.change("sign", "bright"), toggle=True)
        self.group = QButtonGroup(self)
        self.group.addButton(self.dark)
        self.group.addButton(self.bright)
        options.addLayout(row(self.dark, self.bright))
        slider(options, "radius", "Rayon extérieur", 210, 3360)
        slider(options, "inner", "Rayon intérieur", 0, 3359)
        slider(options, "soft", "Douceur des bords", 0, 75)
        self.details.hide()
        layout.addWidget(self.details)
        self.keep = button("Garder la correction", self.commit, "primary")
        layout.addWidget(self.keep)

    def expand(self, on):
        self.fine.setText("▾ Réglages fins" if on else "▸ Réglages fins")
        self.details.setVisible(on)
        self.win.canvas.fine = on
        self.win.canvas.update()

    def sync(self, ready):
        w, c = self.win, self.win.canvas
        s, m = w.session, c.marker
        zone = s.candidates[c.active - 1] if ready and c.active in s.enabled else None
        key = None
        if ready and m:
            key = (id(s), m.name, m.x, m.y, m.radius)
        elif zone:
            key = (id(s), id(zone), c.cross if c.adjusting else None, c.pending_radius)
        if key and key == self.key:
            return
        self.setVisible(key is not None)
        if not key or not self.key or key[:2] != self.key[:2]:
            self.overrides = {}
        elif self.base and self.controls:
            defaults = tuning.settings(self.base)
            self.overrides = {k: v for k, v in self.controls.items() if v != defaults[k]}
            if "inner" in self.overrides:
                self.overrides["inner"] /= self.base["radius"]
        self.timer.stop()
        self.redraw.stop()
        if s:
            s.preview()
        c.preview_inner = None
        self.key, self.base, self.controls = key, None, None
        self.dirty = False
        if not key:
            self.fine.setChecked(False)
            return
        if m or c.adjusting:
            self.dirty = True
            self.keep.show()
            self.keep.setEnabled(False)
            self.sliders["power"].setEnabled(False)
            self.sliders["inner"].setEnabled(False)
            self.sliders["soft"].setEnabled(False)
            self.dark.setEnabled(False)
            self.bright.setEnabled(False)
            self.reset.hide()
            self.timer.start(140)
        else:
            self.method = "current"
            self.base = zone.get("proposal", zone)
            self.controls = zone.get("controls", tuning.settings(self.base)).copy()
            self.initial = self.controls.copy()
            self.render()

    def prepare(self):
        self.timer.stop()
        w, c = self.win, self.win.canvas
        m = c.marker
        if not self.key or not (m or c.adjusting):
            return
        report = []
        try:
            if m:
                self.base, self.method = w.session.proposal(
                    None, m.x, m.y, m.radius, report=report,
                )
            else:
                old = w.session.candidates[c.active - 1]
                self.base, self.method = w.session.proposal(
                    c.active, *c.cross, c.pending_radius or old["radius"],
                )
        except ValueError as exc:
            self.hide()
            self.dirty = False
            w.sync()
            w.message(str(exc), True)
            return
        self.controls = tuning.settings(self.base)
        self.controls.update(self.overrides)
        if "inner" in self.overrides:
            self.controls["inner"] *= self.base["radius"]
        self.initial = None
        self.render()
        if self.method == "manual":
            reason = report[0] if report else "Mesure incertaine."
            w.message(reason + " Ajuste l’intensité avant de garder la correction.", True)
        elif self.base.get("clipped"):
            w.message("Le bord coupe le donut. Vérifie la partie visible.")
        else:
            w.message("Ajuste l’intensité si nécessaire, puis garde la correction.")
        self.preview()

    def render(self):
        self.dark.setEnabled(True)
        self.bright.setEnabled(True)
        opts, base = self.controls, self.base
        paired = "halo_offset" in base
        maximum = tuning.max_power(base, opts["sign"])
        opts["power"] = min(opts["power"], maximum)
        self.fine.setVisible(not paired)
        if paired:
            self.fine.setChecked(False)
        with QSignalBlocker(self.dark), QSignalBlocker(self.bright):
            (self.dark if opts["sign"] == "dark" else self.bright).setChecked(True)
        for key, slider in self.sliders.items():
            slider.setEnabled(True)
            n = base["radius"] if key == "radius" else opts[key]
            length = key in ("radius", "inner")
            with QSignalBlocker(slider):
                if key == "power":
                    slider.setMaximum(maximum)
                    slider.setToolTip(f"100 % correspond à la proposition. Limite de ce profil {maximum} %.")
                if key == "inner":
                    slider.setMaximum(round(base["radius"] * 9))
                slider.setValue(round(n * 10) if length else n)
            self.values[key].setText(pixels(n) if length else f"{n} %")
        self.reset.setVisible(opts != tuning.settings(base))
        self.dirty = opts != self.initial
        self.keep.setEnabled(self.dirty)
        self.keep.setVisible(self.dirty)

    def change(self, key, n):
        c = self.win.canvas
        if key == "radius":
            self.values[key].setText(pixels(n / 10))
            if c.marker:
                c.marker.radius = n / 10
                self.win.update_marker()
            else:
                c.pending_radius = n / 10
                c.place_center(*(c.cross if c.adjusting else (self.base["x"], self.base["y"])))
            return
        if not self.base:
            return
        self.controls[key] = n / 10 if key == "inner" else n
        self.render()
        self.win.sync()
        if not self.redraw.isActive():
            self.redraw.start(30)

    def restore(self):
        self.overrides = {}
        self.controls = tuning.settings(self.base)
        self.render()
        self.win.sync()
        self.preview()

    def preview(self):
        self.redraw.stop()
        w = self.win
        if not self.base:
            return
        try:
            item = tuning.adjust(self.base, **self.controls)
            w.session.preview(item if self.dirty else None)
        except ValueError as exc:
            w.message(str(exc), True)
            self.keep.setEnabled(False)
            return
        w.canvas.preview_inner = item.get("inner_radius")
        w.canvas.update()
        w.sync()

    def commit(self):
        w, c = self.win, self.win.canvas
        if not self.base or not self.dirty or w.worker:
            return
        self.redraw.stop()
        marker = c.marker
        try:
            index = w.session.keep(
                self.base, self.method, self.controls,
                name=marker.name if marker else self.base.get("label"),
            )
        except ValueError as exc:
            w.message(str(exc), True)
            return
        if marker:
            c.markers.remove(marker)
            c.marker = None
        c.active = index
        c.cross = c.adjusting = c.pending_radius = w.unconfirmed_cross = None
        w.mark_button.setChecked(False)
        w.populate(index)
        c.setFocus()
        w.message(f"Point {w.point_label(index)} · Correction gardée. Compare avec C.")


class Window(QMainWindow):
    validated = Signal(object, object)

    def __init__(self, project=None):
        super().__init__()
        self.project = project
        self.notify_applied = False
        self.validated.connect(self.offer_share)
        self.setWindowTitle(NAME)
        self.setMinimumSize(876, 590)
        screen = self.screen().availableGeometry()
        self.resize(int(screen.width() * 0.80), int(screen.height() * 0.80))
        self.move(screen.center() - self.rect().center())
        self.setAcceptDrops(project is None)
        self.session = None
        self.worker = None
        self.canvas = Canvas()
        self.marker_number = 0
        self.marker_radius = 60.0
        self.canvas.marker_clicked.connect(self.add_marker)
        self.canvas.marker_picked.connect(self.pick_marker)
        self.canvas.marker_moved.connect(self.update_marker)
        self.canvas.measure_requested.connect(self.measure_marker)
        self.canvas.remove_requested.connect(self.remove_marker)
        self.canvas.marking_finished.connect(self.finish_marking)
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
        self.image_size = label("")
        header = row(label(NAME, "brand"), self.open_file, self.name, self.image_size)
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
        shell = QVBoxLayout(panel)
        shell.setContentsMargins(0, 0, 0, 0)
        shell.setSpacing(0)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        inner = QFrame()
        inner.setObjectName("side")
        scroll.setWidget(inner)
        shell.addWidget(scroll, 1)
        side = QVBoxLayout(inner)
        side.setContentsMargins(16, 15, 16, 15)
        side.setSpacing(7)
        self.count = label("Points · 0", "title")
        self.summary = label("0 à corriger")
        side.addLayout(row(self.count, None, self.summary))
        self.findings = label("", "quiet", True)
        self.findings.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Preferred)
        self.all = button("Tout cocher", self.toggle_all, "link")
        side.addLayout(row(self.findings, self.all))
        self.diffuse = QCheckBox("Inclure les taches diffuses")
        self.diffuse.setToolTip(
            "Recherche aussi les taches presque pleines, automatiquement et au pointage. Vérifie les nébuleuses et les halos d’étoiles."
        )
        self.diffuse.toggled.connect(self.reanalyze)
        side.addWidget(self.diffuse)
        self.mark_button = button("＋ Marquer un donut", self.toggle_marking, toggle=True)
        self.mark_button.setToolTip("Place plusieurs croix, puis vérifie chaque repère avec Entrée.")
        side.addWidget(self.mark_button)
        self.zones = PointList()
        self.zones.setMinimumHeight(61)
        self.zones.itemChanged.connect(self.checked)
        self.zones.itemClicked.connect(self.open_zone)
        self.zones.itemActivated.connect(self.activate_point)
        self.zones.currentItemChanged.connect(self.highlight)
        for key, action in [
            ("Esc", self.finish_marking), ("Del", self.remove_marker), ("Backspace", self.remove_marker)
        ]:
            shortcut = QShortcut(QKeySequence(key), self.zones, activated=action)
            shortcut.setContext(Qt.WidgetShortcut)
        side.addWidget(self.zones, 1)
        self.dimensions = label("", "quiet", True)
        self.guide_label = label("", "help", True)
        self.guides.toggled.connect(self.sync)
        side.addWidget(self.guide_label)
        self.info = label(
            "FITS ou XISF mono, RVB ou Bayer, avant retrait du gradient et étirement.",
            "quiet",
            True,
        )
        self.info.setMinimumHeight(34)
        side.addWidget(self.info)
        self.correction = CorrectionPanel(self)
        self.correction.details.layout().addWidget(self.dimensions)
        self.correction.setToolTip("Glisse la croix pour déplacer le centre et le point blanc pour régler le rayon.")
        self.canvas.cancel_requested.connect(self.cancel_tuning)
        side.addWidget(self.correction)
        self.remove_button = button("Retirer", self.remove_marker, "link")
        self.remove_button.setAccessibleName("Retirer le repère sélectionné")
        self.measure_button = button("Mesurer · Entrée", self.measure_marker, "link")
        self.measure_button.setToolTip("Flèches pour déplacer la croix, [ et ] pour régler le rayon.")
        self.undo = button("Retirer la dernière croix", self.undo_point, "link")
        self.undo.setStyleSheet("text-align: left")
        side.addLayout(row(self.remove_button, self.undo, None, self.measure_button))
        self.export = button(
            "Appliquer à HelloPhotons" if project else "Enregistrer une copie…",
            self.choose_output,
            "primary",
        )
        bottom = QVBoxLayout()
        bottom.setContentsMargins(16, 0, 16, 12)
        bottom.addWidget(self.export)
        shell.addLayout(bottom)
        if project:
            bottom.addWidget(button("Annuler", self.close))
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
        self.dimensions.setVisible(bool(active and not self.correction.dirty))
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
            self.correction.fine.setToolTip(detail)
        if not self.canvas.guides:
            text = "Appuie sur H pour retrouver les contours et les croix."
        elif self.canvas.marker:
            text = "Glisse la croix ou le point blanc pour régler le centre ou le rayon."
        elif self.canvas.marking:
            text = "Clique au centre de chaque donut manqué. Échap pour terminer."
        elif self.canvas.active:
            text = "Glisse le point blanc pour régler le rayon. Clique dans la zone pour déplacer la croix."
        else:
            text = "Clique au centre d’un anneau manqué pour placer une croix."
        if not active:
            self.correction.fine.setToolTip("")
        self.guide_label.setText(text)
        self.guide_label.setVisible(not active and not self.canvas.marker)
        self.canvas.setAccessibleDescription(text)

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
        self.correction.sync(ready)
        pending = pending or (self.correction.dirty and not self.canvas.marker)
        self.mark_button.setEnabled(ready and not pending)
        marker = self.canvas.marker
        self.undo.setVisible(bool(not marker and (pending or (self.session and self.session.marks))))
        self.remove_button.setVisible(bool(marker))
        self.measure_button.setVisible(bool(marker and not self.correction.base))
        self.measure_button.setEnabled(bool(ready and marker and self.canvas.guides))
        self.remove_button.setEnabled(bool(ready and marker))
        self.diffuse.setEnabled(not self.worker and not pending)
        self.undo.setEnabled(bool(ready and (pending or self.session.marks)))
        self.export.setEnabled(bool(ready and self.session.enabled and not pending and not self.correction.dirty))
        self.export.setVisible(not self.correction.dirty)
        self.all.setEnabled(bool(ready and self.session.candidates))
        self.all.setVisible(bool(ready and self.session.candidates))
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
            self.count.setText(f"Points · {total + len(self.canvas.markers)}")
            self.summary.setText(f"{n} à corriger")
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
        if same and self.unconfirmed_cross and self.canvas.marker:
            x, y = self.unconfirmed_cross
            if any(np.hypot(c["x"] - x, c["y"] - y) < c["radius"] for c in session.candidates):
                self.canvas.markers.remove(self.canvas.marker)
                self.canvas.marker = None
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
        self.image_size.setText(f"{d.w} × {d.h} · {kind}")
        self.image_size.setToolTip(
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
            self.marker_number = 0
            self.marker_radius = 60.0
            for c in session.candidates:
                number = 0
                for letter in c.get("label", ""):
                    number = 26 * number + ord(letter) - 64
                self.marker_number = max(self.marker_number, number)
            self.mark_button.setChecked(False)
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
        if self.canvas.marker:
            self.show_marker()
        self.canvas.setFocus()

    def point_label(self, index):
        return self.session.candidates[index - 1].get("label", str(index))

    def populate(self, selected=None):
        self.findings.setText(findings_text(self.session.candidates))
        with QSignalBlocker(self.zones):
            self.zones.clear()
            # Les lettres gardent leur place, quel que soit l'ordre de validation.
            points = [(self.point_label(c["id"]), c) for c in self.session.candidates]
            points.extend((m.name, m) for m in self.canvas.markers)
            for name, point in sorted(points, key=lambda p: (not p[0].isdigit(), len(p[0]), p[0])):
                if isinstance(point, Marker):
                    self.zones.add_point(
                        name, "Repère", "R " + pixels(point.radius), manual=True, marker=point
                    )
                    continue
                i = point["id"]
                kind = "Ombre" if point["sign"] == "dark" else "Halo clair"
                if "halo_offset" in point:
                    kind = "Ombre et halo"
                if "axis_ratio" in point:
                    radius = "R " + pixels(point["radius"])
                else:
                    radius = f"R ≈ {point['radius']:.0f} px"
                item = self.zones.add_point(
                    name, kind, radius, manual=i > self.session.automatic,
                    zone=i, checked=i in self.session.enabled,
                )
                detail = f"Centre ({point['x']:.1f}, {point['y']:.1f}) · rayon {pixels(point['radius'])}"
                if point.get("guided") == "diffuse":
                    detail += " · Tache diffuse"
                if point.get("guided") in ("recentered", "resized"):
                    detail += " · Mesure ajustée"
                item.setToolTip(detail)
            current = self.zones.find_point(selected, self.canvas.marker)
            if current:
                self.zones.setCurrentItem(current)
        self.sync()

    def checked(self, item):
        index = item.data(Qt.UserRole)
        if self.worker or not index:
            return
        ids = self.session.enabled.copy()
        (ids.add if item.checkState() == Qt.Checked else ids.discard)(index)
        self.session.select(ids)
        if self.correction.base and self.correction.dirty and self.canvas.active != index:
            self.correction.redraw.start(0)
        with QSignalBlocker(self.zones):
            self.zones.describe(item, *item.data(DETAIL))
        self.sync()

    def highlight(self, item, previous):
        del previous
        index = item.data(Qt.UserRole) if item else None
        if self.canvas.adjusting and self.canvas.adjusting != index:
            self.canvas.cancel_adjustment()
        self.canvas.active = index
        self.canvas.marker = item.data(MARKER) if item else None
        if self.canvas.marker:
            self.canvas.cross = self.unconfirmed_cross = None
            self.guides.setChecked(True)
            self.show_marker()
        elif index:
            self.unconfirmed_cross = self.canvas.cross = None
            self.mark_button.setChecked(False)
            self.message(f"Point {self.point_label(index)} · Compare avec C et masque les repères avec H.")
        self.sync()

    def activate_point(self, item):
        if item.data(MARKER):
            self.measure_marker()
        else:
            self.open_zone(item)

    def open_zone(self, item):
        if self.worker:
            return
        if item.data(MARKER):
            self.canvas.setFocus()
        else:
            self.focus_zone(item.data(Qt.UserRole))

    def focus_zone(self, index):
        self.finish_marking()
        c = self.session.candidates[index - 1]
        self.zones.setCurrentItem(self.zones.find_point(index))
        self.canvas.detail(c)
        self.canvas.setFocus()
        self.sync()
        self.message(f"Point {self.point_label(index)} · Compare avec C et masque les repères avec H.")

    def toggle_all(self):
        s = self.session
        s.select(set() if len(s.enabled) == len(s.candidates) else {c["id"] for c in s.candidates})
        self.populate(self.canvas.active)
        if self.correction.base and self.correction.dirty:
            self.correction.redraw.start(0)

    def toggle_marking(self, on):
        self.canvas.marking = on
        if on:
            retry = self.canvas.cross if self.unconfirmed_cross is not None else None
            if self.canvas.active:
                self.marker_radius = self.session.candidates[self.canvas.active - 1]["radius"]
            self.zones.setCurrentRow(-1)
            self.canvas.active = self.canvas.cross = self.unconfirmed_cross = None
            self.guides.setChecked(True)
            self.message("Les repères à vérifier restent hors de la copie et du partage.")
            if retry is not None:
                marker = next((m for m in self.canvas.markers if (m.x, m.y) == retry), None)
                if marker:
                    self.zones.setCurrentItem(self.zones.find_point(marker=marker))
                else:
                    self.add_marker(*retry)
        elif not self.canvas.active:
            self.zones.setCurrentRow(-1)
            self.message("Sélectionne une croix pour la mesurer." if self.canvas.markers else "Pointage terminé.")
        self.canvas.setFocus()
        self.sync()

    def finish_marking(self):
        if self.canvas.marking:
            self.mark_button.setChecked(False)
        elif self.canvas.marker:
            self.zones.setCurrentRow(-1)
            self.message("Sélectionne une croix pour la mesurer.")
        self.sync()

    def next_label(self):
        self.marker_number += 1
        number, name = self.marker_number, ""
        while number:
            number, digit = divmod(number - 1, 26)
            name = chr(65 + digit) + name
        return name

    def add_marker(self, x, y):
        d = self.session.display
        marker = Marker(self.next_label(), min(x, d.w - 1), min(y, d.h - 1), self.marker_radius)
        self.canvas.markers.append(marker)
        item = self.zones.add_point(
            marker.name, "Repère", "R " + pixels(marker.radius), manual=True, marker=marker
        )
        self.zones.setCurrentItem(item)
        self.canvas.setFocus()

    def pick_marker(self, index):
        marker = self.canvas.markers[index]
        self.zones.setCurrentItem(self.zones.find_point(marker=marker))

    def show_marker(self):
        m = self.canvas.marker
        self.marker_radius = m.radius
        pos = self.canvas.pixel(m.x, m.y)
        if not self.canvas.rect().contains(pos.toPoint()):
            self.canvas.center += (pos - self.canvas.origin()) / self.canvas.scale
            self.canvas.fitted = False
        if m.reason:
            self.message(f"{m.name} conservé. {m.reason}", True)
            return
        d = self.session.display
        if min(m.x, m.y, d.w - m.x, d.h - m.y) < m.radius:
            self.message("Le bord coupe l’anneau. Seule la partie visible sera mesurée.")
        elif self.canvas.marking:
            self.message("Clique pour ajouter un repère. Échap termine le pointage.")
        else:
            self.message(f"Repère {m.name} · Entrée pour mesurer, Suppr pour retirer.")

    def update_marker(self):
        self.canvas.cross = self.unconfirmed_cross = None
        m = self.canvas.marker
        m.reason = ""
        with QSignalBlocker(self.zones):
            self.zones.describe(self.zones.currentItem(), m.name, "Repère", "R " + pixels(m.radius), True)
        self.show_marker()
        self.sync()

    def remove_marker(self):
        if not self.canvas.marker or self.worker:
            return
        self.unconfirmed_cross = None
        self.canvas.markers.remove(self.canvas.marker)
        self.canvas.marker = self.canvas.cross = None
        self.populate()
        self.canvas.setFocus()
        self.message("Repère retiré.")

    def measure_marker(self):
        m = self.canvas.marker
        if not m or self.worker or not self.canvas.guides:
            return
        if self.correction.overrides and self.correction.timer.isActive():
            self.correction.prepare()
        if self.correction.base and self.correction.controls != tuning.settings(self.correction.base):
            self.correction.commit()
            return
        self.canvas.setFocus()
        report = []
        index = self.session.measure_marker(m.x, m.y, m.radius, name=m.name, report=report)
        if index is None:
            m.reason = report[0] if report else "Profil incertain. Ajuste le centre ou le rayon."
            self.show_marker()
            return
        self.canvas.cross = self.unconfirmed_cross = None
        self.canvas.markers.remove(m)
        self.canvas.marker = None
        self.canvas.active = None if self.canvas.marking else index
        self.populate(self.canvas.active)
        self.message(f"Point {m.name} confirmé. Compare avec C.")

    def point(self, x, y):
        if self.worker or not self.session:
            return
        if self.canvas.adjusting and self.correction.overrides and self.correction.timer.isActive():
            self.correction.prepare()
        if self.canvas.adjusting and self.correction.base and (
            self.correction.controls != tuning.settings(self.correction.base)
            or "controls" in self.session.candidates[self.canvas.adjusting - 1]
        ):
            self.correction.commit()
            return
        if self.canvas.adjusting:
            self.recenter(self.canvas.adjusting, x, y)
            return
        self.finish_marking()
        hit = self.session.point(x, y)
        status = hit["status"]
        self.unconfirmed_cross = (x, y) if status == "unconfirmed" else None
        self.canvas.cross = None
        if status == "added":
            self.guides.setChecked(True)
            name = self.next_label()
            self.session.candidates[hit["id"] - 1]["label"] = hit["label"] = name
            self.canvas.active = hit["id"]
            self.populate(hit["id"])
            if self.session.candidates[hit["id"] - 1].get("guided") == "diffuse":
                self.message(
                    f"Tache diffuse proposée. Clique sur le point {self.point_label(hit['id'])}, puis appuie sur C pour comparer."
                )
            else:
                self.message(f"Point {name} ajouté. La croix indique le centre retenu.")
        elif status == "matched":
            self.focus_zone(hit["id"])
            self.message(f"Déjà repéré dans le point {self.point_label(hit['id'])}.")
        else:
            if status == "unconfirmed":
                self.add_marker(x, y)
                self.unconfirmed_cross = (x, y)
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
                f"Point {self.point_label(self.canvas.adjusting)} · Entrée pour recalculer, Échap pour annuler."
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
            self.message(f"Point {self.point_label(index)} recalculé. Compare avec C et masque les repères avec H.")
        else:
            self.message(f"Point {self.point_label(index)} recalculé. Coche-le pour voir la correction.")

    def cancel_tuning(self):
        if self.correction.dirty:
            self.undo_point()

    def undo_point(self):
        if self.correction.dirty and not self.canvas.adjusting:
            self.correction.key = None
            self.sync()
            self.message("Réglage annulé.")
            return
        if self.canvas.adjusting:
            self.canvas.cancel_adjustment()
            return
        self.finish_marking()
        mark = self.session.undo_point()
        if mark:
            self.canvas.cross = None
            if "previous" in mark:
                self.canvas.active = mark["id"]
                self.populate(mark["id"])
                self.message(f"Point {self.point_label(mark['id'])} · Mesure précédente rétablie.")
            else:
                self.canvas.active = None
                self.populate()
                self.message("Dernière croix retirée.")

    def choose_output(self):
        if self.correction.dirty:
            return
        if self.project:
            if (
                self.worker
                or not self.session
                or not self.session.enabled
                or self.canvas.adjusting is not None
            ):
                return
            destination = self.destination() if self.notify_applied else None
            try:
                recipe = json.dumps(self.session.selection(), allow_nan=False)
                temp = self.project / "selection.tmp"
                temp.write_text(recipe, encoding="utf-8")
                marker = self.project / "wait-for-apply"
                if destination:
                    try:
                        tiles = selection(self.session)
                        regions = [
                            [t.left, t.top, t.metadata["width"], t.metadata["height"]] for t in tiles
                        ]
                        marker.write_text(json.dumps(regions), encoding="utf-8")
                    except (ValueError, OSError):
                        # Le partage facultatif ne doit pas bloquer le traitement.
                        destination = None
                if not destination:
                    marker.unlink(missing_ok=True)
                temp.replace(self.project / "selection.json")
            except (OSError, ValueError) as error:
                QMessageBox.warning(self, NAME, str(error))
                return
            if destination:
                self.start(
                    lambda progress: self.wait_for_application(progress, regions),
                    lambda ok: self.applied(ok, destination),
                )
            else:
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

        def saved(f):
            self.message("Copie vérifiée et enregistrée. " + f.name)
            destination = self.destination()
            if destination:
                self.validated.emit(self.session, destination)

        self.start(run, saved)

    def destination(self):
        try:
            return Destination.configured()
        except ValueError as exc:
            self.message(str(exc), True)
            return None

    def wait_for_application(self, progress, regions):
        progress("Application de la sélection dans HelloPhotons…")
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline and self.project.is_dir():
            receipt = self.project / "applied"
            if receipt.is_file():
                # Le projet applique la recette en Rust. Sa sortie linéaire fait foi,
                # même si l’éditeur et l’hôte sont de versions différentes.
                try:
                    result = self.session.result
                    expected = sum(w * h for _, _, w, h in regions) * (result.shape[0] if result.ndim == 3 else 1)
                    if receipt.stat().st_size != expected * 4:
                        return False
                    with receipt.open("rb") as stream:
                        for x, y, w, h in regions:
                            view = result[..., y:y+h, x:x+w]
                            pixels = np.fromfile(stream, dtype="<f4", count=view.size).reshape(view.shape)
                            if view.astype("<f4", copy=False).tobytes() != pixels.tobytes():
                                view[...] = pixels
                                self.session.display.refresh(result, x, y, x + w, y + h)
                    receipt.unlink()
                    return True
                except (OSError, ValueError):
                    return False
            time.sleep(0.1)
        return False

    def applied(self, ok, destination):
        if ok:
            self.validated.emit(self.session, destination)
        self.close()

    def offer_share(self, session, destination):
        try:
            tiles = selection(session)
        except ValueError as exc:
            QMessageBox.information(self, NAME, f"Traitement validé. Partage indisponible. {exc}")
            return

        options = {}

        def send(_progress):
            try:
                return destination.send(session, integrated=self.project is not None, consent=True, **options)
            except ReplayMismatch:
                # Aucune seconde requête avant un clic sur Réessayer.
                options["recipe"] = False
                raise

        # Le dialogue ne lance le travail qu'au clic explicite sur Partager.
        dialog = ShareDialog(self, session, tiles, destination, Job(send, self))
        try:
            dialog.exec()
        finally:
            dialog.deleteLater()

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
