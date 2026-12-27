# Changelog

## 4.2.5 — «Accesibilidad, seguridad y pulido»

### Accesibilidad

- **Menús ARIA**: `menubar`/`menu`/`menuitem`, `aria-haspopup` y
  `aria-expanded`; navegación con flechas, Inicio/Fin y Escape.
- **Modales** con `role="dialog"` y `aria-modal="true"`: al abrir enfocan el
  primer campo y al cerrar devuelven el foco a donde estaba.
- **Barra de estado** con `role="status"` y `aria-live="polite"`; botones de
  icono del timeline con `aria-label`.
- **Foco visible** reforzado (2 px) y **contraste** de textos atenuados subido
  (`#666/#777/#6f6f6f` → `#8f8f8f/#9a9a9a`, `--dim: #8f8f8f`).
- **`prefers-reduced-motion`** respetado en CSS y en las hormigas de selección.

### Seguridad

- Eliminado el comando `pick_media` del shell Tauri (sin uso desde 4.2.1):
  menos superficie IPC.
- `save_export` sanea en Rust el nombre propuesto (sin rutas, controles ni
  caracteres inválidos).
- **Carga de proyecto validada**: tamaño máximo 64 MB, lienzo 4–400, hasta 64
  capas con celdas coherentes, animación ≤600 fotogramas y ≤256 objetos con
  arte regular, y normalización de columnas/carácter/paleta. Un proyecto
  inválido se rechaza con mensaje claro sin tocar el documento actual.
- 5 tests nuevos de validación de proyectos (26 en total).

## 4.2.4 — «Cancelar análisis y exportadores unificados»

### Añadido

- **Cancelar análisis de vídeo**: botón «✕ Cancelar análisis» en la barra de
  estado mientras se capturan fotogramas; al pulsarlo el bucle de captura se
  detiene en el siguiente tick y el documento actual queda intacto.
- Iniciar otro vídeo cancela automáticamente el análisis anterior (secuencia
  de importación), evitando resultados cruzados.
- Progreso con porcentaje **limitado a ~12 actualizaciones por segundo** para
  que la captura no se frene re-renderizando la interfaz en cada fotograma.

### Refactor

- **Exportadores unificados** en `export.rs` (PNG, TXT, HTML, SVG, ANSI, GIF de
  vídeo/animación, WebM con WebCodecs + muxer EBML, portapapeles): `io.rs` se
  queda solo con carga/importación y proyecto (723 líneas frente a 1 600).
- Revisados los `unwrap/expect`: los únicos que quedan son los 24
  `use_context::<Ctx>().expect("ctx")` de componentes garantizados por la app
  y 1 en un test; ningún `unwrap` en rutas de datos.

## 4.2.3 — «Limpieza, pruebas y módulos»

### Añadido

- **21 tests unitarios** de la lógica pura: transformaciones y keyframes,
  máscaras, efectos GrowIn/Pulse/Dissolve, capas de texto/sólido, timeline
  multi-pista, `safe_name` y el muxer WebM. La CI ejecuta `cargo test`.
- `editor/clip.rs` con todo el timeline de vídeo (~470 líneas) fuera de
  `editor/mod.rs`.

### Limpieza

- Eliminado `#![allow(dead_code)]` global: 36 bloques de código muerto fuera
  (GIF sincrónicos duplicados, `pick_native_file` obsoleto, `export_html`
  antiguo, helpers sin uso, campos y variantes muertas).
- Eliminados los paneles antiguos de vídeo y exportación (~700 líneas) que ya
  no estaban montados en la interfaz.
- `panels.rs` pasa a `components/panels/mod.rs`.

## 4.2.2 — «Vídeo WebM directo y controles en vivo»

### Añadido

- **Exportación directa de vídeo WebM** desde el timeline (todos los clips,
  pistas, máscaras, efectos y fondos) y desde animación, con WebCodecs (VP8) y
  empaquetado WebM propio; sin ffmpeg. Botones GIF/WebM en la barra del
  timeline y en los menús Archivo y Vídeo.
