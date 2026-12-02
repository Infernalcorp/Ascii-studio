"""Compatibilidad: la hoja de estilos se genera dinámicamente en ui.theme."""
from ui.theme import active, build_stylesheet, get_theme

APP_STYLESHEET = build_stylesheet(get_theme("mono"))
