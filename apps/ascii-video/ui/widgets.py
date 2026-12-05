"""Widgets reutilizables — estética de terminal (tema dinámico)."""
from pathlib import Path
from typing import Optional, Tuple

from PyQt6.QtCore import QSize, Qt, QTimer, pyqtSignal
from PyQt6.QtGui import QColor, QPainter, QPen, QPixmap
from PyQt6.QtWidgets import (
    QColorDialog, QFileDialog, QHBoxLayout, QLabel, QLineEdit, QPushButton,
    QSizePolicy, QSlider, QSpinBox, QVBoxLayout, QWidget,
)

from ui.theme import active as active_theme

VIDEO_SUFFIXES = {".mp4", ".mov", ".avi", ".mkv", ".webm", ".gif", ".m4v"}
IMAGE_SUFFIXES = {".png", ".jpg", ".jpeg", ".bmp", ".tif", ".tiff", ".webp"}
MEDIA_SUFFIXES = VIDEO_SUFFIXES | IMAGE_SUFFIXES
VIDEO_FILTER = "Videos e imágenes (*.mp4 *.mov *.avi *.mkv *.webm *.gif *.m4v *.png *.jpg *.jpeg *.bmp *.tif *.tiff *.webp)"
VIDEO_OUTPUT_FILTER = "Video MP4 (*.mp4);;Todos (*)"
IMAGE_OUTPUT_FILTER = "Imagen PNG (*.png);;JPEG (*.jpg);;BMP (*.bmp);;Todos (*)"


def _c(key: str) -> QColor:
    return QColor(getattr(active_theme(), key))


class SectionLabel(QLabel):
    """Encabezado de sección estilo terminal: «01 · ENTRADA»."""

    def __init__(self, text: str, parent=None):
        super().__init__(text, parent)
        self.setObjectName("section")


class SimpleButton(QPushButton):
    """Botón plano con variantes: ghost | primary | danger."""

    def __init__(self, text: str, variant: str = "ghost", parent=None):
        super().__init__(text, parent)
        self.setObjectName(variant)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setMinimumHeight(32)
        self.setFocusPolicy(Qt.FocusPolicy.StrongFocus)


class DropArea(QWidget):
    """Zona para arrastrar el video o hacer clic y elegirlo."""

    file_dropped = pyqtSignal(str)
    clicked = pyqtSignal()

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setAcceptDrops(True)
        self.setMinimumHeight(84)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.setToolTip("Arrastra un video o haz clic para elegirlo (Ctrl+O)")
        self._path: Optional[str] = None
        self._hover = False

    # --- API ---
    def set_path(self, path: str) -> None:
        self._path = path
        self.update()

    def path(self) -> Optional[str]:
        return self._path

    # --- Drag & drop ---
    @staticmethod
    def _is_video(path: str) -> bool:
        return Path(path).suffix.lower() in MEDIA_SUFFIXES

    def dragEnterEvent(self, e) -> None:  # noqa: N802
        urls = e.mimeData().urls()
        if urls and self._is_video(urls[0].toLocalFile()):
            e.acceptProposedAction()
            self._hover = True
            self.update()
        else:
            e.ignore()

    def dragLeaveEvent(self, e) -> None:  # noqa: N802
        self._hover = False
        self.update()

    def dropEvent(self, e) -> None:  # noqa: N802
        self._hover = False
        for url in e.mimeData().urls():
            path = url.toLocalFile()
            if self._is_video(path):
                self.set_path(path)
                self.file_dropped.emit(path)
                break
        self.update()

    def mouseReleaseEvent(self, e) -> None:  # noqa: N802
        if e.button() == Qt.MouseButton.LeftButton:
            self.clicked.emit()

    # --- Pintado ---
    def paintEvent(self, e) -> None:  # noqa: N802
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
        p.fillRect(self.rect(), _c("panel"))

        pen = QPen(_c("accent") if self._hover else _c("line"), 1,
                   Qt.PenStyle.DashLine)
        p.setPen(pen)
        p.drawRect(self.rect().adjusted(1, 1, -2, -2))

        fm = p.fontMetrics()
        if self._path:
            name = fm.elidedText(Path(self._path).name,
                                 Qt.TextElideMode.ElideMiddle,
                                 self.width() - 24)
            folder = fm.elidedText(str(Path(self._path).parent),
                                   Qt.TextElideMode.ElideMiddle,
                                   self.width() - 24)
            lines = [(name, _c("fg")), (folder, _c("dim")),
                     ("clic para cambiar", _c("dim"))]
        else:
            lines = [
                ("[+] ARRASTRA TU VIDEO O IMAGEN AQUI", _c("fg")),
                ("o haz clic para elegir", _c("dim")),
                ("mp4 · mov · avi · mkv · webm · gif · png · jpg", _c("dim")),
            ]

        total_h = len(lines) * fm.height()
        y = (self.height() - total_h) // 2
        for text, color in lines:
            p.setPen(color)
            p.drawText(0, y, self.width(), fm.height(),
                       Qt.AlignmentFlag.AlignHCenter | Qt.AlignmentFlag.AlignVCenter,
                       text)
            y += fm.height()


