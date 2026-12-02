"""Temas visuales y generación de la hoja de estilos (QSS)."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Dict


@dataclass(frozen=True)
class Theme:
    key: str
    label: str
    bg: str
    panel: str
    fg: str
    dim: str
    line: str
    accent: str
    accent_dim: str
    on_accent: str
    danger: str
    empty: str


THEMES: Dict[str, Theme] = {
    "mono": Theme(
        key="mono", label="Monocromo (blanco)",
        bg="#000000", panel="#070707", fg="#f0f0f0", dim="#8a8a8a",
        line="#2c2c2c", accent="#f0f0f0", accent_dim="#4a4a4a",
        on_accent="#000000", danger="#ff6b6b", empty="#333333",
    ),
    "ambar": Theme(
        key="ambar", label="Ámbar",
        bg="#000000", panel="#080600", fg="#f5e6c8", dim="#9a8a68",
        line="#332a14", accent="#ffb000", accent_dim="#4a3300",
        on_accent="#000000", danger="#ff6b6b", empty="#3a3018",
    ),
    "verde": Theme(
        key="verde", label="Verde fósforo",
        bg="#000000", panel="#000600", fg="#e8e8e8", dim="#7a8a7a",
        line="#1e2c1e", accent="#00ff66", accent_dim="#004a1e",
        on_accent="#000000", danger="#ff5555", empty="#223322",
    ),
    "azul": Theme(
        key="azul", label="Azul",
        bg="#000000", panel="#05070a", fg="#e8eef8", dim="#7f8ea3",
        line="#1e2a3a", accent="#64b5ff", accent_dim="#173a5e",
        on_accent="#000000", danger="#ff6b6b", empty="#1f2a38",
    ),
    "contraste": Theme(
        key="contraste", label="Alto contraste",
        bg="#000000", panel="#000000", fg="#ffffff", dim="#e0e0e0",
        line="#ffffff", accent="#ffff00", accent_dim="#666600",
        on_accent="#000000", danger="#ff9090", empty="#777777",
    ),
    "claro": Theme(
        key="claro", label="Claro (negro sobre blanco)",
        bg="#f4f4f4", panel="#ffffff", fg="#111111", dim="#555555",
        line="#b8b8b8", accent="#111111", accent_dim="#cfcfcf",
        on_accent="#ffffff", danger="#b00020", empty="#c9c9c9",
    ),
}

DEFAULT_THEME = "mono"
_active: Theme = THEMES[DEFAULT_THEME]


def get_theme(key: str) -> Theme:
    return THEMES.get(key, THEMES[DEFAULT_THEME])


def set_active(key: str) -> Theme:
    global _active
    _active = get_theme(key)
    return _active


def active() -> Theme:
    return _active


def build_stylesheet(theme: Theme | None = None, scale: float = 1.0) -> str:
    t = theme or _active
    scale = max(0.8, min(1.6, scale))

    def px(base: float) -> int:
        return max(9, int(round(base * scale)))

    fs = px(12)
    fs_small = px(11)
    fs_tiny = px(10)

    return f"""
QMainWindow, QWidget {{
    background-color: {t.bg};
    color: {t.fg};
    font-family: "Consolas", "Cascadia Mono", "Courier New", monospace;
    font-size: {fs}px;
}}
QLabel {{ background: transparent; }}
QLabel#banner       {{ color: {t.accent}; font-size: {fs_small}px; }}
QLabel#appSubtitle  {{ color: {t.dim}; font-size: {fs_tiny}px; }}
QLabel#section      {{
    color: {t.accent}; font-weight: 700; font-size: {fs_small}px;
    padding: 4px 0 2px 0; border-bottom: 1px solid {t.line};
}}
QLabel#hint         {{ color: {t.dim}; font-size: {fs_small}px; }}
QLabel#tag          {{ color: {t.dim}; font-size: {fs_tiny}px; }}
QLabel#loop_on      {{ color: {t.accent}; font-weight: 700; }}
QLabel#loop_off     {{ color: {t.dim}; }}

