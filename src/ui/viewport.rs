//! The world on the screen: drawing it, and what the pointer does in it.

use super::app::{Act, App, Camera, Tool};
use super::theme;
use crate::geom::{self, Vec2, turn};
use crate::model::*;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui, vec2};

impl Camera {
    pub fn show(&self, p: Vec2, r: Rect) -> Pos2 {
        let d = (p - self.at) * self.scale;
        r.center() + vec2(d.x, -d.y)
    }
    pub fn world(&self, p: Pos2, r: Rect) -> Vec2 {
        let d = p - r.center();
        self.at + Vec2::new(d.x, -d.y) / self.scale
    }
    fn zoom(&mut self, by: f32, at: Pos2, r: Rect) {
        let old = self.world(at, r);
        self.scale = (self.scale * by).clamp(2.0, 2000.0);
        self.at += old - self.world(at, r);
    }
}
/// A step of 1, 2 or 5 that is well visible.
pub fn grid(scale: f32) -> f32 {
    let want = 14.0 / scale;
    let k = 10f32.powf(want.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * k).find(|s| *s >= want).unwrap_or(k * 10.0)
}
fn col(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The grips of one chosen body: to turn it and to change its size.
fn grips(b: &Body, cam: &Camera, r: Rect) -> [Pos2; 2] {
    let h = b.half();
    let up = cam.show(b.world(Vec2::new(0.0, h.y)), r);
    let out = turn(Vec2::Y, b.angle);
    let corner = if matches!(b.form, Form::Circle { .. } | Form::Gear { .. }) { h * std::f32::consts::FRAC_1_SQRT_2 } else { h };
    [up + vec2(out.x, -out.y) * 26.0, cam.show(b.world(Vec2::new(corner.x, -corner.y)), r)]
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    let view = ui.interact(r, Id::unique("view"), Sense::click_and_drag());
    if app.fit {
        app.fit = false;
        fit(app, r);
    }
    look(app, ui, &view, r);
    let at = ui.input(|i| i.pointer.latest_pos()).map(|p| app.cam.world(p, r));
    if let Some(at) = at {
        act(app, ui, &view, r, at);
    }
    app.input.mouse = at.unwrap_or(app.input.mouse);
    // For scripts. The tools that draw keep their clicks.
    let (pressed, down) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
    app.down = down && view.is_pointer_button_down_on();
    if pressed && view.hovered() && app.playing && app.tool == Tool::Move {
        app.input.press = true;
    }
    app.input.hold = match (&app.act, at) {
        (Some(Act::Hold { id, on }), Some(at)) if app.playing => Some((*id, *on, at)),
        _ => None,
    };
    app.input.finger = match (app.input.hold, at) {
        (Some(h), _) => Some(h.0),
        (_, Some(at)) if app.down && app.playing && app.tool == Tool::Move => app.doc.at(at).next().map(|b| b.id),
        _ => None,
    };
    draw(app, ui, r, at.filter(|_| view.hovered() || app.act.is_some()));
    if !app.words.is_empty() {
        let size = (r.width() / 14.0).clamp(20.0, 34.0);
        let font = egui::FontId::new(size, egui::FontFamily::Name(hexa_ui::BOLD.into()));
        let g = ui.painter().layout(app.words.clone(), font, theme::get(ui.ctx()).text, r.width() - 24.0);
        ui.painter_at(r).galley(Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 14.0), g, Color32::WHITE);
    }
    if hexa_ui::touched(ui.ctx()) && app.playing {
        pad(app, ui, r);
    }
}

