# ASCII Studio 4.2.0

Editor de arte ASCII para imagen, vídeo y animación, instalable y actualizable
desde el launcher **Infernal Studio**.
Está escrito en Rust: motor de conversión, celdas, capas, selecciones, historial y
exportadores; la interfaz es Leptos (CSR → WebAssembly) sobre Canvas2D.
Es una única aplicación: no hay código ni dependencias de Python en el
repositorio.

## Capturas

| Inicio | Importación | Editor |
| --- | --- | --- |
| ![Inicio](docs/welcome.png) | ![Importar](docs/import.png) | ![Editor](docs/editor.png) |

## Qué incluye esta versión

- **Shell de edición**: barra de menús, barra de opciones contextual, caja de
  herramientas, mesa de trabajo con zoom/pan, reglas, pestañas y paneles de
  capas, ajustes, historial y exportación.
- **Motor calibrado**: cada glifo se rasteriza con la fuente real, se mide su
  tinta y se ordena por cobertura. Modos *shape match* (correlación normalizada),
  tonos, bloques 2×2, braille 2×4 y bordes Sobel; dithering Floyd–Steinberg y
  Bayer; ajustes de brillo, contraste, saturación y gamma.
- **Color**: original, monocromo, paletas (Infernal, fósforo, ámbar, CGA, C64,
  hielo, papel), duotono y fósforo verde.
- **Selección inteligente**: rectangular, lazo, varita mágica por color con
  tolerancia, selección de objeto con parada en contornos, suavizado, modos
  reemplazar/añadir/restar/intersecar, quitar fondo y seleccionar fondo.
- **Capas**: orden, visibilidad, bloqueo, opacidad, siete modos de mezcla,
  duplicar, fusionar, aplanar y miniaturas SVG en vivo.
- **Herramientas**: mover, lápiz de caracteres, borrador, relleno, degradado,
  texto multilínea, formas, cuentagotas, mano y zoom; atajos tipo Photoshop.
- **Exportación**: PNG a 1×–6×, TXT, HTML coloreado, SVG, ANSI y proyecto
  `.ascs.json`; en escritorio el guardado usa el diálogo nativo de Windows.
- **Vídeo**: abre MP4/WebM locales y decodifícalos con `<video>` + canvas
  (sin ffmpeg), reproduce con velocidad y bucle, navega por fotogramas y exporta
  un **GIF animado** o el fotograma actual a PNG/TXT/HTML/SVG/ANSI.