- **Sliders con campo numérico** en el inspector de clip (Clip, Máscara,
  Efecto, Contenido) y en los paneles de animación: arrastre en vivo y valor
  editable a mano.
- **Velocidad continua 0,10×–8,00×** para vídeo y animación, con slider y
  campo numérico (sustituye los presets fijos).
- **Formas con clic derecho**: Línea, Rectángulo, Elipse, Triángulo, Rombo,
  Estrella y Flecha; menú contextual en el lienzo y en el botón de la caja de
  herramientas, con vista previa punteada al arrastrar.
- **Exportar HTML** guarda el archivo y abre un modal con el código listo para
  copiar e incrustar en una web.
- **Aviso de cambios sin guardar al cerrar**: la ventana pide confirmación y
  Ctrl+S marca el proyecto como guardado.

### Corregido

- **Clics de la pantalla principal**: el listener global de pointerup ya no
  reconstruye la interfaz al soltar el ratón; la bienvenida y los modales
  vuelven a responder al primer clic.
- **Lápiz y borrador no cierran los trazos abiertos**: al soltar solo se
  completa el último tramo, sin repintar desde el inicio (una «C» ya no se
  convierte en «O»).
- **Restablecer, Quitar efecto y Restablecer máscara** refrescan los sliders y
  el contador de keyframes del inspector (incluido al mover el playhead en
  clips con animación).
- **Campos numéricos fuera de rango** se normalizan al valor máximo/mínimo.

## 4.2.1 — «Apertura fiable y captura rápida»

### Corregido

- **Botones de abrir archivo**: el clic en «Abrir imagen», «Abrir vídeo»,
  «Abrir proyecto» y los accesos de la bienvenida se difiere al siguiente tick;
  antes el `click()` del input oculto reentraba en el listener de Leptos
  (`closure invoked recursively`) y el botón quedaba inerte.
- **La barra del timeline ya no se recrea en cada fotograma**: se monta con un
  memo de visibilidad; el inspector de clip permanece abierto al cambiar
  velocidad, pista, máscara o cualquier valor, y los botones responden siempre.
- **Paneles de animación** con el mismo tratamiento estable al abrirse.
- **Importación de vídeo acelerada de verdad**: ruta rápida del modo Tonos
  (sin rejilla densa 8×12 por celda, cálculo directo por celda), lienzo de
  captura con `willReadFrequently` y espera de seek más fina.

## 4.2.0 — «Interfaz estable y edición en timeline»

### Añadido

- **Inspector de clip en la línea de tiempo** al estilo CapCut: pestañas
  Clip (transformación y pista), Máscara, Efecto, Contenido y Reproducción
  (velocidad, bucle y captura rápida) ancladas a la barra del timeline.
- **Menú Archivo contextual**: incluye las exportaciones (PNG, TXT, HTML, SVG,
  ANSI, GIF, WebM) y se habilitan según el tipo de contenido abierto; la
  etiqueta del documento muestra si es imagen, vídeo, animación o lienzo.
- **Exportación PNG** (escala y fondo transparente) movida a Ajustes → Documento.

### Corregido

- **Importación de vídeo mucho más rápida**: captura por seek fotograma a
  fotograma en lugar de reproducir el vídeo en tiempo real, con respaldo en
  tiempo real para streams sin duración.
- **Botones de la bienvenida** («Abrir imagen» y «Abrir vídeo») ya abren el
  selector de archivo; el diálogo nativo pasa a segundo plano y se ejecuta como
  comando asíncrono sin bloquear el WebView.
- **Reproducir/Pausar y demás botones del timeline funcionan con clic**: la
  barra y los clips ya no se reconstruyen en cada fotograma; solo se actualizan
  el icono, el contador y el playhead.
- **Los menús desplegables (velocidad, pista, forma, color…) ya no se cierran
  solos**: los paneles laterales y la barra de opciones se montan de forma
  estable y reaccionan solo a cambios reales de pestaña o herramienta.