/// Arrow keys for fingers, if the scene uses them.
fn pad(app: &mut App, ui: &mut Ui, r: Rect) {
    let keys = |k: &Kind| matches!(k, Kind::Hinge { runs: Runs::Keys, motor: true, .. });
    let code = |k: &str| app.doc.code.contains(&format!("\"{k}\""));
    let side = app.doc.links.iter().any(|l| keys(&l.kind)) || code("left") || code("right");
    let up = app.doc.links.iter().any(|l| matches!(l.kind, Kind::Thruster { runs: Runs::Keys, .. })) || code("up");
    let down = code("down");
    let (y, k) = (r.bottom() - 44.0, 64.0);
    let all = [("Left", side, r.left() + 44.0, y, -1.0), ("Right", side, r.left() + 44.0 + k, y, 1.0), ("Up", up, r.right() - 44.0, y - if down { k } else { 0.0 }, 0.0), ("Down", down, r.right() - 44.0, y, 0.0)];
    let pal = theme::get(ui.ctx());
    for (name, _, x, y, turn) in all.into_iter().filter(|a| a.1) {
        let c = Pos2::new(x, y);
        let b = ui.interact(Rect::from_center_size(c, vec2(56.0, 56.0)), Id::unique(name), Sense::drag());
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let on = b.is_pointer_button_down_on();
        ui.painter().circle(c, 27.0, if on { pal.accent.gamma_multiply(0.5) } else { pal.panel.gamma_multiply(0.8) }, Stroke::new(1.0, pal.line));
        let d = match name {
            "Left" => vec2(-1.0, 0.0),
            "Right" => vec2(1.0, 0.0),
            "Up" => vec2(0.0, -1.0),
            _ => vec2(0.0, 1.0),
        } * 10.0;
        ui.painter().add(Shape::convex_polygon(vec![c + d, c + d.rot90() * 0.8 - d * 0.5, c - d.rot90() * 0.8 - d * 0.5], pal.text, Stroke::NONE));
        if on {
            app.input.turn += turn;
            app.input.up |= name == "Up";
            app.input.down |= name == "Down";
        }
    }
    // Other keys that the code asks for, left of the arrows.
    let more: Vec<&str> = crate::sim::KEYS[4..].iter().copied().filter(|k| app.wants(k)).take(6).collect();
    let right = r.right() - 44.0 - if up || down { k } else { 0.0 };
    for (i, name) in more.into_iter().enumerate() {
        let c = Pos2::new(right - k * (i % 2) as f32, y - k * (i / 2) as f32);
        let b = ui.interact(Rect::from_center_size(c, vec2(56.0, 56.0)), Id::unique(("key", name)), Sense::drag());
        let words = name[..1].to_uppercase() + &name[1..];
        b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
        let on = b.is_pointer_button_down_on();
        ui.painter().circle(c, 27.0, if on { pal.accent.gamma_multiply(0.5) } else { pal.panel.gamma_multiply(0.8) }, Stroke::new(1.0, pal.line));
        ui.painter().text(c, egui::Align2::CENTER_CENTER, &words, egui::FontId::proportional(if name.len() > 1 { 13.0 } else { 18.0 }), pal.text);
        if on {
            app.input.held |= crate::sim::key(name).unwrap_or(0);
        }
    }
}

fn fit(app: &mut App, r: Rect) {
    let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for b in app.doc.bodies.iter().filter(|b| !b.ground()) {
        for p in b.outline() {
            (lo, hi) = (lo.min(b.world(p)), hi.max(b.world(p)));
        }
    }
    for d in &app.doc.water {
        (lo, hi) = (lo.min(d.p), hi.max(d.p));
    }
    // Room for what swings.
    for l in app.doc.links.iter().filter(|l| l.b.is_none() && matches!(l.kind, Kind::Hinge { motor: false, .. } | Kind::Rope { .. })) {
        let far = app.doc.group(&[l.a]).iter().filter_map(|i| app.doc.get(*i)).map(|b| b.pos.distance(l.pb) + b.half().max_element()).fold(0.0, f32::max);
        (lo, hi) = (lo.min(l.pb - Vec2::splat(far)), hi.max(l.pb + Vec2::new(far, 0.3)));
    }
    if lo.x <= hi.x {
        // Very wide scenes start with their left part.
        hi.x = hi.x.min(lo.x + 45.0);
        let size = (hi - lo).max(Vec2::splat(2.0));
        app.cam.scale = (r.width() / size.x).min(r.height() / size.y).clamp(4.0, 220.0) * 0.8;
        app.cam.at = (lo + hi) / 2.0;
    } else {
        app.cam = Camera::default();
    }
}