QLineEdit, QSpinBox, QComboBox {{
    background-color: {t.bg}; border: 1px solid {t.line};
    padding: 5px 7px; color: {t.fg};
    selection-background-color: {t.accent}; selection-color: {t.on_accent};
}}
QLineEdit:focus, QSpinBox:focus, QComboBox:focus {{ border-color: {t.accent}; }}
QLineEdit:read-only {{ color: {t.dim}; }}
QComboBox:disabled {{ color: {t.dim}; border-color: {t.line}; }}
QComboBox::down-arrow:disabled {{ border-top-color: {t.dim}; }}
QSpinBox:disabled, QLineEdit:disabled {{ color: {t.dim}; border-color: {t.line}; }}

QComboBox::drop-down {{ border: none; width: 18px; }}
QComboBox::down-arrow {{
    image: none; width: 0; height: 0;
    border-left: 4px solid transparent;
    border-right: 4px solid transparent; border-top: 5px solid {t.accent};
    margin-right: 6px;
}}
QComboBox QAbstractItemView {{
    background: {t.bg}; border: 1px solid {t.line}; outline: none;
    selection-background-color: {t.accent}; selection-color: {t.on_accent};
}}

QPushButton {{
    background: transparent; color: {t.fg}; border: 1px solid {t.line};
    padding: 7px 12px; font-weight: 700;
}}
QPushButton:hover   {{ border-color: {t.accent}; color: {t.accent}; }}
QPushButton:pressed {{ background: {t.panel}; }}
QPushButton:disabled {{ color: {t.dim}; border-color: {t.line}; }}

QPushButton#primary {{ border-color: {t.accent}; color: {t.accent}; }}
QPushButton#primary:hover {{ background: {t.accent}; color: {t.on_accent}; }}
QPushButton#primary:disabled {{ border-color: {t.line}; color: {t.dim}; }}
QPushButton#danger {{ border-color: {t.line}; color: {t.danger}; }}
QPushButton#danger:hover {{ background: {t.danger}; color: {t.on_accent}; }}
QPushButton#danger:disabled {{ border-color: {t.line}; color: {t.dim}; }}
QPushButton#ghost {{ color: {t.fg}; }}

QSlider::groove:horizontal {{ height: 2px; background: {t.line}; }}
QSlider::sub-page:horizontal {{ background: {t.accent}; }}
QSlider::add-page:horizontal {{ background: {t.line}; }}
QSlider::handle:horizontal {{
    width: 9px; height: 14px; margin: -6px 0;
    background: {t.accent}; border: none;
}}
QSlider::handle:horizontal:hover {{ background: {t.fg}; }}

QCheckBox {{ color: {t.fg}; spacing: 8px; }}
QCheckBox::indicator {{
    width: 12px; height: 12px; border: 1px solid {t.line};
    background: {t.bg};
}}
QCheckBox::indicator:hover {{ border-color: {t.accent}; }}
QCheckBox::indicator:checked {{
    background: {t.accent}; border-color: {t.accent};
}}

QScrollArea {{ border: none; background: transparent; }}
QScrollBar:vertical {{ background: {t.bg}; width: 10px; border-left: 1px solid {t.line}; }}
QScrollBar::handle:vertical {{ background: {t.dim}; min-height: 30px; }}
QScrollBar::handle:vertical:hover {{ background: {t.accent}; }}
QScrollBar::add-line, QScrollBar::sub-line {{ height: 0; }}
QScrollBar::add-page, QScrollBar::sub-page {{ background: transparent; }}

QSplitter::handle {{ background: {t.line}; width: 1px; }}

QStatusBar {{
    background: {t.bg}; color: {t.dim};
    border-top: 1px solid {t.line};
}}
QStatusBar::item {{ border: none; }}

QToolTip {{
    background: {t.bg}; color: {t.accent};
    border: 1px solid {t.accent}; padding: 4px;
}}

QMessageBox {{ background: {t.bg}; }}
QMessageBox QLabel {{ color: {t.fg}; }}

QMenu {{ background: {t.bg}; border: 1px solid {t.line}; }}
QMenu::item {{ padding: 6px 18px; }}
QMenu::item:selected {{ background: {t.accent}; color: {t.on_accent}; }}

QProgressBar {{ border: 1px solid {t.line}; background: {t.bg}; color: {t.fg}; }}
QProgressBar::chunk {{ background: {t.accent}; }}
"""
