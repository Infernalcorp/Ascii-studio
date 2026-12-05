"""Lectura de video."""
from pathlib import Path
from typing import Optional

import cv2
import numpy as np


IMAGE_SUFFIXES = {".png", ".jpg", ".jpeg", ".bmp", ".tif", ".tiff", ".webp"}


def is_image_file(ruta: str) -> bool:
    return Path(ruta).suffix.lower() in IMAGE_SUFFIXES


def read_image(ruta: str) -> np.ndarray:
    path = Path(ruta)
    if not path.exists():
        raise FileNotFoundError(f"No existe: {ruta}")
    data = np.fromfile(str(path), dtype=np.uint8)
    frame = cv2.imdecode(data, cv2.IMREAD_COLOR)
    if frame is None:
        raise IOError("No se pudo abrir la imagen.")
    return frame


class VideoReader:
    def __init__(self, ruta: str):
        self.ruta = Path(ruta)
        if not self.ruta.exists():
            raise FileNotFoundError(f"No existe: {ruta}")
        self.is_image = is_image_file(str(self.ruta))
        if self.is_image:
            frame = read_image(str(self.ruta))
            self.fps = 1.0
            self.alto, self.ancho = frame.shape[:2]
            self.total_frames = 1
            self.cap: Optional[cv2.VideoCapture] = None
            return
        self.cap = cv2.VideoCapture(str(self.ruta))
        if not self.cap.isOpened():
            raise IOError("No se pudo abrir el video.")
        self.fps = self.cap.get(cv2.CAP_PROP_FPS) or 30.0
        self.ancho = int(self.cap.get(cv2.CAP_PROP_FRAME_WIDTH))
        self.alto = int(self.cap.get(cv2.CAP_PROP_FRAME_HEIGHT))
        self.total_frames = int(self.cap.get(cv2.CAP_PROP_FRAME_COUNT))

    def leer_frames(self):
        if self.is_image:
            yield 0, read_image(str(self.ruta))
            return
        idx = 0
        while True:
            ret, frame = self.cap.read()
            if not ret:
                break
            yield idx, frame
            idx += 1
        self.cap.release()

    def liberar(self):
        if self.cap is not None:
            self.cap.release()
