"""Renderiza un AsciiFrame a una imagen RGB (Rust si está disponible)."""
from functools import lru_cache
from pathlib import Path
from typing import Tuple

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from core.ascii_converter import AsciiFrame
from core.engine import load_engine

_ASCII_FONTS = [
    "C:/Windows/Fonts/consola.ttf",
    "C:/Windows/Fonts/Consola.ttf",
    "/System/Library/Fonts/Menlo.ttc",
    "/System/Library/Fonts/Monaco.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
]
_SYMBOL_FONTS = [
    "C:/Windows/Fonts/seguisym.ttf",
    "C:/Windows/Fonts/segoeui.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
]


@lru_cache(maxsize=16)
def _load_font_file(path: str, size: int) -> ImageFont.FreeTypeFont:
    try:
        return ImageFont.truetype(path, size)
    except Exception:
        return ImageFont.load_default()


@lru_cache(maxsize=2)
def _first_font(candidates: Tuple[str, ...], size: int) -> ImageFont.FreeTypeFont:
    for path in candidates:
        if Path(path).exists():
            return _load_font_file(path, size)
    return ImageFont.load_default()


class FrameRenderer:
    def __init__(self, cell_w: int = 8, cell_h: int = 14,
                 bg_color: Tuple[int, int, int] = (0, 0, 0)):
        self.cell_w = cell_w
        self.cell_h = cell_h
        self.bg_color = bg_color
        self._size = max(6, cell_h - 3)
        self._ascii_font = _first_font(tuple(_ASCII_FONTS), self._size)
        self._symbol_font = _first_font(tuple(_SYMBOL_FONTS), self._size)
        self._glyph_cache: dict[str, np.ndarray] = {}
        self._glyph_u8_cache: dict[str, np.ndarray] = {}
        self._engine = load_engine()
        self.backend = "rust" if self._engine is not None else "numpy"

    def _font_for(self, ch: str):
        return self._ascii_font if ord(ch) < 128 else self._symbol_font

    def _get_glyph(self, ch: str) -> np.ndarray:
        cached = self._glyph_cache.get(ch)
        if cached is not None:
            return cached

        img = Image.new("L", (self.cell_w, self.cell_h), 0)
        draw = ImageDraw.Draw(img)
        font = self._font_for(ch)
        # Centrar el carácter en la celda
        bbox = font.getbbox(ch)
        ch_w = bbox[2] - bbox[0]
        ch_h = bbox[3] - bbox[1]
        off_x = max(0, (self.cell_w - ch_w) // 2 - bbox[0])
        off_y = max(0, (self.cell_h - ch_h) // 2 - bbox[1])
        draw.text((off_x, off_y), ch, fill=255, font=font)

        mask = np.array(img, dtype=np.float32) / 255.0
        self._glyph_cache[ch] = mask
        return mask

    def _get_glyph_u8(self, ch: str) -> np.ndarray:
        cached = self._glyph_u8_cache.get(ch)
        if cached is not None:
            return cached
        mask = (self._get_glyph(ch) * 255.0 + 0.5).astype(np.uint8)
        self._glyph_u8_cache[ch] = mask
        return mask

    def _glyph_map(self, ascii_frame: AsciiFrame):
        rows, cols = ascii_frame.rows, ascii_frame.cols
        flat = "".join(ascii_frame.chars)
        if len(flat) == rows * cols and flat.isascii() is False:
            # Símbolos Unicode de un solo punto de código
            try:
                arr = np.array(list(flat), dtype="<U1").reshape(rows, cols)
            except (ValueError, TypeError):
                arr = None
        elif len(flat) == rows * cols:
            arr = np.array(list(flat), dtype="<U1").reshape(rows, cols)
        else:
            arr = None

        if arr is not None and arr.dtype.kind == "U" and arr.shape == (rows, cols):
            unique, inverse = np.unique(arr, return_inverse=True)
            glyphs = unique.tolist()
            ids = inverse.reshape(rows, cols).astype(np.int32)
            return glyphs, ids

        # Fallback para caracteres multibyte/multicódigo
        lookup: dict[str, int] = {}
        glyphs: list[str] = []
        ids = np.empty((rows, cols), dtype=np.int32)
        for y, row in enumerate(ascii_frame.chars):
            base = y * cols
            for x, ch in enumerate(row):
                gid = lookup.get(ch)
                if gid is None:
                    gid = len(glyphs)
                    lookup[ch] = gid
                    glyphs.append(ch)
                ids.flat[base + x] = gid
        return glyphs, ids

    def render(self, ascii_frame: AsciiFrame,
               bg_color: Tuple[int, int, int] | None = None) -> np.ndarray:
        bg = bg_color if bg_color is not None else self.bg_color
        rows, cols = ascii_frame.rows, ascii_frame.cols
        out_h, out_w = rows * self.cell_h, cols * self.cell_w
        if rows == 0 or cols == 0:
            return np.zeros((max(1, out_h), max(1, out_w), 3), dtype=np.uint8)

        glyphs, ids = self._glyph_map(ascii_frame)
        if not glyphs:
            return np.full((out_h, out_w, 3), bg, dtype=np.uint8)

        # --- Ruta nativa (Rust) ---
        if self._engine is not None:
            atlas_u8 = np.ascontiguousarray(
                np.stack([self._get_glyph_u8(ch) for ch in glyphs]),
                dtype=np.uint8,
            )
            colors_u8 = np.ascontiguousarray(ascii_frame.colors, dtype=np.uint8)
            out = np.empty((out_h, out_w, 3), dtype=np.uint8)
            if self._engine.render(ids, atlas_u8, colors_u8, bg, out):
                return out

        # --- Fallback NumPy ---
        atlas = np.stack([self._get_glyph(ch) for ch in glyphs])  # (G,h,w)
        masks = atlas[ids]                                        # (R,C,h,w)
        colors = ascii_frame.colors.astype(np.float32)            # (R,C,3)

        colored = masks[..., None] * colors[:, :, None, None, :]
        colored = colored.transpose(0, 2, 1, 3, 4).reshape(out_h, out_w, 3)

        out = np.full_like(colored, np.asarray(bg, dtype=np.float32))
        np.maximum(out, colored, out=out)
        return out.astype(np.uint8)
