// Motor de render ASCII -> RGB compilado como cdylib y usado desde Python (ctypes).
// No depende de PyO3: ABI C pura, compatible con cualquier versión de Python.

#![allow(clippy::missing_safety_doc)]

use std::slice;

/// Compone la imagen final a partir de:
/// - `glyph_ids`: rows*cols int32 (índice de glifo por celda, -1 = vacío)
/// - `atlas`: n_glyphs*cell_h*cell_w uint8 (máscara 0..255 por glifo)
/// - `colors`: rows*cols*3 uint8 (RGB por celda)
/// - `out`: rows*cell_h * cols*cell_w * 3 uint8 (RGB)
/// Devuelve 0 si todo fue bien.
#[no_mangle]
pub unsafe extern "C" fn render_ascii(
    rows: usize,
    cols: usize,
    cell_h: usize,
    cell_w: usize,
    glyph_ids: *const i32,
    atlas: *const u8,
    n_glyphs: usize,
    colors: *const u8,
    bg_r: u8,
    bg_g: u8,
    bg_b: u8,
    out: *mut u8,
) -> i32 {
    if rows == 0 || cols == 0 || cell_h == 0 || cell_w == 0 {
        return -1;
    }
    if glyph_ids.is_null() || atlas.is_null() || colors.is_null() || out.is_null() {
        return -2;
    }

    let cells = rows * cols;
    let out_w = cols * cell_w;
    let out_h = rows * cell_h;
    let ids = slice::from_raw_parts(glyph_ids, cells);
    let atlas = slice::from_raw_parts(atlas, n_glyphs * cell_h * cell_w);
    let colors = slice::from_raw_parts(colors, cells * 3);
    let out = slice::from_raw_parts_mut(out, out_h * out_w * 3);

    // Fondo
    for pixel in out.chunks_exact_mut(3) {
        pixel[0] = bg_r;
        pixel[1] = bg_g;
        pixel[2] = bg_b;
    }

    for cy in 0..rows {
        for cx in 0..cols {
            let gid = ids[cy * cols + cx];
            if gid < 0 {
                continue;
            }
            let gid = gid as usize;
            if gid >= n_glyphs {
                continue;
            }

            let cidx = (cy * cols + cx) * 3;
            let r = colors[cidx] as u16;
            let g = colors[cidx + 1] as u16;
            let b = colors[cidx + 2] as u16;
            let white = r == 255 && g == 255 && b == 255;

            let glyph_off = gid * cell_h * cell_w;
            for py in 0..cell_h {
                let row_off = (cy * cell_h + py) * out_w;
                let goff = glyph_off + py * cell_w;
                for px in 0..cell_w {
                    let mask = atlas[goff + px] as u16;
                    if mask == 0 {
                        continue;
                    }
                    let oidx = (row_off + cx * cell_w + px) * 3;
                    if white {
                        if mask as u8 > out[oidx] {
                            out[oidx] = mask as u8;
                            out[oidx + 1] = mask as u8;
                            out[oidx + 2] = mask as u8;
                        }
                    } else {
                        let v0 = ((r * mask + 127) / 255) as u8;
                        let v1 = ((g * mask + 127) / 255) as u8;
                        let v2 = ((b * mask + 127) / 255) as u8;
                        if v0 > out[oidx] {
                            out[oidx] = v0;
                        }
                        if v1 > out[oidx + 1] {
                            out[oidx + 1] = v1;
                        }
                        if v2 > out[oidx + 2] {
                            out[oidx + 2] = v2;
                        }
                    }
                }
            }
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn engine_version() -> i32 {
    1
}
