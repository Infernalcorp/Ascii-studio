"""Persistencia de preferencias en config.json (modo portable)."""
from __future__ import annotations

import json
import sys
from dataclasses import asdict
from pathlib import Path
from typing import Any, Dict

if getattr(sys, "frozen", False):
    PROJECT_ROOT = Path(sys.executable).resolve().parent
else:
    PROJECT_ROOT = Path(__file__).resolve().parent.parent
SETTINGS_PATH = PROJECT_ROOT / "config.json"

# Campos que se guardan entre sesiones
PERSISTED_FIELDS = {
    "tema",
    "escala_fuente",
    "reducir_movimiento",
    "bucle",
    "abrir_ultimo",
    "preset_caracteres",
    "caracteres",
    "invertir_mapa",
    "ancho_ascii",
    "modo_color",
    "paleta_preset",
    "color_fondo",
    "metodo_segmentacion",
    "ruta_salida",
    "ultimo_video",
}


def load_settings(path: Path | None = None) -> Dict[str, Any]:
    path = path or SETTINGS_PATH
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    if not isinstance(data, dict):
        return {}
    return {k: v for k, v in data.items() if k in PERSISTED_FIELDS}


def save_settings(data: Dict[str, Any], path: Path | None = None) -> None:
    path = path or SETTINGS_PATH
    clean = {k: v for k, v in data.items() if k in PERSISTED_FIELDS}
    try:
        path.write_text(
            json.dumps(clean, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
    except OSError:
        pass


def config_payload(config) -> Dict[str, Any]:
    data = asdict(config)
    return {k: v for k, v in data.items() if k in PERSISTED_FIELDS}


def _as_int(value: Any, minimum: int, maximum: int, default: int) -> int:
    try:
        number = int(value)
    except (TypeError, ValueError):
        return default
    return max(minimum, min(maximum, number))


def _as_color(value: Any, default):
    try:
        rgb = tuple(int(c) for c in value)
    except (TypeError, ValueError):
        return default
    if len(rgb) != 3 or any(c < 0 or c > 255 for c in rgb):
        return default
    return rgb


def apply_payload(config, data: Dict[str, Any]) -> None:
    """Aplica ajustes guardados validando tipos y rangos."""
    if not data:
        return
    if isinstance(data.get("tema"), str):
        config.tema = data["tema"]
    if "escala_fuente" in data:
        config.escala_fuente = _as_int(data["escala_fuente"], 80, 180, 100)
    for flag in ("reducir_movimiento", "bucle", "abrir_ultimo", "invertir_mapa"):
        if flag in data:
            setattr(config, flag, bool(data[flag]))
    if isinstance(data.get("preset_caracteres"), str):
        config.preset_caracteres = data["preset_caracteres"]
    if isinstance(data.get("caracteres"), str) and data["caracteres"]:
        config.caracteres = data["caracteres"]
    if "ancho_ascii" in data:
        config.ancho_ascii = _as_int(data["ancho_ascii"], 30, 300, 100)
    if data.get("modo_color") in ("bw", "bw_inv", "color_original", "color_paleta"):
        config.modo_color = data["modo_color"]
    if isinstance(data.get("paleta_preset"), str):
        config.paleta_preset = data["paleta_preset"]
    if "color_fondo" in data:
        config.color_fondo = _as_color(data["color_fondo"], config.color_fondo)
    if data.get("metodo_segmentacion") in ("ninguno", "rembg", "chroma"):
        config.metodo_segmentacion = data["metodo_segmentacion"]
    if isinstance(data.get("ruta_salida"), str) and data["ruta_salida"]:
        config.ruta_salida = data["ruta_salida"]
    if isinstance(data.get("ultimo_video"), str):
        config.ultimo_video = data["ultimo_video"]
