#!/usr/bin/env python3
"""Crea el ZIP portable descargable (sin entorno virtual ni datos de usuario).

Uso: python empaquetar.py
"""
from __future__ import annotations

import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DIST = ROOT / "dist"
VERSION = "2.2"
NAME = f"ASCIIVideoStudio-{VERSION}-portable"
OUT = DIST / f"{NAME}.zip"

EXCLUDE_DIRS = {
    ".venv", "__pycache__", "output", "dist", ".git", ".opencode",
    "presets/charsets",
}
EXCLUDE_FILES = {
    "config.json", "hub_config.json", "libascii_engine.dll.a",
}
EXCLUDE_SUFFIXES = {".pyc", ".pyo", ".download"}


def _excluded(rel: Path) -> bool:
    rel_posix = rel.as_posix()
    for directory in EXCLUDE_DIRS:
        if rel_posix == directory or rel_posix.startswith(directory + "/"):
            return True
        if f"/{directory}/" in f"/{rel_posix}":
            return True
    if rel.name in EXCLUDE_FILES:
        return True
    return rel.suffix.lower() in EXCLUDE_SUFFIXES


def main() -> int:
    if not (ROOT / "main.py").exists():
        print("[X] Ejecuta este script desde la carpeta del proyecto.")
        return 1
    DIST.mkdir(exist_ok=True)
    count = 0
    with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for path in sorted(ROOT.rglob("*")):
            if not path.is_file():
                continue
            rel = path.relative_to(ROOT)
            if _excluded(rel):
                continue
            if path.resolve() == OUT.resolve():
                continue
            zf.write(path, arcname=str(Path(NAME) / rel).replace("\\", "/"))
            count += 1

    size_mb = OUT.stat().st_size / (1024 * 1024)
    print(f"[OK] {OUT}")
    print(f"     {count} archivos · {size_mb:.2f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