- Eliminadas las pestañas laterales confusas de Vídeo y Exportar; sus funciones
  viven ahora en la línea de tiempo y en el menú Archivo.

## 4.1.2 — «Verificación del canal»

### Cambios

- Sin cambios funcionales respecto a 4.1.1: nueva compilación para comprobar
  el ciclo completo de publicación de la app, actualización y firma del
  catálogo central y actualización desde el launcher de Infernal Studio.

## 4.1.1 — «Escritorio y fluidez»

### Corregido

- **Diálogo nativo a prueba de fallos**: ahora se comprueba que
  `__TAURI__.core.invoke` exista; si no, se usa el selector interno. Si el
  comando nativo falla, cae al selector del sistema y muestra el error, en vez
  de quedarse en silencio.
- **Guardado/exportación en escritorio**: si el comando nativo de guardado
  falla, se usa la descarga del WebView como respaldo.
- **Sliders fluidos**: arrastrar ya no re-renderiza ni sustituye el propio
  input; se actualiza el lienzo sin re-render y se sincroniza al soltar. Antes
  solo se aplicaba el primer paso del arrastre.
- Slider de fotograma (vídeo y animación) con la misma mejora.
- Cerrar bienvenida y modales ya no genera errores de consola.
- Descripciones del instalador en UTF-8 correcto (acentos arreglados).

## 4.1.0 — «Auditoría y pulido»

Auditoría completa de la interfaz: cada menú, botón y herramienta probado de
principio a fin.

### Corregido

- **GIF de vídeo y animación ya no bloquea la UI**: se genera por lotes con
  progreso (`Generando GIF… n/total`) y la ventana sigue respondiendo.
- **Cerrar animación**: nuevo comando y botón para salir del modo animación.
  Abrir un vídeo, una imagen o un documento nuevo también sale de animación.
- El timeline de vídeo se oculta en modo animación (antes se mostraba vacío y
  confundía).
- Errores de consola al usar los menús (closure destruida al re-renderizar).
- Los nombres de archivo exportados ya no empiezan por guion o espacio.

### Deduplicado

- **Archivo**: solo acciones de archivo (nuevo, abrir, guardar).
- **Edición**: sin duplicados de selección ni de copiar ASCII.
- **Vídeo**: solo transporte y GIF; se quitó «Abrir vídeo» duplicado.
- **Exportar**: sin «Guardar proyecto» duplicado.
- **Paneles Vídeo/Animación**: sin botones de reproducción duplicados; el
  transporte vive en la barra del timeline y en Espacio.

### Feedback

- Subir/bajar capa, reglas, damero, visibilidad, bloqueo e intercambio de
  colores ahora informan en la barra de estado cuando no hay cambio o cuando
  la acción se aplica.

## 4.0.0 — «Video Lab · capas»

Cierre del Video Lab: composición por capas sobre un timeline multi-pista.

### Añadido

- **Capas de texto**: se añaden como clips, con texto editable, color, fondo y
  escala; se rasterizan sobre la rejilla y se componen encima del vídeo.
- **Capas sólidas**: color plano a pantalla completa, combinable con máscara,
  transformación y efectos.
- **Arrastre vertical** de clips entre pistas directamente en el timeline.
- Botones **T Texto** y **■ Sólido** en la barra del timeline; insignias `TXT` y
  `SOLID` en el clip.
- Panel propio de la capa seleccionada (texto o sólido).

### Incluye todo el Video Lab

- 3.5 timeline (clips, cortes, trims, snap, zoom, seek).
- 3.6 keyframes de transformación (escala no uniforme, rotación, shear, alfa).
- 3.7 máscaras y fondo sólido por clip.
- 3.8 efectos GrowIn / Pulse / Dissolve.
- 3.9 timeline multi-pista con composición de abajo arriba.

## 3.9.0 — «Video Lab · multi-pista»

### Añadido

- **Timeline multi-pista** (hasta 8 pistas): los clips se componen de abajo
  arriba, con transformación, máscara, efecto y fondo por clip.