fn look(app: &mut App, ui: &Ui, view: &egui::Response, r: Rect) {
    if let Some(t) = ui.input(|i| i.multi_touch()) {
        app.act = None;
        app.cam.at -= Vec2::new(t.translation_delta.x, -t.translation_delta.y) / app.cam.scale;
        app.cam.zoom(t.zoom_delta, t.center_pos, r);
        return;
    }
    if view.dragged_by(PointerButton::Secondary) || view.dragged_by(PointerButton::Middle) {
        let d = view.drag_delta();
        app.cam.at -= Vec2::new(d.x, -d.y) / app.cam.scale;
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    }
    if view.hovered()
        && let Some(p) = ui.input(|i| i.pointer.hover_pos())
    {
        let by = ui.input(|i| (i.smooth_scroll_delta().y / 240.0).exp() * i.zoom_delta());
        if by != 1.0 {
            app.cam.zoom(by, p, r);
        }
    }
}

fn snapped(app: &App, ui: &Ui, p: Vec2) -> Vec2 {
    if app.settings.snap && !ui.input(|i| i.modifiers.alt) {
        let g = grid(app.cam.scale);
        (p / g).round() * g
    } else {
        p
    }
}
/// Width and height of a box that is drawn. Shift makes a square.
fn drawn(ui: &Ui, a: Vec2, b: Vec2) -> (Vec2, Vec2) {
    let mut d = b - a;
    if ui.input(|i| i.modifiers.shift) {
        d = Vec2::splat(d.abs().max_element()) * d.signum();
    }
    (a + d / 2.0, d.abs())
}

fn act(app: &mut App, ui: &Ui, view: &egui::Response, r: Rect, at: Vec2) {
    let (pressed, down, shift) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.modifiers.shift || i.modifiers.command));
    let near = if hexa_ui::touched(ui.ctx()) { 20.0 } else { 9.0 } / app.cam.scale;
    let snap = snapped(app, ui, at);
    if pressed && view.hovered() && app.act.is_none() && ui.input(|i| i.multi_touch()).is_none() {
        begin(app, r, at, snap, near, shift);
    }
    if down && !pressed {
        go_on(app, r, at, snap);
    }
    if !down && let Some(a) = app.act.take() {
        end(app, ui, a, at, snap);
    }
}

fn begin(app: &mut App, r: Rect, at: Vec2, snap: Vec2, near: f32, shift: bool) {
    let hinge = |motor| Kind::Hinge { motor, speed: 1.0, torque: 0.0, runs: Runs::Always };
    app.act = match app.tool {
        Tool::Move => {
            if let ([one], false) = (&app.chosen[..], app.playing)
                && let Some(b) = app.doc.get(*one).filter(|b| !b.ground())
            {
                let g = grips(b, &app.cam, r).map(|g| app.cam.world(g, r).distance(at) < near * 1.2);
                if g[0] {
                    app.act = Some(Act::Turn { last: (at - b.pos).to_angle() });
                    return;
                }
                if g[1] {
                    app.act = Some(Act::Size);
                    return;
                }
            }
            // Links are small and lie on bodies, so they come first.
            let link = app.doc.links.iter().rev().find(|l| {
                let [p, q] = app.doc.ends(l);
                if l.kind.stiff() || p == q { at.distance(p) < near } else { geom::to_segment(at, p, q) < near * 0.7 }
            });
            if let Some(l) = link.map(|l| l.id).filter(|_| !app.playing) {
                (app.link, app.chosen) = (Some(l), vec![]);
                return;
            }
            let hit = app.doc.at(at).next().map(|b| (b.id, b.local(at), b.fixed || b.ground()));
            match hit {
                Some((id, on, still)) => {
                    app.link = None;
                    if shift {
                        match app.chosen.iter().position(|c| *c == id) {
                            Some(i) => drop(app.chosen.remove(i)),
                            None => app.chosen.push(id),
                        }
                        return;
                    }
                    if !app.chosen.contains(&id) {
                        app.chosen = vec![id];
                    }
                    match (app.playing, still) {
                        (true, true) => None,
                        (true, false) => Some(Act::Hold { id, on }),
                        _ => Some(Act::Move { from: at, gone: Vec2::ZERO }),
                    }
                }
                None => {
                    if !shift {
                        (app.chosen, app.link) = (vec![], None);
                    }
                    Some(Act::Lasso { from: at })
                }
            }
        }
        Tool::Hinge | Tool::Motor => return app.connect(hinge(app.tool == Tool::Motor), at, at),
        Tool::Weld => return app.connect(Kind::Weld { angle: 0.0 }, at, at),
        Tool::Thruster => return app.connect(Kind::Thruster { force: 0.0, angle: std::f32::consts::FRAC_PI_2, runs: Runs::Always }, at, at),
        Tool::Pen => return app.connect(Kind::Pen, at, at),
        Tool::Laser => return app.connect(Kind::Laser { angle: 0.0, color: None }, at, at),
        Tool::Water => Some(Act::Water),
        Tool::Box | Tool::Circle | Tool::Gear => Some(Act::Shape { line: vec![snap] }),
        Tool::Draw | Tool::Cut | Tool::Spring | Tool::Rope => Some(Act::Shape { line: vec![at] }),
    };
    if app.act == Some(Act::Water) {
        go_on(app, r, at, snap);
    }
}

