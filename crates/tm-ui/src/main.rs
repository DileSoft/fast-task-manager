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
                .with_icon(app_icon());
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

/// Иконка приложения в стиле диспетчера задач: синяя плитка, экран с сеткой и
/// зелёным графиком. Повторяет `assets/icon.ico` (тот же рисунок в векторе,
/// см. `build.rs`) — окно, панель задач и трей выглядят одинаково.
fn app_icon() -> egui::IconData {
    const SIZE: usize = 64;
    const SAMPLES: usize = 4;
    const DESIGN: f32 = 256.0;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0.0f32; 3];
            let mut covered = 0usize;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * DESIGN / SIZE as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * DESIGN / SIZE as f32;
                    if let Some(color) = icon_color(px, py) {
                        sum[0] += color[0] as f32;
                        sum[1] += color[1] as f32;
                        sum[2] += color[2] as f32;
                        covered += 1;
                    }
                }
            }
            if covered == 0 {
                continue;
            }
            let total = (SAMPLES * SAMPLES) as f32;
            let idx = (y * SIZE + x) * 4;
            rgba[idx] = (sum[0] / covered as f32).round() as u8;
            rgba[idx + 1] = (sum[1] / covered as f32).round() as u8;
            rgba[idx + 2] = (sum[2] / covered as f32).round() as u8;
            rgba[idx + 3] = (covered as f32 / total * 255.0).round() as u8;
        }
    }

    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

/// Цвет иконки в точке дизайна 256×256 или `None` вне скруглённой плитки.
fn icon_color(px: f32, py: f32) -> Option<[u8; 3]> {
    let x = px - 128.0;
    let y = py - 128.0;
    if round_box(x, y, 120.0, 120.0, 54.0) > 0.0 {
        return None;
    }
    if round_box(x, y, 112.0, 112.0, 46.0) > 0.0 {
        return Some([12, 39, 84]); // тёмно-синяя окантовка плитки
    }
    let t = ((px + py - 32.0) / 448.0).clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    let bg = [lerp(74, 27), lerp(134, 74), lerp(232, 148)];

    let sx = px - 128.0;
    let sy = py - 126.0;
    if round_box(sx, sy, 84.0, 76.0, 18.0) <= 0.0 {
        if round_box(sx, sy, 78.0, 70.0, 13.0) > 0.0 {
            return Some([20, 60, 102]); // рамка экрана
        }
        const GRAPH: [(f32, f32); 7] = [
            (-72.0, 48.0),
            (-44.0, 26.0),
            (-20.0, 42.0),
            (4.0, -24.0),
            (26.0, 10.0),
            (46.0, -14.0),
            (76.0, -48.0),
        ];
        for pair in GRAPH.windows(2) {
            let (ax, ay) = pair[0];
            let (bx, by) = pair[1];
            if segment_dist(sx, sy, ax, ay, bx, by) <= 7.0 {
                return Some([53, 208, 123]); // зелёный график
            }
        }
        let grid_x = (sx + 28.0).abs() <= 1.2 || (sx - 28.0).abs() <= 1.2;
        let grid_y = (sy + 23.0).abs() <= 1.2 || (sy - 23.0).abs() <= 1.2;
        if grid_x || grid_y {
            return Some([24, 58, 90]); // сетка
        }
        return Some([8, 25, 43]); // фон экрана
    }
    Some(bg)
}

/// SDF скруглённого прямоугольника с центром в (0, 0).
fn round_box(x: f32, y: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let qx = x.abs() - half_w + radius;
    let qy = y.abs() - half_h + radius;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - radius
}

/// Расстояние от точки до отрезка.
fn segment_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let cx = ax + dx * t;
    let cy = ay + dy * t;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}