- Botón **+ Pista** en la barra del timeline y selector **Pista** en el panel de
  transformación para mover el clip entre pistas.
- Cada pista se dibuja en su propia fila; el playhead y el seek funcionan en
  todas.
- El render, la reproducción y el **GIF** componen todas las pistas.

## 3.8.0 — «Video Lab · efectos dinámicos»

### Añadido

- **GrowIn**: el clip entra escalando desde 0 con suavizado.
- **Pulse**: latido continuo (escala oscilante) durante todo el clip.
- **Dissolve**: materialización con partículas deterministas al inicio.
- Panel **Efectos dinámicos** con duración, intensidad y semilla; el render, la
  reproducción y el **GIF** aplican el efecto.
- Insignia del efecto activo (`GROW` / `PULSE` / `DISSOLVE`) en el clip del
  timeline.

## 3.7.0 — «Video Lab · máscaras y fondos»

### Añadido

- **Máscaras por clip**: elipse o rectángulo, con centro, tamaño y suavizado de
  borde, aplicadas en vivo sobre el ASCII (el clásico «ASCII solo en el
  emblema»).
- **Fondo sólido por clip**: negro, blanco, rojo, azul, verde o gris detrás del
  clip, visible fuera de la máscara.
- El render, la reproducción y el **GIF** respetan máscara y fondo.

## 3.6.0 — «Video Lab · transformaciones»

### Añadido

- **Keyframes de transformación por clip**: posición X/Y, **escala no
  uniforme**, rotación, shear y alfa, con interpolación lineal y marcadores en
  la línea de tiempo.
- Panel **Transformación** del clip con steppers en vivo, fijar/quitar keyframe
  y restablecer.
- El render, la reproducción y el **GIF** aplican la transformación de forma no
  destructiva (squash horizontal, inclinación y rotación sobre el ASCII).
- **Seek clicando en la regla** del timeline.

### Corregido

- Los campos numéricos dentro de los paneles ya no se colapsan (ancho mínimo y
  rejilla de una columna en Transformación).

## 3.5.0 — «Video Lab · timeline»

### Añadido

- **Timeline de vídeo estilo CapCut**: pista de clips con regla, playhead,
  selección, **mover clips**, **recortar por ambos extremos**, **dividir (S)**,
  **borrar (Supr)**, **snap** a bordes y **zoom** de la línea de tiempo.
- La reproducción, el contador y la exportación **GIF** respetan los cortes y
  trims del timeline; los huecos se muestran como fotogramas vacíos.
- Atajos de timeline: `S` dividir, `Supr` borrar clip.

## 3.4.3

### Corregido

- **Apertura de archivos desde la bienvenida y los menús**: en escritorio se usa
  el **diálogo nativo del backend** (siempre en primer plano), con fallback al
  input en navegador. Los inputs ocultos dejan de tener `display:none`.
- Captura de vídeo **en tiempo real**: se reproduce el vídeo y se muestrean los
  fotogramas, guardando el **fps efectivo** para que la duración sea correcta.
- Rasterizado del vídeo directamente a resolución de rejilla (menos CPU por
  fotograma) y **modo rápido (tono)** activado por defecto, desactivable.
- Hasta **300 fotogramas** por vídeo.

### Añadido

- Transporte estilo CapCut: **Espacio** play/pausa en vídeo/animación,
  **←/→** ±1 fotograma (**Shift** ±10), **Home/End**, **J/K/L** y **D** para
  resetear colores.

## 3.4.2

### Corregido

- **Importación de vídeo robusta**: los vídeos sin duración declarada (WebM
  grabados, streams) ya no fallan; se resuelve la duración forzando el escaneo
  de metadatos y, si no hay, se capturan los fotogramas reproduciendo el vídeo.
- Eliminado el error de consola `closure invoked recursively or after being
  dropped` al limpiar el reproductor de vídeo.
