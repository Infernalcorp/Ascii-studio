"""Compila el motor Rust a core/ascii_engine.(dll|so|dylib).

Soporta dos rutas:
  * MSVC (link.exe disponible)  -> target nativo por defecto.
  * GNU/MinGW (gcc disponible)  -> target x86_64-pc-windows-gnu.

Uso:
    python rust/build_engine.py
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = Path(__file__).resolve().parent / "ascii_engine.rs"
CC = os.environ.get("W64DEVKIT", str(Path.home() / "w64devkit"))


def find_rustc() -> str | None:
    found = shutil.which("rustc")
    if found:
        return found
    candidate = Path.home() / ".cargo" / "bin" / ("rustc.exe" if os.name == "nt" else "rustc")
    return str(candidate) if candidate.exists() else None


def find_rustup() -> str | None:
    found = shutil.which("rustup")
    if found:
        return found
    candidate = Path.home() / ".cargo" / "bin" / ("rustup.exe" if os.name == "nt" else "rustup")
    return str(candidate) if candidate.exists() else None


def find_gcc() -> str | None:
    found = shutil.which("gcc")
    if found:
        return found
    candidate = Path(CC) / "bin" / ("gcc.exe" if os.name == "nt" else "gcc")
    return str(candidate) if candidate.exists() else None


def target_path() -> Path:
    if os.name == "nt":
        name = "ascii_engine.dll"
    elif sys.platform == "darwin":
        name = "libascii_engine.dylib"
    else:
        name = "libascii_engine.so"
    return ROOT / "core" / name


def _run(cmd: list[str], env=None, quiet=False) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, env=env)


def _prepare_gnu(gcc: str, env: dict) -> bool:
    """Asegura target GNU y el libgcc_eh.a que Rust espera en MinGW."""
    rustup = find_rustup()
    if rustup:
        installed = _run([rustup, "target", "list", "--installed"]).stdout
        if "x86_64-pc-windows-gnu" not in installed:
            print("[+] Instalando target GNU de Rust…")
            result = _run([rustup, "target", "add", "x86_64-pc-windows-gnu"])
            if result.returncode != 0:
                print(result.stdout, result.stderr)
                return False
    try:
        libdir = Path(_run([gcc, "-print-libgcc-file-name"]).stdout.strip()).parent
        libgcc = libdir / "libgcc.a"
        libgcc_eh = libdir / "libgcc_eh.a"
        if libgcc.exists() and not libgcc_eh.exists():
            shutil.copyfile(libgcc, libgcc_eh)
            print(f"[+] libgcc_eh.a preparado en {libdir}")
    except OSError as exc:
        print(f"[!] No se pudo preparar libgcc_eh.a: {exc}")
    return True


def main() -> int:
    rustc = find_rustc()
    if not rustc:
        print("[X] No se encontró rustc. Instala Rust desde https://rustup.rs")
        return 1

    cmd = [rustc, "-O", "--edition", "2021", "--crate-type", "cdylib"]
    env = os.environ.copy()

    if os.name == "nt" and shutil.which("link") is None:
        gcc = find_gcc()
        if not gcc:
            print(
                "[X] No hay linker de MSVC ni gcc/MinGW.\n"
                "    Instala Visual Studio Build Tools (C++) o MinGW-w64."
            )
            return 1
        gcc_dir = str(Path(gcc).parent)
        env["PATH"] = gcc_dir + os.pathsep + env.get("PATH", "")
        if not _prepare_gnu(gcc, env):
            return 1
        cmd += ["--target", "x86_64-pc-windows-gnu"]
        print(f"[+] Usando MinGW: {gcc}")

    cmd += [
        "-C", "strip=symbols",
        "-C", "panic=abort",
        "-C", "lto=fat",
        "-C", "codegen-units=1",
        str(SOURCE),
        "-o", str(target_path()),
    ]
    print("[+] Compilando motor nativo…")
    result = _run(cmd, env=env)
    if result.stdout:
        print(result.stdout)
    if result.stderr:
        print(result.stderr)
    if result.returncode != 0:
        print(f"[X] rustc falló con código {result.returncode}")
        return result.returncode
    out = target_path()
    print(f"[OK] Motor nativo: {out} ({out.stat().st_size / 1024:.1f} KB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
