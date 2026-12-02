"""Lectura de video."""
from pathlib import Path
import cv2


class VideoReader:
    def __init__(self, ruta: str):
        self.ruta = Path(ruta)
        if not self.ruta.exists():
            raise FileNotFoundError(f"No existe: {ruta}")
        self.cap = cv2.VideoCapture(str(self.ruta))
        if not self.cap.isOpened():
            raise IOError("No se pudo abrir el video.")
        self.fps = self.cap.get(cv2.CAP_PROP_FPS) or 30.0
        self.ancho = int(self.cap.get(cv2.CAP_PROP_FRAME_WIDTH))
        self.alto = int(self.cap.get(cv2.CAP_PROP_FRAME_HEIGHT))
        self.total_frames = int(self.cap.get(cv2.CAP_PROP_FRAME_COUNT))

    def leer_frames(self):
        idx = 0
        while True:
            ret, frame = self.cap.read()
            if not ret:
                break
            yield idx, frame
            idx += 1
        self.cap.release()

    def liberar(self):
        self.cap.release()