- `Esc` cierra ahora el **selector de color** y los **desplegables de menú**.
- La barra de estado muestra el **número real** de pasos de deshacer/rehacer.

### Mejorado

- **Reordenar herramientas** con un modo explícito en la cabecera del toolbox
  (ya no compite con los clics normales).
- Los campos numéricos de animación (FPS, frames, X/Y/giro/alfa) tienen botones
  `−`/`+` para cambiar en vivo.
- El timeline muestra una pista con indicación aunque no haya objeto
  seleccionado.

## 3.4.1

### Corregido

- **La pantalla de bienvenida bloqueaba el área de trabajo**: capturaba todos
  los clics del lienzo, así que dibujar o interactuar parecía no funcionar.
  Ahora se cierra al hacer clic fuera, con una **X** visible y con `Esc`.
- Título de la ventana actualizado (decía «ASCII Studio 3.1»).

## 3.4.0

### Añadido

- **Selector de color propio** (sin diálogo nativo): área de saturación/valor
  arrastrable, barra de matiz, entrada hex y 12 presets. Ya no se cierra al
  hacer clic y permite explorar la variedad de colores.
- **Welcome con «Abrir vídeo»**: el arranque ofrece imagen, vídeo, documento
  nuevo y atajos; el texto de arrastre reconoce MP4/WebM y el tipo de archivo
  decide el flujo.
- **Editor de rampas de caracteres**: presets (`Clásica`, `01 / =`, `Numérica`,
  `Bloques`, `Braille`, `Minimal`), preview en vivo y edición manual. La rampa
  se aplica a imagen, vídeo y animación.

### Cambiado

- Los ajustes de importación muestran la rampa activa de sombra a luz.

## 3.3.0 — «Forge»

### Corregido
- **Iconos**: los SVG se generaban sin `<path>`, así que ningún icono se
  dibujaba desde la 3.0. Ahora se ven en caja de herramientas, botones,
  pestañas, menús y modales.
- **Botones invisibles**: contraste subido, eliminada la opacidad de los
  botones de objeto y añadidos iconos/tooltips a la barra de opciones y al
  zoom.
- **Pestañas del panel** ya no se solapan (grid de 3 columnas).
- **Campos numéricos** (FPS, frames, X/Y/Giro/Alfa) ya no se colapsan.
- **Versión única**: el modal «Acerca de» muestra la versión real
  (`CARGO_PKG_VERSION`) en lugar de «3.0.0».
- El panel Historial y la barra de estado reflejan el undo/redo de la animación.

### Añadido
- **Caja de herramientas tipo Illustrator**: flotante, arrastrable, acoplable,
  reordenable con drag & drop, densidad compacta/expandida y posición/orden
  persistidos en `localStorage`.
- **Timeline de animación**: pista de keyframes con arrastre, playhead y salto
  de fotograma con un clic.
- **Onion skin**: fantasmas del fotograma anterior y siguiente.
- **Undo/redo de animación** con pila de instantáneas etiquetadas.
- **«Variar esta animación»**: semilla y velocidad aleatorias por objeto.
- **Exportar deshabilitado** cuando la animación no tiene objetos.

### Cambios
- Flechas en modo animación: mueven el objeto seleccionado o avisan de que no
  hay selección.
- Redimensionar el lienzo en animación sincroniza el proyecto.

## 3.2.0

- Editor de animación ASCII: objetos con keyframes, glifos que rotan y se
  mezclan, 8 assets integrados, selección/arrastre de objetos sobre el lienzo,
  demo y exportación GIF + WebM sin ffmpeg.
- Herramienta V: mueve solo la selección flotante, `Alt` duplica, flechas
  desplazan 1/10 celdas.

## 3.1.0

- Vídeo MVP: importación local sin ffmpeg, reproducción con velocidad y bucle,
  navegación por fotogramas y exportación GIF.

## 3.0.0

- Primera edición del editor de imagen en Rust + Leptos + Tauri: motor
  shape-match, capas, selecciones, historial y exportación PNG/TXT/HTML/SVG/ANSI.
