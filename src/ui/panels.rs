//! Menus, the toolbar, the properties on the right, and the bar that runs time.

use super::app::{App, GRAPH, Next, Tool};
use super::dialogs::Dialog;
use super::theme::{self, keys};
use crate::model::*;
use crate::scenes;
use eframe::egui::{self, Align, Button, Color32, DragValue, FontId, Layout, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Shape, Slider, Stroke, Ui, WidgetInfo, vec2};
use hexa_ui::{SIM, primary_sized};
use std::ops::RangeInclusive;

fn item(ui: &mut Ui, on: bool, name: &str, key: &str) -> bool {
    ui.add_enabled(on, Button::new(name).shortcut_text(keys(key))).clicked()
}

pub fn menu(app: &mut App, ui: &mut Ui) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            if item(ui, true, "New", "Ctrl+N") {
                app.guard(Next::New);
            }
            if item(ui, true, "Open…", "Ctrl+O") {
                app.guard(Next::Open(None));
            }
            if item(ui, true, "Save", "Ctrl+S") {
                app.save(false);
            }
            if item(ui, true, "Save as…", "Ctrl+Shift+S") {
                app.save(true);
            }
            if cfg!(not(target_arch = "wasm32")) {
                ui.separator();
                if item(ui, true, "Quit", "") {
                    app.guard(Next::Quit);
                }
            }
        });
        ui.menu_button("Edit", |ui| {
            if item(ui, app.can_undo(), "Undo", "Ctrl+Z") {
                app.undo(true);
            }
            if item(ui, app.can_redo(), "Redo", "Ctrl+Y") {
                app.undo(false);
            }
            ui.separator();
            if item(ui, app.some(), "Copy", "Ctrl+C") {
                app.copy();
            }
            if item(ui, true, "Paste", "Ctrl+V") {
                app.paste(None);
            }
            if item(ui, app.some(), "Duplicate", "Ctrl+D") {
                app.duplicate();
            }
            if item(ui, app.some(), "Delete", "Delete") {
                app.delete();
            }
            ui.separator();
            if item(ui, true, "Select all", "Ctrl+A") {
                app.choose_all();
            }
            if item(ui, !app.doc.water.is_empty(), "Remove all water", "") {
                app.doc.water.clear();
            }
        });
        ui.menu_button("Scenes", |ui| {
            for (i, (name, _)) in scenes::ALL.iter().enumerate() {
                if item(ui, true, name, "") {
                    app.guard(Next::Scene(i));
                }
            }
        });
        ui.menu_button("View", |ui| {
            if item(ui, true, "Show everything", "F") {
                app.fit = true;
            }
            if item(ui, true, if app.code { "Hide the code" } else { "Show the code" }, "Ctrl+E") {
                app.code = !app.code;
            }
            ui.separator();
            ui.checkbox(&mut app.settings.grid, "Grid");
            ui.checkbox(&mut app.settings.snap, "Snap to the grid");
            ui.checkbox(&mut app.settings.arrows, "Arrows for speed");
            ui.checkbox(&mut app.settings.sound, "Sounds");
            ui.separator();
            ui.menu_button("Theme", |ui| {
                for (name, v) in [("Dark", Some(true)), ("Light", Some(false)), ("Like the system", None)] {
                    ui.radio_value(&mut app.settings.dark, v, name);
                }
            });
            let mut on = app.animated();
            if ui.checkbox(&mut on, "Animations").changed() {
                app.settings.motion = Some(on);
            }
        });
        ui.menu_button("Help", |ui| {
            if item(ui, true, "Mouse and keys", "F1") {
                app.dialog = Dialog::Help;
            }
        });
        if app.narrow {
            ui.separator();
            if ui.add_enabled(app.can_undo(), Button::new("Undo")).clicked() {
                app.undo(true);
            }
            if ui.add_enabled(app.can_redo(), Button::new("Redo")).clicked() {
                app.undo(false);
            }
            if ui.add_enabled(app.some(), Button::new("Delete")).clicked() {
                app.delete();
            }
        }
    });
}