fn go_on(app: &mut App, _r: Rect, at: Vec2, snap: Vec2) {
    let free = app.tool == Tool::Draw;
    let step = 2.0 / app.cam.scale;
    let grid = app.settings.snap.then(|| grid(app.cam.scale));
    match app.act.clone() {
        Some(Act::Move { from, gone }) if !app.playing => {
            let mut to = at - from;
            if let (Some(g), Some(b)) = (grid, app.chosen.first().and_then(|c| app.doc.get(*c)).filter(|_| snap != at)) {
                // The middle of the first body lands on the grid.
                let start = b.pos - gone;
                to = ((start + to) / g).round() * g - start;
            }
            if to != gone && (gone != Vec2::ZERO || to.length() > step * 1.5) {
                let mut ids = app.group();
                // The ground only goes up and down when it is meant.
                ids.extend(app.chosen.iter().filter(|c| app.doc.get(**c).is_some_and(Body::ground)));
                app.doc.shift(&ids, to - gone, Vec2::ZERO, 0.0);
                app.act = Some(Act::Move { from, gone: to });
            }
        }
        Some(Act::Turn { last }) => {
            if let Some(b) = app.chosen.first().and_then(|c| app.doc.get(*c)) {
                let (mid, a) = (b.pos, (at - b.pos).to_angle());
                let by = Vec2::from_angle(last).angle_to(Vec2::from_angle(a));
                let ids = app.group();
                app.doc.shift(&ids, Vec2::ZERO, mid, by);
                app.act = Some(Act::Turn { last: a });
            }
        }
        Some(Act::Size) => {
            if let Some(b) = app.chosen.first().copied().and_then(|c| app.doc.get_mut(c)) {
                let mut to = b.local(at);
                if matches!(b.form, Form::Circle { .. } | Form::Gear { .. }) {
                    to = Vec2::splat(to.length());
                }
                b.resize(to);
            }
        }
        Some(Act::Shape { mut line }) => {
            if free {
                if line.last().is_some_and(|l| l.distance(at) > step) && line.len() < 5000 {
                    line.push(at);
                }
            } else {
                line.truncate(1);
                line.push(if matches!(app.tool, Tool::Box | Tool::Circle | Tool::Gear) { snap } else { at });
            }
            app.act = Some(Act::Shape { line });
        }
        Some(Act::Water) => {
            // A splash as wide as the brush, dropped a little unevenly.
            let mut any = false;
            for i in 0..19 {
                let a = i as f32 * 2.4;
                any |= app.doc.splash(at + Vec2::from_angle(a) * (i as f32).sqrt() * DROP * 1.9);
            }
            if !any && app.doc.water.len() >= MAX_DROPS {
                app.say(format!("This is all the water there is: {MAX_DROPS} drops"));
            }
        }
        _ => {}
    }
}

