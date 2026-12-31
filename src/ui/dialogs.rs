//! Questions, messages and help.

use super::app::{App, Next};
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
use super::theme;
#[cfg(target_arch = "wasm32")]
use super::web::Recovery;
use eframe::egui::{self, Id, Key, Modal, RichText, Ui};
use hexa_ui::{SIM, primary};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Dialog {
    #[default]
    None,
    Message(String),
    Unsaved(Next),
    Recover(Vec<PathBuf>),
    Help,
}

const HELP: &[(&str, &str)] = &[
    ("Start and stop", "Space"),
    ("Back to the start", "Ctrl+R"),
    ("Pull things while it runs", "Drag with Move"),
    ("Drive motors, use thrusters", "Left and right arrow keys, up arrow key"),
    ("Move the view", "Drag with the right or middle button"),
    ("Zoom", "Mouse wheel"),
    ("Show everything", "F"),
    ("Tools", "1 to 6, G, H, M, W, S, R, T, P, L"),
    ("Choose several", "Shift and click, or drag a box"),
    ("Square instead of a box", "Hold Shift"),
    ("Without the grid", "Hold Alt"),
    ("Code of the scene", "Ctrl+E"),
    ("Undo, redo", "Ctrl+Z, Ctrl+Y"),
    ("Copy, paste, duplicate, delete", "Ctrl+C, Ctrl+V, Ctrl+D, Delete"),
    ("New, open, save, save as", "Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S"),
];

pub fn show(app: &mut App, ctx: &egui::Context) {
    let d = app.dialog.clone();
    if d == Dialog::None {
        return;
    }
    let r = Modal::new(Id::unique("dialog")).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(16)).show(ctx, |ui| {
        ui.set_max_width(hexa_ui::fit(ui.ctx(), 460.0));
        match &d {
            Dialog::Message(t) => {
                ui.label(t);
                ui.add_space(10.0);
                if primary(ui, &SIM, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::Unsaved(next) => {
                ui.heading("Save your changes?");
                ui.label(format!("{} has changes that are not saved.", app.name()));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if primary(ui, &SIM, "Save").clicked() {
                        app.dialog = Dialog::None;
                        if app.save(false) {
                            app.go(next.clone());
                        }
                    }
                    if ui.button("Don't save").clicked() {
                        app.go(next.clone());
                    }
                    if ui.button("Cancel").clicked() {
                        app.dialog = Dialog::None;
                    }
                });
            }
            Dialog::Recover(files) => recover(app, ui, files),
            Dialog::Help => {
                ui.heading("Mouse and keys");
                ui.add_space(4.0);
                let narrow = hexa_ui::narrow(ui.ctx());
                egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() * 0.6).show(ui, |ui| {
                    egui::Grid::new("help").num_columns(if narrow { 1 } else { 2 }).spacing([24.0, 6.0]).show(ui, |ui| {
                        for (what, how) in HELP {
                            ui.label(*what);
                            if narrow {
                                ui.end_row();
                            }
                            ui.label(RichText::new(theme::keys(how)).weak());
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Saving keeps the scene as it was before Play, unless you changed it while it ran.").weak());
                ui.label(RichText::new(format!("HexaSim {}  ·  {}", env!("CARGO_PKG_VERSION"), app.graphics)).weak().small());
                ui.add_space(8.0);
                if primary(ui, &SIM, "Close").clicked() {
                    app.dialog = Dialog::None;
                }
            }
            Dialog::None => {}
        }
    });
    // Left work must be kept or thrown away on purpose.
    if r.should_close() && app.dialog == d && !matches!(d, Dialog::Recover(_)) {
        app.dialog = Dialog::None;
    }
}

fn recover(app: &mut App, ui: &mut Ui, files: &[PathBuf]) {
    ui.heading("Recover unsaved work?");
    ui.label("HexaSim did not close normally. This work was not saved:");
    ui.add_space(6.0);
    let mut left = files.to_vec();
    let mut open = None;
    for f in files {
        ui.horizontal(|ui| {
            ui.label(Recovery::time(f).unwrap_or_else(|| "Unknown time".into()));
            // One document fits into a window, so the others stay for the next start.
            if primary(ui, &SIM, "Open").clicked() {
                open = Some(f.clone());
            }
            if ui.button("Delete").clicked() {
                Recovery::discard(f);
                left.retain(|x| x != f);
            }
        });
    }
    ui.add_space(8.0);
    let later = ui.button("Later").clicked();
    if let Some(f) = open {
        app.dialog = Dialog::None;
        app.recover(&f);
    } else if later || left.is_empty() {
        app.dialog = Dialog::None;
    } else {
        app.dialog = Dialog::Recover(left);
    }
}
