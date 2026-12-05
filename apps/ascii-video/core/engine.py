"""Carga opcional del motor nativo (Rust) para el render ASCII."""
from __future__ import annotations

import ctypes
import sys
from pathlib import Path
from typing import Optional, Tuple

import numpy as np

_NAMES = ("ascii_engine.dll", "libascii_engine.so", "libascii_engine.dylib")
_engine: Optional["RustEngine"] = None
_error: Optional[str] = None
_checked = False


class RustEngine:
    def __init__(self, path: Path):
        self.path = str(path)
        self.lib = ctypes.CDLL(str(path))
        fn = self.lib.render_ascii
        fn.restype = ctypes.c_int
        fn.argtypes = [
            ctypes.c_size_t, ctypes.c_size_t,  # rows, cols
            ctypes.c_size_t, ctypes.c_size_t,  # cell_h, cell_w
            ctypes.POINTER(ctypes.c_int32),
            ctypes.POINTER(ctypes.c_uint8),
            ctypes.c_size_t,                   # n_glyphs
            ctypes.POINTER(ctypes.c_uint8),
            ctypes.c_uint8, ctypes.c_uint8, ctypes.c_uint8,
            ctypes.POINTER(ctypes.c_uint8),
        ]
        self._fn = fn

    def render(self, ids: np.ndarray, atlas: np.ndarray,
               colors: np.ndarray, bg: Tuple[int, int, int],
               out: np.ndarray) -> bool:
        rows, cols = ids.shape
        cell_h, cell_w = atlas.shape[1], atlas.shape[2]
        rc = self._fn(
            rows, cols, cell_h, cell_w,
            ids.ctypes.data_as(ctypes.POINTER(ctypes.c_int32)),
            atlas.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
            atlas.shape[0],
            colors.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
            ctypes.c_uint8(bg[0]), ctypes.c_uint8(bg[1]), ctypes.c_uint8(bg[2]),
            out.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
        )
        return rc == 0


def load_engine() -> Optional[RustEngine]:
    global _engine, _error, _checked
    if _checked:
        return _engine
    _checked = True
    bases = [Path(__file__).resolve().parent]
    if getattr(sys, "frozen", False):
        exe_dir = Path(sys.executable).resolve().parent
        meipass = Path(getattr(sys, "_MEIPASS", exe_dir))
        bases = [exe_dir / "core", meipass / "core", exe_dir, meipass] + bases
    for base in bases:
        for name in _NAMES:
            candidate = base / name
            if candidate.exists():
                try:
                    _engine = RustEngine(candidate)
                    return _engine
                except OSError as exc:
                    _error = str(exc)
    return _engine


def engine_status() -> Tuple[Optional[str], Optional[str]]:
    """Devuelve (ruta del motor, mensaje de error)."""
    engine = load_engine()
    return (engine.path if engine else None), _error
