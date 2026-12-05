@echo off
setlocal
cd /d "%~dp0"

if exist ".venv\Scripts\python.exe" (
    set "PY=.venv\Scripts\python.exe"
) else (
    set "PY=python"
)

echo Iniciando ASCII Video Studio...
"%PY%" main.py
if errorlevel 1 (
    echo.
    echo La aplicacion termino con un error. Revisa el mensaje anterior.
    pause
)
