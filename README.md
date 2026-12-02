# ASCII VIDEO STUDIO — Terminal Edition (v2.2)

Convierte cualquier video en **arte ASCII animado** con una interfaz de terminal
minimalista. Reproduce el resultado dentro de la app, en **bucle continuo**, y
exporta a MP4 sin bloquear la ventana.

A partir de v2.2 el tema por defecto es **monocromo (blanco sobre negro)** —el
verde fósforo sigue disponible como tema opcional—, hay **presets de
caracteres**, opciones de **accesibilidad**, un **núcleo Rust ~10× más rápido** y
un **Studio Hub** para instalar componentes.

![Python](https://img.shields.io/badge/python-3.10%2B-blue)
![PyQt6](https://img.shields.io/badge/PyQt6-6.6%2B-green)
![Rust](https://img.shields.io/badge/n%C3%BAcleo-Rust%20opcional-orange)

---

## ✨ Novedades v2.2

| Área | Novedad |
| --- | --- |
| **Bucle** | El video se repite indefinidamente hasta que pulses PAUSA (`Ctrl+P`) o `Esc`. Se puede desactivar. |
| **Temas** | Monocromo (por defecto), ámbar, verde fósforo, azul, alto contraste y claro. |
| **Presets ASCII** | Clásico, bloques, sombras, minimal, detallado, símbolos y estrellas; también presets de usuario descargables. |
| **Accesibilidad** | Tamaño de letra 80–160 %, alto contraste, reducir movimiento, navegación por teclado y tooltips. |
| **Preferencias** | Se guardan en `config.json` y se restauran al abrir. |
| **Rust** | Motor nativo opcional (ctypes + cdylib). Si falta el DLL, la app usa NumPy automáticamente. |
| **Studio Hub** | Lanzador con catálogo de apps/componentes, instalación de presets y recompilación del núcleo. |
| **Distribución** | Instalador portable (`instalar.bat`) y ZIP descargable generado con `empaquetar.py`. |

---

## 🚀 Instalación

### Opción A — ZIP portable (recomendado para otra PC)

1. Descarga/descomprime `ASCIIVideoStudio-2.2-portable.zip`.
2. Necesitas **Python 3.10+** instalado (marca *Add Python to PATH*).
3. Doble clic en **`instalar.bat`**.
   - Crea `.venv`, instala dependencias y genera los accesos directos
     **Studio Hub** y **ASCII Video Studio**.
4. Abre **Studio Hub** o **ASCII Video Studio** desde el escritorio.

### Opción B — Manual

```bash
python -m venv .venv
# Windows
.venv\Scripts\activate
# macOS/Linux
source .venv/bin/activate

pip install -r requirements.txt
python main.py
```

Lanzadores incluidos:

| Archivo | Qué abre |
| --- | --- |
| `iniciar.bat` / `ascii_studio.bat` | App directamente |
| `hub.bat` | Studio Hub (componentes/descargas) |
| `instalar.bat` | Instalador portable |
| `crear_paquete.bat` | Genera el ZIP de distribución en `dist/` |

> `rembg`/`snipbg` siguen siendo **opcionales**: dependen de `onnxruntime`, que
> aún no publica wheels para Python 3.13+/3.15. Sin ellos funciona «Sin
> segmentación» y «Chroma key».

---

## 🎮 Uso

1. Arrastra un video o una imagen a la zona `[+] ARRASTRA TU VIDEO O IMAGEN AQUI` (o `Ctrl+O`).
   - Videos admitidos: MP4, MOV, AVI, MKV, WEBM y GIF.
   - Imágenes admitidas: PNG, JPG/JPEG, BMP, TIFF y WEBP.
2. Elige **conjunto de caracteres**, **ancho**, **modo de color** y **paleta**.
3. Pulsa **▶ PLAY**: se reproduce en bucle hasta que pauses.
4. Cambia la **vista** a «Máscara de silueta» para afinar la segmentación.
5. Elige la **salida** con `SALIDA` y pulsa **▶ EXPORTAR**.

### ⌨️ Atajos

| Atajo | Acción |
| --- | --- |
| `Ctrl+O` | Abrir video de entrada |
| `Ctrl+S` | Elegir archivo de salida |
| `Ctrl+E` | Exportar video |
| `Ctrl+P` | Reproducir / pausar |
| `Ctrl+L` | Activar/desactivar bucle |
| `F11` | Pantalla completa |
| `Ctrl++` / `Ctrl+-` | Tamaño de letra |
| `Esc` | Salir de pantalla completa, detener exportación o pausar |

---

## 🎨 Temas

| Tema | Descripción |
| --- | --- |
| **Monocromo** | Blanco sobre negro (por defecto, sin verde). |
| **Ámbar** | Fósforo ámbar clásico. |
| **Verde fósforo** | El verde `#00ff66` de v2.1. |
| **Azul** | Terminal azul. |
| **Alto contraste** | Bordes blancos, texto blanco y acentos amarillos. |
| **Claro** | Negro sobre blanco, para ambientes luminosos. |

El tema se cambia en **06 · PREFERENCIAS** y se guarda automáticamente.

---

## 🔤 Presets de caracteres

| Preset | Caracteres |
| --- | --- |
| Clásico | ` .:-=+*#%@` |
| Bloques | ` ░▒▓█` |
| Sombras | ` ▁▂▃▄▅▆▇█` |
| Minimal | ` .·:*#` |
| Detallado | 68 niveles |
| Símbolos | ` ·∙•◦○◔◑◕●` |
| Estrellas | ` .·+*✦✧★` |

- El campo de texto sigue siendo editable: al modificarlo, el preset pasa a
  **Personalizado**.
- Los presets de usuario son archivos `.txt` en `presets/charsets/`; el Hub
  instala un pack con 6 adicionales.
- Los símbolos Unicode se dibujan con una fuente de respaldo (Segoe UI Symbol)
  si Consolas no los contiene.

---

## ♿ Accesibilidad y calidad de vida

- **Escala de letra** 80–160 % (`Ctrl++` / `Ctrl+-`).
- **Alto contraste** y **tema claro**.
- **Reducir movimiento**: desactiva el spinner animado.
- **Navegación por teclado** y nombres accesibles en los controles.
- **Tooltips** descriptivos.
- **Persistencia**: tema, escala, bucle, preset, ancho, colores, segmentación,
  ruta de salida y último video (opcional).
- **Pantalla completa** (`F11`) para previsualizar sin distracciones.

---

## ⚡ Núcleo Rust

El render final (glifos → imagen RGB) puede ejecutarse en Rust:

```
rust/ascii_engine.rs     # ABI C: render_ascii(...)
rust/build_engine.py     # compila a core/ascii_engine.dll
core/engine.py           # carga con ctypes
core/renderer.py         # usa Rust si existe; si no, NumPy
```

Compilar:

```bash
python rust/build_engine.py
# o doble clic en rust\build_engine.bat
# o botón "RECOMPILAR" en Studio Hub
```

Requisitos: Rust instalado (`https://rustup.rs`). En Windows sin Visual Studio,
el script detecta **MinGW-w64** (`gcc`) y usa el target
`x86_64-pc-windows-gnu`; también prepara `libgcc_eh.a` si hace falta.

### Rendimiento medido (748×418, 24 fps)

| Ancho | NumPy | Rust | Mejora |
| --- | --- | --- | --- |
| 100 cols | 13.62 ms | **1.22 ms** | **11.2×** |
| 159 cols | 44.82 ms | **4.38 ms** | **10.2×** |
| 200 cols | 73.31 ms | **6.31 ms** | **11.6×** |

Salida idéntica píxel a píxel (diferencia máxima 0). El DLL pesa ~238 KB y solo
depende de DLLs del sistema. La exportación de 125 frames (748×418) baja de
~3.5 s en v2.1 a **~0.7 s** con el motor Rust.

El mapeo de densidad conserva el comportamiento de v2.1 (zonas oscuras =
caracteres densos, silueta sólida). La casilla **Invertir densidad** usa la
luminancia normal (zonas claras densas).

---

## 🧩 Studio Hub y catálogo

`hub.py` es un lanzador que lee `catalog.json` (local o remoto) y permite:

- Abrir **ASCII Video Studio**.
- Instalar **presets extra** (ZIP incluido o URL remota).
- Recompilar el **núcleo Rust**.
- Añadir futuras apps/componentes editando el catálogo.

Formato mínimo:

```json
{
  "apps": [
    {
      "id": "mi_app",
      "name": "Mi próxima app",
      "version": "1.0",
      "description": "…",
      "target": "apps/mi_app",
      "check": "main.py",
      "entry": "main.py",
      "url": "https://ejemplo.com/mi_app.zip",
      "bundled": ""
    }
  ],
  "packages": [
    {
      "id": "presets_extra",
      "name": "Presets extra",
      "version": "1.0",
      "target": "presets/charsets",
      "check": "retro.txt",
      "url": "",
      "bundled": "presets/packs/pack_presets_extra.zip"
    }
  ]
}
```

- `url` tiene prioridad; si está vacío se usa `bundled` (archivo local).
- Las URLs relativas se resuelven contra la URL del catálogo remoto.
- La extracción de ZIP bloquea rutas fuera del destino (*zip-slip*).
- El campo de URL del Hub se guarda en `hub_config.json`.

Para publicar un catálogo remoto, sube `catalog.json` y los ZIP a cualquier
servidor estático y pega la URL en el Hub.

---

## 📦 Distribución

```bash
python empaquetar.py
```

Genera `dist/ASCIIVideoStudio-2.2-portable.zip` sin `.venv`, sin `output/`,
sin configuraciones personales y sin presets instalados. Incluye el DLL de Rust,
el pack de presets y todos los lanzadores.

> El instalador es un **bootstrap portable**: requiere Python en la máquina y
> crea el entorno. No se genera un `.exe` único porque PyInstaller aún no
> soporta Python 3.15; el ZIP + `instalar.bat` funciona sin permisos de
> administrador.

---

## 📁 Estructura

```
Nueva carpeta/
├── main.py                  # Launcher de la app
├── hub.py                   # Studio Hub (catálogo/componentes)
├── setup.py                 # Instalador portable
├── instalar.bat             # Doble clic: instala y abre el Hub
├── iniciar.bat              # Abre la app directamente
├── ascii_studio.bat         # Ídem (nombre explícito)
├── hub.bat                  # Abre el Hub
├── empaquetar.py            # Genera el ZIP portable
├── crear_paquete.bat
├── catalog.json             # Catálogo local
├── config.py                # AppConfig
├── config.json              # Preferencias guardadas (se crea al usar)
├── requirements.txt
├── README.md
├── LEEME_PRIMERO.txt
├── ui/
│   ├── theme.py             # Temas + QSS dinámico
│   ├── styles.py            # Compatibilidad
│   ├── widgets.py           # DropArea, PreviewPanel, ColorButton…
│   └── main_window.py       # Ventana principal v2.2
├── core/
│   ├── ascii_converter.py
│   ├── colorizer.py
│   ├── renderer.py          # Rust o fallback NumPy
│   ├── engine.py            # Carga del DLL (ctypes)
│   ├── segmentation.py
│   ├── video_reader.py
│   ├── worker.py
│   └── ascii_engine.dll     # Motor nativo compilado
├── rust/
│   ├── ascii_engine.rs
│   ├── build_engine.py
│   └── build_engine.bat
├── presets/
│   ├── charsets/            # Presets de usuario (.txt)
│   └── packs/               # ZIP descargables
├── utils/
│   ├── helpers.py
│   ├── presets.py
│   └── settings.py
├── output/
└── dist/                    # ZIP generado
```

---

## ⚙️ Preferencias (`config.json`)

| Campo | Descripción |
| --- | --- |
| `tema` | `mono` \| `ambar` \| `verde` \| `azul` \| `contraste` \| `claro` |
| `escala_fuente` | 80–160 (%) |
| `bucle` | Reproducción continua (por defecto `true`) |
| `reducir_movimiento` | Sin spinner animado |
| `preset_caracteres` | Clave del preset activo |
| `caracteres` | Mapa ASCII activo |
| `invertir_mapa` | Invierte densidad |
| `ancho_ascii` | Columnas (30–300) |
| `modo_color` | `bw` \| `bw_inv` \| `color_original` \| `color_paleta` |
| `paleta_preset` | Paleta temática |
| `color_fondo` | RGB del fondo |
| `metodo_segmentacion` | `ninguno` \| `rembg` \| `chroma` |
| `ruta_salida` | MP4 de salida |
| `abrir_ultimo` | Cargar el último video al iniciar |
| `ultimo_video` | Ruta recordada |

---

## 🛠️ Solución de problemas

- **“Faltan dependencias”** → ejecuta `instalar.bat` o
  `.venv\Scripts\python.exe -m pip install -r requirements.txt`.
- **El motor Rust no carga** → comprueba `core/ascii_engine.dll`; la app
  funciona igual con NumPy. En la barra inferior se muestra el motor activo.
- **No compila Rust en Windows** → instala Rust y MinGW-w64 (w64devkit) o Visual
  Studio Build Tools con C++. El Hub muestra la salida del compilador.
- **`pip` falla con `onnxruntime`** → es la parte opcional de IA.
- **Playback por debajo de los fps** → baja el ancho o usa un video menor; el
  reproductor salta frames para mantener el tiempo real.
- **La app no arranca desde un acceso directo** → revisa que `.venv` exista;
  vuelve a ejecutar `instalar.bat`.

---

## 🔮 Próximas mejoras

- Editor visual de presets con vista previa.
- ROI dibujable para limitar la silueta.
- Exportar GIF/PNG además de MP4.
- Catálogo remoto firmado y actualizaciones de la propia app.
- Empaquetado `.exe` cuando PyInstaller soporte Python 3.15.