/// A button with a picture above its name.
fn tile(ui: &mut Ui, sign: &str, tip: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(sign.into(), FontId::proportional(11.5), Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2((g.size().x + 14.0).max(46.0), 42.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, sign));
    let v = ui.style().interact(&resp);
    let c = v.text_color();
    let fill = if on { Some(ui.visuals().selection.bg_fill) } else { (resp.hovered() || resp.has_focus()).then_some(v.weak_bg_fill) };
    if let Some(f) = fill {
        ui.painter().rect_filled(r, 6.0, f);
    }
    theme::sign(ui.painter(), Rect::from_center_size(Pos2::new(r.center().x, r.top() + 14.0), vec2(18.0, 18.0)), sign, c);
    ui.painter().galley_with_override_text_color(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 25.0), g, c);
    resp.on_hover_text(keys(tip))
}

pub const TOOLS: [&[(Tool, &str, &str)]; 3] = [
    &[
        (Tool::Move, "Move", "Choose and move. While it runs: pull things. (1)"),
        (Tool::Box, "Box", "Drag from corner to corner. Shift makes a square. (2)"),
        (Tool::Circle, "Circle", "Drag from the middle (3)"),
        (Tool::Gear, "Gear", "Drag from the middle. It hangs on an axle and fits into a gear next to it. (G)"),
        (Tool::Draw, "Draw", "Draw any shape by hand (4)"),
        (Tool::Water, "Water", "Hold to pour water (5)"),
        (Tool::Cut, "Cut", "Drag a line through bodies to cut them (6)"),
    ],
    &[
        (Tool::Hinge, "Hinge", "Click where two bodies lie over each other. On a single body it hangs on the background. (H)"),
        (Tool::Motor, "Motor", "A hinge that turns by itself or with the arrow keys. Click the middle of a gear or wheel to drive it. (M)"),
        (Tool::Weld, "Weld", "Holds two bodies together, or one to the background (W)"),
        (Tool::Spring, "Spring", "Drag from one body to another, or to the background (S)"),
        (Tool::Rope, "Rope", "Drag from one body to another, or to the background (R)"),
    ],
    &[
        (Tool::Thruster, "Thruster", "Click a body that should be pushed (T)"),
        (Tool::Pen, "Pen", "Click a body: a line shows where this point goes (P)"),
        (Tool::Laser, "Laser", "Click a body: it shines from there. Bodies can be mirrors or glass. (L)"),
    ],
];

pub fn toolbar(app: &mut App, ui: &mut Ui) {
    // On a phone the tools are in one line that can be swiped.
    let line = Layout::left_to_right(Align::Center).with_main_wrap(!app.narrow);
    ui.with_layout(line, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (i, set) in TOOLS.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            for (t, name, tip) in *set {
                if tile(ui, name, tip, app.tool == *t).clicked() {
                    app.tool = *t;
                }
            }
        }
        if !app.narrow {
            ui.separator();
            if tile(ui, "Code", "Make things happen with a few lines of code (Ctrl+E)", app.code).clicked() {
                app.code = !app.code;
            }
        }
    });
}

