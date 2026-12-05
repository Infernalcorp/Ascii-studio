"""Aplica el modo de color a un AsciiFrame (vectorizado)."""
import numpy as np

from config import AppConfig
from core.ascii_converter import AsciiFrame
from utils.helpers import get_palette


class Colorizer:
    def __init__(self, config: AppConfig):
        self.config = config
        self.palette = get_palette(config.paleta_preset)

    def refresh_palette(self) -> None:
        self.palette = get_palette(self.config.paleta_preset)

    def apply(self, ascii_frame: AsciiFrame,
              mask: np.ndarray | None = None,
              frame_bgr: np.ndarray | None = None) -> None:
        mode = self.config.modo_color
        colors = ascii_frame.colors

        if mode == "bw":
            colors[:] = (255, 255, 255)
        elif mode == "bw_inv":
            colors[:] = (0, 0, 0)
        elif mode == "color_paleta":
            palette = np.asarray(
                self.palette or [(255, 255, 255)], dtype=np.uint8
            )
            h, w = colors.shape[:2]
            index = (np.arange(w)[None, :] + np.arange(h)[:, None]) % len(palette)
            colors[:] = palette[index]
        # "color_original": los colores ya vienen del frame original
