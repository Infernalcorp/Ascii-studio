//! Modelo de vídeo: secuencias de fotogramas ya convertidos a celdas ASCII.
//!
//! La decodificación se hace en el navegador/WebView2 con `<video>` + canvas y
//! se reutiliza el mismo motor de conversión que las imágenes, así que un vídeo
//! es simplemente una lista de documentos ASCII con la misma rejilla.

use crate::model::Cell;

/// Un vídeo importado y rasterizado a celdas ASCII.
pub struct VideoClip {
    /// Nombre del archivo sin extensión.
    pub name: String,
    /// Columnas de la rejilla ASCII.
    pub cols: usize,
    /// Filas de la rejilla ASCII.
    pub rows: usize,
    /// Fotogramas por segundo usados al capturar y al reproducir.
    pub fps: f64,
    /// Fotogramas, cada uno con `cols * rows` celdas.
    pub frames: Vec<Vec<Cell>>,
}
