"""Visionneuse. Toutes les coordonnées internes suivent le tableau du FITS."""

import numpy as np
from PySide6.QtCore import QPointF, QRectF, Qt, Signal
from PySide6.QtGui import QColor, QFont, QImage, QPainter, QPen
from PySide6.QtWidgets import QWidget


def screen_image(a):
    format = QImage.Format_RGB888 if a.ndim == 3 else QImage.Format_Grayscale8
    return QImage(a.data, a.shape[1], a.shape[0], a.strides[0], format)


class Canvas(QWidget):
    clicked = Signal(float, float)
    zoomed = Signal(str)
    picked = Signal(int)

    def __init__(self):
        super().__init__()
        self.setAccessibleName("Image. Flèches pour déplacer la croix, Entrée pour vérifier.")
        self.setFocusPolicy(Qt.StrongFocus)
        self.setMouseTracking(True)
        self.setMinimumSize(320, 270)
        self.setCursor(Qt.CrossCursor)
        self.session = None
        self.background = False
        self.compare = False
        self.split = 0.5
        self.guides = True
        self.active = None
        self.cross = None
        self.drag = None
        self.fitted = True
        self.scale = 1
        self.center = QPointF()

    def attach(self, session):
        self.session = session
        self.active = self.cross = self.drag = None
        self.fit()

    def fit(self):
        if not self.session:
            return
        d = self.session.display
        self.center = QPointF(d.w / 2, d.h / 2)
        self.fitted = True
        self.scale = min(self.width() / d.w, self.height() / d.h)
        self.refresh()

    def refresh(self):
        self.zoomed.emit(f"{self.scale * 100:.0f} %")
        self.update()

    def resizeEvent(self, event):
        if self.fitted:
            self.fit()

    def origin(self):
        return QPointF(self.width() / 2, self.height() / 2)

    def where(self, pos):
        return (pos - self.origin()) / self.scale + self.center

    def pixel(self, x, y):
        return self.origin() + (QPointF(x + 0.5, y + 0.5) - self.center) * self.scale

    def constrain(self):
        d = self.session.display
        self.center = QPointF(max(0, min(self.center.x(), d.w)), max(0, min(self.center.y(), d.h)))

    def zoom(self, value, anchor=None):
        if not self.session:
            return
        d = self.session.display
        anchor = anchor if anchor is not None else self.origin()
        old = self.where(anchor)
        self.scale = max(min(1, self.width() / d.w, self.height() / d.h) * 0.5, min(16, value))
        self.fitted = False
        self.center += old - self.where(anchor)
        self.constrain()
        self.refresh()

    def detail(self, c):
        self.active = c["id"]
        self.cross = None
        self.center = QPointF(c["x"] + 0.5, c["y"] + 0.5)
        self.zoom(min(self.width(), self.height()) / (5 * c["radius"]))

    def wheelEvent(self, e):
        if self.session:
            self.zoom(self.scale * 1.22 ** max(-3, min(3, e.angleDelta().y() / 120)), e.position())
            e.accept()

    def mousePressEvent(self, e):
        if not self.session or e.button() != Qt.LeftButton:
            return
        pos = e.position()
        self.setFocus()
        divider = self.compare and abs(pos.x() - self.width() * self.split) < 10
        self.drag = ("split" if divider else "point", pos, self.center)

    def mouseMoveEvent(self, e):
        if not self.session:
            return
        pos = e.position()
        if not self.drag:
            self.setCursor(
                Qt.SplitHCursor
                if self.compare and abs(pos.x() - self.width() * self.split) < 10
                else Qt.CrossCursor
            )
            return
        kind, start, center = self.drag
        if kind == "split":
            self.split = max(0.05, min(0.95, pos.x() / self.width()))
            self.update()
        elif kind == "pan" or (pos - start).manhattanLength() > 4:
            self.drag = ("pan", start, center)
            self.fitted = False
            self.center = center - (pos - start) / self.scale
            self.constrain()
            self.setCursor(Qt.ClosedHandCursor)
            self.update()

    def mouseReleaseEvent(self, e):
        if not self.drag:
            return
        kind, start, _ = self.drag
        self.drag = None
        self.setCursor(Qt.CrossCursor)
        if kind != "point" or (e.position() - start).manhattanLength() > 4:
            return
        pos = self.where(e.position())
        d = self.session.display
        if not (0 <= pos.x() < d.w and 0 <= pos.y() < d.h):
            return
        for c in self.session.candidates:
            if self.guides and (self.pixel(c["x"], c["y"]) - e.position()).manhattanLength() < max(
                12, c["radius"] * self.scale
            ):
                self.picked.emit(c["id"])
                return
        self.clicked.emit(max(0, pos.x() - 0.5), max(0, pos.y() - 0.5))

    def keyPressEvent(self, e):
        if not self.session:
            return super().keyPressEvent(e)
        if (
            self.compare
            and e.modifiers() & Qt.AltModifier
            and e.key() in (Qt.Key_Left, Qt.Key_Right)
        ):
            self.split = np.clip(
                self.split + (0.05 if e.key() == Qt.Key_Right else -0.05), 0.05, 0.95
            )
            self.update()
            return
        step = 10 if e.modifiers() & Qt.ShiftModifier else 1
        arrows = {
            Qt.Key_Left: (-1, 0),
            Qt.Key_Right: (1, 0),
            Qt.Key_Up: (0, -1),
            Qt.Key_Down: (0, 1),
        }
        d = self.session.display
        if e.key() in arrows:
            dx, dy = arrows[e.key()]
            x, y = self.cross or (round(self.center.x() - 0.5), round(self.center.y() - 0.5))
            self.cross = (max(0, min(d.w - 1, x + step * dx)), max(0, min(d.h - 1, y + step * dy)))
            if not self.rect().adjusted(8, 8, -8, -8).contains(self.pixel(*self.cross).toPoint()):
                self.center = QPointF(*self.cross)
                self.fitted = False
            self.update()
        elif e.key() in (Qt.Key_Enter, Qt.Key_Return):
            self.clicked.emit(
                *(self.cross or (round(self.center.x() - 0.5), round(self.center.y() - 0.5)))
            )
        elif e.key() == Qt.Key_Escape:
            self.active = self.cross = None
            self.update()
        else:
            super().keyPressEvent(e)

    def paintEvent(self, event):
        p = QPainter(self)
        try:
            p.fillRect(self.rect(), QColor("#080c11"))
            p.setRenderHint(QPainter.Antialiasing)
            if not self.session:
                p.setPen(QColor("#c9d6dd"))
                p.setFont(QFont("Helvetica Neue", 16))
                p.drawText(self.rect(), Qt.AlignCenter, "Dépose ici un empilement FITS linéaire")
                return
            d = self.session.display
            before, after, block = d.pixels(self.background)
            corner = self.pixel(-0.5, -0.5)
            frame = QRectF(corner.x(), corner.y(), d.w * self.scale, d.h * self.scale)
            p.save()
            p.setClipRect(frame)
            p.setRenderHint(QPainter.SmoothPixmapTransform, self.scale < 1 or self.background)

            def draw(a):
                p.drawImage(frame, screen_image(a), QRectF(0, 0, d.w / block, d.h / block))

            draw(after)
            split = self.width() * self.split
            if self.compare:
                p.save()
                p.setClipRect(QRectF(0, 0, split, self.height()), Qt.IntersectClip)
                draw(before)
                p.restore()
            if self.guides:
                for c in self.session.candidates:
                    center = self.pixel(c["x"], c["y"])
                    radius = max(8, c["radius"] * self.scale * 1.17)
                    enabled = c["id"] in self.session.enabled
                    color = QColor("#73ebd9" if enabled else "#c1c6cd")
                    style = Qt.SolidLine if enabled else Qt.DashLine
                    p.setPen(QPen(QColor(0, 0, 0, 150), 3))
                    p.setBrush(Qt.NoBrush)
                    p.drawEllipse(center, radius, radius)
                    p.setPen(QPen(color, 2.4 if c["id"] == self.active else 1.15, style))
                    p.drawEllipse(center, radius, radius)
                    badge = center + QPointF(radius * 0.77, -radius * 0.77)
                    p.setBrush(QColor("#111c26"))
                    p.drawEllipse(badge, 10, 10)
                    p.setFont(QFont("Helvetica Neue", 11, QFont.Bold))
                    p.drawText(
                        QRectF(badge.x() - 12, badge.y() - 10, 24, 20), Qt.AlignCenter, str(c["id"])
                    )
                for mark in self.session.marks:
                    self.draw_cross(p, self.pixel(mark["x"], mark["y"]))
            if self.cross is not None:
                self.draw_cross(p, self.pixel(*self.cross))
            p.restore()
            if self.compare:
                p.setPen(QPen(QColor("white"), 1.4))
                p.drawLine(QPointF(split, 0), QPointF(split, self.height()))
                p.setBrush(QColor("#142330"))
                center = QPointF(split, self.height() / 2)
                p.drawEllipse(center, 15, 15)
                p.setFont(QFont("Helvetica Neue", 15, QFont.Bold))
                p.drawText(QRectF(split - 15, center.y() - 15, 30, 30), Qt.AlignCenter, "⇔")
                p.setFont(QFont("Helvetica Neue", 12, QFont.Medium))
                for x, label in [(12, "Avant"), (self.width() - 80, "Après")]:
                    zone = QRectF(x, 12, 68, 27)
                    p.setPen(Qt.NoPen)
                    p.setBrush(QColor(12, 21, 32, 214))
                    p.drawRoundedRect(zone, 6, 6)
                    p.setPen(Qt.white)
                    p.drawText(zone, Qt.AlignCenter, label)
        finally:
            p.end()

    @staticmethod
    def draw_cross(p, center):
        for color, size in [("#13212f", 3.5), ("#ffce75", 1.7)]:
            p.setPen(QPen(QColor(color), size))
            for step in (QPointF(9, 0), QPointF(0, 9)):
                p.drawLine(center - step, center + step)