/// For screen readers.
fn named(r: &Response, name: &str) {
    r.ctx.accesskit_node_builder(r.id, |a| a.set_label(name));
}
fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(92.0, ui.spacing().interact_size.y), Sense::hover());
        ui.painter().with_clip_rect(r).text(r.left_center(), egui::Align2::LEFT_CENTER, name, FontId::proportional(13.0), ui.visuals().weak_text_color());
        add(ui);
    });
}
fn head(ui: &mut Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(t).font(FontId::new(13.0, egui::FontFamily::Name(hexa_ui::BOLD.into()))));
}
/// A number that can be dragged or typed.
fn num(ui: &mut Ui, name: &str, v: &mut f32, unit: &str, range: RangeInclusive<f32>) -> bool {
    let mut hit = false;
    row(ui, name, |ui| {
        let speed = (v.abs() * 0.01).max(0.01);
        let r = ui.add_sized([ui.available_width(), 22.0], DragValue::new(v).speed(speed).range(range).max_decimals(2).suffix(unit).update_while_editing(false));
        named(&r, name);
        hit = r.changed();
    });
    hit
}
/// The same number of several bodies. The first one is shown.
fn each(ui: &mut Ui, all: &mut [&mut Body], name: &str, unit: &str, range: RangeInclusive<f32>, at: impl Fn(&mut Body) -> &mut f32) {
    let mut v = *at(all[0]);
    if num(ui, name, &mut v, unit, range) {
        all.iter_mut().for_each(|b| *at(b) = v);
    }
}
fn tick(ui: &mut Ui, all: &mut [&mut Body], name: &str, tip: &str, at: impl Fn(&mut Body) -> &mut bool) {
    let mut v = *at(all[0]);
    if ui.checkbox(&mut v, name).on_hover_text(tip).changed() {
        all.iter_mut().for_each(|b| *at(b) = v);
    }
}
fn degrees(ui: &mut Ui, name: &str, v: &mut f32) -> bool {
    let mut d = v.to_degrees();
    let hit = num(ui, name, &mut d, "°", -3600.0..=3600.0);
    if hit {
        *v = d.to_radians();
    }
    hit
}
/// `there`: which numbers of buttons the scene has.
fn runs(ui: &mut Ui, v: &mut Runs, key: &str, there: &[bool; 10]) {
    row(ui, "Works", |ui| {
        ui.selectable_value(v, Runs::Always, "Always");
        ui.selectable_value(v, Runs::Keys, key);
        let on = matches!(v, Runs::Button(_));
        if ui.selectable_label(on, "Button").on_hover_text("While something touches a body that is a button").clicked() && !on {
            *v = Runs::Button(1);
        }
    });
    if let Runs::Button(n) = v {
        whole(ui, "Which button", n, 1);
        let t = match there.get(*n as usize) {
            Some(true) => format!("Runs while something touches a body with the button number {n}."),
            _ => format!("No body is button {n} yet. Click a body and set its Button number to {n}: this then runs while something touches it."),
        };
        ui.label(RichText::new(t).small().weak());
    }
}
/// The number of a button, 1 to 9. With `least` 0 there can be none.
fn whole(ui: &mut Ui, name: &str, v: &mut u8, least: u8) -> bool {
    let mut hit = false;
    row(ui, name, |ui| {
        let d = DragValue::new(v).speed(0.05).range(least..=9).update_while_editing(false).custom_formatter(|n, _| if n < 0.5 { "None".into() } else { format!("{n:.0}") });
        let r = ui.add_sized([ui.available_width(), 22.0], d);
        named(&r, name);
        hit = r.changed();
    });
    hit
}

pub fn properties(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.link.is_some() {
            link(app, ui);
        } else if app.chosen.is_empty() {
            world(app, ui);
        } else {
            bodies(app, ui);
        }
    });
}

fn world(app: &mut App, ui: &mut Ui) {
    if app.narrow {
        head(ui, "Time");
        num(ui, "Speed", &mut app.speed, "×", 0.1..=3.0);
    }
    head(ui, "World");
    num(ui, "Gravity", &mut app.doc.gravity.y, " m/s²", -100.0..=100.0);
    ui.horizontal_wrapped(|ui| {
        for (name, g) in [("Earth", -9.81), ("Moon", -1.62), ("Jupiter", -24.8), ("None", 0.0)] {
            if ui.selectable_label(app.doc.gravity.y == g, name).clicked() {
                app.doc.gravity.y = g;
            }
        }
    });
    num(ui, "Sideways pull", &mut app.doc.gravity.x, " m/s²", -100.0..=100.0);
    num(ui, "Air drag", &mut app.doc.air, "", 0.0..=20.0);
    ui.scope(|ui| num(ui, "Attraction", &mut app.doc.attract, "", -100.0..=100.0)).response.on_hover_text("Bodies pull each other like planets. Heavy ones pull more. Below zero they push each other away.");
    head(ui, "Contents");
    let n = app.doc.bodies.iter().filter(|b| !b.ground()).count();
    ui.label(RichText::new(format!("{n} bodies, {} connections, {} drops of water", app.doc.links.len(), app.doc.water.len())).weak());
    if !app.doc.bodies.iter().any(Body::ground) && ui.button("Add ground").clicked() {
        let g = Document::default().bodies.remove(0);
        app.doc.add(g);
        let g = app.doc.bodies.pop().unwrap();
        app.doc.bodies.insert(0, g);
    }
    head(ui, "New bodies");
    look(ui, &mut [&mut app.style]);
}

/// What light does at these bodies.
fn light(ui: &mut Ui, all: &mut [&mut Body]) {
    row(ui, "Light", |ui| {
        let mut v = all[0].light;
        for (l, name) in [(Light::Stops, "Stops"), (Light::Mirrors, "Mirror"), (Light::Passes, "Glass")] {
            if ui.selectable_value(&mut v, l, name).changed() {
                all.iter_mut().for_each(|b| b.light = l);
            }
        }
    });
}

