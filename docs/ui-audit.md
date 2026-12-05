# Auditoría de UI — ASCII Studio 3.3 «Forge»

Auditoría hecha con la app servida en local (`trunk serve` + navegador
integrado), no solo leyendo código. Cada punto se reprodujo, se corrigió y se
verificó en pantalla.

## Bug raíz: ningún icono se dibujaba

`icons::svg()` generaba:

```html
<svg …>M12 2v20M2 12h20…</svg>
```

Los comandos de trazado iban como **texto suelto**, sin `<path d="…">`. El
navegador ignora ese texto, así que **todos los iconos de la app estaban
vacíos** desde la 3.0: caja de herramientas, botones de capas, pestañas,
cabecera, modales y barra de opciones. Se corrigió envolviendo el trazado en
`<path>`.

Efecto secundario: los botones parecían "invisibles" porque solo quedaba su
texto o su área vacía.

## Layout

| Problema | Causa | Corrección |
| --- | --- | --- |
| Pestañas del panel se solapaban | `grid` de 4 columnas con 6 pestañas y alto fijo de 36 px | grid de 3 columnas, alto automático por fila, iconos a 14 px |
| Controles FPS/Frames y X/Y/Giro/Alfa invisibles | `.ctl` es `inline-flex` con `flex: 0 0 auto`; el input quedaba a 16 px | `.ctl-num` con ancho completo y `flex: 1` |
| Texto a 8 px ilegible | pestañas, chips y kicker del welcome | subido a 9.5–10 px |
| Botones de objeto apagados | `.obj-row .mini-btn { opacity: 0.65 }` | eliminado |
| Contraste bajo en botones pequeños | `#a0a0a0` sobre `#171717` | `#b8b8b8`; `.tab-add` a `#c4c4c4` |

## Controles sin icono o sin nombre

- Barra de opciones: «Todo», «Nada», «Acercar», «Alejar», «Ajustar» ahora
  llevan icono y `title`.
- Cluster de zoom: `−`, `+`, «Ajustar» sustituidos por iconos con tooltip.
- Transporte de animación: play/pausa y stop ganaron `title`.
- Auditoría DOM: **0 botones sin icono ni texto**; 183 botones revisados.

## Caja de herramientas (estilo Illustrator)

- Asa de arrastre: se puede **flotar** y mover a cualquier punto; posición
  recordada en `localStorage`.
- **Reordenar herramientas** con arrastrar y soltar; orden persistido.
- Dos densidades: compacta (icono + tecla) y expandida (icono + nombre + tecla).
- Botones para acoplar/desacoplar y cambiar densidad.
- Persistencia verificada tras recargar.

## Correcciones funcionales

- **Undo/redo real en animación**: pila propia de instantáneas con etiqueta;
  también aparece en el panel Historial y en la barra de estado.
- **Flechas en animación**: mueven el objeto seleccionado o avisan si no hay
  ninguno (antes movían la previsualización y se perdía al cambiar de frame).
- **Redimensionar lienzo** en animación sincroniza las dimensiones del proyecto.
- **Exportar** GIF/WebM se deshabilita si no hay objetos.
- **Timeline**: pista con diamantes de keyframes, arrastre para moverlos, clic
  para saltar de fotograma y playhead.
- **Onion skin**: fantasmas de los frames anterior y siguiente (verificado por
  diferencia de píxeles del canvas).
- **Variar animación**: semilla y velocidad aleatorias por objeto.
- Versión única desde `CARGO_PKG_VERSION` (el modal decía «3.0.0»).

## Verificación en vivo

- 3 workflows de CI en verde (clippy wasm + `trunk build --release` +
  `cargo check` de Tauri).
- Pruebas manuales en navegador: flotar/acoplar toolbox, reordenar, recargar y
  comprobar persistencia, arrastrar keyframes, undo, onion skin, GIF (328 KB) y
  WebM (379 KB) exportados desde la demo.

## Backlog conocido (no bloqueante)

- MP4: WebView2 graba WebM de forma nativa; MP4 requiere conversión externa.
- Segmentación automática de objetos dentro de vídeo importado: se resuelve
  recortando regiones como objetos, no con IA.
- Al entrar en modo animación el historial de imagen se reinicia (el documento
  pasa a ser una previsualización del proyecto).
- Arrastrar keyframes en pantallas táctiles no está probado.

## 3.4 — accesibilidad de entrada

- **Selector de color propio**: se eliminó `<input type="color">` (diálogo
  nativo de WebView2 que se cerraba al hacer clic). Nuevo overlay con área SV
  arrastrable, matiz, hex y presets; verificado arrastrando con eventos de
  puntero y comprobando el cambio de color en vivo.
- **Welcome con vídeo**: botón «Abrir vídeo», texto de arrastre con MP4/WebM y
  detección por extensión en `handle_file`.
- **Rampas**: presets y preview en el modal de importación; el campo
  personalizado ya existía y ahora es descubrible.