fn end(app: &mut App, ui: &Ui, act: Act, at: Vec2, snap: Vec2) {
    let small = 5.0 / app.cam.scale;
    match act {
        Act::Lasso { from } => {
            let (lo, hi) = (from.min(at), from.max(at));
            if (hi - lo).max_element() > small {
                let inside = |b: &&Body| !b.ground() && b.pos.cmpge(lo).all() && b.pos.cmple(hi).all();
                let new: Vec<u64> = app.doc.bodies.iter().filter(inside).map(|b| b.id).filter(|b| !app.chosen.contains(b)).collect();
                app.chosen.extend(new);
            }
        }
        // A gear that was let go next to another one fits into it.
        Act::Move { gone, .. } if gone != Vec2::ZERO && !app.playing => {
            if let [one] = app.chosen[..] {
                app.doc.mesh(one);
            }
        }
        Act::Shape { line } => {
            let from = line[0];
            match app.tool {
                Tool::Box => {
                    let (mid, d) = drawn(ui, from, snap);
                    if d.min_element() > small {
                        app.add(Form::Box { w: d.x, h: d.y }, mid);
                    } else if d.max_element() < small {
                        app.add(Form::Box { w: 1.0, h: 1.0 }, from);
                    }
                }
                Tool::Circle => {
                    let r = from.distance(snap);
                    app.add(Form::Circle { r: if r > small { r } else { 0.5 } }, from);
                }
                Tool::Gear => {
                    let r = from.distance(snap);
                    app.add(Form::Gear { teeth: if r > small { geom::gear_teeth(r) } else { 20 } }, from);
                    let id = app.chosen[0];
                    app.doc.hang_gear(id);
                }
                Tool::Draw => match geom::from_line(&line, 1.5 / app.cam.scale) {
                    Some(o) => {
                        let c = geom::centroid(&o);
                        app.add(Form::Poly(o.iter().map(|p| *p - c).collect()), c);
                    }
                    None => app.say("Draw around a shape. The ends are joined by themselves."),
                },
                Tool::Cut => {
                    if app.doc.cut(from, at) == 0 {
                        app.say("Draw the cut all the way through a body");
                    }
                }
                Tool::Spring => app.connect(Kind::Spring { length: 0.0, stiffness: 0.0, damping: 0.0 }, from, at),
                Tool::Rope => app.connect(Kind::Rope { length: 0.0 }, from, at),
                _ => {}
            }
        }
        _ => {}
    }
}