/// Material and colour.
fn look(ui: &mut Ui, all: &mut [&mut Body]) {
    let is = |b: &Body, m: &(&str, f32, f32, f32)| (b.density, b.friction, b.bounce) == (m.1, m.2, m.3);
    row(ui, "Material", |ui| {
        let now = MATERIALS.iter().find(|m| is(all[0], m)).map_or("Own", |m| m.0);
        let c = egui::ComboBox::from_id_salt("material").selected_text(now).width(ui.available_width()).show_ui(ui, |ui| {
            for m in &MATERIALS {
                if ui.selectable_label(is(all[0], m), m.0).clicked() {
                    all.iter_mut().for_each(|b| b.made_of(m));
                }
            }
        });
        named(&c.response, "Material");
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (i, c) in COLORS.into_iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Colour {}", i + 1)));
            ui.painter().rect_filled(r.shrink(2.0), 4.0, Color32::from_rgb(c[0], c[1], c[2]));
            if all[0].color == c {
                ui.painter().rect_stroke(r, 5.0, Stroke::new(1.5, ui.visuals().text_color()), egui::StrokeKind::Inside);
            }
            if resp.clicked() {
                all.iter_mut().for_each(|b| b.color = c);
            }
        }
        let mut c = all[0].color;
        let r = ui.color_edit_button_srgb(&mut c).on_hover_text("Any colour");
        named(&r, "Any colour");
        if r.changed() {
            all.iter_mut().for_each(|b| b.color = c);
        }
    });
}

fn bodies(app: &mut App, ui: &mut Ui) {
    let chosen = app.chosen.clone();
    let mut all: Vec<&mut Body> = app.doc.bodies.iter_mut().filter(|b| chosen.contains(&b.id)).collect();
    if all.is_empty() {
        return;
    }
    let ground = all.iter().any(|b| b.ground());
    let one = all.len() == 1;
    let name = match &all[0].form {
        _ if !one => format!("{} bodies", all.len()),
        Form::Circle { .. } => "Circle".into(),
        Form::Box { .. } => "Box".into(),
        Form::Poly(_) => "Shape".into(),
        Form::Gear { .. } => "Gear".into(),
        Form::Ground => "Ground".into(),
    };
    head(ui, &name);
    if one {
        row(ui, "Name", |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut all[0].name).char_limit(60).hint_text("For the code").desired_width(f32::INFINITY));
            named(&r, "Name");
        });
    }
    look(ui, &mut all);
    if !ground {
        tick(ui, &mut all, "Fixed in place", "It never moves", |b| &mut b.fixed);
        tick(ui, &mut all, "Touches other things", "Without this, only the ground stops it", |b| &mut b.solid);
    }
    light(ui, &mut all);
    head(ui, "Surface and weight");
    if !ground {
        each(ui, &mut all, "Density", " kg/m²", 1.0..=100_000.0, |b| &mut b.density);
    }
    each(ui, &mut all, "Friction", "", 0.0..=5.0, |b| &mut b.friction);
    each(ui, &mut all, "Bounce", "", 0.0..=1.0, |b| &mut b.bounce);
    each(ui, &mut all, "Belt", " m/s", -20.0..=20.0, |b| &mut b.belt);
    if !ground {
        each(ui, &mut all, "Shatters at", " m/s", 0.0..=100.0, |b| &mut b.brittle);
        let mut k = all[0].button;
        if whole(ui, "Button number", &mut k, 0) {
            all.iter_mut().for_each(|b| b.button = k);
        }
        if all[0].button > 0 {
            ui.label(RichText::new("Motors and thrusters that listen to this number work while something touches it. Fixed and without touching other things, it lets them through.").small().weak());
        }
        let mass: f32 = all.iter().map(|b| b.mass()).sum();
        row(ui, "Mass", |ui| drop(ui.label(format!("{} kg", short(mass)))));
    }
    let id = all[0].id;
    // Moves the whole group, like the mouse does.
    let mut moved = None;
    if one {
        let b = &mut *all[0];
        head(ui, "Place and size");
        let (mut pos, mut angle) = (b.pos, b.angle);
        let hit = [num(ui, "X", &mut pos.x, " m", -2500.0..=2500.0), num(ui, "Y", &mut pos.y, " m", -2500.0..=2500.0), degrees(ui, "Angle", &mut angle)];
        if hit.contains(&true) {
            moved = Some((pos - b.pos, b.pos, angle - b.angle));
        }
        match &mut b.form {
            Form::Circle { r } => {
                let mut d = *r * 2.0;
                if num(ui, "Diameter", &mut d, " m", 0.06..=1000.0) {
                    *r = d / 2.0;
                }
            }
            Form::Gear { teeth } => {
                let mut n = *teeth as f32;
                if num(ui, "Teeth", &mut n, "", *crate::geom::TEETH.start() as f32..=*crate::geom::TEETH.end() as f32) {
                    *teeth = n.round() as u32;
                }
            }
            Form::Box { w, h } => {
                num(ui, "Width", w, " m", 0.06..=1000.0);
                num(ui, "Height", h, " m", 0.06..=1000.0);
            }
            _ => {}
        }
        if !b.fixed {
            head(ui, "Movement");
            num(ui, "Speed X", &mut b.vel.x, " m/s", -500.0..=500.0);
            num(ui, "Speed Y", &mut b.vel.y, " m/s", -500.0..=500.0);
            degrees(ui, "Spin", &mut b.spin);
        }
    }
    if let Some((by, around, angle)) = moved {
        let ids = if ground { vec![id] } else { app.doc.group(&[id]) };
        app.doc.shift(&ids, by, around, angle);
    }
    if one && app.graph.len() > 1 {
        head(ui, "Last 10 seconds");
        graph(app, ui, 0, "Speed", "m/s");
        graph(app, ui, 1, "Height", "m");
    }
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("To the front").clicked() {
            app.order(true);
        }
        if ui.button("To the back").clicked() {
            app.order(false);
        }
        if ui.button("Delete").clicked() {
            app.delete();
        }
    });
}

