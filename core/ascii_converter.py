"""Conversión de frames a matrices ASCII."""
from dataclasses import dataclass
from typing import List

import cv2
import numpy as np

from config import AppConfig


@dataclass
class AsciiFrame:
    chars: List[str]                # Una cadena por fila
    colors: np.ndarray              # (filas, columnas, 3) uint8 en RGB

    @property
    def rows(self) -> int:
        return len(self.chars)

    @property
    def cols(self) -> int:
        return len(self.chars[0]) if self.chars else 0


class AsciiConverter:
    def __init__(self, config: AppConfig):
        self.config = config

    def convert(self, frame_bgr: np.ndarray,
                mask: np.ndarray | None = None) -> AsciiFrame:
        cfg = self.config
        target_w = max(1, int(cfg.ancho_ascii))
        h, w = frame_bgr.shape[:2]
        target_h = max(1, int(h * (target_w / w) * 0.5))

        small = cv2.resize(frame_bgr, (target_w, target_h),
                           interpolation=cv2.INTER_AREA)
        gray = cv2.cvtColor(small, cv2.COLOR_BGR2GRAY)

        chars = cfg.caracteres or " .:-=+*#%@"
        if len(chars) == 1:
            chars = chars + " "
        n = len(chars)

        # Mapeo tono -> índice de carácter.
        # Comportamiento v2.1: las zonas oscuras reciben los caracteres densos
        # (silueta sólida). «Invertir densidad» usa la luminancia normal.
        tones = gray.astype(np.float32) / 255.0
        if not cfg.invertir_mapa:
            tones = 1.0 - tones
        idx = np.clip((tones * (n - 1)).astype(np.int32), 0, n - 1)

        # Máscara: las celdas de fondo se fuerzan a espacio (índice -1)
        if mask is not None:
            mask_small = cv2.resize(mask, (target_w, target_h),
                                    interpolation=cv2.INTER_NEAREST)
            idx[mask_small < 127] = -1

        if all(len(c) == 1 for c in chars):
            char_arr = np.array(list(chars), dtype="<U1")
            mapped = np.where(idx >= 0, char_arr[np.maximum(idx, 0)], " ")
            rows = ["".join(row) for row in mapped]
        else:
            rows = ["".join(chars[i] if i >= 0 else " " for i in row)
                    for row in idx]

        # Colores originales (RGB) por celda
        colors = cv2.cvtColor(small, cv2.COLOR_BGR2RGB)
        return AsciiFrame(chars=rows, colors=colors)