fn draw(app: &mut App, ui: &Ui, r: Rect, at: Option<Vec2>) {
    let pal = theme::get(ui.ctx());
    let p = ui.painter_at(r);
    p.rect_filled(r, 0.0, pal.bg);
    let cam = app.cam;
    let to = |v: Vec2| cam.show(v, r);
    if app.settings.grid {
        let g = grid(cam.scale) * 5.0;
        let (lo, hi) = (cam.world(r.left_bottom(), r), cam.world(r.right_top(), r));
        let s = Stroke::new(1.0, pal.line.gamma_multiply(0.5));
        for i in (lo.x / g).ceil() as i64..=(hi.x / g).floor() as i64 {
            p.vline(to(Vec2::new(i as f32 * g, 0.0)).x, r.y_range(), s);
        }
        for i in (lo.y / g).ceil() as i64..=(hi.y / g).floor() as i64 {
            p.hline(r.x_range(), to(Vec2::new(0.0, i as f32 * g)).y, s);
        }
    }
    for (l, t) in &app.trails {
        let c = app.doc.link(*l).and_then(|l| app.doc.get(l.a)).map_or(pal.accent, |b| col(b.color));
        p.add(Shape::line(t.iter().map(|v| to(*v)).collect(), Stroke::new(2.0, c.gamma_multiply(0.75))));
    }
    // Two rounds, so that the drops flow into one another.
    let clip = r.expand(20.0);
    for (k, c) in [(1.35, theme::WATER[0]), (0.95, theme::WATER[1])] {
        for d in &app.doc.water {
            let q = to(d.p);
            if clip.contains(q) {
                p.circle_filled(q, (d.r * k * cam.scale).max(1.0), c);
            }
        }
    }
    let edge = Stroke::new(2.0, pal.accent);
    for b in &app.doc.bodies {
        let on = app.chosen.contains(&b.id);
        let c = if b.solid { col(b.color) } else { col(b.color).gamma_multiply(0.55) };
        // Glass lets the background and the light inside show through.
        let c = if b.light == Light::Passes { c.gamma_multiply(0.35) } else { c };
        let line = if on { edge } else { Stroke::new(1.2, col(hexa_ui::apps::mix(b.color, [0, 0, 0], 38))) };
        if b.ground() {
            // Large enough to reach over every edge of the view.
            let far = (r.width() + r.height()) / cam.scale + b.local(cam.at).length();
            let q = [(-far, 0.0), (far, 0.0), (far, -far), (-far, -far)].map(|(x, y)| to(b.world(Vec2::new(x, y))));
            p.add(Shape::convex_polygon(q.to_vec(), c, Stroke::NONE));
            p.line_segment([q[0], q[1]], if on { edge } else { Stroke::new(1.5, c.lerp_to_gamma(Color32::WHITE, 0.25)) });
            continue;
        }
        let f = app.fills.entry(b.id).or_insert_with(|| (Form::Ground, vec![], vec![]));
        if f.0 != b.form {
            let o = b.outline();
            *f = (b.form.clone(), o.clone(), geom::triangles(&o));
        }
        let pts: Vec<Pos2> = f.1.iter().map(|v| to(b.world(*v))).collect();
        if !Rect::from_points(&pts).intersects(r) {
            continue;
        }
        let mut m = Mesh::default();
        pts.iter().for_each(|v| m.colored_vertex(*v, c));
        m.indices = f.2.iter().flatten().copied().collect();
        p.add(m);
        if let Form::Gear { teeth } = b.form {
            let r = geom::gear_radius(teeth);
            p.circle_stroke(to(b.pos), r * 0.72 * cam.scale, Stroke::new(1.0, line.color));
            p.line_segment([to(b.world(Vec2::new(r * 0.72, 0.0))), to(b.world(Vec2::new(r * 0.9, 0.0)))], Stroke::new(2.0, line.color));
        }
        if let Form::Circle { r: radius } = b.form {
            // Shows that it turns.
            p.line_segment([to(b.pos), to(b.world(Vec2::new(radius, 0.0)))], Stroke::new(1.2, line.color));
        }
        if b.light == Light::Mirrors && !on {
            p.add(Shape::closed_line(pts.clone(), Stroke::new(3.0, theme::MIRROR)));
        }
        if b.belt != 0.0 {
            belt(&p, &pts, b.belt, app.time, app.cam.scale, line.color);
        }
        p.add(Shape::closed_line(pts, line));
        if b.button > 0 {
            let on = app.playing && app.sim.as_ref().is_some_and(|s| s.pressed >> b.button & 1 == 1);
            let size = (b.half().min_element() * cam.scale * 0.8).clamp(8.0, 18.0);
            p.circle(to(b.pos), size, if on { pal.accent } else { pal.bg }, Stroke::new(1.5, pal.accent));
            p.text(to(b.pos), egui::Align2::CENTER_CENTER, b.button, egui::FontId::proportional(size * 1.3), if on { pal.bg } else { pal.text });
        } else if b.fixed {
            p.circle_filled(to(b.pos), 2.5, pal.bg.gamma_multiply(0.7));
        }
    }
    for b in crate::light::beams(&app.doc) {
        let c = b.color.map_or(Color32::WHITE, col);
        let ends = [to(b.a), to(b.b)];
        p.line_segment(ends, Stroke::new(5.0, c.gamma_multiply(0.16)));
        p.line_segment(ends, Stroke::new(1.6, if pal.dark || b.color.is_some() { c } else { pal.dim }));
    }
    for l in &app.doc.links {
        link(app, &p, l, r, pal);
    }
    if app.settings.arrows {
        for b in app.doc.bodies.iter().filter(|b| b.vel.length() > 0.05 && !b.fixed) {
            let (a, e) = (to(b.pos), to(b.pos + b.vel * 0.25));
            p.arrow(a, e - a, Stroke::new(2.0, pal.text));
        }
    }
    if let ([one], false, Tool::Move) = (&app.chosen[..], app.playing, app.tool)
        && let Some(b) = app.doc.get(*one).filter(|b| !b.ground())
    {
        let [t, s] = grips(b, &cam, r);
        p.line_segment([to(b.world(Vec2::new(0.0, b.half().y))), t], Stroke::new(1.0, pal.accent));
        p.circle(t, 5.0, pal.bg, edge);
        p.rect(Rect::from_center_size(s, vec2(9.0, 9.0)), 2.0, pal.bg, edge, egui::StrokeKind::Middle);
    }
    preview(app, ui, &p, r, at, pal);
    if app.doc.bodies.iter().all(Body::ground) && app.doc.water.is_empty() && app.act.is_none() {
        let text = format!("Choose a tool {} and draw, or open one of the ready-made scenes.", if app.narrow { "below" } else { "above" });
        let mut job = egui::text::LayoutJob::simple(text, egui::FontId::proportional(15.0), pal.dim, r.width() - 40.0);
        job.halign = egui::Align::Center;
        let g = p.layout_job(job);
        p.galley(r.center() - vec2(0.0, 40.0 + g.size().y / 2.0), g, pal.dim);
    }
}

