//! The user interface.

pub mod app;
pub mod code;
pub mod dialogs;
#[cfg(not(target_arch = "wasm32"))]
pub mod gpu;
pub mod motion;
pub mod panels;
#[cfg(not(target_arch = "wasm32"))]
pub mod recovery;
pub mod theme;
pub mod viewport;
#[cfg(target_arch = "wasm32")]
pub mod web;

use crate::sim::KEYS;
use app::{App, Next, Tool};
use eframe::egui::{self, Event, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, ViewportCommand};

pub struct Gui {
    pub app: App,
    title: String,
    dark: Option<Option<bool>>,
    /// Counts presses of the pointer, to tell one drag from the next.
    presses: u64,
}

impl Gui {
    pub fn new(cc: &eframe::CreationContext, app: App) -> Gui {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(hexa_ui::fonts());
        hexa_ui::install(ctx, &hexa_ui::SIM);
        hexa_ui::motion(ctx, app.animated());
        Gui { app, title: String::new(), dark: None, presses: 0 }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let app = &mut self.app;
        app.now = ctx.input(|i| i.time);
        let on = app.animated();
        if (ctx.global_style().animation_time > 0.0) != on {
            hexa_ui::motion(&ctx, on);
        }
        if self.dark != Some(app.settings.dark) {
            self.dark = Some(app.settings.dark);
            ctx.set_theme(match app.settings.dark {
                None => egui::ThemePreference::System,
                Some(true) => egui::ThemePreference::Dark,
                Some(false) => egui::ThemePreference::Light,
            });
        }
        if ctx.input(|i| i.viewport().close_requested()) && !app.quit {
            app.commit(None);
            if app.dirty() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                app.guard(Next::Quit);
            } else {
                app.quit = true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        web::update(app, &ctx);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().cloned()) {
            app.arrive(f.path(), true);
        }
        if let Some((_, end)) = &app.toast {
            let left = (*end - app.now) as f32;
            if left < 0.0 { app.toast = None } else { ctx.request_repaint_after_secs(left + 0.05) }
        }
        app.autosave();
        if app.dirty() && app.recovery.is_some() {
            ctx.request_repaint_after_secs(10.0);
        }
        if app.dialog == dialogs::Dialog::None && !egui::Popup::is_any_open(&ctx) {
            keys(app, &ctx);
        } else {
            app.input = Default::default();
        }

        let p = theme::get(&ctx);
        let bar = |x: i8, y: i8| Frame::new().inner_margin(Margin::symmetric(x, y)).fill(p.panel);
        hexa_ui::follow_touch(&ctx);
        hexa_ui::strip(ui, &hexa_ui::SIM);
        app.narrow = hexa_ui::narrow(&ctx);
        if app.narrow {
            // A phone: the scene stays in sight, and the properties cover its lower part.
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| hexa_ui::swipe(ui, "menu", |ui| panels::menu(app, ui)));
            Panel::bottom("time").frame(bar(8, 0)).exact_size(46.0).show(ui, |ui| panels::bar(app, ui));
            Panel::bottom("tools").frame(bar(6, 4)).show(ui, |ui| hexa_ui::swipe(ui, "tools", |ui| panels::toolbar(app, ui)));
            if app.code {
                Panel::bottom("code").frame(bar(8, 6)).exact_size(ctx.content_rect().height() * 0.5).resizable(false).show(ui, |ui| code::show(app, ui));
            } else if app.sheet {
                Panel::bottom("sheet").frame(bar(12, 8)).exact_size(ctx.content_rect().height() * 0.4).resizable(false).show(ui, |ui| panels::properties(app, ui));
            }
        } else {
            Panel::top("menu").frame(bar(6, 2)).show(ui, |ui| panels::menu(app, ui));
            Panel::top("tools").frame(bar(6, 4)).show(ui, |ui| panels::toolbar(app, ui));
            Panel::bottom("time").frame(bar(8, 0)).exact_size(42.0).show(ui, |ui| panels::bar(app, ui));
            if app.code {
                Panel::left("code").frame(bar(8, 6)).default_size(400.0).size_range(260.0..=800.0).show(ui, |ui| code::show(app, ui));
            }
            Panel::right("properties").frame(bar(10, 8)).default_size(250.0).size_range(220.0..=420.0).show(ui, |ui| panels::properties(app, ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| viewport::show(app, ui));
        dialogs::show(app, &ctx);
        #[cfg(target_arch = "wasm32")]
        web::can_go_back(app.dialog != dialogs::Dialog::None || (app.narrow && (app.sheet || app.code)) || egui::Popup::is_any_open(&ctx));

        if ctx.input(|i| i.pointer.any_pressed()) {
            self.presses += 1;
        }
        let held = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let key = match ctx.memory(|m| m.focused()) {
            Some(f) if ctx.text_edit_focused() => Some(f.value()),
            _ if held => Some(self.presses),
            _ => None,
        };
        app.commit(key);
        if app.playing {
            app.advance(ctx.input(|i| i.stable_dt));
            ctx.request_repaint();
        }
        app.store_settings();
        #[cfg(target_arch = "wasm32")]
        if let Some(kinds) = app.pick.take() {
            web::pick(&ctx, kinds);
        }
        let t = app.title();
        if t != self.title {
            #[cfg(target_arch = "wasm32")]
            web::state(&t, app.dirty());
            ctx.send_viewport_cmd(ViewportCommand::Title(t.clone()));
            self.title = t;
        }
        if app.quit {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for Gui {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// Runs shortcuts. Those without Ctrl only work while nothing is typed.
fn keys(app: &mut App, ctx: &egui::Context) {
    app.input.held = 0;
    let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
    let (ctrl, shift) = (Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT);
    if hit(shift, Key::S) {
        app.save(true);
    }
    if hit(ctrl, Key::S) {
        app.save(false);
    }
    if hit(ctrl, Key::O) {
        app.guard(Next::Open(None));
    }
    if hit(ctrl, Key::N) {
        app.guard(Next::New);
    }
    if hit(Modifiers::NONE, Key::F1) {
        app.dialog = dialogs::Dialog::Help;
    }
    if hit(ctrl, Key::E) {
        app.code = !app.code;
    }
    if ctx.text_edit_focused() {
        app.input = Default::default();
        return;
    }
    if hit(shift, Key::Z) || hit(ctrl, Key::Y) {
        app.undo(false);
    }
    if hit(ctrl, Key::Z) {
        app.undo(true);
    }
    if hit(ctrl, Key::D) {
        app.duplicate();
    }
    if hit(ctrl, Key::A) {
        app.choose_all();
    }
    if hit(ctrl, Key::R) {
        app.reset();
    }
    // The system turns Ctrl+C and Ctrl+V into these.
    let (copy, cut, paste) = ctx.input(|i| (i.events.contains(&Event::Copy), i.events.contains(&Event::Cut), i.events.iter().any(|e| matches!(e, Event::Paste(_)))));
    if copy || cut {
        app.copy();
        if app.some() {
            // An empty clipboard would give no Paste.
            ctx.copy_text("HexaSim".into());
        }
    }
    if cut {
        app.delete();
    }
    if paste || hit(ctrl, Key::V) {
        app.paste(None);
    }
    // Before the letters, because these may be held.
    app.input.down = ctx.input(|i| i.key_down(Key::ArrowDown));
    (app.input.turn, app.input.up) = ctx.input(|i| ((i.key_down(Key::ArrowRight) as i32 - i.key_down(Key::ArrowLeft) as i32) as f32, i.key_down(Key::ArrowUp)));
    // Keys that the code asks for belong to the scene and do nothing else.
    let mut own = vec![];
    if app.playing {
        for name in &KEYS[4..] {
            if app.wants(name) && let Some(k) = Key::from_name(&(name[..1].to_uppercase() + &name[1..])) {
                own.push(k);
                if ctx.input(|i| i.key_down(k)) {
                    app.input.held |= crate::sim::key(name).unwrap_or(0);
                }
            }
        }
    }
    let hit = |k| !own.contains(&k) && hit(Modifiers::NONE, k);
    if hit(Key::Space) {
        app.play(!app.playing);
    }
    if hit(Key::Delete) || hit(Key::Backspace) {
        app.delete();
    }
    if hit(Key::F) {
        app.fit = true;
    }
    use Key::*;
    let tools = [Num1, Num2, Num3, G, Num4, Num5, Num6, H, M, W, S, R, T, P, L];
    for (k, t) in tools.into_iter().zip(panels::TOOLS.iter().copied().flatten()) {
        if hit(k) {
            app.tool = t.0;
        }
    }
    if app.narrow && (app.sheet || app.code) && hit(Key::Escape) {
        (app.sheet, app.code) = (false, false);
    } else if hit(Key::Escape) {
        if app.act.take().is_none() && app.tool == Tool::Move {
            (app.chosen, app.link) = (vec![], None);
        }
        app.tool = Tool::Move;
    }
}
