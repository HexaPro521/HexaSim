//! Ready-made scenes to start from.

use crate::geom::{self, Vec2};
use crate::model::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub const ALL: [(&str, fn() -> Document); 18] = [
    ("Dominoes", dominoes),
    ("Car on hills", car),
    ("Newton's cradle", cradle),
    ("Double pendulum", pendulum),
    ("Wrecking ball", wrecking),
    ("Weak bridge", bridge),
    ("Breaking glass", glass),
    ("Boat and water", boat),
    ("Rocket", rocket),
    ("Marble run", marbles),
    ("Button and catapult", catapult),
    ("Gears", gears),
    ("Light and glass", light),
    ("Planets", planets),
    // These run code.
    ("Catch the balls", catch),
    ("Knock it down", knock),
    ("Fireworks", fireworks),
    ("Conveyor belts", factory),
];

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn rect(d: &mut Document, x: f32, y: f32, w: f32, h: f32, color: usize) -> u64 {
    d.add(Body { form: Form::Box { w, h }, pos: v(x, y), color: COLORS[color], ..Default::default() })
}
fn ball(d: &mut Document, x: f32, y: f32, r: f32, color: usize) -> u64 {
    d.add(Body { form: Form::Circle { r }, pos: v(x, y), color: COLORS[color], ..Default::default() })
}
fn poly(d: &mut Document, o: Vec<Vec2>, color: usize) -> u64 {
    let c = geom::centroid(&o);
    d.add(Body { form: Form::Poly(o.iter().map(|p| *p - c).collect()), pos: c, color: COLORS[color], ..Default::default() })
}
fn of(d: &mut Document, id: u64, material: usize) -> &mut Body {
    let b = d.get_mut(id).unwrap();
    b.made_of(&MATERIALS[material]);
    b
}
const HINGE: Kind = Kind::Hinge { motor: false, speed: 1.0, torque: 0.0, runs: Runs::Always };

