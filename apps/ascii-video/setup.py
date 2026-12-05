#!/usr/bin/env python3
"""Instalador portable de ASCII Video Studio.

Crea el entorno virtual, instala dependencias y genera accesos directos.
No requiere permisos de administrador.

Uso:
    python setup.py                 # instalar y abrir Studio Hub
    python setup.py --no-launch     # solo instalar
    python setup.py --dry-run       # mostrar acciones sin ejecutar
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
VENV = ROOT / ".venv"
REQUIREMENTS = ROOT / "requirements.txt"
IS_WINDOWS = os.name == "nt"


def venv_python() -> Path:
    if IS_WINDOWS:
        return VENV / "Scripts" / "python.exe"
    return VENV / "bin" / "python"


def venv_pythonw() -> Path:
    if IS_WINDOWS:
        return VENV / "Scripts" / "pythonw.exe"
    return venv_python()


def ensure_venv(dry: bool = False) -> Path:
    python = venv_python()
    if python.exists():
        print(f"[=] Entorno existente: {VENV}")
        return python
    print(f"[+] Creando entorno virtual en {VENV}")
    if not dry:
        import venv

        venv.EnvBuilder(with_pip=True, clear=False).create(VENV)
    return python


def install_requirements(python: Path, dry: bool = False) -> None:
    if not REQUIREMENTS.exists():
        print("[!] No se encontró requirements.txt; se omite.")
        return
    print("[+] Actualizando pip")
    if not dry:
        subprocess.check_call(
            [str(python), "-m", "pip", "install", "--upgrade", "pip"]
        )
    print("[+] Instalando dependencias")
    if not dry:
        subprocess.check_call(
            [str(python), "-m", "pip", "install", "-r", str(REQUIREMENTS)]
        )


def ensure_config() -> None:
    path = ROOT / "config.json"
    if path.exists():
        return
    defaults = {
        "tema": "mono",
        "escala_fuente": 100,
        "reducir_movimiento": False,
        "bucle": True,
        "abrir_ultimo": False,
        "preset_caracteres": "clasico",
        "caracteres": " .:-=+*#%@",
        "invertir_mapa": False,
        "ancho_ascii": 100,
        "modo_color": "bw",
        "paleta_preset": "floral",
        "color_fondo": [0, 0, 0],
        "metodo_segmentacion": "ninguno",
        "ruta_salida": "output/resultado.mp4",
        "ultimo_video": "",
    }
    try:
        path.write_text(
            json.dumps(defaults, ensure_ascii=False, indent=2), encoding="utf-8"
        )
        print(f"[+] Configuración inicial: {path}")
    except OSError as exc:
        print(f"[!] No se pudo escribir config.json: {exc}")


def _ps_quote(value: str) -> str:
    return value.replace("'", "''")


def _desktop_dir() -> Path:
    """Devuelve el escritorio real (OneDrive/redirigido si aplica)."""
    if IS_WINDOWS:
        try:
            import winreg

            key_path = (
                r"Software\Microsoft\Windows\CurrentVersion\Explorer"
                r"\User Shell Folders"
            )
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key_path) as key:
                value, _ = winreg.QueryValueEx(key, "Desktop")
            candidate = Path(os.path.expandvars(value))
            if candidate.exists():
                return candidate
        except OSError:
            pass
    for name in ("Desktop", "Escritorio"):
        candidate = Path.home() / name
        if candidate.exists():
            return candidate
    return Path.home() / "Desktop"


def create_shortcuts(dry: bool = False) -> None:
    if not IS_WINDOWS:
        print("[=] Accesos directos: solo en Windows; se omite.")
        return
    pythonw = venv_pythonw()
    if not pythonw.exists():
        pythonw = venv_python()
    desktop = _desktop_dir()
    desktop.mkdir(parents=True, exist_ok=True)

    hub = ROOT / "hub.py"
    app = ROOT / "main.py"
    targets = [
        (desktop / "Studio Hub.lnk", str(hub), "Studio Hub — launcher y componentes"),
        (desktop / "ASCII Video Studio.lnk", str(app), "ASCII Video Studio v2.2"),
    ]
    print(f"[+] Creando accesos directos en {desktop}")
    if dry:
        return

    lines = [
        "$ws = New-Object -ComObject WScript.Shell",
        "function New-Link($path, $target, $args, $workdir, $desc) {",
        "  $sc = $ws.CreateShortcut($path)",
        "  $sc.TargetPath = $target",
        "  $sc.Arguments = $args",
        "  $sc.WorkingDirectory = $workdir",
        "  $sc.Description = $desc",
        "  $sc.WindowStyle = 1",
        "  $sc.Save()",
        "}",
    ]
    for link, script, description in targets:
        lines.append(
            "New-Link '{}' '{}' '\"{}\"' '{}' '{}'".format(
                _ps_quote(str(link)),
                _ps_quote(str(pythonw)),
                _ps_quote(str(script)),
                _ps_quote(str(ROOT)),
                _ps_quote(description),
            )
        )
    temp = Path(os.environ.get("TEMP", str(ROOT))) / "asv_shortcuts.ps1"
    try:
        temp.write_text("\n".join(lines), encoding="utf-8-sig")
        subprocess.run(
            [
                "powershell", "-NoProfile", "-ExecutionPolicy", "Bypass",
                "-File", str(temp),
            ],
            check=False,
        )
    except OSError as exc:
        print(f"[!] No se pudieron crear accesos directos: {exc}")
    finally:
        try:
            temp.unlink()
        except OSError:
            pass


def main() -> int:
    parser = argparse.ArgumentParser(description="Instalador de ASCII Video Studio")
    parser.add_argument("--no-install", action="store_true",
                        help="No crear entorno ni instalar dependencias")
    parser.add_argument("--no-shortcuts", action="store_true",
                        help="No crear accesos directos")
    parser.add_argument("--no-launch", action="store_true",
                        help="No abrir Studio Hub al terminar")
    parser.add_argument("--dry-run", action="store_true",
                        help="Mostrar acciones sin ejecutarlas")
    args = parser.parse_args()

    print("=" * 56)
    print("  ASCII VIDEO STUDIO · INSTALADOR PORTABLE v2.2")
    print("=" * 56)
    print(f"  Python: {sys.version.split()[0]}")
    print(f"  Destino: {ROOT}")
    print()

    if sys.version_info < (3, 10):
        print("[X] Se requiere Python 3.10 o superior.")
        return 1

    python = ensure_venv(args.dry_run)
    if not args.no_install:
        install_requirements(python, args.dry_run)
    else:
        print("[=] Instalación de dependencias omitida.")
    ensure_config()

    if not args.no_shortcuts:
        create_shortcuts(args.dry_run)

    print()
    print("[OK] Instalación lista.")
    if args.dry_run:
        print("[=] Modo simulación: no se abrió nada.")
        return 0
    if args.no_launch:
        print("Abre la app con iniciar.bat o el Hub con hub.bat.")
        return 0

    hub = ROOT / "hub.py"
    print("[+] Abriendo Studio Hub…")
    try:
        subprocess.Popen([str(python), str(hub)], cwd=str(ROOT))
    except OSError as exc:
        print(f"[!] No se pudo abrir el Hub: {exc}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
