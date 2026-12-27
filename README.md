# ASCII Studio

[![CI](https://github.com/Infernalcorp/Ascii-studio/actions/workflows/ci.yml/badge.svg)](https://github.com/Infernalcorp/Ascii-studio/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Infernalcorp/Ascii-studio?label=release&color=ff5a5a)](https://github.com/Infernalcorp/Ascii-studio/releases/latest)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%C2%B7%20WebAssembly-lightgrey.svg)](#desarrollo)

**Editor de arte ASCII para imagen, vídeo y animación.** Motor calibrado,
edición por capas, timeline multi-pista y exportación a PNG, SVG, HTML, ANSI,
GIF y WebM, sin ffmpeg ni dependencias de Python.

Escrito íntegramente en **Rust**: motor de conversión, modelo de celdas, capas,
historial y exportadores; interfaz **Leptos** (CSR → WebAssembly) dibujada sobre
Canvas2D y empaquetada para escritorio con **Tauri 2**.

![Editor de ASCII Studio](docs/editor.png)

## Vídeo de muestra

[![Vídeo de muestra convertido a ASCII en ASCII Studio](docs/demo-poster.png)](https://cdn.jsdelivr.net/gh/Infernalcorp/Ascii-studio@main/docs/demo.mp4)

▶ **[Reproducir el vídeo de muestra (MP4, 51 s)](https://cdn.jsdelivr.net/gh/Infernalcorp/Ascii-studio@main/docs/demo.mp4)** · también en el repositorio: [`docs/demo.mp4`](docs/demo.mp4)

Vídeo de muestra incluido en el repositorio (`docs/demo.mp4`). El póster superior
muestra ese mismo vídeo convertido a ASCII dentro del editor; puedes abrirlo en
ASCII Studio con **Archivo → Abrir vídeo…** y verlo en el timeline.

## Capturas

| Bienvenida | Importar imagen |
| --- | --- |
| ![Bienvenida](docs/welcome.png) | ![Importar y ajustar](docs/import.png) |

| Editor y capas | Timeline de vídeo |
| --- | --- |
| ![Editor](docs/editor.png) | ![Timeline multi-pista](docs/video-timeline.png) |

| Inspector de clip | Animación |
| --- | --- |
| ![Inspector de clip](docs/clip-inspector.png) | ![Animación](docs/animation.png) |

| Exportar HTML | Atajos de teclado |
| --- | --- |
| ![Código HTML exportado](docs/html-export.png) | ![Atajos de teclado](docs/shortcuts.png) |

## Qué incluye

### Imagen

- **Motor calibrado**: cada glifo se rasteriza con la fuente real, se mide su
  tinta y se ordena por cobertura. Modos *shape match* (correlación
  normalizada), tonos, bloques 2×2, braille 2×4 y bordes Sobel; dithering
  Floyd–Steinberg y Bayer; brillo, contraste, saturación y gamma.
- **Rampas**: `Clásica`, `01 / =`, `Numérica`, `Bloques`, `Braille`, `Minimal` y
  rampa personalizada con vista previa en vivo.
- **Color**: original, monocromo, siete paletas (Infernal, fósforo, ámbar, CGA,
  C64, hielo, papel), duotono y fósforo verde.
- **Selección inteligente**: rectangular, lazo, varita mágica por color,
  selección de objeto, suavizado, modos reemplazar/añadir/restar/intersecar,
  quitar fondo y seleccionar fondo.
- **Capas**: orden, visibilidad, bloqueo, opacidad, siete modos de mezcla,
  duplicar, fusionar, aplanar y miniaturas en vivo.
- **Herramientas**: mover, lápiz de caracteres, borrador, relleno, degradado,
  texto multilínea, siete formas (línea, rectángulo, elipse, triángulo, rombo,
  estrella, flecha con clic derecho), cuentagotas, mano y zoom.
- **Exportación**: PNG 1×–6×, TXT, HTML coloreado (con código listo para
  incrustar), SVG, ANSI y proyecto `.ascs.json`.

### Vídeo · Video Lab

- **Apertura local** de MP4/WebM/MOV/MKV/OGV decodificando con `<video>` +
  canvas, sin ffmpeg. Captura por *seek* con progreso y **cancelación**.
- **Timeline multi-pista** estilo CapCut: clips, playhead, mover, cortar con
  `S`, borrar con `Supr`, recortar extremos, imán, zoom y seek en la regla.
- **Transformaciones con keyframes** por clip: posición, escala X/Y no
  uniforme, rotación, shear y alfa, con interpolación y marcadores en el clip.
- **Máscaras y fondos** por clip (elipse/rectángulo con centro, tamaño y
  suavizado; fondo de color).
- **Efectos dinámicos**: GrowIn, Pulse y Dissolve con duración, intensidad y
  semilla.
- **Capas de texto y sólido** sobre el vídeo, con inspector propio.
- **Exportación**: GIF animado por lotes (sin bloquear la interfaz) y **WebM
  directo** con WebCodecs + empaquetado EBML propio, además del fotograma actual
  a PNG/TXT/HTML/SVG/ANSI.

| Timeline de vídeo | Inspector de clip |
| --- | --- |
| ![Timeline](docs/video-timeline.png) | ![Inspector](docs/clip-inspector.png) |

### Animación

- Proyectos propios con **objetos**, keyframes de posición, giro y opacidad, y
  **glifos animados** que rotan y se mezclan fotograma a fotograma.
- Modos *mezclar, girar, ola, lluvia y parpadeo*; ocho assets integrados
  (spinner, lluvia, chispas, fuego, olas, marco, estrella, cursor).
- **Onion skin**, timeline de keyframes arrastrables, reproducción en tiempo
  real, undo/redo propio y exportación **GIF** y **WebM**.
- Botón **Demo** con una escena lista para ver el efecto al instante.

### Escritorio y calidad

- App de escritorio **Tauri 2** con guardado nativo, cierre seguro si hay
  cambios sin guardar y diálogo de confirmación.
- **Proyectos validados** al abrir (tamaño, dimensiones, capas, animación) para
  rechazar archivos corruptos o maliciosos sin tocar el documento actual.
- **Accesibilidad**: menús y modales con roles ARIA, navegación completa por
  teclado, foco gestionado, contraste reforzado y respeto a
  `prefers-reduced-motion`.
- Caja de herramientas **flotante y reordenable** por drag & drop, con densidad
  compacta/expandida y posición recordada.

## Inicio rápido

1. Instala o actualiza desde el launcher **Infernal Studio** (catálogo oficial).
2. O descarga la última release desde
   [GitHub Releases](https://github.com/Infernalcorp/Ascii-studio/releases/latest):
   instalador `.exe` o ZIP portable.
3. El ZIP contiene `ascii-studio.exe` en la raíz.

## Cómo se usa

- **Imagen**: *Archivo → Abrir imagen…* (o arrastra el archivo a la mesa).
  Ajusta columnas, rampa, modo, dithering y color en la vista previa; pulsa
  **Nuevo documento** o **Colocar como capa**.
- **Vídeo**: *Archivo → Abrir vídeo…*; el análisis muestra progreso y puede
  cancelarse desde la barra de estado. Edita en el timeline, abre el inspector
  **Clip / Máscara / Efecto / Contenido / Reproducción** y exporta GIF o WebM.
- **Animación**: menú *Animación → Nuevo proyecto* o *Cargar demo*; añade
  objetos desde la imagen o los assets, mueve keyframes y exporta GIF/WebM.

### Atajos

`V` mover · `B` lápiz · `E` borrador · `G` relleno · `R` degradado · `T` texto ·
`U` formas · `M` selección · `L` lazo · `W` varita · `O` objeto · `I`
cuentagotas · `H` mano · `Z` zoom · `X` intercambiar colores · `Espacio`
reproducir/pausar (o mover vista) · flechas para fotograma/desplazamiento ·
`Inicio`/`Fin` primer/último fotograma · `S` dividir clip · `Supr` borrar ·
`Ctrl+Z`/`Ctrl+Y` deshacer/rehacer · `Ctrl+A`/`Ctrl+D`
seleccionar/deseleccionar · `Ctrl+Shift+N` nueva capa · `Ctrl+J` duplicar ·
`Ctrl+M` fusionar · `Ctrl+S` guardar proyecto · `F1` atajos.

## Desarrollo

Requisitos: Rust estable con target `wasm32-unknown-unknown`, [Trunk](https://trunkrs.dev/)
y Node.js (solo para la CLI de Tauri).

```powershell
# Interfaz en el navegador (http://127.0.0.1:8123)
cd ui
trunk serve

# Aplicación de escritorio en desarrollo
npx --yes @tauri-apps/cli@2 dev

# Build de producción (UI + escritorio)
cd ui
trunk build --release
cd ..
cargo build -p ascii-studio --features custom-protocol --release
```

El build de escritorio embebe `ui/dist`; no necesita servidor en producción.
El ejecutable queda en `target/release/ascii-studio.exe`.

### Calidad

```powershell
cd ui
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test          # 26 tests de lógica pura (sin navegador)
```

La CI de GitHub ejecuta clippy, los tests, `trunk build --release` y
`cargo check` del shell Tauri.

## Arquitectura

```text
ui/src/model.rs            Celdas, capas, selección e historial
ui/src/engine.rs           Glifos calibrados, conversión, paletas y ajustes
ui/src/render.rs           Canvas2D: documento, reglas, selección y miniaturas
ui/src/tools.rs            Herramientas y eventos de puntero
ui/src/editor/mod.rs       Estado central, vista, importación y portapapeles
ui/src/editor/clip.rs      Timeline de vídeo: clips, transformaciones, máscaras y efectos
ui/src/scene.rs            Transformaciones y keyframes sobre la rejilla de celdas
ui/src/video_edit.rs       Timeline, clips, texto/sólido, máscaras y efectos
ui/src/anim.rs             Objetos, keyframes, glifos animados y assets
ui/src/io.rs               Carga de imagen/vídeo/proyecto y guardado de proyecto
ui/src/export.rs           Exportadores: PNG, TXT, HTML, SVG, ANSI, GIF y WebM
ui/src/actions.rs          Comandos de menú, reproducción y atajos
ui/src/components/         Shell, menús, paneles, timeline, modales y mesa de trabajo
ui/assets/anim/            Assets de animación incluidos en el binario
src-tauri/src/main.rs      Shell Tauri: guardado nativo y cierre seguro
```

## Estado

Versión actual **4.2.5**. El historial completo de versiones está en
[CHANGELOG.md](CHANGELOG.md). La auditoría de interfaz de versiones anteriores
se conserva en [docs/ui-audit.md](docs/ui-audit.md).

| App | Versión | Tecnología | Ruta | Tags de release |
| --- | --- | --- | --- | --- |
| ASCII Studio (imagen + vídeo + animación) | 4.2.5 | Rust + Leptos + Tauri | `src-tauri/`, `ui/` | `ascii-studio-v*` |

## Licencia

[MIT](LICENSE) © 2026 Infernal Studio.