/// Marks that run around a body as fast as its belt.
fn belt(p: &egui::Painter, pts: &[Pos2], speed: f32, time: f32, scale: f32, c: Color32) {
    let around: f32 = (0..pts.len()).map(|i| pts[i].distance(pts[(i + 1) % pts.len()])).sum();
    if around < 40.0 || !around.is_finite() {
        return;
    }
    let n = (around / 26.0).round().clamp(2.0, 400.0);
    let gap = around / n;
    let mut next = (-speed * time * scale).rem_euclid(gap);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let l = a.distance(b);
        let d = (b - a) / l.max(1e-3);
        // The outline runs against the clock, and so do these when the belt is negative.
        let (on, side) = (d * -speed.signum() * 5.0, d.rot90());
        while next < l {
            let at = a + d * next - side * 5.0;
            p.line(vec![at - on * 0.5 - side * 3.0, at + on * 0.5, at - on * 0.5 + side * 3.0], Stroke::new(1.6, c));
            next += gap;
        }
        next -= l;
    }
}

fn link(app: &App, p: &egui::Painter, l: &Link, r: Rect, pal: hexa_ui::Palette) {
    let ends = app.doc.ends(l);
    let [a, b] = ends.map(|v| app.cam.show(v, r));
    let on = app.link == Some(l.id);
    // Turns to the colour of a flame shortly before it breaks.
    let strain = l.breaks.and_then(|b| Some(app.load(l.id)? / b)).map_or(0.0, |s| ((s - 0.3) / 0.7).clamp(0.0, 1.0));
    let c = if on { pal.accent } else { pal.text.lerp_to_gamma(theme::FLAME[0], strain) };
    let (line, dark) = (Stroke::new(2.0, c), Stroke::new(1.5, pal.bg));
    let knob = |q: Pos2| {
        p.circle(q, 3.5, c, dark);
    };
    match &l.kind {
        Kind::Hinge { motor, .. } => {
            p.circle(a, 6.0, pal.bg, line);
            p.circle_filled(a, 2.0, c);
            if *motor {
                p.circle_stroke(a, 9.5, Stroke::new(1.5, c));
                p.circle_filled(a + vec2(9.5, 0.0), 2.5, c);
            }
        }
        Kind::Weld { .. } => {
            p.circle(a, 6.5, pal.bg, dark);
            for d in [vec2(4.0, 4.0), vec2(4.0, -4.0)] {
                p.line_segment([a - d, a + d], line);
            }
        }
        Kind::Spring { .. } => {
            let (d, n) = (b - a, 24);
            let side = d.normalized().rot90() * (0.09 * app.cam.scale).clamp(3.0, 16.0);
            let at = |i: usize| {
                let k = if i < 2 || i > n - 2 { 0.0 } else if i % 2 == 0 { 1.0 } else { -1.0 };
                a + d * (i as f32 / n as f32) + side * k
            };
            p.add(Shape::line((0..=n).map(at).collect(), line));
            knob(a);
            knob(b);
        }
        Kind::Rope { length } => {
            // What is not needed hangs down.
            let slack = (length * length - ends[0].distance_squared(ends[1])).max(0.0).sqrt() * app.cam.scale * 0.6;
            let at = |i: usize| {
                let t = i as f32 / 20.0;
                a + (b - a) * t + vec2(0.0, slack * 4.0 * t * (1.0 - t))
            };
            p.add(Shape::line((0..=20).map(at).collect(), line));
            knob(a);
            knob(b);
        }
        Kind::Thruster { angle, runs, .. } => {
            let d = turn(Vec2::X, app.doc.get(l.a).map_or(0.0, |b| b.angle) + angle);
            let d = vec2(d.x, -d.y);
            let side = d.rot90();
            let k = (app.cam.scale * 0.25).clamp(9.0, 40.0);
            let on = match runs {
                Runs::Always => true,
                Runs::Keys => app.input.up,
                Runs::Button(n) => app.sim.as_ref().is_some_and(|s| s.pressed >> n & 1 == 1),
            };
            if app.playing && on {
                let long = 1.5 + 0.25 * (app.time * 60.0).sin();
                for (w, f) in [(1.0, theme::FLAME[0]), (0.55, theme::FLAME[1])] {
                    p.add(Shape::convex_polygon(vec![a + side * k * 0.4 * w, a - side * k * 0.4 * w, a - d * k * long * w], f, Stroke::NONE));
                }
            }
            p.add(Shape::convex_polygon(vec![a + d * k * 0.7, a + side * k * 0.45, a - side * k * 0.45], c, dark));
        }
        Kind::Laser { angle, .. } => {
            let d = turn(Vec2::X, app.doc.get(l.a).map_or(0.0, |b| b.angle) + angle);
            let d = vec2(d.x, -d.y);
            let side = d.rot90() * 4.0;
            p.add(Shape::convex_polygon(vec![a - d * 9.0 - side, a + d * 5.0 - side, a + d * 5.0 + side, a - d * 9.0 + side], c, dark));
        }
        Kind::Pen => {
            p.circle(a, 4.0, app.doc.get(l.a).map_or(c, |b| col(b.color)), line);
        }
    }
}

