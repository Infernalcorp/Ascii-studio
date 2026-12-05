@echo off
setlocal
set "ROOT=%~dp0"
if exist "%ROOT%..\.venv\Scripts\python.exe" (
    "%ROOT%..\.venv\Scripts\python.exe" "%ROOT%build_engine.py"
) else (
    python "%ROOT%build_engine.py"
)
if errorlevel 1 (
    echo [X] No se pudo compilar el motor Rust.
    pause
    exit /b 1
)
pause
