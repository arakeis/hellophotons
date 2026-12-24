"""Une ligne par point. La case indique son état, le pictogramme son origine."""

from PySide6.QtCore import QEvent, QPointF, QRectF, QSize, Qt
from PySide6.QtGui import QColor, QFont, QPainter, QPainterPath, QPen
from PySide6.QtWidgets import QListWidget, QListWidgetItem, QStyle, QStyledItemDelegate

from qt_language import t

# L'identifiant de la recette reste indépendant du numéro de ligne.
MARKER = Qt.UserRole + 1
DETAIL = Qt.UserRole + 2


def status(checked):
    if checked is None:
        return t("dust.point.needsReview"), "#ffcf80"
    if checked:
        return t("dust.point.toCorrect"), "#80e6d5"
    return t("dust.point.excluded"), "#a9bbcf"


def origin_icon(p, manual):
    if manual:
        hand = QPainterPath(QPointF(6, 15))
        hand.lineTo(1, 9)
        hand.quadTo(1, 7, 3, 8)
        hand.lineTo(5, 10)
        hand.lineTo(5, 2)
        hand.cubicTo(5, 0, 7.5, 0, 7.5, 2)
        for i in range(3):
            x = 7.5 + 2.5 * i
            hand.lineTo(x, 8 + i)
            hand.lineTo(x, 5 + i)
            hand.cubicTo(x, 3.5 + i, x + 2.5, 3.5 + i, x + 2.5, 5 + i)
        hand.lineTo(15, 11)
        hand.lineTo(13, 15)
        hand.closeSubpath()
        p.drawPath(hand)
    else:
        p.drawEllipse(QPointF(8, 8), 3, 3)
        for x in (1, 15):
            for y in (1, 15):
                p.drawLine(x, y, x + (4 if x == 1 else -4), y)
                p.drawLine(x, y, x, y + (4 if y == 1 else -4))


class PointDelegate(QStyledItemDelegate):
    def sizeHint(self, option, index):
        return QSize(220, 57)

    def paint(self, p, option, index):
        label, kind, radius, manual = index.data(DETAIL)
        checked = None if index.data(MARKER) else index.data(Qt.CheckStateRole) == Qt.Checked.value
        state, color = status(checked)
        selected = option.state & QStyle.State_Selected
        p.save()
        p.translate(option.rect.topLeft())
        w = option.rect.width()
        p.setRenderHint(QPainter.Antialiasing)
        if selected or option.state & QStyle.State_MouseOver:
            p.fillRect(0, 0, w, 57, QColor("#24394b" if selected else "#1c2b3c"))
        if selected:
            p.fillRect(0, 0, 3, 57, QColor(color))
        p.setPen(QPen(QColor("#293849")))
        p.drawLine(0, 56, w, 56)
        p.setPen(QPen(QColor(color), 1.6, Qt.SolidLine, Qt.RoundCap, Qt.RoundJoin))
        p.setBrush(Qt.NoBrush)
        box = QRectF(11, 20, 16, 16)
        font = QFont(option.font)
        font.setPixelSize(13)
        font.setBold(True)
        p.setFont(font)
        if checked is None:
            p.drawEllipse(box)
            p.drawText(box, Qt.AlignCenter, "?")
        else:
            p.drawRoundedRect(box, 3, 3)
            if checked:
                p.drawLine(14, 28, 18, 32)
                p.drawLine(18, 32, 24, 24)
        p.setPen(QColor("#eef4fa"))
        p.drawText(QRectF(30, 0, 28, 56), Qt.AlignCenter, label)
        font.setBold(False)
        p.setFont(font)
        p.drawText(62, 22, kind)
        font.setPixelSize(12)
        p.setFont(font)
        p.setPen(QColor("#b7c8db"))
        p.drawText(QRectF(0, 6, w - 10, 22), Qt.AlignRight | Qt.AlignVCenter, radius)
        p.save()
        p.translate(62, 30)
        p.scale(0.85, 0.85)
        origin_icon(p, manual)
        p.restore()
        origin = (t("dust.point.manual") if manual else t("dust.point.automatic")) + " · "
        p.drawText(81, 41, origin)
        p.setPen(QColor(color))
        start = 81 + p.fontMetrics().horizontalAdvance(origin)
        state_text = p.fontMetrics().elidedText(state, Qt.ElideRight, max(0, w - start - 8))
        p.drawText(start, 41, state_text)
        p.restore()

    def editorEvent(self, event, model, option, index):
        # La case est dessinée par cette vue. Garder la touche Espace native.
        if event.type() in (QEvent.MouseButtonPress, QEvent.MouseButtonRelease, QEvent.MouseButtonDblClick):
            return False
        return super().editorEvent(event, model, option, index)


class PointList(QListWidget):
    def __init__(self):
        super().__init__()
        self.setItemDelegate(PointDelegate(self))
        self.setMouseTracking(True)
        self.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.setAccessibleName(t("dust.point.listAccessible"))

    def mousePressEvent(self, event):
        item = self.itemAt(event.position().toPoint())
        if (item and not item.data(MARKER) and event.button() == Qt.LeftButton
                and event.position().x() <= 32):
            item.setCheckState(Qt.Unchecked if item.checkState() == Qt.Checked else Qt.Checked)
            return
        super().mousePressEvent(event)

    def add_point(self, label, kind, radius, *, manual, marker=None, zone=None, checked=None):
        item = QListWidgetItem()
        item.setData(Qt.UserRole, zone)
        item.setData(MARKER, marker)
        if marker is not None:
            item.setFlags(item.flags() & ~Qt.ItemIsUserCheckable)
        else:
            item.setCheckState(Qt.Checked if checked else Qt.Unchecked)
        self.describe(item, label, kind, radius, manual)
        self.addItem(item)
        return item

    def describe(self, item, label, kind, radius, manual):
        item.setData(DETAIL, (label, kind, radius, manual))
        origin = t("dust.point.manual") if manual else t("dust.point.automatic")
        state, _ = status(None if item.data(MARKER) else item.checkState() == Qt.Checked)
        item.setText(t("dust.point.description", point=label, kind=kind, radius=radius, origin=origin, state=state))

    def find_point(self, zone=None, marker=None):
        for i in range(self.count()):
            item = self.item(i)
            if marker is not None and item.data(MARKER) is marker:
                return item
            if zone is not None and item.data(Qt.UserRole) == zone:
                return item
        return None