/// What is being drawn right now.
fn preview(app: &App, ui: &Ui, p: &egui::Painter, r: Rect, at: Option<Vec2>, pal: hexa_ui::Palette) {
    let to = |v: Vec2| app.cam.show(v, r);
    let s = Stroke::new(1.5, pal.accent);
    let fill = pal.accent.gamma_multiply(0.15);
    let note = |q: Vec2, t: String| {
        let q = to(q) + vec2(12.0, 14.0);
        p.text(q, Align2::LEFT_TOP, t, egui::FontId::proportional(12.0), pal.text);
    };
    match &app.act {
        Some(Act::Lasso { from }) => {
            if let Some(at) = at {
                p.rect(Rect::from_two_pos(to(*from), to(at)), 0.0, fill, Stroke::new(1.0, pal.accent), egui::StrokeKind::Middle);
            }
        }
        Some(Act::Hold { id, on }) => {
            if let (Some(at), Some(b)) = (at, app.doc.get(*id)) {
                p.line_segment([to(b.world(*on)), to(at)], s);
                p.circle_filled(to(b.world(*on)), 3.5, pal.accent);
            }
        }
        Some(Act::Shape { line }) if line.len() > 1 => {
            let (a, b) = (line[0], line[line.len() - 1]);
            match app.tool {
                Tool::Box => {
                    let (m, d) = drawn(ui, a, b);
                    p.rect(Rect::from_center_size(to(m), vec2(d.x, d.y) * app.cam.scale), 0.0, fill, s, egui::StrokeKind::Middle);
                    note(b, format!("{:.2} × {:.2} m", d.x, d.y));
                }
                Tool::Circle => {
                    p.circle(to(a), a.distance(b) * app.cam.scale, fill, s);
                    note(b, format!("{:.2} m", a.distance(b) * 2.0));
                }
                Tool::Gear => {
                    let teeth = geom::gear_teeth(a.distance(b));
                    p.add(Shape::closed_line(geom::gear(teeth).iter().map(|v| to(a + *v)).collect(), s));
                    note(b, format!("{teeth} teeth"));
                }
                Tool::Draw => {
                    p.add(Shape::line(line.iter().map(|v| to(*v)).collect(), s));
                    p.extend(Shape::dashed_line(&[to(b), to(a)], s, 4.0, 5.0));
                }
                Tool::Cut => p.extend(Shape::dashed_line(&[to(a), to(b)], s, 7.0, 4.0)),
                _ => {
                    p.line_segment([to(a), to(b)], s);
                }
            }
        }
        _ => {
            if app.tool == Tool::Water
                && let Some(at) = at
            {
                p.circle_stroke(to(at), DROP * 9.0 * app.cam.scale, Stroke::new(1.0, theme::WATER[1]));
            }
        }
    }

}
