"""Genera el ZIP de presets extra incluido en la distribución.

Uso: python presets/packs/make_pack.py
"""
from pathlib import Path
import zipfile

HERE = Path(__file__).resolve().parent
OUT = HERE / "pack_presets_extra.zip"

FILES = {
    "retro.txt": " .oO0@",
    "neon.txt": " .·:*#@",
    "ascii_puro.txt": " .,:;i1tfLCG08@",
    "punticos.txt": " .·•●",
    "bloques_suaves.txt": " ░▒▓█",
    "lineas.txt": " ._-=+*#%@",
}


def main() -> None:
    HERE.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as zf:
        for name, chars in FILES.items():
            zf.writestr(name, chars)
    print(f"[OK] {OUT} ({OUT.stat().st_size} bytes, {len(FILES)} presets)")


if __name__ == "__main__":
    main()
