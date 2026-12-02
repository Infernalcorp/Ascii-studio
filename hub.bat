@echo off
setlocal
cd /d "%~dp0"
if exist ".venv\Scripts\python.exe" (
    set "PY=.venv\Scripts\python.exe"
) else (
    set "PY=python"
)
"%PY%" hub.py
if errorlevel 1 (
    echo.
    echo El Hub termino con un error. Revisa el mensaje anterior.
    pause
)