- **Animación (3.2)**: proyectos propios con objetos, keyframes de posición,
  giro y opacidad, y **glifos animados** que rotan y se mezclan fotograma a
  fotograma (`/` → `\` → `|` → `-`), con modos *mezclar, girar, ola, lluvia y
  parpadeo*. Incluye assets predeterminados (spinner, lluvia, chispas, fuego,
  olas, marco, estrella, cursor), reproducción en tiempo real, exportación
  **GIF** y **WebM** sin ffmpeg. El botón **Demo** carga una escena lista para
  ver el efecto al instante.
- **Herramienta V mejorada**: mueve solo la selección flotante, `Alt`+arrastrar
  duplica, flechas desplazan 1 celda (`Shift` = 10) y en modo animación
  selecciona y arrastra objetos directamente sobre el lienzo.
- **Caja de herramientas 3.3**: flotante y arrastrable, se acopla a la izquierda,
  se reordena con drag & drop, tiene densidad compacta/expandida y recuerda su
  posición y orden.
- **Timeline y onion skin**: keyframes arrastrables sobre la pista, playhead,
  salto de fotograma y fantasmas del frame anterior/siguiente.
- **Iconos arreglados**: los SVG no incluían `<path>`, por lo que ningún icono
  se dibujaba; ahora toda la interfaz muestra sus iconos.
- **Selector de color propio (3.4)**: área HS arrastrable, matiz, hex y presets,
  sin el diálogo nativo de Windows que se cerraba al hacer clic.
- **Rampas configurables (3.4)**: presets `Clásica`, `01 / =`, `Numérica`,
  `Bloques`, `Braille` y `Minimal`, con preview en vivo y rampa personalizada.

## Cómo se usa

1. Abre un PNG/JPG/WebP con **Archivo → Abrir imagen** o arrástralo a la mesa.
2. Ajusta columnas, glifos, modo, dithering y color en la vista previa.
3. Pulsa **Nuevo documento** para reemplazar el lienzo o **Colocar como capa**.
4. Edita con las herramientas y exporta desde el panel **Exportar**.
5. Para vídeo usa **Archivo → Abrir vídeo…** o el panel **Vídeo**: reproduce,
   cambia la velocidad, activa el bucle y pulsa **GIF animado**.
6. Para animación abre el panel **Animación**, pulsa **Nuevo** (o **Usar imagen**),
   elige un asset, ajusta X/Y en distintos fotogramas y exporta GIF o WebM.

### Atajos

`V` mover · `B` lápiz · `E` borrador · `G` relleno · `R` degradado · `T` texto ·
`U` formas · `M` selección · `L` lazo · `W` varita · `O` objeto · `I` cuentagotas ·
`H` mano · `Z` zoom · `Espacio`+arrastrar para mover la vista · rueda para zoom ·
`Ctrl+Z`/`Ctrl+Y` deshacer/rehacer · `Ctrl+A`/`Ctrl+D` seleccionar/deseleccionar ·
`Ctrl+Shift+N` nueva capa · `Ctrl+J` duplicar · `Ctrl+M` fusionar · `Supr` borrar.

## Desarrollo

```powershell
# Interfaz en el navegador
cd ui
trunk serve

# Aplicación de escritorio
npx --yes @tauri-apps/cli@2 dev

# Build de producción (UI + Tauri)
cd ui
trunk build --release
cd ..
cargo build -p ascii-studio --features custom-protocol --release
```

El build de escritorio embebe `ui/dist`; no necesita servidor en producción.
El ejecutable queda en `target/release/ascii-studio.exe` (o en el directorio de
`CARGO_TARGET_DIR` si está definido).

## Arquitectura

```text
ui/src/model.rs      Celdas, capas, selección e historial
ui/src/engine.rs     Glifos calibrados, conversión, selección y ajustes
ui/src/editor.rs     Estado central, vista, importación y portapapeles
ui/src/tools.rs      Herramientas y eventos de puntero
ui/src/render.rs     Canvas: damero, capas, reglas, selección y export
ui/src/io.rs         Carga de imagen/proyecto/vídeo y exportadores
ui/src/video.rs      Modelo de vídeo (fotogramas ASCII)
ui/src/anim.rs       Objetos, keyframes y animación de glifos
ui/assets/anim/      Assets de animación incluidos en el binario
ui/src/actions.rs    Comandos de menú, reproducción y atajos
ui/src/components/   Shell, menús, paneles, modales y mesa de trabajo
src-tauri/src/main.rs  Shell Tauri y guardado nativo
```

## Estado

La 4.2 añade la importación de vídeo por seek (mucho más rápida), la línea de
tiempo estable con inspector de clip estilo CapCut (Clip, Máscara, Efecto,
Contenido y Reproducción), los accesos de la bienvenida funcionales, menús
contextuales que se habilitan según el archivo abierto y la eliminación de los
paneles laterales de Vídeo y Exportar. El editor de vídeo incluye timeline
multi-pista, capas de texto y sólido, transformaciones, máscaras, fondos y
efectos de entrada/pulso/disolución.

## App del repositorio

| App | Versión | Tecnología | Ruta | Tags de release |
| --- | --- | --- | --- | --- |
| ASCII Studio (imagen + vídeo + animación) | 4.2.0 | Rust + Leptos + Tauri | `src-tauri/`, `ui/` | `ascii-studio-v*` |