class FileRow(QWidget):
    """Fila con botón para elegir archivo y etiqueta con la ruta seleccionada."""

    file_selected = pyqtSignal(str)

    def __init__(self, dialog_title: str, file_filter: str,
                 mode: str = "open", button_text: str = "ELEGIR",
                 parent=None):
        super().__init__(parent)
        self._dialog_title = dialog_title
        self._file_filter = file_filter
        self._mode = mode
        self._path: Optional[str] = None

        layout = QHBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(6)

        self.btn = SimpleButton(button_text, "ghost")
        self.btn.setMinimumHeight(28)
        self.btn.clicked.connect(self._pick)

        self.lbl = QLineEdit()
        self.lbl.setReadOnly(True)
        self.lbl.setPlaceholderText("sin archivo")
        self.lbl.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Fixed)

        layout.addWidget(self.btn)
        layout.addWidget(self.lbl, 1)

    def _pick(self) -> None:
        start_dir = ""
        if self._path:
            start_dir = str(Path(self._path).parent)
        if self._mode == "open":
            path, _ = QFileDialog.getOpenFileName(
                self, self._dialog_title, start_dir, self._file_filter
            )
        else:
            path, _ = QFileDialog.getSaveFileName(
                self, self._dialog_title, self._path or "", self._file_filter
            )
        if path:
            self.set_path(path)

    def set_path(self, path: str) -> None:
        self._path = path
        self.lbl.setText(path)
        self.lbl.setToolTip(path)
        self.file_selected.emit(path)

    def set_filter(self, file_filter: str) -> None:
        self._file_filter = file_filter

    def path(self) -> Optional[str]:
        return self._path


class SliderRow(QWidget):
    """Slider + SpinBox sincronizados con etiqueta."""

    value_changed = pyqtSignal(int)

    def __init__(self, label: str, minimum: int, maximum: int,
                 value: int, suffix: str = "", parent=None):
        super().__init__(parent)
        layout = QVBoxLayout(self)
        layout.setContentsMargins(0, 0, 0, 0)
        layout.setSpacing(4)

        top = QHBoxLayout()
        self.lbl = QLabel(label)
        self.spin = QSpinBox()
        self.spin.setRange(minimum, maximum)
        self.spin.setValue(value)
        self.spin.setSuffix(f" {suffix}" if suffix else "")
        self.spin.setFixedWidth(84)
        self.spin.setAlignment(Qt.AlignmentFlag.AlignRight)
        top.addWidget(self.lbl, 1)
        top.addWidget(self.spin)

        self.slider = QSlider(Qt.Orientation.Horizontal)
        self.slider.setRange(minimum, maximum)
        self.slider.setValue(value)

        layout.addLayout(top)
        layout.addWidget(self.slider)

        self.slider.valueChanged.connect(self._on_slider)
        self.spin.valueChanged.connect(self._on_spin)

    def _on_slider(self, v: int) -> None:
        self.spin.blockSignals(True)
        self.spin.setValue(v)
        self.spin.blockSignals(False)
        self.value_changed.emit(v)

    def _on_spin(self, v: int) -> None:
        self.slider.blockSignals(True)
        self.slider.setValue(v)
        self.slider.blockSignals(False)
        self.value_changed.emit(v)

    def value(self) -> int:
        return self.slider.value()


class ColorButton(QPushButton):
    """Botón que muestra y permite elegir un color."""

    color_changed = pyqtSignal(tuple)

    def __init__(self, initial: Tuple[int, int, int], parent=None):
        super().__init__(parent)
        self._color = initial
        self.setFixedHeight(30)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self._update()
        self.clicked.connect(self._pick)

    def _update(self) -> None:
        r, g, b = self._color
        brightness = (r * 299 + g * 587 + b * 114) // 1000
        text = "#000000" if brightness > 128 else "#e8e8e8"
        self.setStyleSheet(
            f"QPushButton {{ background-color: rgb({r},{g},{b});"
            f" color: {text}; border: 1px solid {active_theme().line};"
            f" padding: 4px; font-weight: 700; }}"
        )
        self.setText(f"FONDO  #{r:02x}{g:02x}{b:02x}")

    def _pick(self) -> None:
        c = QColorDialog.getColor(QColor(*self._color), self, "Elige un color")
        if c.isValid():
            self._color = (c.red(), c.green(), c.blue())
            self._update()
            self.color_changed.emit(self._color)

    def color(self) -> Tuple[int, int, int]:
        return self._color


