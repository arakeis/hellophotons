"""Visionneuse. Toutes les coordonnées internes suivent le tableau de pixels."""

from dataclasses import dataclass

import numpy as np
from PySide6.QtCore import QPointF, QRectF, Qt, Signal
from PySide6.QtGui import QColor, QFont, QImage, QPainter, QPen
from PySide6.QtWidgets import QWidget

from dust_messages import Message
from qt_language import percent, t

import geometry


@dataclass
class Marker:
    name: str
    x: float
    y: float
    radius: float
    reason: str | Message = ""


def screen_image(a):
    format = QImage.Format_RGB888 if a.ndim == 3 else QImage.Format_Grayscale8
    return QImage(a.data, a.shape[1], a.shape[0], a.strides[0], format)


class Canvas(QWidget):
    clicked = Signal(float, float)
    zoomed = Signal(str)
    picked = Signal(int)
    adjustment_changed = Signal()
    cancel_requested = Signal()
    marker_clicked = Signal(float, float)
    marker_picked = Signal(int)
    marker_moved = Signal()
    measure_requested = Signal()
    remove_requested = Signal()
    marking_finished = Signal()

    def __init__(self):
        super().__init__()
        self.setAccessibleName(t("dust.canvas.accessible"))
        self.setFocusPolicy(Qt.StrongFocus)
        self.setMouseTracking(True)
        self.setMinimumSize(320, 270)
        self.setCursor(Qt.CrossCursor)
        self.session = None
        self.empty_text = t("dust.canvas.empty")
        self.view = "color"
        self.brightness = 100
        self.compare = False
        self.split = 0.5
        self.guides = True
        self.fine = False
        self.preview_inner = None
        self.active = None
        self.cross = None
        self.adjusting = self.pending_radius = None
        self.drag = None
        # Brouillons visuels uniquement. La session ne connaît que les mesures acceptées.
        self.markers = []
        self.marker = None
        self.marking = False
        self.fitted = True
        self.scale = 1
        self.center = QPointF()

    def attach(self, session):
        self.session = session
        self.markers.clear()
        self.marker = None
        self.marking = False
        self.active = self.cross = self.drag = self.adjusting = self.pending_radius = None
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
        self.zoomed.emit(percent(self.scale * 100))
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
        self.cross = self.adjusting = self.pending_radius = None
        self.center = QPointF(c["x"] + 0.5, c["y"] + 0.5)
        self.zoom(min(self.width(), self.height()) / (5 * c["radius"]))

    def wheelEvent(self, e):
        if self.session:
            self.zoom(self.scale * 1.22 ** max(-3, min(3, e.angleDelta().y() / 120)), e.position())
            e.accept()

    def outline(self, c):
        if self.adjusting == c["id"]:
            return self.pixel(*self.cross), (self.pending_radius or c["radius"]) * self.scale
        return self.pixel(c["x"], c["y"]), c["radius"] * self.scale

    def handle(self):
        if self.guides and self.marker:
            m = self.marker
            center = self.pixel(m.x, m.y)
            radius = m.radius * self.scale
            if center.x() + radius > self.width() - 7 and center.x() >= radius + 7:
                radius = -radius
            return center + QPointF(radius, 0)
        if not self.guides or not self.active:
            return None
        c = self.session.candidates[self.active - 1]
        center, radius = self.outline(c)
        # Intersection du bord avec l'horizontale, même pour une ellipse inclinée.
        return center + QPointF(radius / np.hypot(*geometry.axes(c, 1, 0)), 0)

    def on_handle(self, pos):
        handle = self.handle()
        if handle is None:
            return False
        distance = (pos - handle).manhattanLength()
        if self.marker:
            # À faible zoom la poignée peut être à quelques pixels de la croix.
            center = self.pixel(self.marker.x, self.marker.y)
            if (pos - center).manhattanLength() <= distance:
                return False
        return distance <= 12

    def move_handle(self, pos):
        if self.marker:
            center = self.pixel(self.marker.x, self.marker.y)
            radius = abs(pos.x() - center.x()) / self.scale
            self.marker.radius = float(np.clip(radius, *geometry.MANUAL_RADII))
            self.marker_moved.emit()
            self.update()
            return
        c = self.session.candidates[self.active - 1]
        center, _ = self.outline(c)
        radius = (pos.x() - center.x()) * np.hypot(*geometry.axes(c, 1, 0)) / self.scale
        self.pending_radius = float(np.clip(radius, *geometry.limits(c, manual=True)))
        self.place_center(*(self.cross if self.adjusting else (c["x"], c["y"])))

    def mousePressEvent(self, e):
        if not self.session or e.button() != Qt.LeftButton:
            return
        pos = e.position()
        self.setFocus()
        if self.on_handle(pos):
            self.drag = ("radius", pos, self.center)
            return
        if self.guides and not self.adjusting:
            for i in reversed(range(len(self.markers))):
                marker = self.markers[i]
                if (pos - self.pixel(marker.x, marker.y)).manhattanLength() <= 12:
                    self.marker_picked.emit(i)
                    self.drag = ("marker", pos, self.center)
                    return
        divider = self.compare and abs(pos.x() - self.width() * self.split) < 10
        if self.guides and self.active and not divider:
            center, _ = self.outline(self.session.candidates[self.active - 1])
            if (pos - center).manhattanLength() <= 12:
                self.drag = ("center", pos, self.center)
                return
        self.drag = ("split" if divider else "point", pos, self.center)

    def mouseMoveEvent(self, e):
        if not self.session:
            return
        pos = e.position()
        if not self.drag:
            if self.on_handle(pos):
                self.setCursor(Qt.SizeHorCursor)
                return
            self.setCursor(
                Qt.SplitHCursor
                if self.compare and abs(pos.x() - self.width() * self.split) < 10
                else Qt.CrossCursor
            )
            return
        kind, start, center = self.drag
        if kind == "radius":
            self.move_handle(pos)
        elif kind == "marker":
            self.move_marker(pos)
        elif kind == "center":
            self.move_center(pos)
        elif kind == "split":
            self.split = max(0.05, min(0.95, pos.x() / self.width()))
            self.update()
        elif kind == "pan" or (pos - start).manhattanLength() > 4:
            self.drag = ("pan", start, center)
            self.fitted = False
            self.center = center - (pos - start) / self.scale
            self.constrain()
            self.setCursor(Qt.ClosedHandCursor)
            self.update()

    def move_center(self, pos):
        d = self.session.display
        point = self.where(pos)
        self.place_center(max(0, min(d.w - 1, point.x() - .5)), max(0, min(d.h - 1, point.y() - .5)))

    def move_marker(self, pos):
        if self.marker is None:
            return
        d = self.session.display
        point = self.where(pos)
        self.marker.x = max(0, min(d.w - 1, point.x() - 0.5))
        self.marker.y = max(0, min(d.h - 1, point.y() - 0.5))
        self.marker_moved.emit()
        self.update()

    def mouseReleaseEvent(self, e):
        if not self.drag:
            return
        kind, start, _ = self.drag
        self.drag = None
        self.setCursor(Qt.CrossCursor)
        if kind == "center":
            self.move_center(e.position())
            return
        if kind == "marker":
            if e.position() != start:
                self.move_marker(e.position())
            return
        if kind == "radius":
            if e.position() != start or self.pending_radius is not None:
                self.move_handle(e.position())
            return
        if kind in ("pan", "split") or (e.position() - start).manhattanLength() > 4:
            return
        pos = self.where(e.position())
        d = self.session.display
        if not (0 <= pos.x() < d.w and 0 <= pos.y() < d.h):
            return
        x, y = max(0, pos.x() - 0.5), max(0, pos.y() - 0.5)
        if self.marking:
            if self.guides:
                self.marker_clicked.emit(min(x, d.w - 1), min(y, d.h - 1))
            return
        if self.guides and self.active:
            c = self.session.candidates[self.active - 1]
            center, radius = self.outline(c)
            delta = e.position() - center
            if np.hypot(*geometry.axes(c, delta.x(), delta.y())) <= radius:
                self.place_center(x, y)
                return
        if self.adjusting:
            return
        if self.guides:
            for c in self.session.candidates:
                if np.hypot(*geometry.axes(c, x - c["x"], y - c["y"])) <= max(
                    12 / self.scale, c["radius"]
                ):
                    self.picked.emit(c["id"])
                    return
        self.clicked.emit(x, y)

    def place_center(self, x, y):
        self.adjusting = self.active
        self.cross = (x, y)
        self.adjustment_changed.emit()
        self.update()

    def cancel_adjustment(self):
        self.drag = None
        self.cross = self.adjusting = self.pending_radius = None
        self.adjustment_changed.emit()
        self.update()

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
        if self.marker and e.key() in (Qt.Key_Backspace, Qt.Key_Delete):
            self.remove_requested.emit()
            return
        if self.marker and self.guides and e.key() in (Qt.Key_BracketLeft, Qt.Key_BracketRight):
            delta = step if e.key() == Qt.Key_BracketRight else -step
            self.marker.radius = float(np.clip(self.marker.radius + delta, *geometry.MANUAL_RADII))
            self.marker_moved.emit()
            self.update()
            return
        if e.key() in arrows:
            dx, dy = arrows[e.key()]
            if self.marker:
                if self.guides:
                    pos = self.pixel(self.marker.x + step * dx, self.marker.y + step * dy)
                    self.move_marker(pos)
                    if not self.rect().contains(pos.toPoint()):
                        self.center = QPointF(self.marker.x + 0.5, self.marker.y + 0.5)
                        self.fitted = False
                return
            if self.active and self.guides and self.cross is None:
                c = self.session.candidates[self.active - 1]
                self.place_center(c["x"], c["y"])
            x, y = self.cross or (round(self.center.x() - 0.5), round(self.center.y() - 0.5))
            self.cross = (max(0, min(d.w - 1, x + step * dx)), max(0, min(d.h - 1, y + step * dy)))
            if not self.rect().adjusted(8, 8, -8, -8).contains(self.pixel(*self.cross).toPoint()):
                self.center = QPointF(*self.cross)
                self.fitted = False
            if self.adjusting:
                self.adjustment_changed.emit()
            self.update()
        elif e.key() in (Qt.Key_Enter, Qt.Key_Return):
            if self.marker or self.marking:
                if self.guides:
                    if self.marker:
                        self.measure_requested.emit()
                    else:
                        self.marker_clicked.emit(*(self.cross or (self.center.x(), self.center.y())))
                return
            self.clicked.emit(
                *(self.cross or (round(self.center.x() - 0.5), round(self.center.y() - 0.5)))
            )
        elif e.key() == Qt.Key_Escape:
            if self.marking or self.marker:
                self.marking_finished.emit()
            elif self.adjusting:
                self.cancel_adjustment()
            else:
                self.cross = None
                self.cancel_requested.emit()
                self.update()
        else:
            super().keyPressEvent(e)

    def draw_photo(self, painter, frame, split):
        display = self.session.display
        background = self.view == "background"
        before, after, block = display.pixels(background)
        source = QRectF(0, 0, display.w / block, display.h / block)

        def draw(target):
            target.setRenderHint(QPainter.SmoothPixmapTransform, self.scale < 1 or background)
            target.drawImage(frame, screen_image(after), source)
            if self.compare:
                target.save()
                target.setClipRect(QRectF(0, 0, split, self.height()), Qt.IntersectClip)
                target.drawImage(frame, screen_image(before), source)
                target.restore()

        if self.brightness == 100 and not (self.view == "mono" and len(display.curves) == 3):
            draw(painter)
            return

        # Une seule surface à la résolution de l’écran pour les deux côtés.
        # Le réglage intervient après le stretching, avant les repères et les textes.
        ratio = self.devicePixelRatioF()
        fmt = QImage.Format_RGB888 if self.view == "color" else QImage.Format_Grayscale8
        preview = QImage(self.size() * ratio, fmt)
        preview.setDevicePixelRatio(ratio)
        preview.fill(Qt.black)
        with QPainter(preview) as buffer:
            draw(buffer)
        if self.brightness != 100:
            levels = (np.arange(256) * self.brightness + 50) // 100
            table = levels.clip(0, 255).astype("u1")
            pixels = np.frombuffer(preview.bits(), dtype="u1")
            pixels[:] = table[pixels]
        painter.drawImage(0, 0, preview)

    def paintEvent(self, event):
        p = QPainter(self)
        try:
            p.fillRect(self.rect(), QColor("#080c11"))
            p.setRenderHint(QPainter.Antialiasing)
            if not self.session:
                p.setPen(QColor("#c9d6dd"))
                p.setFont(QFont("Helvetica Neue", 16))
                p.drawText(self.rect(), Qt.AlignCenter, self.empty_text)
                return
            d = self.session.display
            corner = self.pixel(-0.5, -0.5)
            frame = QRectF(corner.x(), corner.y(), d.w * self.scale, d.h * self.scale)
            p.save()
            p.setClipRect(frame)
            split = self.width() * self.split
            self.draw_photo(p, frame, split)
            if self.guides:
                for c in self.session.candidates:
                    center, radius = self.outline(c)
                    active = c["id"] == self.active
                    enabled = c["id"] in self.session.enabled
                    color = QColor("#73ebd9" if enabled else "#c1c6cd")
                    style = Qt.SolidLine if enabled else Qt.DashLine
                    pen = QPen(color, 2.2 if active else 1.15, style)
                    q = c.get("axis_ratio", 1)
                    p.save()
                    p.translate(center)
                    p.rotate(np.degrees(c.get("angle", 0)))
                    p.setPen(QPen(QColor(0, 0, 0, 150), 3))
                    p.setBrush(Qt.NoBrush)
                    p.drawEllipse(QPointF(), radius, radius * q)
                    p.setPen(pen)
                    p.drawEllipse(QPointF(), radius, radius * q)
                    inner = self.preview_inner if self.preview_inner is not None else c.get("inner_radius")
                    if self.fine and active and inner:
                        inner *= self.scale
                        p.setPen(QPen(color, 1.4, Qt.DashLine))
                        p.drawEllipse(QPointF(), inner, inner * q)
                    p.restore()
                    p.setPen(pen)
                    radius = max(radius + 8, 21)
                    badge = center + QPointF(radius * 0.77, -radius * 0.77)
                    p.setBrush(QColor("#111c26"))
                    p.setFont(QFont("Helvetica Neue", 11, QFont.Bold))
                    name = c.get("label", str(c["id"]))
                    width = max(20, p.fontMetrics().horizontalAdvance(name) + 8)
                    rect = QRectF(badge.x() - width / 2, badge.y() - 10, width, 20)
                    p.drawRoundedRect(rect, 10, 10)
                    p.drawText(rect, Qt.AlignCenter, name)
                # Un seul repère par zone, même après plusieurs recentrages.
                visible = {mark["id"]: mark for mark in self.session.marks}
                if self.active:
                    visible[self.active] = self.session.candidates[self.active - 1]
                visible.pop(self.adjusting, None)
                for mark in visible.values():
                    self.draw_cross(p, self.pixel(mark["x"], mark["y"]))
            p.restore()
            if self.guides:
                self.draw_markers(p)
            if self.compare:
                p.setPen(QPen(QColor("white"), 1.4))
                p.drawLine(QPointF(split, 0), QPointF(split, self.height()))
                p.setBrush(QColor("#142330"))
                center = QPointF(split, self.height() / 2)
                p.drawEllipse(center, 15, 15)
                p.setFont(QFont("Helvetica Neue", 15, QFont.Bold))
                p.drawText(QRectF(split - 15, center.y() - 15, 30, 30), Qt.AlignCenter, "⇔")
                p.setFont(QFont("Helvetica Neue", 12, QFont.Medium))
                for x, label in [(12, t("dust.view.before")), (self.width() - 80, t("dust.view.after"))]:
                    zone = QRectF(x, 12, 68, 27)
                    p.setPen(Qt.NoPen)
                    p.setBrush(QColor(12, 21, 32, 214))
                    p.drawRoundedRect(zone, 6, 6)
                    p.setPen(Qt.white)
                    p.drawText(zone, Qt.AlignCenter, label)
            handle = self.handle()
            if handle is not None:
                p.setPen(QPen(QColor("#163d42"), 1.8))
                p.setBrush(Qt.white)
                p.drawEllipse(handle, 6, 6)
            if not self.marker and self.cross is not None and (self.guides or not self.adjusting):
                self.draw_cross(p, self.pixel(*self.cross))
        finally:
            p.end()

    def draw_markers(self, painter):
        painter.save()
        amber = QColor("#ffce75")
        painter.setFont(QFont("Helvetica Neue", 11, QFont.Bold))
        for marker in self.markers:
            center = self.pixel(marker.x, marker.y)
            if marker is self.marker:
                radius = marker.radius * self.scale
                painter.setBrush(Qt.NoBrush)
                painter.setPen(QPen(QColor(0, 0, 0, 145), 3))
                painter.drawEllipse(center, radius, radius)
                painter.setPen(QPen(amber, 1.8, Qt.DashLine))
                painter.drawEllipse(center, radius, radius)
                if self.fine and self.preview_inner:
                    inner = self.preview_inner * self.scale
                    painter.drawEllipse(center, inner, inner)
            self.draw_cross(painter, center)
            badge = center + QPointF(
                -19 if center.x() > self.width() - 32 else 19, 19 if center.y() < 32 else -19
            )
            width = max(20, painter.fontMetrics().horizontalAdvance(marker.name) + 8)
            rect = QRectF(badge.x() - width / 2, badge.y() - 10, width, 20)
            painter.setBrush(QColor("#162233"))
            painter.setPen(QPen(amber, 1.3))
            painter.drawRoundedRect(rect, 10, 10)
            painter.drawText(rect, Qt.AlignCenter, marker.name)
        painter.restore()

    @staticmethod
    def draw_cross(p, center):
        for color, size in [("#13212f", 3.5), ("#ffce75", 1.7)]:
            p.setPen(QPen(QColor(color), size))
            for step in (QPointF(9, 0), QPointF(0, 9)):
                p.drawLine(center - step, center + step)