fn planets() -> Document {
    let mut d = Document { gravity: Vec2::ZERO, air: 0.0, attract: 10.0, ..Default::default() };
    d.bodies.clear();
    let sun = ball(&mut d, 0.0, 0.0, 1.4, 2);
    let sun = of(&mut d, sun, 1);
    sun.fixed = true;
    let pull = sun.mass() * d.attract / 1000.0;
    for (far, r, color, start) in [(3.2, 0.16, 8, 0.4), (4.8, 0.26, 0, 2.5), (6.6, 0.3, 5, 4.2), (9.2, 0.24, 1, 5.6)] {
        let at = Vec2::from_angle(start) * far;
        let id = ball(&mut d, at.x, at.y, r, color);
        let b = of(&mut d, id, 5);
        // Light and out of each other's way, so that every year is like the last.
        (b.solid, b.density) = (false, 2.0);
        b.vel = Vec2::from_angle(start + FRAC_PI_2) * (pull / far).sqrt();
        d.connect(Kind::Pen, at, Vec2::ZERO);
    }
    // A comet comes close and flies far out again.
    let id = ball(&mut d, -13.0, 0.0, 0.14, 4);
    let b = of(&mut d, id, 4);
    (b.solid, b.density) = (false, 2.0);
    b.vel = v(0.0, (pull / 13.0).sqrt() * 0.62);
    d.connect(Kind::Pen, v(-13.0, 0.0), Vec2::ZERO);
    d
}
fn factory() -> Document {
    let mut d = Document::default();
    for (x, y, w, speed) in [(-3.0, 8.0, 9.0, 2.0), (2.6, 5.8, 9.0, -2.5), (-2.6, 3.4, 8.0, 3.0)] {
        let b = rect(&mut d, x, y, w, 0.5, 9);
        let b = d.get_mut(b).unwrap();
        (b.fixed, b.friction, b.bounce, b.belt) = (true, 1.0, 0.0, speed);
    }
    // Boards that keep the boxes from falling past the belts, and a container.
    for (x, y, w, h) in [(-7.8, 9.0, 0.2, 2.4), (7.4, 7.0, 0.2, 3.0), (-6.9, 4.8, 0.2, 2.6), (3.0, 1.0, 0.2, 2.0), (8.0, 1.8, 0.2, 3.6)] {
        let b = rect(&mut d, x, y, w, h, 8);
        let b = d.get_mut(b).unwrap();
        (b.fixed, b.friction) = (true, 0.1);
    }
    d.code = include_str!("scenes/factory.rhai").replace('\r', "");
    d
}
fn catch() -> Document {
    let mut d = Document::default();
    let o = vec![v(-1.2, 1.2), v(-1.0, 0.1), v(1.0, 0.1), v(1.2, 1.2), v(1.0, 1.2), v(0.85, 0.3), v(-0.85, 0.3), v(-1.0, 1.2)];
    let b = poly(&mut d, o, 5);
    let b = d.get_mut(b).unwrap();
    (b.name, b.fixed) = ("basket".into(), true);
    for x in [-7.2, 7.2] {
        let w = rect(&mut d, x, 5.0, 0.2, 10.0, 9);
        d.get_mut(w).unwrap().fixed = true;
    }
    d.code = include_str!("scenes/catch.rhai").replace('\r', "");
    d
}
fn knock() -> Document {
    let mut d = Document::default();
    let post = rect(&mut d, -9.0, 1.0, 0.6, 2.0, 9);
    d.get_mut(post).unwrap().fixed = true;
    for row in 0..6 {
        for i in 0..3 {
            let b = rect(&mut d, 5.0 + i as f32 * 1.05, 0.5 + row as f32, 1.0, 1.0, row % 2 * 2);
            d.get_mut(b).unwrap().name = if row > 0 { "block" } else { "foot" }.into();
        }
    }
    d.code = include_str!("scenes/knock.rhai").replace('\r', "");
    d
}
fn fireworks() -> Document {
    let mut d = Document::default();
    for x in [-9.0, 9.0] {
        let b = rect(&mut d, x, 0.25, 1.0, 0.5, 9);
        d.get_mut(b).unwrap().fixed = true;
    }
    // A mark for the view.
    let top = rect(&mut d, 0.0, 12.0, 0.1, 0.1, 9);
    let top = d.get_mut(top).unwrap();
    (top.fixed, top.solid) = (true, false);
    d.code = include_str!("scenes/fireworks.rhai").replace('\r', "");
    d
}
fn dominoes() -> Document {
    let mut d = Document::default();
    for i in 0..24 {
        rect(&mut d, i as f32 * 0.7 - 7.0, 0.75, 0.2, 1.5, i % 8);
    }
    let shelf = rect(&mut d, -10.2, 2.6, 4.0, 0.2, 9);
    let s = d.get_mut(shelf).unwrap();
    (s.fixed, s.angle) = (true, -0.22);
    let b = ball(&mut d, -11.3, 3.4, 0.4, 8);
    of(&mut d, b, 1);
    d
}
fn car() -> Document {
    let mut d = Document::default();
    let mut o: Vec<Vec2> = (0..=80).map(|i| i as f32).map(|x| v(x + 8.0, (1.0 - (x * 0.35).cos()) * (0.4 + x * 0.018))).collect();
    o.push(v(88.0, -1.0));
    o.push(v(8.0, -1.0));
    o.reverse();
    let hills = poly(&mut d, o, 3);
    of(&mut d, hills, 2).fixed = true;
    poly(&mut d, vec![v(-1.8, 0.8), v(1.8, 0.8), v(1.8, 1.3), v(0.9, 1.4), v(0.4, 2.0), v(-1.0, 2.0), v(-1.5, 1.4), v(-1.8, 1.4)], 1);
    for x in [-1.1, 1.1] {
        let w = ball(&mut d, x, 0.6, 0.55, 9);
        let b = of(&mut d, w, 3);
        b.bounce = 0.1;
        d.connect(Kind::Hinge { motor: true, speed: 2.5, torque: 0.0, runs: Runs::Keys }, v(x, 0.6), Vec2::ZERO);
    }
    d
}
fn cradle() -> Document {
    let mut d = Document { air: 0.0, ..Default::default() };
    for i in 0..5 {
        let x = i as f32 * 1.03 - 2.06;
        let (mut p, mut angle) = (v(x, 2.0), 0.0);
        if i == 0 {
            angle = -0.9;
            p = v(x, 6.0) + geom::turn(v(0.0, -4.0), angle);
        }
        let b = ball(&mut d, p.x, p.y, 0.5, 8);
        let b = of(&mut d, b, 1);
        (b.friction, b.bounce, b.angle) = (0.0, 1.0, angle);
        d.connect(Kind::Rope { length: 0.0 }, p, v(x, 6.0));
    }
    rect(&mut d, 0.0, 6.15, 6.0, 0.3, 9);
    d.bodies.last_mut().unwrap().fixed = true;
    d
}
fn pendulum() -> Document {
    let mut d = Document { air: 0.0, ..Default::default() };
    for (x, c) in [(1.0, 5), (3.0, 1)] {
        rect(&mut d, x, 7.0, 2.2, 0.2, c);
        d.connect(HINGE, v(x - 1.0, 7.0), Vec2::ZERO);
    }
    d.connect(Kind::Pen, v(4.0, 7.0), Vec2::ZERO);
    d
}
fn wrecking() -> Document {
    let mut d = Document::default();
    for y in 0..8 {
        for x in 0..4 {
            rect(&mut d, x as f32 + 1.0, y as f32 * 0.6 + 0.3, 0.96, 0.6, (x + y) % 3);
        }
    }
    let b = ball(&mut d, -7.0, 7.5, 0.8, 8);
    of(&mut d, b, 1);
    d.connect(Kind::Rope { length: 0.0 }, v(-7.0, 7.5), v(-0.5, 8.0));
    d
}
/// Its hinges break. Only the last weight is too much.
fn bridge() -> Document {
    let mut d = Document::default();
    for x in [-5.0, 5.0] {
        let t = rect(&mut d, x, 1.6, 2.1, 3.2, 9);
        d.get_mut(t).unwrap().fixed = true;
    }
    // It hangs from the start; a straight one would be pulled apart by its own weight.
    let at = |i: i32| v(i as f32 - 4.0, 3.1 - 0.9 * (1.0 - (i as f32 / 4.0 - 1.0).powi(2)));
    for i in 0..8 {
        let (a, b) = (at(i), at(i + 1));
        let id = rect(&mut d, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0, a.distance(b) + 0.1, 0.2, 0);
        d.get_mut(id).unwrap().angle = (b - a).to_angle();
    }
    for i in 0..9 {
        d.connect(HINGE, at(i), at(i));
    }
    for l in &mut d.links {
        l.breaks = Some(1.6e6);
    }
    for (i, r) in [0.2, 0.3, 0.45, 0.6].into_iter().enumerate() {
        // Thrown up, so that they come down one after another.
        let b = ball(&mut d, i as f32 * 1.4 - 2.1, 4.5, r, 8);
        of(&mut d, b, 1).vel.y = 4.0 + i as f32 * 4.5;
    }
    d
}
fn glass() -> Document {
    let mut d = Document::default();
    // Windows in a row, for a ball that comes from the left.
    for x in [-2.0, 0.5, 3.0] {
        let id = rect(&mut d, x, 1.6, 0.14, 3.2, 5);
        let b = of(&mut d, id, 7);
        (b.light, b.fixed) = (Light::Passes, true);
    }
    let id = ball(&mut d, -9.0, 2.0, 0.35, 8);
    of(&mut d, id, 1).vel = v(16.0, 3.0);
    // Glasses on a shelf, and a weight above them.
    for x in [6.0, 9.4] {
        let id = rect(&mut d, x, 1.0, 0.3, 2.0, 0);
        d.get_mut(id).unwrap().fixed = true;
    }
    let id = rect(&mut d, 7.7, 2.1, 4.2, 0.2, 0);
    d.get_mut(id).unwrap().fixed = true;
    for i in 0..4 {
        let id = rect(&mut d, 6.5 + i as f32 * 0.8, 2.6, 0.4, 0.8, 4);
        of(&mut d, id, 7).light = Light::Passes;
    }
    let id = rect(&mut d, 7.7, 11.0, 3.4, 0.5, 9);
    of(&mut d, id, 1);
    d
}
fn boat() -> Document {
    let mut d = Document::default();
    for (x, y, w, h) in [(-5.2, 1.5, 0.4, 3.0), (5.2, 1.5, 0.4, 3.0)] {
        rect(&mut d, x, y, w, h, 9);
        d.bodies.last_mut().unwrap().fixed = true;
    }
    for i in 0..57 * 13 {
        d.splash(v((i % 57) as f32 * 0.17 - 4.85, (i / 57) as f32 * 0.17 + 0.1));
    }
    poly(&mut d, vec![v(-1.2, 2.3), v(1.2, 2.3), v(1.7, 3.1), v(1.5, 3.1), v(1.05, 2.5), v(-1.05, 2.5), v(-1.5, 3.1), v(-1.7, 3.1)], 0);
    ball(&mut d, 0.0, 3.4, 0.25, 1);
    let s = rect(&mut d, 3.0, 4.0, 0.5, 0.5, 8);
    of(&mut d, s, 1);
    d
}
fn rocket() -> Document {
    let mut d = Document::default();
    poly(&mut d, vec![v(-0.4, 0.1), v(0.4, 0.1), v(0.4, 2.2), v(0.0, 3.1), v(-0.4, 2.2)], 8);
    d.connect(Kind::Thruster { force: 0.0, angle: FRAC_PI_2, runs: Runs::Keys }, v(0.0, 0.2), Vec2::ZERO);
    d.connect(Kind::Pen, v(0.0, 0.3), Vec2::ZERO);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU;
        let b = ball(&mut d, a.cos() * 6.0, 14.0 + a.sin() * 3.0, 0.7, i + 1);
        d.get_mut(b).unwrap().fixed = true;
    }
    d
}
fn light() -> Document {
    let mut d = Document::default();
    let mut put = |b: Body, light: Light| {
        let id = d.add(Body { fixed: true, light, ..b });
        d.get_mut(id).unwrap().pos
    };
    let laser = put(Body { form: Form::Box { w: 1.0, h: 0.4 }, pos: v(-7.0, 2.2), angle: 0.42, color: COLORS[8], ..Default::default() }, Light::Stops);
    put(Body { form: Form::Poly((0..3).map(|i| Vec2::from_angle(FRAC_PI_2 + i as f32 * TAU / 3.0) * 1.5).collect()), pos: v(-3.0, 4.0), color: COLORS[5], ..Default::default() }, Light::Passes);
    put(Body { form: Form::Box { w: 0.3, h: 7.0 }, pos: v(5.0, 3.5), color: COLORS[9], ..Default::default() }, Light::Stops);
    let red = put(Body { form: Form::Box { w: 1.0, h: 0.4 }, pos: v(-7.0, 7.6), color: COLORS[8], ..Default::default() }, Light::Stops);
    // A mirror that turns by itself.
    let m = d.add(Body { form: Form::Box { w: 2.0, h: 0.2 }, pos: v(0.0, 7.6), angle: 0.9, color: COLORS[8], light: Light::Mirrors, ..Default::default() });
    d.connect(Kind::Hinge { motor: true, speed: 0.05, torque: 0.0, runs: Runs::Always }, v(0.0, 7.6), Vec2::ZERO);
    debug_assert!(d.get(m).is_some());
    d.connect(Kind::Laser { angle: 0.0, color: None }, laser, Vec2::ZERO);
    d.connect(Kind::Laser { angle: 0.0, color: Some([0xFF, 0x3B, 0x3B]) }, red, Vec2::ZERO);
    d
}
fn catapult() -> Document {
    let mut d = Document::default();
    // A ball rolls down onto a button.
    for (x, y, w, h, turn) in [(-9.2, 4.6, 4.6, 0.2, -0.2), (-6.6, 0.6, 0.2, 1.2, 0.0), (-4.6, 1.4, 0.2, 2.8, 0.0)] {
        let id = rect(&mut d, x, y, w, h, 9);
        let b = d.get_mut(id).unwrap();
        (b.fixed, b.angle) = (true, turn);
    }
    ball(&mut d, -10.8, 5.6, 0.4, 1);
    let pad = rect(&mut d, -5.6, 0.2, 1.7, 0.4, 2);
    let b = d.get_mut(pad).unwrap();
    (b.fixed, b.button) = (true, 1);
    // The button swings the arm, which throws the load at the tower.
    let rest = rect(&mut d, -2.9, 0.45, 0.4, 0.9, 9);
    d.get_mut(rest).unwrap().fixed = true;
    poly(&mut d, vec![v(-3.4, 0.9), v(0.5, 0.9), v(0.5, 1.1), v(-3.2, 1.1), v(-3.2, 1.3), v(-3.4, 1.3)], 4);
    d.connect(Kind::Hinge { motor: true, speed: 0.75, torque: 150_000.0, runs: Runs::Button(1) }, v(0.0, 1.0), Vec2::ZERO);
    let load = ball(&mut d, -2.9, 1.4, 0.3, 5);
    of(&mut d, load, 2);
    for i in 0..18 {
        rect(&mut d, 7.0 + (i % 3) as f32 * 0.72, 0.35 + (i / 3) as f32 * 0.7, 0.7, 0.7, i % 5);
    }
    d
}
/// A small motor turns ever larger gears, and the last one moves a piston.
fn gears() -> Document {
    let mut d = Document::default();
    let mut last = 0;
    for (i, (teeth, x, y)) in [(12, -5.0, 5.0), (40, -2.5, 5.3), (20, 0.0, 3.8), (60, 3.5, 5.0)].into_iter().enumerate() {
        let id = d.add(Body { form: Form::Gear { teeth }, pos: v(x, y), color: COLORS[[4, 0, 2, 1][i]], friction: 0.1, ..Default::default() });
        // Next to the one before, wherever the numbers above put it.
        if let Some(b) = d.get(last).cloned() {
            let far = geom::gear_radius(teeth) + b.half().x - 0.08;
            d.get_mut(id).unwrap().pos = b.pos + (v(x, y) - b.pos).normalize() * far;
            d.mesh(id);
        }
        let at = d.get(id).unwrap().pos;
        d.connect(Kind::Hinge { motor: i == 0, speed: 1.0, torque: 20_000.0, runs: Runs::Always }, at, Vec2::ZERO);
        last = id;
    }
    let mid = d.get(last).unwrap().pos;
    let pin = mid + v(0.0, 1.6);
    let block = rect(&mut d, pin.x + 6.0, mid.y, 1.0, 0.9, 5);
    d.get_mut(block).unwrap().friction = 0.05;
    for y in [-0.6, 0.6] {
        let id = rect(&mut d, pin.x + 6.2, mid.y + y, 5.6, 0.25, 9);
        (d.get_mut(id).unwrap().fixed, d.get_mut(id).unwrap().friction) = (true, 0.05);
    }
    let end = v(pin.x + 6.0, mid.y);
    let (along, half) = (end - pin, (end - pin).perp().normalize() * 0.1);
    // It reaches a little beyond both pins.
    let (from, to) = (pin - along.normalize() * 0.15, end + along.normalize() * 0.15);
    let rod = poly(&mut d, vec![from - half, to - half, to + half, from + half], 4);
    d.get_mut(rod).unwrap().solid = false;
    d.connect(HINGE, pin, Vec2::ZERO);
    d.connect(HINGE, end, Vec2::ZERO);
    d
}
fn marbles() -> Document {
    let mut d = Document::default();
    for i in 0..5 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let s = rect(&mut d, side * -1.2, 8.5 - i as f32 * 1.6, 6.0, 0.2, 9);
        let s = d.get_mut(s).unwrap();
        (s.fixed, s.angle) = (true, side * -0.2);
    }
    let w = rect(&mut d, 5.6, 3.4, 2.6, 0.16, 4);
    d.get_mut(w).unwrap().friction = 0.2;
    d.connect(Kind::Hinge { motor: true, speed: -0.4, torque: 0.0, runs: Runs::Always }, v(5.6, 3.4), Vec2::ZERO);
    for i in 0..18 {
        let m = ball(&mut d, -3.6 + (i % 6) as f32 * 0.42, 10.0 + (i / 6) as f32 * 0.5, 0.2, i % 8);
        of(&mut d, m, 3).bounce = 0.4;
    }
    d
}