fn graph(app: &App, ui: &mut Ui, which: usize, name: &str, unit: &str) {
    let v = app.graph.iter().map(|g| g[which]);
    let (lo, hi) = (v.clone().fold(f32::MAX, f32::min), v.clone().fold(f32::MIN, f32::max));
    row(ui, name, |ui| drop(ui.label(format!("{:.2} {unit}", app.graph.back().unwrap()[which]))));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let p = theme::get(ui.ctx());
    ui.painter().rect_filled(r, 4.0, p.bg);
    let r = r.shrink2(vec2(2.0, 5.0));
    let span = (hi - lo).max(0.05);
    let pts = v.enumerate().map(|(i, v)| Pos2::new(r.left() + r.width() * i as f32 / GRAPH as f32, r.bottom() - r.height() * (v - lo) / span)).collect();
    ui.painter().add(Shape::line(pts, Stroke::new(1.5, p.accent)));
}

fn link(app: &mut App, ui: &mut Ui) {
    let there = std::array::from_fn(|n| app.doc.bodies.iter().any(|b| b.button as usize == n));
    let Some(l) = app.link.and_then(|i| app.doc.links.iter_mut().find(|l| l.id == i)) else { return };
    head(ui, l.kind.name());
    match &mut l.kind {
        Kind::Hinge { motor, speed, torque, runs: r } => {
            ui.checkbox(motor, "Motor");
            if *motor {
                num(ui, "Speed", speed, " turns/s", -50.0..=50.0);
                num(ui, "Strength", torque, " Nm", 0.0..=1e9);
                runs(ui, r, "Arrow keys", &there);
            }
        }
        Kind::Weld { .. } => drop(ui.label(RichText::new("Holds both parts together.").weak())),
        Kind::Spring { length, stiffness, damping } => {
            num(ui, "Length", length, " m", 0.0..=1000.0);
            num(ui, "Stiffness", stiffness, " N/m", 0.0..=1e9);
            num(ui, "Damping", damping, " Ns/m", 0.0..=1e9);
        }
        Kind::Rope { length } => drop(num(ui, "Length", length, " m", 0.05..=1000.0)),
        Kind::Thruster { force, angle, runs: r } => {
            num(ui, "Force", force, " N", 0.0..=1e9);
            degrees(ui, "Direction", angle);
            runs(ui, r, "Up key", &there);
        }
        Kind::Laser { angle, color } => {
            degrees(ui, "Direction", angle);
            row(ui, "Colour", |ui| {
                for (name, c) in [("White", None), ("Red", Some([0xFF, 0x3B, 0x3B])), ("Green", Some([0x4D, 0xE0, 0x5A])), ("Blue", Some([0x4C, 0x78, 0xFF]))] {
                    ui.selectable_value(color, c, name);
                }
            });
            ui.label(RichText::new("Glass bends the light and splits white into its colours.").weak());
        }
        Kind::Pen => drop(ui.label(RichText::new("Draws a line in the colour of its body.").weak())),
    }
    let single = l.kind.single();
    if !single {
        let some = app.link.and_then(|i| app.doc.link(i)).map_or(1.0, |l| app.doc.some_strength(l));
        let load = app.link.and_then(|i| app.load(i));
        let Some(l) = app.link.and_then(|i| app.doc.links.iter_mut().find(|l| l.id == i)) else { return };
        ui.add_space(4.0);
        let mut can = l.breaks.is_some();
        if ui.checkbox(&mut can, "Can break").on_hover_text("When it is pulled too hard").changed() {
            l.breaks = can.then_some(some);
        }
        if let Some(b) = &mut l.breaks {
            num(ui, "Breaks at", b, " N", 0.1..=1e9);
        }
        if let Some(n) = load {
            row(ui, "Load now", |ui| drop(ui.label(format!("{n:.0} N"))));
        }
    }
    ui.add_space(8.0);
    if ui.button("Delete").clicked() {
        app.delete();
    }
}

