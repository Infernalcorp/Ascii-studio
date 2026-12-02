"""Configuración central de la aplicación."""
from dataclasses import dataclass, field
from typing import List, Tuple, Optional


@dataclass
class AppConfig:
    # --- ASCII ---
    ancho_ascii: int = 100
    caracteres: str = " .:-=+*#%@"
    invertir_mapa: bool = False  # False = silueta oscura sólida; True = claros densos

    # --- Color ---
    modo_color: str = "bw"  # bw | bw_inv | color_original | color_paleta
    paleta_preset: str = "floral"
    paleta_colores: List[Tuple[int, int, int]] = field(default_factory=list)
    color_fondo: Tuple[int, int, int] = (0, 0, 0)

    # --- Segmentación ---
    metodo_segmentacion: str = "ninguno"   # ninguno | rembg | chroma
    chroma_color: Tuple[int, int, int] = (0, 255, 0)
    chroma_tolerancia: int = 40
    modelo_rembg: str = "isnet-general-use"

    # --- Render ---
    cell_w: int = 8            # píxeles por carácter (ancho)
    cell_h: int = 14           # píxeles por carácter (alto)

    # --- Export ---
    fps_salida: Optional[int] = None
    ruta_salida: str = "output/resultado.mp4"

    # --- Interfaz / preferencias ---
    tema: str = "mono"
    escala_fuente: int = 100          # 80..160 (%)
    reducir_movimiento: bool = False
    bucle: bool = True                # reproducir en bucle hasta pausar
    abrir_ultimo: bool = False
    preset_caracteres: str = "clasico"
    ultimo_video: str = ""
