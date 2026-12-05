"""Segmentación de silueta: IA (rembg), chroma key o nada."""
import cv2
import numpy as np
from config import AppConfig


class Segmenter:
    def __init__(self, config: AppConfig):
        self.config = config
        self._rembg_session = None

    def _load_rembg(self):
        if self._rembg_session is None:
            from rembg import new_session
            self._rembg_session = new_session(self.config.modelo_rembg)
        return self._rembg_session

    def get_mask(self, frame_bgr: np.ndarray) -> np.ndarray:
        metodo = self.config.metodo_segmentacion
        if metodo == "ninguno":
            return np.full(frame_bgr.shape[:2], 255, dtype=np.uint8)

        if metodo == "rembg":
            try:
                from rembg import remove
                session = self._load_rembg()
                rgb = cv2.cvtColor(frame_bgr, cv2.COLOR_BGR2RGB)
                mask = remove(rgb, session=session, only_mask=True)
                return mask
            except Exception:
                return np.full(frame_bgr.shape[:2], 255, dtype=np.uint8)

        if metodo == "chroma":
            hsv = cv2.cvtColor(frame_bgr, cv2.COLOR_BGR2HSV)
            # Rango del color de chroma en HSV
            target = self._bgr_to_hsv(self.config.chroma_color)
            tol = self.config.chroma_tolerancia
            lower = np.array([max(0, target[0] - tol), 80, 80])
            upper = np.array([min(179, target[0] + tol), 255, 255])
            chroma = cv2.inRange(hsv, lower, upper)
            return cv2.bitwise_not(chroma)

        return np.full(frame_bgr.shape[:2], 255, dtype=np.uint8)

    @staticmethod
    def _bgr_to_hsv(bgr):
        rgb = np.uint8([[bgr]])
        hsv = cv2.cvtColor(rgb, cv2.COLOR_RGB2HSV)[0, 0]
        return int(hsv[0]), int(hsv[1]), int(hsv[2])
