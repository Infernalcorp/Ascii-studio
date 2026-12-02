"""Paletas de color y utilidades varias."""
from typing import Dict, List, Tuple

PALETTES: Dict[str, List[Tuple[int, int, int]]] = {
    "floral": [
        (255, 182, 193), (255, 105, 180), (218, 112, 214),
        (147, 112, 219), (100, 149, 237), (255, 215, 0), (50, 205, 50),
    ],
    "cyberpunk": [
        (255, 0, 128), (0, 255, 255), (128, 0, 255),
        (255, 255, 0), (0, 255, 0),
    ],
    "fuego": [
        (255, 255, 0), (255, 165, 0), (255, 69, 0),
        (139, 0, 0), (30, 0, 0),
    ],
    "hielo": [
        (255, 255, 255), (176, 224, 230), (135, 206, 250),
        (30, 144, 255), (0, 0, 139),
    ],
    "neon": [
        (57, 255, 20), (0, 255, 255), (255, 20, 147),
        (255, 255, 0), (138, 43, 226),
    ],
    "monocromo": [
        (255, 255, 255), (200, 200, 200), (150, 150, 150),
        (100, 100, 100), (50, 50, 50),
    ],
}


def get_palette(name: str) -> List[Tuple[int, int, int]]:
    return PALETTES.get(name, [(255, 255, 255)])


def format_time(seconds: float) -> str:
    minutes = int(seconds // 60)
    secs = seconds % 60
    return f"{minutes:02d}:{secs:05.2f}"
