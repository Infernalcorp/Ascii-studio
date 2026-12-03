# -*- mode: python ; coding: utf-8 -*-
from pathlib import Path

root = Path(SPECPATH)
datas = []
presets = root / "presets"
if presets.is_dir():
    datas.append((str(presets), "presets"))

binaries = []
engine = root / "core" / "ascii_engine.dll"
if engine.is_file():
    binaries.append((str(engine), "core"))

icon = root / "icon.ico"

a = Analysis(
    ["main.py"],
    pathex=[str(root)],
    binaries=binaries,
    datas=datas,
    hiddenimports=["tqdm", "PIL", "PIL.Image", "cv2", "numpy"],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "rembg",
        "onnxruntime",
        "snipbg",
        "matplotlib",
        "pandas",
        "scipy",
        "tkinter",
        "IPython",
        "pytest",
    ],
    noarchive=False,
)

pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="ASCII Video Studio",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    icon=str(icon) if icon.is_file() else None,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    name="ASCII Video Studio",
)
