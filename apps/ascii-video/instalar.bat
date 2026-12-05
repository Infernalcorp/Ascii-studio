@echo off
setlocal
cd /d "%~dp0"

set "PY="
where py >nul 2>nul && set "PY=py -3"
if not defined PY (
    where python >nul 2>nul && set "PY=python"
)
if not defined PY (
    echo.
    echo [X] Python no esta instalado o no esta en el PATH.
    echo     Descargalo desde https://www.python.org/downloads/
    echo     Marca "Add Python to PATH" durante la instalacion.
    echo.
    start "" "https://www.python.org/downloads/"
    pause
    exit /b 1
)

echo Instalando ASCII Video Studio...
%PY% setup.py %*
if errorlevel 1 (
    echo.
    echo La instalacion termino con errores. Revisa el mensaje anterior.
    pause
)
