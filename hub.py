#!/usr/bin/env python3
"""Studio Hub — lanzador y gestor de componentes de ASCII Video Studio."""
from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path
from typing import Any, Dict, Optional

from PyQt6.QtCore import QProcess, Qt, QThread, QUrl, pyqtSignal
from PyQt6.QtGui import QDesktopServices, QFont
from PyQt6.QtWidgets import (
    QApplication, QFrame, QHBoxLayout, QLabel, QLineEdit, QMainWindow,
    QMessageBox, QPlainTextEdit, QPushButton, QScrollArea, QStatusBar,
    QVBoxLayout, QWidget,
)

ROOT = Path(__file__).resolve().parent
CATALOG_PATH = ROOT / "catalog.json"
HUB_CONFIG = ROOT / "hub_config.json"


def _load_json(path: Path, default):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return default


def _save_json(path: Path, data) -> None:
    try:
        path.write_text(
            json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8"
        )
    except OSError:
        pass


def _find_rustc() -> Optional[str]:
    found = shutil.which("rustc")
    if found:
        return found
    candidate = Path.home() / ".cargo" / "bin" / "rustc.exe"
    return str(candidate) if candidate.exists() else None


class InstallWorker(QThread):
    """Descarga/extrae un paquete sin bloquear la interfaz."""

    progress = pyqtSignal(int)
    message = pyqtSignal(str)
    done = pyqtSignal(bool, str)

    def __init__(self, item: Dict[str, Any], root: Path, base_url: str):
        super().__init__()
        self.item = item
        self.root = root
        self.base_url = base_url

    def run(self) -> None:
        temp: Optional[Path] = None
        try:
            target = self.root / self.item.get("target", ".")
            url = self.item.get("url") or ""
            bundled = self.item.get("bundled") or ""
            if url:
                absolute = (
                    urllib.parse.urljoin(self.base_url, url)
                    if self.base_url
                    else url
                )
                if not absolute.startswith(("http://", "https://")):
                    raise ValueError("URL de paquete no válida.")
                self.message.emit(f"descargando {absolute}")
                request = urllib.request.Request(
                    absolute, headers={"User-Agent": "StudioHub/2.2"}
                )
                with urllib.request.urlopen(request, timeout=60) as response:
                    total = int(response.headers.get("Content-Length") or 0)
                    fd, name = tempfile.mkstemp(suffix=".download")
                    temp = Path(name)
                    read = 0
                    with os.fdopen(fd, "wb") as fh:
                        while True:
                            chunk = response.read(65536)
                            if not chunk:
                                break
                            fh.write(chunk)
                            read += len(chunk)
                            if total:
                                self.progress.emit(min(99, int(read * 100 / total)))
                archive = temp
            elif bundled:
                archive = self.root / bundled
                if not archive.exists():
                    raise FileNotFoundError(f"No se encontró {archive}")
            else:
                raise ValueError("El paquete no tiene URL ni archivo incluido.")

            target.mkdir(parents=True, exist_ok=True)
            if zipfile.is_zipfile(archive):
                self._extract(archive, target)
                result = f"instalado en {target}"
            else:
                dest = target / self.item.get(
                    "filename", Path(bundled or archive.name).name
                )
                if archive.resolve() != dest.resolve():
                    shutil.copy2(archive, dest)
                result = f"copiado a {dest}"
            self.progress.emit(100)
            self.done.emit(True, result)
        except Exception as exc:  # noqa: BLE001
            self.done.emit(False, str(exc))
        finally:
            if temp is not None and temp.exists():
                try:
                    temp.unlink()
                except OSError:
                    pass

    def _extract(self, archive: Path, target: Path) -> None:
        target_resolved = target.resolve()
        with zipfile.ZipFile(archive) as zf:
            for info in zf.infolist():
                if info.is_dir():
                    continue
                dest = (target / info.filename).resolve()
                if dest != target_resolved and target_resolved not in dest.parents:
                    raise ValueError(f"ruta no segura en el paquete: {info.filename}")
                dest.parent.mkdir(parents=True, exist_ok=True)
                with zf.open(info) as src, open(dest, "wb") as out:
                    shutil.copyfileobj(src, out)


