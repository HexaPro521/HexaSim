//! The code of a scene: the editor, what went wrong, what was printed, and the list of commands.

use super::app::App;
use super::theme;
use crate::script::COMMANDS;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, ScrollArea, TextEdit, TextFormat, Ui, text::LayoutJob, vec2};

const SIZE: f32 = 13.0;
const WORDS: [&str; 19] = ["let", "const", "if", "else", "for", "in", "while", "loop", "fn", "return", "break", "continue", "true", "false", "switch", "do", "until", "this", "is"];

/// Text, words of the language, commands of HexaSim, numbers, texts, notes.
struct Tint([Color32; 6]);
impl Tint {
    fn new(ui: &Ui) -> Tint {
        let p = theme::get(ui.ctx());
        let c = |dark: [u8; 3], light: [u8; 3]| {
            let c = if ui.visuals().dark_mode { dark } else { light };
            Color32::from_rgb(c[0], c[1], c[2])
        };
        Tint([p.text, c([0xC6, 0x9B, 0xF2], [0x7B, 0x2F, 0xBE]), c([0x7C, 0xB8, 0xF0], [0x1B, 0x62, 0xB0]), c([0xF0, 0xB0, 0x72], [0xA8, 0x55, 0x00]), c([0x9C, 0xCF, 0x84], [0x2E, 0x7A, 0x1E]), ui.visuals().weak_text_color()])
    }
}
fn known(word: &str) -> bool {
    COMMANDS[..5].iter().flat_map(|c| c.1).any(|(c, _)| c.starts_with(word) && c[word.len()..].starts_with('(')) || matches!(word, "kick" | "push")
}
/// Cuts the code into coloured pieces.
fn colored(code: &str, t: &Tint) -> LayoutJob {
    let mut job = LayoutJob::default();
    let b = code.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let from = i;
        let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 128;
        let kind = if b[i..].starts_with(b"//") {
            i += code[i..].find('\n').unwrap_or(b.len() - i);
            5
        } else if b[i..].starts_with(b"/*") {
            i += code[i..].find("*/").map_or(b.len() - i, |n| n + 2);
            5
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            while !code.is_char_boundary(i) {
                i += 1;
            }
            4
        } else if b[i].is_ascii_digit() {
            while i < b.len() && (word(b[i]) || (b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit))) {
                i += 1;
            }
            3
        } else if word(b[i]) {
            while i < b.len() && word(b[i]) {
                i += 1;
            }
            let w = &code[from..i];
            if WORDS.contains(&w) { 1 } else if known(w) { 2 } else { 0 }
        } else {
            while i < b.len() && !word(b[i]) && b[i] != b'"' && !b[i..].starts_with(b"//") && !b[i..].starts_with(b"/*") {
                i += 1;
            }
            0
        };
        job.append(&code[from..i], 0.0, TextFormat::simple(FontId::monospace(SIZE), t.0[kind]));
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let pal = theme::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new("Code").font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Close").clicked() {
                app.code = false;
            }
            ui.selectable_value(&mut app.commands, true, "Commands");
            ui.selectable_value(&mut app.commands, false, "Editor");
        });
    });
    ui.add_space(2.0);
    if app.commands {
        commands(ui);
        return;
    }
    let below = if app.fault.is_some() || !app.said.is_empty() { (ui.available_height() * 0.3).clamp(48.0, 150.0) } else { 0.0 };
    let tint = Tint::new(ui);
    let mut code = app.doc.code.clone();
    let lines = code.split('\n').count();
    let gutter = 14.0 + 8.0 * lines.max(10).ilog10() as f32 + 8.0;
    let bad = app.fault.as_ref().and_then(|f| f.line);
    let size = vec2(ui.available_width(), (ui.available_height() - below).max(40.0));
    egui::Frame::new().fill(pal.bg).corner_radius(4).show(ui, |ui| {
        ui.set_min_size(size);
        ScrollArea::both().id_salt("code").max_height(size.y).auto_shrink([false, false]).show(ui, |ui| {
            let mut layout = |ui: &Ui, t: &dyn egui::TextBuffer, _: f32| ui.fonts_mut(|f| f.layout_job(colored(t.as_str(), &tint)));
            let edit = TextEdit::multiline(&mut code)
                .id(egui::Id::unique("code"))
                .code_editor()
                .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: gutter as i8, right: 8, top: 6, bottom: 6 }))
                .hint_text("circle(0, 5, 0.5);\n\non_click(|x, y| {\n    box(x, y, 1, 1);\n});")
                .desired_width(f32::INFINITY)
                .min_size(size)
                .layouter(&mut layout);
            let out = edit.show(ui);
            out.response.ctx.accesskit_node_builder(out.response.id, |a| a.set_label("Code of the scene"));
            // Numbers of the lines.
            let mut n = 1;
            let mut first = true;
            for row in &out.galley.rows {
                let y = out.galley_pos.y + row.pos.y;
                if first {
                    let hit = bad == Some(n);
                    if hit {
                        ui.painter().rect_filled(Rect::from_min_size(Pos2::new(ui.clip_rect().left(), y), vec2(ui.clip_rect().width(), row.size.y)), 0.0, pal.error.gamma_multiply(0.18));
                    }
                    let c = if hit { pal.error } else { ui.visuals().weak_text_color().gamma_multiply(0.7) };
                    ui.painter().text(Pos2::new(out.galley_pos.x - 8.0, y), egui::Align2::RIGHT_TOP, n, FontId::monospace(SIZE - 1.0), c);
                }
                first = row.ends_with_newline;
                n += first as usize;
            }
        });
    });
    if code != app.doc.code {
        // New code belongs to the scene before Play, not to what is left of a run.
        app.reset();
        app.fault = None;
        if code.len() <= crate::model::MAX_CODE {
            app.doc.code = code;
        } else {
            app.say("This is too much code");
        }
    }
    if below > 0.0 {
        ScrollArea::vertical().id_salt("said").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            for s in &app.said {
                ui.label(RichText::new(s).monospace().size(12.0));
            }
            if let Some(f) = &app.fault {
                let t = f.line.map_or(f.text.clone(), |l| format!("Line {l}: {}", f.text));
                ui.label(RichText::new(t).color(pal.error));
            }
        });
    }
}

fn commands(ui: &mut Ui) {
    ScrollArea::vertical().id_salt("commands").auto_shrink([false, false]).show(ui, |ui| {
        ui.label(RichText::new("The code runs when you press Play. The scenes at the end of the Scenes menu are examples. The language is Rhai.").weak());
        for (group, all) in COMMANDS {
            ui.add_space(8.0);
            ui.label(RichText::new(*group).font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
            for (c, what) in *all {
                ui.add_space(2.0);
                ui.label(RichText::new(*c).monospace().size(12.0).color(theme::get(ui.ctx()).accent));
                ui.label(RichText::new(*what).weak().small());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colouring_keeps_every_letter() {
        let t = Tint([Color32::WHITE; 6]);
        for code in ["", "let a = \"é\\\"x\"; // ö\n/* b */ circle(1.5, 0..3)", "\"open", "\"\\", "/* open", "é = \"\\é", "a/b"] {
            assert_eq!(colored(code, &t).text, code);
        }
        assert!(known("circle") && known("random") && !known("circ") && !known("n"));
    }
}
