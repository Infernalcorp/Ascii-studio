"""Worker de exportación ejecutado en QThread."""
from pathlib import Path
from typing import Optional

import cv2
import numpy as np
from PyQt6.QtCore import QThread, pyqtSignal

from config import AppConfig
from core.ascii_converter import AsciiConverter
from core.colorizer import Colorizer
from core.renderer import FrameRenderer
from core.segmentation import Segmenter
from core.video_reader import VideoReader


class ExportWorker(QThread):
    progress = pyqtSignal(int, int)
    finished = pyqtSignal(str)
    error = pyqtSignal(str)

    def __init__(self, input_path: str, config: AppConfig,
                 converter: AsciiConverter, colorizer: Colorizer,
                 renderer: FrameRenderer, segmenter: Segmenter):
        super().__init__()
        self.input_path = input_path
        self.config = config
        self.converter = converter
        self.colorizer = colorizer
        self.renderer = renderer
        self.segmenter = segmenter
        self._abort = False

    def stop(self) -> None:
        self._abort = True

    def run(self) -> None:
        writer: Optional[cv2.VideoWriter] = None
        try:
            reader = VideoReader(self.input_path)
            if reader.is_image:
                mask = None
                for _, frame in reader.leer_frames():
                    mask = self.segmenter.get_mask(frame)
                    ascii_frame = self.converter.convert(frame, mask)
                    self.colorizer.apply(ascii_frame, mask, frame)
                    img = self.renderer.render(ascii_frame)

                    output_path = Path(self.config.ruta_salida)
                    if output_path.suffix.lower() not in {
                        ".png", ".jpg", ".jpeg", ".bmp", ".tif", ".tiff", ".webp"
                    }:
                        output_path = output_path.with_suffix(".png")
                        self.config.ruta_salida = str(output_path)
                    output_path.parent.mkdir(parents=True, exist_ok=True)

                    rgb = np.ascontiguousarray(img)
                    ok, encoded = cv2.imencode(
                        output_path.suffix,
                        cv2.cvtColor(rgb, cv2.COLOR_RGB2BGR),
                    )
                    if not ok or encoded is None:
                        raise IOError(f"No se pudo crear la imagen de salida: {output_path}")
                    output_path.write_bytes(encoded.tobytes())
                    self.progress.emit(1, 1)
                reader.liberar()
                if self._abort:
                    self.error.emit("Exportación cancelada por el usuario.")
                else:
                    self.finished.emit(self.config.ruta_salida)
                return

            fps = (self.config.fps_salida or reader.fps) or 30.0
            total = reader.total_frames

            for i, frame in reader.leer_frames():
                if self._abort:
                    break

                mask = self.segmenter.get_mask(frame)
                ascii_frame = self.converter.convert(frame, mask)
                self.colorizer.apply(ascii_frame, mask, frame)
                img = self.renderer.render(ascii_frame)

                if writer is None:
                    h, w = img.shape[:2]
                    Path(self.config.ruta_salida).parent.mkdir(
                        parents=True, exist_ok=True
                    )
                    fourcc = cv2.VideoWriter_fourcc(*"mp4v")
                    writer = cv2.VideoWriter(
                        self.config.ruta_salida, fourcc, fps, (w, h)
                    )
                    if not writer.isOpened():
                        raise IOError(
                            "No se pudo crear el video de salida: "
                            f"{self.config.ruta_salida}"
                        )
                writer.write(cv2.cvtColor(img, cv2.COLOR_RGB2BGR))
                self.progress.emit(i + 1, total)

            if writer:
                writer.release()
            reader.liberar()

            if self._abort:
                self.error.emit("Exportación cancelada por el usuario.")
            else:
                self.finished.emit(self.config.ruta_salida)

        except Exception as exc:
            if writer:
                writer.release()
            self.error.emit(str(exc))
