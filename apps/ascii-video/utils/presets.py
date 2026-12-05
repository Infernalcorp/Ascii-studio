"""Conjuntos de caracteres ASCII y carga de presets de usuario."""
import sys
from pathlib import Path
from typing import Dict, Tuple

# clave -> (etiqueta, cadena de caracteres)
# El orden va de «vacío» a «denso»: el primer carácter se usa en zonas
# claras y el último en zonas oscuras (schema actual del conversor).
PRESETS: Dict[str, Tuple[str, str]] = {
    "clasico": (
        "Clásico",
        " .:-=+*#%@",
    ),
    "bloques": (
        "Bloques",
        " ░▒▓█",
    ),
    "sombras": (
        "Sombras",
        " ▁▂▃▄▅▆▇█",
    ),
    "minimal": (
        "Minimal",
        " .·:*#",
    ),
    "detallado": (
        "Detallado",
        " .'`^\",:;Il!i~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$",
    ),
    "simbolos": (
        "Símbolos",
        " ·∙•◦○◔◑◕●",
    ),
    "estrellas": (
        "Estrellas",
        " .·+*✦✧★",
    ),
    "custom": ("Personalizado", ""),
}

DEFAULT_PRESET = "clasico"


def user_presets_dir(project_root: Path | None = None) -> Path:
    if project_root is None:
        if getattr(sys, "frozen", False):
            project_root = Path(sys.executable).resolve().parent
        else:
            project_root = Path(__file__).resolve().parent.parent
    return project_root / "presets" / "charsets"


def load_user_presets(directory: Path | None = None) -> Dict[str, Tuple[str, str]]:
    """Carga archivos .txt de presets (una línea = conjunto de caracteres)."""
    directory = directory or user_presets_dir()
    found: Dict[str, Tuple[str, str]] = {}
    if not directory.is_dir():
        return found
    for path in sorted(directory.glob("*.txt")):
        try:
            # Conservar el espacio inicial: solo quitar saltos de línea
            text = path.read_text(encoding="utf-8").splitlines()
            chars = text[0].rstrip("\r\n") if text else ""
        except OSError:
            continue
        if not chars:
            continue
        label = path.stem.replace("_", " ").replace("-", " ").title()
        found[f"user:{path.stem}"] = (label, chars)
    return found


def all_presets(directory: Path | None = None) -> Dict[str, Tuple[str, str]]:
    presets = dict(PRESETS)
    # Insertar los de usuario antes de «Personalizado»
    user = load_user_presets(directory)
    custom = presets.pop("custom")
    presets.update(user)
    presets["custom"] = custom
    return presets


def preset_chars(key: str, directory: Path | None = None) -> str:
    if key == "custom":
        return ""
    presets = all_presets(directory)
    if key in presets:
        return presets[key][1]
    return PRESETS[DEFAULT_PRESET][1]