class AsciiProgressBar(QWidget):
    """Barra de progreso ASCII: [██████░░░░░░]  42%."""

    def __init__(self, parent=None):
        super().__init__(parent)
        self._value = 0
        self._maximum = 100
        self.setMinimumHeight(22)
        self.setSizePolicy(QSizePolicy.Policy.Expanding, QSizePolicy.Policy.Fixed)

    def setMaximum(self, value: int) -> None:  # noqa: N802
        self._maximum = max(1, int(value))
        self._value = min(self._value, self._maximum)
        self.update()

    def maximum(self) -> int:
        return self._maximum

    def setValue(self, value: int) -> None:  # noqa: N802
        self._value = max(0, min(int(value), self._maximum))
        self.update()

    def value(self) -> int:
        return self._value

    def reset(self) -> None:
        self._value = 0
        self._maximum = 100
        self.update()

    def paintEvent(self, e) -> None:  # noqa: N802
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
        p.fillRect(self.rect(), _c("bg"))
        fm = p.fontMetrics()
        pct = int(round(self._value * 100 / self._maximum)) if self._maximum else 0
        label = f"{pct:3d}%"
        cw = max(1, fm.horizontalAdvance("\u2588"))
        reserve = fm.horizontalAdvance("] " + label) + 4
        columns = max(8, (self.width() - reserve) // cw - 1)
        columns = min(columns, 90)
        filled = int(round(columns * pct / 100))

        y = (self.height() + fm.ascent() - fm.descent()) // 2
        x = 0
        p.setPen(_c("dim"))
        p.drawText(x, y, "[")
        x += cw
        p.setPen(_c("accent"))
        p.drawText(x, y, "\u2588" * filled)
        x += cw * filled
        p.setPen(_c("empty"))
        p.drawText(x, y, "\u2591" * (columns - filled))
        x += cw * (columns - filled)
        p.setPen(_c("dim"))
        p.drawText(x, y, "]")
        x += cw
        p.setPen(_c("fg") if pct else _c("dim"))
        p.drawText(x + 6, y, label)


class PreviewPanel(QWidget):
    """Lienzo de previsualización con marco ASCII y spinner opcional."""

    SPINNER = "|/-\\"

    def __init__(self, parent=None):
        super().__init__(parent)
        self.setMinimumSize(360, 220)
        self.setSizePolicy(QSizePolicy.Policy.Expanding,
                           QSizePolicy.Policy.Expanding)
        self._pixmap: Optional[QPixmap] = None
        self._message = "SIN VIDEO"
        self._hint = "arrastra un archivo para comenzar"
        self._busy = False
        self._spin = 0
        self._reduced_motion = False
        self._timer = QTimer(self)
        self._timer.setInterval(120)
        self._timer.timeout.connect(self._tick)

    def set_reduced_motion(self, enabled: bool) -> None:
        self._reduced_motion = enabled
        if enabled:
            self._timer.stop()
        elif self._busy:
            self._timer.start()
        self.update()

    def set_pixmap(self, pixmap: QPixmap) -> None:
        self._pixmap = pixmap
        self._busy = False
        self._timer.stop()
        self.update()

    def clear(self, message: str = "SIN VIDEO", hint: str = "") -> None:
        self._pixmap = None
        self._message = message
        self._hint = hint
        self._busy = False
        self._timer.stop()
        self.update()

    def set_busy(self, busy: bool, message: str = "calculando…") -> None:
        self._busy = busy
        self._message = message
        if busy and not self._reduced_motion:
            self._timer.start()
        else:
            self._timer.stop()
        self.update()

    def _tick(self) -> None:
        self._spin = (self._spin + 1) % len(self.SPINNER)
        self.update()

    def paintEvent(self, e) -> None:  # noqa: N802
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
        p.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        p.fillRect(self.rect(), _c("bg"))

        p.setPen(QPen(_c("line"), 1))
        p.drawRect(self.rect().adjusted(0, 0, -1, -1))

        # Esquinas estilo terminal
        p.setPen(_c("accent_dim"))
        w, h = self.width(), self.height()
        for cx, cy in ((3, 10), (w - 4, 10), (3, h - 4), (w - 4, h - 4)):
            p.drawText(cx, cy, "+")

        p.setPen(_c("dim"))
        p.drawText(18, 16, "PREVIEW")

        if self._pixmap is not None:
            scaled = self._pixmap.scaled(
                self.size() - QSize(16, 16),
                Qt.AspectRatioMode.KeepAspectRatio,
                Qt.TransformationMode.SmoothTransformation,
            )
            p.drawPixmap((w - scaled.width()) // 2,
                         (h - scaled.height()) // 2, scaled)
        else:
            fm = p.fontMetrics()
            p.setPen(_c("fg"))
            p.drawText(0, h // 2 - fm.height(),
                       w, fm.height(),
                       Qt.AlignmentFlag.AlignHCenter, self._message)
            if self._hint:
                p.setPen(_c("dim"))
                p.drawText(0, h // 2 + 2, w, fm.height(),
                           Qt.AlignmentFlag.AlignHCenter, self._hint)

        if self._busy:
            p.setPen(_c("accent"))
            spinner = "·" if self._reduced_motion else self.SPINNER[self._spin]
            p.drawText(10, h - 10, f"{spinner} {self._message}")
