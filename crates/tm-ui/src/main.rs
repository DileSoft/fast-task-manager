#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod graph;
mod icons;
mod perf;
mod settings;
mod table;
mod theme;
mod tray;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let settings = settings::Settings::load();
    let width = settings.window_w.clamp(760.0, 4000.0);
    let height = settings.window_h.clamp(460.0, 3000.0);

    let options = eframe::NativeOptions {
        viewport: {
            let mut viewport = egui::ViewportBuilder::default()
                .with_inner_size([width, height])
                .with_min_inner_size([760.0, 460.0])
                .with_title("Диспетчер задач")
                .with_icon(embedded_icon());
            if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
                viewport = viewport.with_position([x, y]);
            }
            viewport
        },
        ..Default::default()
    };
    eframe::run_native(
        "Диспетчер задач",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))),
    )
}

/// Иконка окна и панели задач — ровно та же, что в ресурсах exe и в трее
/// (`assets/icon.ico`), а не отдельный рисунок. Декодируем ICO-файл в RGBA.
fn embedded_icon() -> egui::IconData {
    const ICO: &[u8] = include_bytes!("../assets/icon.ico");
    decode_ico(ICO).unwrap_or(egui::IconData {
        rgba: vec![0; 16 * 16 * 4],
        width: 16,
        height: 16,
    })
}

fn le_u16(b: &[u8], o: usize) -> Option<u16> {
    let s = b.get(o..o + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn le_u32(b: &[u8], o: usize) -> Option<u32> {
    let s = b.get(o..o + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Декодирует самый крупный кадр ICO формата DIB (BI_RGB, 1/4/8/24/32 бит).
fn decode_ico(data: &[u8]) -> Option<egui::IconData> {
    let count = le_u16(data, 4)? as usize;
    let mut chosen: Option<(usize, usize, usize)> = None; // (площадь, смещение, длина)
    for i in 0..count {
        let o = 6 + i * 16;
        let w = match *data.get(o)? {
            0 => 256,
            v => v as usize,
        };
        let h = match *data.get(o + 1)? {
            0 => 256,
            v => v as usize,
        };
        let len = le_u32(data, o + 8)? as usize;
        let off = le_u32(data, o + 12)? as usize;
        if off.checked_add(len)? > data.len() {
            continue;
        }
        let area = w * h;
        if chosen.is_none_or(|(a, ..)| area > a) {
            chosen = Some((area, off, len));
        }
    }
    let (_, off, len) = chosen?;
    let dib = data.get(off..off + len)?;

    let hdr_size = le_u32(dib, 0)? as usize;
    let width = le_u32(dib, 4)? as usize;
    let height = le_u32(dib, 8)? as usize / 2;
    let bpp = le_u16(dib, 14)? as usize;
    let compression = le_u32(dib, 16)?;
    if compression != 0 || hdr_size < 40 || width == 0 || height == 0 {
        return None;
    }

    let palette_count = if bpp <= 8 {
        let used = le_u32(dib, 32)? as usize;
        if used > 0 {
            used
        } else {
            1 << bpp
        }
    } else {
        0
    };
    let palette_off = hdr_size;
    let pixel_off = palette_off + palette_count * 4;
    let stride = (width * bpp).div_ceil(32) * 4;
    let mask_off = pixel_off + stride * height;
    let mask_stride = width.div_ceil(32) * 4;
    if mask_off + mask_stride * height > dib.len() {
        return None;
    }

    let palette = |idx: usize| -> Option<[u8; 3]> {
        let p = palette_off + idx * 4;
        let s = dib.get(p..p + 4)?;
        Some([s[2], s[1], s[0]])
    };

    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let sy = height - 1 - y;
        let row = pixel_off + sy * stride;
        let mrow = mask_off + sy * mask_stride;
        for x in 0..width {
            let (rgb, mut alpha) = match bpp {
                32 => {
                    let p = row + x * 4;
                    let s = dib.get(p..p + 4)?;
                    ([s[2], s[1], s[0]], s[3])
                }
                24 => {
                    let p = row + x * 3;
                    let s = dib.get(p..p + 3)?;
                    ([s[2], s[1], s[0]], 255)
                }
                8 => (palette(*dib.get(row + x)? as usize)?, 255),
                4 => {
                    let byte = *dib.get(row + x / 2)?;
                    let idx = if x % 2 == 0 { byte >> 4 } else { byte & 0x0f };
                    (palette(idx as usize)?, 255)
                }
                1 => {
                    let byte = *dib.get(row + x / 8)?;
                    let idx = (byte >> (7 - x % 8)) & 1;
                    (palette(idx as usize)?, 255)
                }
                _ => return None,
            };
            if bpp != 32 {
                let bit = (dib[mrow + x / 8] >> (7 - x % 8)) & 1;
                alpha = if bit != 0 { 0 } else { 255 };
            }
            if alpha == 0 {
                continue;
            }
            let o = (y * width + x) * 4;
            rgba[o] = rgb[0];
            rgba[o + 1] = rgb[1];
            rgba[o + 2] = rgb[2];
            rgba[o + 3] = alpha;
        }
    }

    Some(egui::IconData {
        rgba,
        width: width as u32,
        height: height as u32,
    })
}