class CatalogWorker(QThread):
    done = pyqtSignal(object, str, str)  # catálogo, base_url, error

    def __init__(self, url: str):
        super().__init__()
        self.url = url

    def run(self) -> None:
        try:
            request = urllib.request.Request(
                self.url, headers={"User-Agent": "StudioHub/2.2"}
            )
            with urllib.request.urlopen(request, timeout=20) as response:
                data = json.loads(response.read().decode("utf-8"))
            if not isinstance(data, dict):
                raise ValueError("El catálogo remoto no es un objeto JSON.")
            base = self.url.rsplit("/", 1)[0] + "/"
            self.done.emit(data, base, "")
        except Exception as exc:  # noqa: BLE001
            self.done.emit({}, "", str(exc))


def _banner_text() -> str:
    rows = ["STUDIO HUB", "launcher · componentes · actualizaciones"]
    width = max(len(row) for row in rows) + 2
    lines = ["╔" + "═" * width + "╗"]
    lines += ["║ " + row.ljust(width - 2) + " ║" for row in rows]
    lines.append("╚" + "═" * width + "╝")
    return "\n".join(lines)


class HubWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("STUDIO HUB")
        screen = QApplication.primaryScreen()
        avail = screen.availableGeometry() if screen else None
        if avail is not None and avail.width() > 0:
            width = min(1000, max(820, avail.width() - 40))
            height = min(760, max(600, avail.height() - 40))
        else:
            width, height = 980, 700
        self.resize(width, height)
        self.setMinimumSize(820, 600)

        self.catalog: Dict[str, Any] = _load_json(CATALOG_PATH, {})
        self.hub_config: Dict[str, Any] = _load_json(HUB_CONFIG, {})
        self.base_url = ""
        self._worker: Optional[InstallWorker] = None
        self._catalog_worker: Optional[CatalogWorker] = None
        self._proc: Optional[QProcess] = None
        self._busy = False
        self._action_buttons: list[QPushButton] = []

        self._apply_theme()
        self._build_ui()
        self._refresh_all()

    # ------------------------------------------------------------ Estilo
    def _apply_theme(self) -> None:
        from config import AppConfig
        from ui.theme import active, build_stylesheet, set_active
        from utils.settings import apply_payload, load_settings

        cfg = AppConfig()
        apply_payload(cfg, load_settings())
        theme = set_active(cfg.tema)
        scale = cfg.escala_fuente / 100.0
        extra = f"""
QFrame#card {{
    background: {theme.panel};
    border: 1px solid {theme.line};
}}
QLabel#hubBanner {{ color: {theme.accent}; }}
QLabel#hubSection {{
    color: {theme.accent}; font-weight: 700;
    border-bottom: 1px solid {theme.line}; padding: 8px 0 3px 0;
}}
QLabel#cardTitle {{ color: {theme.accent}; font-weight: 700; }}
QLabel#cardDesc  {{ color: {theme.dim}; }}
QLabel#cardStatus {{ color: {theme.dim}; }}
QLabel#installed {{ color: {theme.accent}; }}
QPlainTextEdit {{
    background: {theme.bg}; border: 1px solid {theme.line};
    color: {theme.dim};
}}
"""
        app = QApplication.instance()
        if app is not None:
            app.setStyleSheet(
                build_stylesheet(theme, scale) + extra
            )
        font = QFont("Consolas")
        font.setStyleHint(QFont.StyleHint.Monospace)
        font.setPointSize(10)
        if app is not None:
            app.setFont(font)

    # ---------------------------------------------------------------- UI
    def _build_ui(self) -> None:
        central = QWidget()
        self.setCentralWidget(central)
        root = QVBoxLayout(central)
        root.setContentsMargins(18, 14, 18, 12)
        root.setSpacing(8)

        banner = QLabel(_banner_text())
        banner.setObjectName("hubBanner")
        root.addWidget(banner)

        subtitle = QLabel("v2.2 · instala módulos sin salir de la app")
        subtitle.setObjectName("appSubtitle")
        root.addWidget(subtitle)

        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        inner = QWidget()
        self.content = QVBoxLayout(inner)
        self.content.setContentsMargins(0, 0, 8, 0)
        self.content.setSpacing(8)

        self.content.addWidget(self._section("APLICACIONES"))
        self.apps_box = QVBoxLayout()
        self.apps_box.setSpacing(6)
        self.content.addLayout(self.apps_box)

        self.content.addWidget(self._section("COMPONENTES DESCARGABLES"))
        self.packages_box = QVBoxLayout()
        self.packages_box.setSpacing(6)
        self.content.addLayout(self.packages_box)

        self.content.addWidget(self._section("CATÁLOGO"))
        row = QHBoxLayout()
        self.url_edit = QLineEdit(
            self.hub_config.get("catalog_url", "")
            or self.catalog.get("catalog_url", "")
        )
        self.url_edit.setPlaceholderText(
            "https://tu-servidor/catalog.json  (vacío = catálogo local)"
        )
        btn_save = QPushButton("[ GUARDAR ]")
        btn_save.clicked.connect(self._save_catalog_url)
        btn_refresh = QPushButton("[ ACTUALIZAR ]")
        btn_refresh.setObjectName("primary")
        btn_refresh.clicked.connect(self._refresh_catalog)
        row.addWidget(self.url_edit, 1)
        row.addWidget(btn_save)
        row.addWidget(btn_refresh)
        self.content.addLayout(row)
        self._action_buttons += [btn_save, btn_refresh]

        self.log = QPlainTextEdit()
        self.log.setReadOnly(True)
        self.log.setMaximumBlockCount(400)
        self.log.setFixedHeight(104)
        self.log.setPlaceholderText("> registro de instalación…")
        self.content.addWidget(self.log)

        self.content.addStretch()
        scroll.setWidget(inner)
        root.addWidget(scroll, 1)

        footer = QHBoxLayout()
        btn_open = QPushButton("[ ABRIR ASCII STUDIO ]")
        btn_open.setObjectName("primary")
        btn_open.clicked.connect(self._open_ascii)
        btn_folder = QPushButton("[ CARPETA DEL PROYECTO ]")
        btn_folder.clicked.connect(
            lambda: QDesktopServices.openUrl(QUrl.fromLocalFile(str(ROOT)))
        )
        btn_output = QPushButton("[ CARPETA DE SALIDA ]")
        btn_output.clicked.connect(self._open_output)
        footer.addWidget(btn_open)
        footer.addStretch()
        footer.addWidget(btn_output)
        footer.addWidget(btn_folder)
        root.addLayout(footer)

        self.setStatusBar(QStatusBar())
        self._status("listo · elige un componente para instalar")

    @staticmethod
    def _section(text: str) -> QLabel:
        label = QLabel(text)
        label.setObjectName("hubSection")
        return label

    def _status(self, msg: str) -> None:
        self.statusBar().showMessage(f"> {msg}")

    def _log(self, msg: str) -> None:
        self.log.appendPlainText(f"> {msg}")
        self._status(msg)

    def _clear_layout(self, layout: QVBoxLayout) -> None:
        while layout.count():
            item = layout.takeAt(0)
            widget = item.widget()
            if widget is not None:
                widget.deleteLater()

    # -------------------------------------------------------- Catálogo
    def _refresh_all(self) -> None:
        self._action_buttons = []
        self._rebuild_apps()
        self._rebuild_packages()

    def _save_catalog_url(self) -> None:
        self.hub_config["catalog_url"] = self.url_edit.text().strip()
        _save_json(HUB_CONFIG, self.hub_config)
        self._log("URL del catálogo guardada")

    def _refresh_catalog(self) -> None:
        url = self.url_edit.text().strip()
        if not url:
            self.catalog = _load_json(CATALOG_PATH, {})
            self.base_url = ""
            self._refresh_all()
            self._log("catálogo local recargado")
            return
        if self._catalog_worker and self._catalog_worker.isRunning():
            return
        self._log(f"descargando catálogo · {url}")
        worker = CatalogWorker(url)
        worker.done.connect(self._on_catalog_loaded)
        self._catalog_worker = worker
        worker.start()

    def _on_catalog_loaded(self, data: object, base: str, error: str) -> None:
        if error:
            self._log(f"error de catálogo · {error}")
            return
        self.catalog = data  # type: ignore[assignment]
        self.base_url = base
        self._refresh_all()
        apps = len(self.catalog.get("apps", []))
        pkgs = len(self.catalog.get("packages", []))
        self._log(f"catálogo remoto cargado · {apps} apps · {pkgs} paquetes")

    # ------------------------------------------------------------- Rutas
    def _target_dir(self, item: Dict[str, Any]) -> Path:
        target = item.get("target")
        return ROOT / target if target else ROOT

    def _check_path(self, item: Dict[str, Any]) -> Path:
        return self._target_dir(item) / item.get("check", "main.py")

    def _source_available(self, item: Dict[str, Any]) -> bool:
        if item.get("url"):
            return True
        bundled = item.get("bundled")
        return bool(bundled and (ROOT / bundled).exists())

    def _new_card(self, title: str, description: str, status: str,
                  installed: bool, buttons: list[QPushButton]) -> QFrame:
        card = QFrame()
        card.setObjectName("card")
        row = QHBoxLayout(card)
        row.setContentsMargins(12, 10, 12, 10)
        row.setSpacing(12)

        left = QVBoxLayout()
        left.setSpacing(3)
        title_lbl = QLabel(title)
        title_lbl.setObjectName("cardTitle")
        desc_lbl = QLabel(description)
        desc_lbl.setObjectName("cardDesc")
        desc_lbl.setWordWrap(True)
        status_lbl = QLabel(status)
        status_lbl.setObjectName("installed" if installed else "cardStatus")
        left.addWidget(title_lbl)
        left.addWidget(desc_lbl)
        left.addWidget(status_lbl)
        row.addLayout(left, 1)

        actions = QVBoxLayout()
        actions.setSpacing(5)
        for btn in buttons:
            btn.setMinimumWidth(122)
            if self._busy:
                btn.setEnabled(False)
            self._action_buttons.append(btn)
            actions.addWidget(btn)
        row.addLayout(actions)
        return card

    # ----------------------------------------------------- Aplicaciones
    def _rebuild_apps(self) -> None:
        self._clear_layout(self.apps_box)
        apps = self.catalog.get("apps", [])
        if not apps:
            self.apps_box.addWidget(QLabel("No hay aplicaciones en el catálogo."))
            return
        for app in apps:
            check = self._check_path(app)
            installed = check.exists()
            buttons = []
            if installed:
                btn = QPushButton("[ ABRIR ]")
                btn.setObjectName("primary")
                btn.clicked.connect(
                    lambda _=False, a=app: self._launch_app(a)
                )
                buttons.append(btn)
            elif self._source_available(app):
                btn = QPushButton("[ INSTALAR ]")
                btn.clicked.connect(lambda _=False, a=app: self._install(a))
                buttons.append(btn)
            status = (
                f"instalada · v{app.get('version', '?')}"
                if installed
                else "no instalada"
            )
            self.apps_box.addWidget(
                self._new_card(
                    app.get("name", app.get("id", "App")),
                    app.get("description", ""),
                    status, installed, buttons,
                )
            )

    def _launch_app(self, app: Dict[str, Any]) -> None:
        target = self._target_dir(app)
        entry = target / app.get("entry", "main.py")
        if not entry.exists():
            self._log(f"no se encontró el ejecutable: {entry}")
            return
        cwd = entry.parent if app.get("target") else ROOT
        QProcess.startDetached(
            sys.executable, [str(entry)], str(cwd)
        )
        self._log(f"abriendo {app.get('name', entry.name)}")

    def _open_ascii(self) -> None:
        entry = ROOT / "main.py"
        QProcess.startDetached(sys.executable, [str(entry)], str(ROOT))
        self._log("abriendo ASCII Video Studio")

    def _open_output(self) -> None:
        output = ROOT / "output"
        output.mkdir(parents=True, exist_ok=True)
        QDesktopServices.openUrl(QUrl.fromLocalFile(str(output)))

    # -------------------------------------------------------- Paquetes
    def _rebuild_packages(self) -> None:
        self._clear_layout(self.packages_box)
        packages = self.catalog.get("packages", [])
        if not packages:
            self.packages_box.addWidget(QLabel("No hay componentes en el catálogo."))
            return
        for pkg in packages:
            check = self._check_path(pkg)
            installed = check.exists()
            kind = pkg.get("kind", "generic")
            buttons = []

            if kind == "engine":
                status = (
                    f"instalado · {check.stat().st_size / 1024:.0f} KB · motor nativo"
                    if installed else "no instalado · se usa el respaldo NumPy"
                )
                build = pkg.get("build")
                if build and _find_rustc():
                    btn = QPushButton("[ RECOMPILAR ]" if installed else "[ COMPILAR ]")
                    btn.clicked.connect(
                        lambda _=False, s=build: self._compile_engine(s)
                    )
                    buttons.append(btn)
                if not installed and self._source_available(pkg):
                    btn = QPushButton("[ INSTALAR ]")
                    btn.setObjectName("primary")
                    btn.clicked.connect(lambda _=False, p=pkg: self._install(p))
                    buttons.append(btn)
                if not installed and not buttons:
                    status = "no disponible · instala Rust o usa el DLL incluido"
            else:
                status = (
                    f"instalado · v{pkg.get('version', '?')}"
                    if installed
                    else f"no instalado · v{pkg.get('version', '?')}"
                )
                if self._source_available(pkg):
                    btn = QPushButton("[ REINSTALAR ]" if installed else "[ INSTALAR ]")
                    if not installed:
                        btn.setObjectName("primary")
                    btn.clicked.connect(lambda _=False, p=pkg: self._install(p))
                    buttons.append(btn)
                else:
                    status += " · sin origen de descarga"

            self.packages_box.addWidget(
                self._new_card(
                    pkg.get("name", pkg.get("id", "Componente")),
                    pkg.get("description", ""),
                    status, installed, buttons,
                )
            )

    def _install(self, item: Dict[str, Any]) -> None:
        if self._worker and self._worker.isRunning():
            self._log("ya hay una instalación en curso")
            return
        if not self._source_available(item):
            self._log("este componente no tiene URL ni archivo incluido")
            return
        worker = InstallWorker(item, ROOT, self.base_url)
        worker.message.connect(self._log)
        worker.done.connect(self._on_install_done)
        self._worker = worker
        self._set_busy(True)
        self._log(f"instalando {item.get('name', item.get('id', 'componente'))}…")
        worker.start()

    def _on_install_done(self, ok: bool, message: str) -> None:
        self._set_busy(False)
        if ok:
            self._log(f"instalación completada · {message}")
            self._log("reinicia ASCII Video Studio para cargar los cambios")
        else:
            self._log(f"error de instalación · {message}")
        self._refresh_all()

    def _compile_engine(self, script: str) -> None:
        if self._proc and self._proc.state() != QProcess.ProcessState.NotRunning:
            self._log("ya hay una compilación en curso")
            return
        path = ROOT / script
        if not path.exists():
            self._log(f"no se encontró {path}")
            return
        self._set_busy(True)
        self._log(f"compilando motor Rust · {script}")
        proc = QProcess(self)
        proc.setWorkingDirectory(str(ROOT))
        proc.setProcessChannelMode(QProcess.ProcessChannelMode.MergedChannels)
        proc.readyReadStandardOutput.connect(
            lambda: self._log(
                bytes(proc.readAllStandardOutput()).decode("utf-8", "replace").rstrip()
            )
        )
        proc.finished.connect(self._on_compile_done)
        proc.start(sys.executable, [str(path)])
        self._proc = proc

    def _on_compile_done(self, code: int, _status) -> None:
        self._set_busy(False)
        self._log(f"compilación finalizada · código {code}")
        self._refresh_all()

    def _set_busy(self, busy: bool) -> None:
        self._busy = busy
        for btn in self._action_buttons:
            btn.setEnabled(not busy)

    # ---------------------------------------------------------- Cierre
    def closeEvent(self, event) -> None:  # noqa: N802
        if self._worker and self._worker.isRunning():
            QMessageBox.warning(
                self, "Instalación en curso",
                "Espera a que termine la instalación antes de cerrar.",
            )
            event.ignore()
            return
        if self._proc and self._proc.state() != QProcess.ProcessState.NotRunning:
            self._proc.kill()
            self._proc.waitForFinished(2000)
        super().closeEvent(event)


def main() -> int:
    from PyQt6.QtCore import Qt

    QApplication.setHighDpiScaleFactorRoundingPolicy(
        Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
    )
    app = QApplication(sys.argv)
    app.setApplicationName("Studio Hub")
    app.setOrganizationName("ASCII Studio")
    app.setStyle("Fusion")
    window = HubWindow()
    window.show()
    return app.exec()


if __name__ == "__main__":
    sys.exit(main())
