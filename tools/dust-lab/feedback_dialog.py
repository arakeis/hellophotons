"""Une demande de partage après validation de toute la sélection."""

from urllib.parse import urlsplit

import numpy as np
from PySide6.QtCore import Qt, QTimer
from PySide6.QtGui import QColor, QPixmap
from PySide6.QtWidgets import (
    QDialog,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QPushButton,
    QTreeWidget,
    QTreeWidgetItem,
    QVBoxLayout,
    QWidget,
)

from branding import CREATOR
from canvas import screen_image
from feedback import estimated_transfer

STATUS = {
    "validated": ("Validé", "#85e6d5"),
    "created": ("Créé", "#8acbff"),
    "invalidated": ("Invalidé", "#ffda90"),
}


def caption(text, style="quiet"):
    label = QLabel(text)
    label.setObjectName(style)
    label.setTextFormat(Qt.PlainText)
    label.setWordWrap(True)
    return label


class ShareDialog(QDialog):
    def __init__(self, parent, session, tiles, destination, upload):
        super().__init__(parent)
        self.setWindowTitle("Partage facultatif · ByeByeDonut")
        self.setFixedWidth(526)
        self.setStyleSheet("""
            QLabel#question {font-weight:600;font-size:18px}
            QTreeWidget {background:#111924;border-radius:7px;border:1px solid #324154;outline:0}
            QTreeWidget:focus {border:1px solid #90e7dd}
            QTreeWidget::item {height:33px;padding:0 6px;border-bottom:1px solid #273444}
            QTreeWidget::item:selected {background:#203647;color:#f5fcfe}
            QTreeWidget::item:hover {background:#213344}
        """)
        self.tiles = tiles
        self.display = session.display
        self.upload = upload
        self.upload.setParent(self)
        self.upload.finished.connect(self.finished_upload)
        self.busy = False
        layout = QVBoxLayout(self)
        layout.setContentsMargins(20, 17, 20, 18)
        layout.setSpacing(10)
        n = len(tiles)
        what = "ce point" if n == 1 else f"ces {n} points"
        layout.addWidget(
            caption(f"Partager {what} pour entraîner ByeByeDonut ?", "question")
        )
        layout.addWidget(caption(f"Modèle {session.model.upper()} · {CREATOR}"))

        self.points = QTreeWidget()
        self.points.setAccessibleName(
            "Statut final des points. Choisis une ligne pour voir ses extraits."
        )
        self.points.setColumnCount(3)
        self.points.setHeaderHidden(True)
        self.points.setRootIsDecorated(False)
        header = self.points.header()
        header.setStretchLastSection(False)
        header.setSectionResizeMode(QHeaderView.ResizeToContents)
        header.setSectionResizeMode(1, QHeaderView.Stretch)
        for i, t in enumerate(tiles, 1):
            m = t.metadata
            zone = m["zone"]
            kind = "Ombre" if zone["sign"] == "dark" else "Halo clair"
            if "halo_offset" in zone:
                kind = "Ombre et halo"
            status, color = STATUS[m["decision"]]
            name = session.candidates[i - 1].get("label", str(i))
            item = QTreeWidgetItem(self.points, [name, kind, status])
            item.setForeground(0, QColor("#a7b6c8"))
            item.setForeground(2, QColor(color))
            item.setTextAlignment(2, Qt.AlignRight | Qt.AlignVCenter)
        layout.addWidget(self.points)
        self.points.ensurePolished()
        self.points.setFixedHeight(2 + min(n, 5) * self.points.sizeHintForRow(0))
        layout.addWidget(
            caption(
                "Le partage inclut les extraits avant et après de chaque point, son statut et les réglages du modèle. "
                "Le fichier complet, son nom et ses en-têtes restent sur ton ordinateur."
            )
        )
        size = f"{estimated_transfer(session, tiles) / 1e6:.1f}".replace(".", ",")
        layout.addWidget(
            caption(f"Environ {size} Mo vers {urlsplit(destination.url).netloc}")
        )
        self.toggle = QPushButton()
        self.toggle.setObjectName("link")
        self.toggle.setCheckable(True)
        layout.addWidget(self.toggle, alignment=Qt.AlignLeft)
        self.preview = QWidget()
        pair = QHBoxLayout(self.preview)
        pair.setContentsMargins(0, 0, 0, 0)
        self.images = []
        for name in ("Avant", "Après"):
            column = QVBoxLayout()
            image = QLabel()
            image.setAlignment(Qt.AlignCenter)
            image.setAccessibleName(name)
            self.images.append(image)
            column.addWidget(image)
            column.addWidget(caption(name), alignment=Qt.AlignCenter)
            pair.addLayout(column)
        layout.addWidget(self.preview)
        self.toggle.toggled.connect(self.show_point)
        self.points.currentItemChanged.connect(self.show_point)

        self.note = caption("", "help")
        self.note.hide()
        layout.addWidget(self.note)
        buttons = QHBoxLayout()
        buttons.addStretch()
        self.decline = QPushButton("Non merci")
        self.decline.clicked.connect(self.reject)
        self.decline.setDefault(True)
        self.decline.setFocus()
        self.share = QPushButton(
            "Partager ce point" if n == 1 else f"Partager les {n} points"
        )
        self.share.setObjectName("primary")
        self.share.clicked.connect(self.start_upload)
        for button in (self.toggle, self.decline, self.share):
            button.setAutoDefault(False)
        buttons.addWidget(self.decline)
        buttons.addWidget(self.share)
        layout.addLayout(buttons)
        self.points.setCurrentItem(self.points.topLevelItem(0))

    def show_point(self):
        index = self.points.currentIndex().row()
        if index < 0:
            return
        show = self.toggle.isChecked()
        self.toggle.setText(
            ("Masquer" if show else "Voir") + f" les extraits · point {index + 1}"
        )
        self.preview.setVisible(show)
        if show:
            # Même rendu de fond de ciel que dans l'éditeur, sans les repères.
            tile = self.tiles[index]
            before, after, step = self.display.pixels(True)
            x, y = tile.left // step, tile.top // step
            h, w = (int(np.ceil(tile.metadata[k] / step)) for k in ("height", "width"))
            for target, pixels in zip(self.images, (before, after), strict=True):
                crop = np.ascontiguousarray(pixels[y : y + h, x : x + w])
                target.setPixmap(
                    QPixmap.fromImage(screen_image(crop)).scaled(
                        215, 128, Qt.KeepAspectRatio, Qt.SmoothTransformation
                    )
                )
        self.fit_contents()

    def fit_contents(self):
        self.adjustSize()
        if self.isVisible():
            screen = self.screen().availableGeometry()
            over = self.frameGeometry().bottom() - screen.bottom() + 8
            if over > 0:
                self.move(self.x(), max(screen.top(), self.y() - over))

    def start_upload(self):
        if self.busy:
            return
        self.busy = True
        self.share.setEnabled(False)
        self.decline.setEnabled(False)
        self.note.setText("Envoi en cours…")
        self.note.show()
        self.fit_contents()
        self.upload.start()

    def finished_upload(self):
        self.busy = False
        self.decline.setEnabled(True)
        self.decline.setText("Fermer")
        if self.upload.error:
            self.note.setText(self.upload.error + " Le traitement est conservé.")
            self.share.setText("Réessayer")
            self.share.setEnabled(True)
        else:
            self.note.setText(self.upload.result)
            self.share.hide()
            QTimer.singleShot(1300, self, self.accept)
        self.fit_contents()

    def reject(self):
        if not self.busy:
            super().reject()
