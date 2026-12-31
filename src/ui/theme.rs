//! Colours, and the small pictures on the buttons.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use hexa_ui::{Palette, SIM};

pub fn get(ctx: &egui::Context) -> Palette {
    Palette::new(&SIM, ctx.global_style().visuals.dark_mode)
}
/// The edge of a mirror.
pub const MIRROR: Color32 = Color32::from_rgb(0xD6, 0xE4, 0xF0);
/// Water, and the lighter middle of each drop.
pub const WATER: [Color32; 2] = [Color32::from_rgb(0x2B, 0x72, 0xB8), Color32::from_rgb(0x45, 0x96, 0xDC)];
pub const FLAME: [Color32; 2] = [Color32::from_rgb(0xF0, 0x7A, 0x2A), Color32::from_rgb(0xFF, 0xD8, 0x6B)];

pub fn on_mac() -> bool {
    #[cfg(target_arch = "wasm32")]
    return super::web::on_mac();
    #[cfg(not(target_arch = "wasm32"))]
    cfg!(target_os = "macos")
}
/// Shortcut names as this system writes them.
pub fn keys(t: &str) -> String {
    if on_mac() { t.replace("Ctrl", "Cmd") } else { t.into() }
}

/// Draws the sign of a tool.
pub fn sign(p: &Painter, r: Rect, name: &str, c: Color32) {
    let s = Stroke::new(1.4, c);
    let k = r.width() / 16.0;
    let at = |x: f32, y: f32| -> Pos2 { pos2(r.left() + k * x, r.top() + k * y) };
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let fill = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(pts.iter().map(|(x, y)| at(*x, *y)).collect(), c, Stroke::NONE));
    };
    let ring = |x: f32, y: f32, r: f32| {
        p.circle_stroke(at(x, y), r * k, s);
    };
    let dot = |x: f32, y: f32, r: f32| {
        p.circle_filled(at(x, y), r * k, c);
    };
    match name {
        "Move" => line(&[(4.0, 2.0), (4.0, 13.0), (7.0, 10.2), (9.0, 14.5), (10.8, 13.6), (8.9, 9.4), (12.8, 9.0), (4.0, 2.0)]),
        "Box" => line(&[(2.0, 3.8), (14.0, 3.8), (14.0, 12.2), (2.0, 12.2), (2.0, 3.8)]),
        "Circle" => ring(8.0, 8.0, 6.0),
        "Gear" => {
            line(&(0..=32).map(|i| {
                let r = if i / 2 % 2 == 0 { 6.6 } else { 4.6 };
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                (8.0 + r * a.cos(), 8.0 + r * a.sin())
            }).collect::<Vec<_>>());
            ring(8.0, 8.0, 1.6);
        }
        "Draw" => line(&[(3.0, 12.0), (2.0, 7.0), (5.0, 2.5), (8.5, 5.0), (12.5, 3.0), (14.0, 8.0), (11.0, 13.0), (7.0, 10.8), (3.0, 12.0)]),
        "Water" => {
            line(&[(8.0, 1.5), (4.4, 7.4), (3.8, 10.0), (4.9, 12.7), (8.0, 14.2), (11.1, 12.7), (12.2, 10.0), (11.6, 7.4), (8.0, 1.5)]);
            line(&[(6.4, 10.2), (7.0, 11.6), (8.4, 12.0)]);
        }
        "Cut" => {
            line(&[(3.0, 2.0), (10.2, 11.0)]);
            line(&[(13.0, 2.0), (5.8, 11.0)]);
            ring(4.6, 12.6, 2.0);
            ring(11.4, 12.6, 2.0);
        }
        "Hinge" => {
            ring(8.0, 8.0, 4.6);
            dot(8.0, 8.0, 1.7);
        }
        "Motor" => {
            p.add(Shape::line((0..=20).map(|i| (-200.0 + i as f32 * 14.0f32).to_radians()).map(|a| at(8.0 + 5.6 * a.cos(), 8.0 + 5.6 * a.sin())).collect(), s));
            line(&[(12.9, 3.2), (13.4, 8.4), (9.4, 6.2)]);
            dot(8.0, 8.0, 1.7);
        }
        "Weld" => {
            line(&[(3.4, 3.4), (12.6, 12.6)]);
            line(&[(12.6, 3.4), (3.4, 12.6)]);
        }
        "Spring" => line(&[(1.0, 8.0), (3.4, 8.0), (4.6, 4.0), (6.8, 12.0), (9.0, 4.0), (11.2, 12.0), (12.4, 8.0), (15.0, 8.0)]),
        "Rope" => {
            line(&[(2.0, 4.0), (3.2, 8.4), (5.6, 11.4), (8.0, 12.2), (10.4, 11.4), (12.8, 8.4), (14.0, 4.0)]);
            dot(2.0, 4.0, 1.6);
            dot(14.0, 4.0, 1.6);
        }
        "Thruster" => {
            line(&[(8.0, 1.0), (11.0, 5.0), (11.0, 9.5), (5.0, 9.5), (5.0, 5.0), (8.0, 1.0)]);
            line(&[(6.0, 11.4), (8.0, 15.0), (10.0, 11.4)]);
        }
        "Pen" => {
            line(&[(2.4, 13.6), (3.4, 9.8), (11.0, 2.2), (13.8, 5.0), (6.2, 12.6), (2.4, 13.6)]);
            line(&[(9.2, 4.0), (12.0, 6.8)]);
        }
        "Laser" => {
            line(&[(1.5, 5.6), (7.0, 5.6), (7.0, 10.4), (1.5, 10.4), (1.5, 5.6)]);
            line(&[(7.0, 8.0), (15.0, 8.0)]);
            line(&[(10.4, 5.0), (12.4, 3.0)]);
            line(&[(10.4, 11.0), (12.4, 13.0)]);
        }
        "Code" => {
            line(&[(5.0, 3.6), (1.2, 8.0), (5.0, 12.4)]);
            line(&[(11.0, 3.6), (14.8, 8.0), (11.0, 12.4)]);
            line(&[(9.4, 2.4), (6.6, 13.6)]);
        }
        "Play" => fill(&[(4.0, 2.4), (13.4, 8.0), (4.0, 13.6)]),
        "Pause" => {
            for x in [3.6, 9.6] {
                p.rect_filled(Rect::from_min_size(at(x, 2.8), vec2(3.0, 10.4) * k), 1.0, c);
            }
        }
        "Reset" => {
            fill(&[(13.4, 2.8), (13.4, 13.2), (5.2, 8.0)]);
            p.rect_filled(Rect::from_min_size(at(2.4, 2.8), vec2(2.2, 10.4) * k), 1.0, c);
        }
        "Step" => {
            fill(&[(2.6, 2.8), (10.8, 8.0), (2.6, 13.2)]);
            p.rect_filled(Rect::from_min_size(at(11.4, 2.8), vec2(2.2, 10.4) * k), 1.0, c);
        }
        _ => {}
    }
}