fn short(v: f32) -> String {
    if v >= 100.0 { format!("{v:.0}") } else { format!("{v:.2}") }
}

/// Play, back to the start, speed, and what can be done now.
pub fn bar(app: &mut App, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        let icon = |ui: &mut Ui, name: &str, tip: &str, on: bool| {
            let r = ui.add_enabled(on, Button::new("").min_size(vec2(34.0, 30.0))).on_hover_text(tip);
            r.widget_info(|| WidgetInfo::labeled(Role::Button, on, tip));
            let c = if on { ui.style().interact(&r).text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.5) };
            theme::sign(ui.painter(), Rect::from_center_size(r.rect.center(), vec2(15.0, 15.0)), name, c);
            r.clicked()
        };
        if icon(ui, "Reset", "Back to the start (Ctrl+R)", app.started()) {
            app.reset();
        }
        if primary_sized(ui, &SIM, if app.playing { "Pause" } else { "Play" }, vec2(84.0, 30.0)).on_hover_text("Space").clicked() {
            app.play(!app.playing);
        }
        if icon(ui, "Step", "One step", !app.playing) {
            app.play(true);
            app.playing = false;
            (0..2).for_each(|_| app.step());
        }
        if app.narrow {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.selectable_label(app.sheet && !app.code, "Properties").clicked() {
                    app.sheet = !app.sheet || app.code;
                    app.code = false;
                }
                if ui.selectable_label(app.code, "Code").clicked() {
                    app.code = !app.code;
                }
                let t = app.toast.as_ref().map_or(format!("{:.1} s", app.time), |t| t.0.clone());
                ui.add(egui::Label::new(RichText::new(t).weak().small()).truncate());
            });
            return;
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Speed").weak());
        ui.spacing_mut().slider_width = 90.0;
        let r = ui.add(Slider::new(&mut app.speed, 0.1..=3.0).logarithmic(true).show_value(false));
        named(&r, "Speed");
        ui.label(format!("{:.1}×", app.speed));
        ui.label(RichText::new(format!("{:.1} s", app.time)).weak());
        ui.separator();
        let t = match (&app.toast, app.tool) {
            (Some((t, _)), _) => RichText::new(t),
            (None, Tool::Move) if hexa_ui::touched(ui.ctx()) => RichText::new("Two fingers move and zoom the view.").weak(),
            (None, Tool::Move) if app.playing => RichText::new("Pull things with the mouse. Ctrl+R goes back to the start.").weak(),
            (None, Tool::Move) => RichText::new("Right button moves the view, the wheel zooms, Space starts and stops.").weak(),
            (None, t) => RichText::new(TOOLS.iter().copied().flatten().find(|x| x.0 == t).map_or("", |x| x.2)).weak(),
        };
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(t.small()).truncate()));
    });
}
