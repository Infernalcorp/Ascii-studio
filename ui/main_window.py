"""Ventana principal de ASCII Video Studio — edición terminal v2.2."""
import time
from collections import OrderedDict
from dataclasses import replace
from pathlib import Path
from typing import Optional

import cv2
import numpy as np
from PyQt6.QtCore import Qt, QTimer, pyqtSlot
from PyQt6.QtGui import QImage, QKeySequence, QPixmap, QShortcut
from PyQt6.QtWidgets import (
    QApplication, QCheckBox, QComboBox, QFileDialog, QFrame, QGridLayout,
    QHBoxLayout, QLabel, QLineEdit, QMainWindow, QMessageBox, QScrollArea,
    QSlider, QSpinBox, QSplitter, QStatusBar, QVBoxLayout, QWidget,
)

from config import AppConfig
from core.ascii_converter import AsciiConverter
from core.colorizer import Colorizer
from core.renderer import FrameRenderer
from core.segmentation import Segmenter
from core.video_reader import VideoReader, is_image_file, read_image
from core.worker import ExportWorker
from ui.theme import THEMES, build_stylesheet, set_active
from ui.widgets import (
    AsciiProgressBar, ColorButton, DropArea, FileRow, PreviewPanel,
    SectionLabel, SimpleButton, SliderRow, VIDEO_FILTER, MEDIA_SUFFIXES,
    IMAGE_SUFFIXES, IMAGE_OUTPUT_FILTER, VIDEO_OUTPUT_FILTER,
)
from utils.helpers import PALETTES, format_time
from utils.presets import all_presets
from utils.settings import (
    apply_payload, config_payload, load_settings, save_settings,
)

CACHE_LIMIT = 16


def _banner() -> str:
    rows = ["ASCII VIDEO STUDIO", "video -> ascii -> mp4"]
    width = max(len(r) for r in rows) + 2
    lines = ["┌" + "─" * width + "┐"]
    lines += ["│ " + r.ljust(width - 2) + " │" for r in rows]
    lines.append("└" + "─" * width + "┘")
    return "\n".join(lines)


class MainWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("ASCII VIDEO STUDIO")
        self.setMinimumSize(900, 560)
        self.setAcceptDrops(True)

        # Ajustar al área útil real (importante con escalado de pantalla)
        screen = QApplication.primaryScreen()
        avail = screen.availableGeometry() if screen else None
        if avail is not None and avail.width() > 0:
            width = min(1280, max(900, avail.width() - 40))
            height = min(820, max(560, avail.height() - 40))
        else:
            width, height = 1180, 760
        self.resize(width, height)

        # --- Estado ---
        self.video_path: Optional[str] = None
        self.video_info: Optional[dict] = None
        self.worker: Optional[ExportWorker] = None
        self._raw_frame = None
        self._playing = False
        self._play_t0 = 0.0
        self._play_base = 0
        self._cap: Optional[cv2.VideoCapture] = None
        self._cap_path: Optional[str] = None
        self._cap_index = -1
        self._cache: "OrderedDict[tuple, QPixmap]" = OrderedDict()

        # --- Configuración persistente ---
        self.config = AppConfig()
        apply_payload(self.config, load_settings())
        if self.config.tema not in THEMES:
            self.config.tema = "mono"
        set_active(self.config.tema)
        self._presets = all_presets()

        # --- Pipeline ---
        self.converter = AsciiConverter(self.config)
        self.colorizer = Colorizer(self.config)
        self.renderer = FrameRenderer(self.config.cell_w, self.config.cell_h,
                                      self.config.color_fondo)
        self.segmenter = Segmenter(self.config)

        # --- Timers ---
        self._preview_timer = QTimer(self)
        self._preview_timer.setSingleShot(True)
        self._preview_timer.setInterval(130)
        self._preview_timer.timeout.connect(self._render_preview)

        self._play_timer = QTimer(self)
        self._play_timer.setTimerType(Qt.TimerType.PreciseTimer)
        self._play_timer.timeout.connect(self._play_next)

        self._save_timer = QTimer(self)
        self._save_timer.setSingleShot(True)
        self._save_timer.setInterval(700)
        self._save_timer.timeout.connect(self._save_settings)

        self._build_ui()
        self._connect_signals()
        self._apply_tooltips()
        self._setup_shortcuts()
        self._apply_appearance()
        self._update_loop_label()
        QTimer.singleShot(0, self._home_scroll)

    def _home_scroll(self) -> None:
        """Mantiene visible el banner al abrir, sin saltos por el foco."""
        self.left_scroll.verticalScrollBar().setValue(0)

    # ------------------------------------------------------------------ UI
    def _build_ui(self) -> None:
        central = QWidget()
        self.setCentralWidget(central)
        root = QHBoxLayout(central)
        root.setContentsMargins(14, 12, 14, 12)
        root.setSpacing(12)

        splitter = QSplitter(Qt.Orientation.Horizontal)
        splitter.addWidget(self._build_left_panel())
        splitter.addWidget(self._build_right_panel())
        splitter.setStretchFactor(0, 0)
        splitter.setStretchFactor(1, 1)
        splitter.setSizes([340, 940])
        root.addWidget(splitter)

        self.setStatusBar(QStatusBar())
        self._status(
            f"listo · motor {self.renderer.backend} · carga un video para comenzar"
        )

    def _build_left_panel(self) -> QWidget:
        inner = QWidget()
        v = QVBoxLayout(inner)
        v.setContentsMargins(2, 0, 10, 8)
        v.setSpacing(4)

        banner = QLabel(_banner())
        banner.setObjectName("banner")
        v.addWidget(banner)

        subtitle = QLabel("v2.2 · desplázate para tema, bucle y accesibilidad ↓")
        subtitle.setObjectName("appSubtitle")
        v.addWidget(subtitle)

        # --- 01 · Entrada ---
        v.addWidget(SectionLabel("01 · ENTRADA"))
        self.drop_area = DropArea()
        v.addWidget(self.drop_area)

        self.output_row = FileRow(
            "Guardar video como", "Video MP4 (*.mp4);;Todos (*)",
            mode="save", button_text="SALIDA",
        )
        self.output_row.set_path(self.config.ruta_salida or "output/resultado.mp4")
        v.addWidget(self.output_row)

        # --- 02 · ASCII ---
        v.addWidget(SectionLabel("02 · ASCII"))
        v.addWidget(QLabel("CONJUNTO DE CARACTERES"))
        self.combo_charset = QComboBox()
        for key, (label, _chars) in self._presets.items():
            self.combo_charset.addItem(label, key)
        idx = self.combo_charset.findData(self.config.preset_caracteres)
        if idx < 0:
            idx = self.combo_charset.findData("custom")
        self.combo_charset.setCurrentIndex(max(0, idx))
        v.addWidget(self.combo_charset)

        v.addWidget(QLabel("CARACTERES (activo)"))
        self.txt_chars = QLineEdit(self.config.caracteres)
        v.addWidget(self.txt_chars)

        self.slider_width = SliderRow(
            "Ancho (caracteres)", 30, 300, self.config.ancho_ascii
        )
        v.addWidget(self.slider_width)

        # --- 03 · Estilo ---
        v.addWidget(SectionLabel("03 · ESTILO"))
        v.addWidget(QLabel("MODO DE COLOR"))
        self.combo_modo = QComboBox()
        self.combo_modo.addItem("Blanco sobre negro", "bw")
        self.combo_modo.addItem("Negro sobre blanco", "bw_inv")
        self.combo_modo.addItem("Color original", "color_original")
        self.combo_modo.addItem("Paleta de colores", "color_paleta")
        idx = self.combo_modo.findData(self.config.modo_color)
        if idx >= 0:
            self.combo_modo.setCurrentIndex(idx)
        v.addWidget(self.combo_modo)

        v.addWidget(QLabel("PALETA"))
        self.combo_palette = QComboBox()
        for name in PALETTES:
            self.combo_palette.addItem(name.capitalize(), name)
        idx = self.combo_palette.findData(self.config.paleta_preset)
        if idx >= 0:
            self.combo_palette.setCurrentIndex(idx)
        self.combo_palette.setEnabled(self.config.modo_color == "color_paleta")
        v.addWidget(self.combo_palette)

        self.btn_bg = ColorButton(self.config.color_fondo)
        v.addWidget(self.btn_bg)

        # --- 04 · Silueta ---
        v.addWidget(SectionLabel("04 · SILUETA"))
        self.combo_seg = QComboBox()
        self.combo_seg.addItem("Sin segmentación", "ninguno")
        self.combo_seg.addItem("IA (rembg)", "rembg")
        self.combo_seg.addItem("Chroma key (fondo verde)", "chroma")
        idx = self.combo_seg.findData(self.config.metodo_segmentacion)
        if idx >= 0:
            self.combo_seg.setCurrentIndex(idx)
        v.addWidget(self.combo_seg)

        # --- 05 · Vista ---
        v.addWidget(SectionLabel("05 · VISTA"))
        self.combo_view = QComboBox()
        self.combo_view.addItem("ASCII final", "ascii")
        self.combo_view.addItem("Máscara de silueta", "mask")
        self.combo_view.addItem("Frame original", "original")
        v.addWidget(self.combo_view)

        # --- 06 · Preferencias ---
        v.addWidget(SectionLabel("06 · PREFERENCIAS"))
        v.addWidget(QLabel("TEMA VISUAL"))
        self.combo_tema = QComboBox()
        for key, theme in THEMES.items():
            self.combo_tema.addItem(theme.label, key)
        idx = self.combo_tema.findData(self.config.tema)
        if idx >= 0:
            self.combo_tema.setCurrentIndex(idx)
        v.addWidget(self.combo_tema)

        font_row = QHBoxLayout()
        font_row.setSpacing(6)
        font_row.addWidget(QLabel("TAMAÑO DE LETRA"), 1)
        self.spin_font = QSpinBox()
        self.spin_font.setRange(80, 160)
        self.spin_font.setSuffix(" %")
        self.spin_font.setValue(self.config.escala_fuente)
        self.spin_font.setFixedWidth(84)
        self.spin_font.setAlignment(Qt.AlignmentFlag.AlignRight)
        font_row.addWidget(self.spin_font)
        v.addLayout(font_row)

        self.chk_loop = QCheckBox("Reproducir en bucle")
        self.chk_loop.setChecked(self.config.bucle)

        self.chk_reduced = QCheckBox("Reducir movimiento")
        self.chk_reduced.setChecked(self.config.reducir_movimiento)

        self.chk_invert = QCheckBox("Invertir densidad")
        self.chk_invert.setChecked(self.config.invertir_mapa)

        self.chk_autoload = QCheckBox("Abrir último video")
        self.chk_autoload.setChecked(self.config.abrir_ultimo)

        checks = QGridLayout()
        checks.setContentsMargins(0, 0, 0, 0)
        checks.setHorizontalSpacing(8)
        checks.setVerticalSpacing(4)
        checks.addWidget(self.chk_loop, 0, 0)
        checks.addWidget(self.chk_reduced, 0, 1)
        checks.addWidget(self.chk_invert, 1, 0)
        checks.addWidget(self.chk_autoload, 1, 1)
        v.addLayout(checks)

        v.addStretch()
        tag = QLabel(f"local · offline · motor {self.renderer.backend}")
        tag.setObjectName("tag")
        v.addWidget(tag)

        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        scroll.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        scroll.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOn)
        scroll.setWidget(inner)
        scroll.setMinimumWidth(300)
        scroll.setMaximumWidth(380)
        self.left_scroll = scroll
        return scroll

    def _build_right_panel(self) -> QWidget:
        w = QWidget()
        v = QVBoxLayout(w)
        v.setContentsMargins(0, 0, 0, 0)
        v.setSpacing(8)

        self.preview = PreviewPanel()
        v.addWidget(self.preview, 1)

        # Timeline
        row = QHBoxLayout()
        self.lbl_frame = QLabel("FRAME 000 / 000")
        self.lbl_loop = QLabel("LOOP ON")
        self.lbl_loop.setObjectName("loop_on")
        self.lbl_time = QLabel("00:00.00")
        self.lbl_time.setObjectName("hint")
        row.addWidget(self.lbl_frame)
        row.addSpacing(10)
        row.addWidget(self.lbl_loop)
        row.addStretch()
        row.addWidget(self.lbl_time)
        v.addLayout(row)

        self.slider_frame = QSlider(Qt.Orientation.Horizontal)
        self.slider_frame.setRange(0, 0)
        v.addWidget(self.slider_frame)

        # Acciones
        actions = QHBoxLayout()
        actions.setSpacing(6)
        self.btn_preview = SimpleButton("[ PREVIEW ]", "ghost")
        self.btn_play = SimpleButton("[ ▶ PLAY ]", "ghost")
        self.btn_export = SimpleButton("[ ▶ EXPORTAR ]", "primary")
        self.btn_stop = SimpleButton("[ ■ DETENER ]", "danger")
        self.btn_stop.setEnabled(False)
        actions.addWidget(self.btn_preview)
        actions.addWidget(self.btn_play)
        actions.addStretch()
        actions.addWidget(self.btn_export)
        actions.addWidget(self.btn_stop)
        v.addLayout(actions)

        self.progress = AsciiProgressBar()
        v.addWidget(self.progress)

        return w

    def _connect_signals(self) -> None:
        self.drop_area.file_dropped.connect(self._load_video)
        self.drop_area.clicked.connect(self._pick_video)
        self.output_row.file_selected.connect(self._on_output_selected)

        self.combo_charset.currentIndexChanged.connect(self._on_charset_changed)
        self.txt_chars.textEdited.connect(self._on_chars_edited)
        self.slider_width.value_changed.connect(self._on_width_changed)
        self.combo_modo.currentIndexChanged.connect(self._on_color_mode_changed)
        self.combo_palette.currentIndexChanged.connect(self._on_palette_changed)
        self.btn_bg.color_changed.connect(self._on_bg_changed)
        self.combo_seg.currentIndexChanged.connect(self._on_segmentation_changed)
        self.combo_view.currentIndexChanged.connect(self._on_view_changed)

        self.combo_tema.currentIndexChanged.connect(self._on_theme_changed)
        self.spin_font.valueChanged.connect(self._on_font_scale_changed)
        self.chk_loop.toggled.connect(self._on_loop_toggled)
        self.chk_reduced.toggled.connect(self._on_reduced_motion_toggled)
        self.chk_invert.toggled.connect(self._on_invert_toggled)
        self.chk_autoload.toggled.connect(self._on_autoload_toggled)

        self.slider_frame.valueChanged.connect(self._on_frame_slider_changed)
        self.btn_preview.clicked.connect(lambda: self._render_preview(force=True))
        self.btn_play.clicked.connect(self._toggle_play)
        self.btn_export.clicked.connect(self._start_export)
        self.btn_stop.clicked.connect(self._stop_export)

    def _apply_tooltips(self) -> None:
        self.drop_area.setToolTip("Arrastra un video o haz clic para elegirlo (Ctrl+O)")
        self.output_row.btn.setToolTip("Elegir el archivo de salida (Ctrl+S)")
        self.btn_preview.setToolTip("Renderizar el frame actual con la configuración elegida")
        self.btn_play.setToolTip("Reproducir / pausar el video en ASCII (Ctrl+P)")
        self.btn_export.setToolTip("Exportar el video completo a MP4 (Ctrl+E)")
        self.btn_stop.setToolTip("Detener la exportación en curso (Esc)")
        self.combo_charset.setToolTip(
            "Elige un conjunto de caracteres; edita el campo para usar uno propio"
        )
        self.txt_chars.setToolTip("De más claro a más denso, p. ej. « .:-=+*#%@»")
        self.slider_width.setToolTip("Número de columnas de caracteres del resultado")
        self.combo_modo.setToolTip("Cómo se colorea el ASCII")
        self.combo_palette.setToolTip("Paleta temática para el modo «Paleta de colores»")
        self.combo_seg.setToolTip("Cómo separar el sujeto del fondo")
        self.combo_view.setToolTip("Qué se muestra en el panel de previsualización")
        self.combo_tema.setToolTip("Esquema de colores de la interfaz")
        self.spin_font.setToolTip("Escala del texto de la interfaz (accesibilidad)")
        self.chk_loop.setToolTip("Repetir el video indefinidamente hasta que lo pauses")
        self.chk_reduced.setToolTip("Desactiva la animación del indicador de cálculo")
        self.chk_invert.setToolTip("Invierte qué zonas reciben los caracteres densos")
        self.chk_autoload.setToolTip("Carga automáticamente el último video al abrir")
        self.slider_frame.setToolTip("Arrastra para explorar el video frame a frame")

        self.drop_area.setAccessibleName("Zona de entrada de video")
        self.combo_charset.setAccessibleName("Conjunto de caracteres ASCII")
        self.txt_chars.setAccessibleName("Caracteres ASCII activos")
        self.slider_width.setAccessibleName("Ancho en caracteres")
        self.combo_modo.setAccessibleName("Modo de color")
        self.combo_palette.setAccessibleName("Paleta de colores")
        self.combo_seg.setAccessibleName("Método de segmentación")
        self.combo_view.setAccessibleName("Vista de previsualización")
        self.combo_tema.setAccessibleName("Tema visual de la interfaz")
        self.spin_font.setAccessibleName("Escala del texto en porcentaje")
        self.chk_loop.setAccessibleName("Reproducción en bucle")
        self.chk_reduced.setAccessibleName("Reducir movimiento")
        self.chk_invert.setAccessibleName("Invertir densidad del mapa ASCII")
        self.chk_autoload.setAccessibleName("Abrir el último video al iniciar")
        self.btn_play.setAccessibleName("Reproducir o pausar")
        self.btn_export.setAccessibleName("Exportar video")
        self.btn_stop.setAccessibleName("Detener exportación")
        self.slider_frame.setAccessibleName("Posición del video")

    def _setup_shortcuts(self) -> None:
        QShortcut(QKeySequence.StandardKey.Open, self,
                  activated=self._pick_video)
        QShortcut(QKeySequence("Ctrl+S"), self, activated=self._pick_output)
        QShortcut(QKeySequence("Ctrl+E"), self, activated=self._start_export)
        QShortcut(QKeySequence("Ctrl+P"), self, activated=self._toggle_play)
        QShortcut(QKeySequence("Ctrl+L"), self, activated=self._toggle_loop)
        QShortcut(QKeySequence("F11"), self, activated=self._toggle_fullscreen)
        QShortcut(QKeySequence("Ctrl+="), self, activated=lambda: self._bump_font(+10))
        QShortcut(QKeySequence("Ctrl++"), self, activated=lambda: self._bump_font(+10))
        QShortcut(QKeySequence("Ctrl+-"), self, activated=lambda: self._bump_font(-10))
        QShortcut(QKeySequence("Esc"), self, activated=self._escape)

    def _pick_video(self) -> None:
        start_dir = ""
        if self.video_path:
            start_dir = str(Path(self.video_path).parent)
        path, _ = QFileDialog.getOpenFileName(
            self, "Elige un video o una imagen", start_dir, VIDEO_FILTER
        )
        if path:
            self.drop_area.set_path(path)
            self._load_video(path)

    def _pick_output(self) -> None:
        self.output_row.btn.click()

    def _escape(self) -> None:
        if self.isFullScreen():
            self.showNormal()
            self._status("pantalla normal")
            return
        if self.worker and self.worker.isRunning():
            self._stop_export()
            return
        if self._playing:
            self._stop_playback()

    def _toggle_fullscreen(self) -> None:
        if self.isFullScreen():
            self.showNormal()
            self._status("pantalla normal")
        else:
            self.showFullScreen()
            self._status("pantalla completa · F11 o Esc para salir")

    def _bump_font(self, delta: int) -> None:
        value = max(80, min(160, self.spin_font.value() + delta))
        self.spin_font.setValue(value)

    # ---------------------------------------------------------- Ajustes
    def _request_save(self) -> None:
        self._save_timer.start()

    def _save_settings(self) -> None:
        if self.video_path:
            self.config.ultimo_video = self.video_path
        save_settings(config_payload(self.config))

    def _apply_appearance(self) -> None:
        theme = set_active(self.config.tema)
        app = QApplication.instance()
        if app is not None:
            app.setStyleSheet(
                build_stylesheet(theme, self.config.escala_fuente / 100.0)
            )
        self.preview.set_reduced_motion(self.config.reducir_movimiento)
        self.btn_bg._update()
        self._update_loop_label()
        self.update()

    def _update_loop_label(self) -> None:
        if not hasattr(self, "lbl_loop"):
            return
        enabled = self.config.bucle
        self.lbl_loop.setText("LOOP ON" if enabled else "LOOP OFF")
        self.lbl_loop.setObjectName("loop_on" if enabled else "loop_off")
        self.lbl_loop.style().unpolish(self.lbl_loop)
        self.lbl_loop.style().polish(self.lbl_loop)

    # ---------------------------------------------------------- Handlers
    def load_video(self, path: str) -> None:
        """Carga un video directamente (API pública: CLI, tests)."""
        if not Path(path).exists():
            raise FileNotFoundError(path)
        self.drop_area.set_path(path)
        self._load_video(path)

    def maybe_autoload(self) -> None:
        """Carga el último video si el usuario activó esa preferencia."""
        if not self.config.abrir_ultimo or not self.config.ultimo_video:
            return
        path = Path(self.config.ultimo_video)
        if path.exists():
            try:
                self.load_video(str(path))
            except Exception:
                pass

    def _status(self, msg: str) -> None:
        self.statusBar().showMessage(f"> {msg}")

    def _load_video(self, path: str) -> None:
        try:
            reader = VideoReader(path)
            image_input = is_image_file(path)
            info = {
                "fps": reader.fps,
                "width": reader.ancho,
                "height": reader.alto,
                "frames": reader.total_frames,
                "duration": reader.total_frames / reader.fps if reader.fps else 0,
            }
            reader.liberar()
        except Exception as exc:
            QMessageBox.critical(self, "Error al abrir archivo", str(exc))
            return

        self._stop_playback()
        self._release_capture()
        self._cache.clear()
        self.video_path = path
        self.video_info = info
        self.config.ultimo_video = path
        self._request_save()

        total = max(0, info["frames"])
        self.slider_frame.setRange(0, max(0, total - 1))
        self.slider_frame.blockSignals(True)
        self.slider_frame.setValue(0)
        self.slider_frame.blockSignals(False)
        self._update_time_labels(0)
        self.progress.reset()
        if image_input:
            self.output_row.set_filter(IMAGE_OUTPUT_FILTER)
            if not Path(self.output_row.path() or "").suffix.lower() in IMAGE_SUFFIXES:
                self.output_row.set_path("output/resultado.png")
            self._status(
                f"imagen cargada · {info['width']}x{info['height']} "
                "· lista para convertir"
            )
        else:
            self.output_row.set_filter(VIDEO_OUTPUT_FILTER)
            if not (self.output_row.path() or "").lower().endswith(".mp4"):
                self.output_row.set_path("output/resultado.mp4")
            self._status(
                f"video cargado · {info['width']}x{info['height']} · "
                f"{info['fps']:.1f} fps · {format_time(info['duration'])}"
            )
        self._render_preview(force=True)

    def _on_output_selected(self, path: str) -> None:
        self.config.ruta_salida = path
        self._request_save()
        self._status(f"salida · {path}")

    def _on_charset_changed(self, _index: int) -> None:
        key = self.combo_charset.currentData()
        self.config.preset_caracteres = key
        if key == "custom":
            self.txt_chars.setFocus()
            self.txt_chars.selectAll()
            self._request_save()
            return
        chars = self._presets.get(key, ("", ""))[1]
        self.txt_chars.blockSignals(True)
        self.txt_chars.setText(chars)
        self.txt_chars.blockSignals(False)
        self.config.caracteres = chars
        self._invalidate_and_schedule()
        self._request_save()

    def _on_chars_edited(self, text: str) -> None:
        if not text:
            return
        self.config.caracteres = text
        self.config.preset_caracteres = "custom"
        idx = self.combo_charset.findData("custom")
        if idx >= 0 and self.combo_charset.currentIndex() != idx:
            self.combo_charset.blockSignals(True)
            self.combo_charset.setCurrentIndex(idx)
            self.combo_charset.blockSignals(False)
        self._invalidate_and_schedule()
        self._request_save()

    def _on_width_changed(self, v: int) -> None:
        self.config.ancho_ascii = v
        self._invalidate_and_schedule()
        self._request_save()

    def _on_color_mode_changed(self) -> None:
        mode = self.combo_modo.currentData()
        self.config.modo_color = mode
        if mode == "bw":
            self._set_bg((0, 0, 0))
        elif mode == "bw_inv":
            self._set_bg((255, 255, 255))
        self.combo_palette.setEnabled(mode == "color_paleta")
        self.colorizer.refresh_palette()
        self._invalidate_and_schedule()
        self._request_save()

    def _set_bg(self, color, emit: bool = False) -> None:
        self.config.color_fondo = tuple(color)
        self.renderer.bg_color = tuple(color)
        self.btn_bg._color = tuple(color)
        self.btn_bg._update()
        if emit:
            self.btn_bg.color_changed.emit(tuple(color))

    def _on_palette_changed(self) -> None:
        self.config.paleta_preset = self.combo_palette.currentData()
        self.colorizer.refresh_palette()
        self._invalidate_and_schedule()
        self._request_save()

    def _on_bg_changed(self, color) -> None:
        self._set_bg(color)
        self._invalidate_and_schedule()
        self._request_save()

    def _on_segmentation_changed(self) -> None:
        self.config.metodo_segmentacion = self.combo_seg.currentData()
        if self.config.metodo_segmentacion == "rembg" and not self._ai_available():
            self._status(
                "segmentación IA no instalada (rembg) · se usará el frame completo"
            )
        self._invalidate_and_schedule()
        self._request_save()

    def _on_view_changed(self) -> None:
        self._invalidate_and_schedule()

    def _on_theme_changed(self) -> None:
        key = self.combo_tema.currentData() or "mono"
        self.config.tema = key
        self._apply_appearance()
        self._request_save()
        self._status(f"tema · {THEMES.get(key, THEMES['mono']).label}")

    def _on_font_scale_changed(self, value: int) -> None:
        self.config.escala_fuente = int(value)
        self._apply_appearance()
        self._request_save()

    def _on_loop_toggled(self, checked: bool) -> None:
        self.config.bucle = bool(checked)
        self._update_loop_label()
        self._request_save()

    def _on_reduced_motion_toggled(self, checked: bool) -> None:
        self.config.reducir_movimiento = bool(checked)
        self.preview.set_reduced_motion(self.config.reducir_movimiento)
        self._request_save()

    def _on_invert_toggled(self, checked: bool) -> None:
        self.config.invertir_mapa = bool(checked)
        self._invalidate_and_schedule()
        self._request_save()

    def _on_autoload_toggled(self, checked: bool) -> None:
        self.config.abrir_ultimo = bool(checked)
        self._request_save()

    def _toggle_loop(self) -> None:
        self.chk_loop.setChecked(not self.chk_loop.isChecked())

    @staticmethod
    def _ai_available() -> bool:
        import importlib.util
        return importlib.util.find_spec("rembg") is not None

    def _invalidate_and_schedule(self) -> None:
        self._cache.clear()
        self._schedule_preview()

    def _schedule_preview(self) -> None:
        if not self.video_path:
            return
        if not self._playing:
            self.preview.set_busy(True, "renderizando…")
        self._preview_timer.start()

    def _on_frame_slider_changed(self, value: int) -> None:
        if not self.video_info:
            return
        self._update_time_labels(value)
        if self._playing:
            # Reajustar la referencia temporal al hacer scrubbing
            self._play_base = value
            self._play_t0 = time.perf_counter()
            return
        self._schedule_preview()

    def _update_time_labels(self, value: int) -> None:
        total = self.video_info["frames"] if self.video_info else 0
        fps = (self.video_info["fps"] if self.video_info else 0) or 30
        self.lbl_frame.setText(f"FRAME {value:03d} / {total:03d}")
        self.lbl_time.setText(format_time(value / fps))

    # ---------------------------------------------------------- Preview
    def _view_mode(self) -> str:
        return self.combo_view.currentData() or "ascii"

    def _cache_key(self, index: int) -> tuple:
        c = self.config
        return (
            index, c.ancho_ascii, c.caracteres, c.invertir_mapa,
            c.modo_color, c.paleta_preset, c.metodo_segmentacion,
            tuple(c.color_fondo), self._view_mode(),
        )

    def _get_frame(self, index: int):
        if self.video_path and is_image_file(self.video_path):
            try:
                return read_image(self.video_path)
            except Exception:
                return None
        if self._cap is None or self._cap_path != self.video_path:
            self._release_capture()
            self._cap = cv2.VideoCapture(self.video_path)
            self._cap_path = self.video_path
            self._cap_index = -1
            if not self._cap.isOpened():
                return None
        if self._cap_index == -1 or index != self._cap_index + 1:
            self._cap.set(cv2.CAP_PROP_POS_FRAMES, index)
        ok, frame = self._cap.read()
        if not ok:
            self._cap_index = -1
            return None
        self._cap_index = index
        return frame

    def _release_capture(self) -> None:
        if self._cap is not None:
            self._cap.release()
            self._cap = None
        self._cap_path = None
        self._cap_index = -1

    def _pixmap_from_rgb(self, rgb: np.ndarray) -> QPixmap:
        rgb = np.ascontiguousarray(rgb)
        h, w = rgb.shape[:2]
        image = QImage(rgb.data, w, h, 3 * w, QImage.Format.Format_RGB888)
        return QPixmap.fromImage(image)

    def _render_preview(self, force: bool = False, busy: bool = True) -> None:
        if not self.video_path:
            return
        index = self.slider_frame.value()
        key = self._cache_key(index)
        if not force and key in self._cache:
            self.preview.set_pixmap(self._cache[key])
            return

        if busy:
            self.preview.set_busy(True, "renderizando…")
            self.preview.repaint()

        try:
            frame = self._get_frame(index)
            if frame is None:
                self._status(f"no se pudo leer el frame {index}")
                return
            self._raw_frame = frame

            mode = self._view_mode()
            if mode == "original":
                rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            elif mode == "mask":
                mask = self.segmenter.get_mask(frame)
                rgb = cv2.cvtColor(mask, cv2.COLOR_GRAY2RGB)
            else:
                mask = self.segmenter.get_mask(frame)
                ascii_frame = self.converter.convert(frame, mask)
                self.colorizer.apply(ascii_frame, mask, frame)
                rgb = self.renderer.render(ascii_frame)

            pixmap = self._pixmap_from_rgb(rgb)
            self._cache[key] = pixmap
            if len(self._cache) > CACHE_LIMIT:
                self._cache.popitem(last=False)
            self.preview.set_pixmap(pixmap)
        except Exception as exc:  # noqa: BLE001
            self._status(f"error en preview · {exc}")
        finally:
            self.preview.set_busy(False)

    # ---------------------------------------------------------- Playback
    def _toggle_play(self) -> None:
        if self._playing:
            self._stop_playback()
            return
        if not self.video_path or not self.video_info:
            self._status("carga un video primero")
            return
        if self.slider_frame.maximum() <= 0:
            return
        if self.slider_frame.value() >= self.slider_frame.maximum():
            self.slider_frame.setValue(0)
        self._playing = True
        self.btn_play.setText("[ || PAUSA ]")
        self._play_base = self.slider_frame.value()
        self._play_t0 = time.perf_counter()
        fps = min(max(1.0, self.video_info["fps"] or 24.0), 30.0)
        self._play_timer.start(max(33, int(1000 / fps)))
        if self.config.bucle:
            self._status("reproduciendo en bucle · Ctrl+P o Esc para pausar")

    def _play_next(self) -> None:
        if not self._playing or not self.video_info:
            return
        # Mantener tiempo real: si el render tarda, se saltan frames
        fps = min(max(1.0, self.video_info["fps"] or 24.0), 30.0)
        total = self.slider_frame.maximum() + 1
        position = self._play_base + int(
            (time.perf_counter() - self._play_t0) * fps
        )

        if self.config.bucle:
            target = position % total
        else:
            if position >= total:
                self._set_play_frame(total - 1)
                self._stop_playback()
                self._status("fin del video")
                return
            target = position

        current = self.slider_frame.value()
        if target == current and position < total:
            return
        self._set_play_frame(target)

    def _set_play_frame(self, index: int) -> None:
        self.slider_frame.blockSignals(True)
        self.slider_frame.setValue(index)
        self.slider_frame.blockSignals(False)
        self._update_time_labels(index)
        self._render_preview(force=True, busy=False)

    def _stop_playback(self) -> None:
        if self._play_timer.isActive():
            self._play_timer.stop()
        self._playing = False
        self.btn_play.setText("[ ▶ PLAY ]")

    # ---------------------------------------------------------- Export
    def _start_export(self) -> None:
        if not self.video_path:
            QMessageBox.warning(self, "Sin video", "Elige un video primero.")
            return
        if not self.output_row.path():
            QMessageBox.warning(self, "Sin salida", "Elige un archivo de salida.")
            return

        self._stop_playback()
        self.config.ruta_salida = self.output_row.path()
        self._save_settings()

        # Snapshot de la configuración: exportar no altera la UI en vivo
        cfg = replace(self.config)
        worker = ExportWorker(
            self.video_path, cfg,
            AsciiConverter(cfg), Colorizer(cfg),
            FrameRenderer(cfg.cell_w, cfg.cell_h, cfg.color_fondo),
            Segmenter(cfg),
        )
        self.worker = worker
        worker.progress.connect(self._on_export_progress)
        worker.finished.connect(self._on_export_finished)
        worker.error.connect(self._on_export_error)
        worker.start()

        total = self.video_info["frames"] if self.video_info else 100
        self.progress.setMaximum(max(1, total))
        self.progress.setValue(0)
        self.btn_export.setEnabled(False)
        self.btn_stop.setEnabled(True)
        self._status("exportando…")

    def _stop_export(self) -> None:
        if self.worker and self.worker.isRunning():
            self.worker.stop()
            self._status("deteniendo exportación…")

    @pyqtSlot(int, int)
    def _on_export_progress(self, current: int, total: int) -> None:
        self.progress.setMaximum(max(1, total))
        self.progress.setValue(current)
        pct = int(current / total * 100) if total else 0
        self._status(f"exportando · frame {current}/{total} · {pct}%")

    @pyqtSlot(str)
    def _on_export_finished(self, path: str) -> None:
        self.btn_export.setEnabled(True)
        self.btn_stop.setEnabled(False)
        self.progress.setValue(self.progress.maximum())
        self._status(f"listo · guardado en {path}")
        self._save_settings()

    @pyqtSlot(str)
    def _on_export_error(self, msg: str) -> None:
        self.btn_export.setEnabled(True)
        self.btn_stop.setEnabled(False)
        if "cancelada" in msg.lower():
            self.progress.setValue(0)
            self._status("exportación cancelada")
            return
        self._status(f"error al exportar · {msg}")
        QMessageBox.critical(self, "Error al exportar", msg)

    # ---------------------------------------------------------- Drag & Drop
    def dragEnterEvent(self, e) -> None:  # noqa: N802
        if e.mimeData().hasUrls():
            e.acceptProposedAction()

    def dropEvent(self, e) -> None:  # noqa: N802
        for url in e.mimeData().urls():
            path = url.toLocalFile()
            if Path(path).suffix.lower() in MEDIA_SUFFIXES:
                self.drop_area.set_path(path)
                self._load_video(path)
                break

    # ---------------------------------------------------------- Close
    def closeEvent(self, e) -> None:  # noqa: N802
        self._save_timer.stop()
        self._save_settings()
        self._stop_playback()
        self._release_capture()
        if self.worker and self.worker.isRunning():
            self.worker.stop()
            self.worker.wait(3000)
        super().closeEvent(e)
