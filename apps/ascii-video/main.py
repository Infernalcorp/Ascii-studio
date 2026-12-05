#!/usr/bin/env python3
"""ASCII Video Studio — Launcher con verificación de dependencias."""
import sys
import traceback


def _show_error(title: str, message: str) -> None:
    try:
        from PyQt6.QtWidgets import QApplication, QMessageBox
        app = QApplication.instance() or QApplication(sys.argv)
        QMessageBox.critical(None, title, message)
    except Exception:
        print(f"{title}\n{message}", file=sys.stderr)


def _check_dependencies() -> list[str]:
    missing = []
    for module, package in [
        ("cv2", "opencv-python"),
        ("numpy", "numpy"),
        ("PyQt6", "PyQt6"),
        ("PIL", "Pillow"),
    ]:
        try:
            __import__(module)
        except ImportError:
            missing.append(package)
    return missing


def main() -> int:
    missing = _check_dependencies()
    if missing:
        msg = (
            "Faltan dependencias obligatorias:\n\n  • "
            + "\n  • ".join(missing)
            + "\n\nInstálalas ejecutando:\n\n    pip install -r requirements.txt"
        )
        _show_error("Dependencias faltantes", msg)
        return 1

    try:
        from PyQt6.QtWidgets import QApplication
        from PyQt6.QtCore import Qt
        from PyQt6.QtGui import QFont
        from config import AppConfig
        from ui.main_window import MainWindow
        from ui.theme import build_stylesheet, set_active
        from utils.settings import apply_payload, load_settings

        QApplication.setHighDpiScaleFactorRoundingPolicy(
            Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
        )
        app = QApplication(sys.argv)
        app.setApplicationName("ASCII Video Studio")
        app.setOrganizationName("ASCII Studio")
        app.setStyle("Fusion")

        # Aplicar tema y escala guardados antes de crear la ventana (sin parpadeo)
        saved = AppConfig()
        apply_payload(saved, load_settings())
        theme = set_active(saved.tema)
        app.setStyleSheet(
            build_stylesheet(theme, saved.escala_fuente / 100.0)
        )

        font = QFont("Consolas")
        font.setStyleHint(QFont.StyleHint.Monospace)
        font.setPointSize(10)
        app.setFont(font)

        window = MainWindow()
        window.show()
        if window.isMaximized():
            # Algunos lanzadores heredan el estado maximizado; el diseño
            # está pensado para 1280x820 y el panel izquierdo se recorta.
            window.showNormal()

        # Apertura opcional: python main.py mi_video.mp4
        if len(sys.argv) > 1:
            from pathlib import Path
            candidate = Path(sys.argv[1])
            if candidate.exists():
                from PyQt6.QtCore import QTimer

                def _open_and_play() -> None:
                    window.load_video(str(candidate))
                    window._toggle_play()

                QTimer.singleShot(0, _open_and_play)
        else:
            from PyQt6.QtCore import QTimer
            QTimer.singleShot(0, window.maybe_autoload)

        return app.exec()

    except Exception as exc:
        traceback.print_exc()
        _show_error("Error al iniciar", f"{exc}\n\n{traceback.format_exc()}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
