//! A scene: bodies, what connects them, and water. Metres, kilograms, seconds and radians; y points up.

use crate::geom::{self, Outline, Vec2, turn};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Form {
    Circle { r: f32 },
    Box { w: f32, h: f32 },
    /// Around its centre of mass.
    Poly(Outline),
    /// A gear. See `geom::gear`.
    Gear { teeth: u32 },
    /// Everything below its own y = 0.
    Ground,
}

/// What a body does to light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light {
    #[default]
    Stops,
    Mirrors,
    /// Like glass.
    Passes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Body {
    pub id: u64,
    pub form: Form,
    pub pos: Vec2,
    pub angle: f32,
    pub vel: Vec2,
    pub spin: f32,
    /// Hangs in place whatever happens.
    pub fixed: bool,
    /// Touches other things, not only the ground.
    pub solid: bool,
    pub color: [u8; 3],
    pub density: f32,
    pub friction: f32,
    pub bounce: f32,
    /// How fast its surface runs around it like a conveyor belt, clockwise in metres per second.
    #[serde(skip_serializing_if = "is_zero")]
    pub belt: f32,
    /// Shatters when a blow would change its speed by more than this, in metres per second. 0 is never.
    #[serde(skip_serializing_if = "is_zero")]
    pub brittle: f32,
    /// With a number from 1 to 9 it is a button: what listens to that number works while something touches it.
    #[serde(skip_serializing_if = "is_none")]
    pub button: u8,
    pub light: Light,
    /// How scripts find it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}
impl Default for Body {
    fn default() -> Self {
        let m = &MATERIALS[0];
        Body {
            id: 0,
            form: Form::Circle { r: 0.5 },
            pos: Vec2::ZERO,
            angle: 0.0,
            vel: Vec2::ZERO,
            spin: 0.0,
            fixed: false,
            solid: true,
            color: COLORS[0],
            density: m.1,
            friction: m.2,
            bounce: m.3,
            belt: 0.0,
            brittle: 0.0,
            button: 0,
            light: Light::Stops,
            name: String::new(),
        }
    }
}

fn is_none(v: &u8) -> bool {
    *v == 0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// Name, density, friction, bounce.
pub const MATERIALS: [(&str, f32, f32, f32); 8] = [
    ("Wood", 600.0, 0.5, 0.3),
    ("Steel", 7800.0, 0.4, 0.2),
    ("Stone", 2500.0, 0.7, 0.1),
    ("Rubber", 1100.0, 1.0, 0.8),
    ("Ice", 920.0, 0.03, 0.1),
    ("Foam", 60.0, 0.6, 0.3),
    ("Super ball", 1100.0, 0.8, 1.0),
    ("Glass", 2500.0, 0.4, 0.05),
];
/// How easily glass shatters.
pub const GLASS: f32 = 4.0;
pub const COLORS: [[u8; 3]; 10] = [
    [0xE0, 0x8A, 0x4E],
    [0xE4, 0x5D, 0x5D],
    [0xE8, 0xC2, 0x4A],
    [0x7F, 0xC0, 0x5A],
    [0x3F, 0xB0, 0xA0],
    [0x4F, 0x9B, 0xE0],
    [0x8C, 0x7A, 0xE6],
    [0xD8, 0x72, 0xB8],
    [0x9A, 0x9A, 0x9E],
    [0x5C, 0x5C, 0x62],
];

impl Body {
    /// A button that things fall through, such as a light barrier.
    pub fn zone(&self) -> bool {
        self.button > 0 && self.fixed && !self.solid
    }
    pub fn made_of(&mut self, m: &(&str, f32, f32, f32)) {
        (_, self.density, self.friction, self.bounce) = *m;
        self.brittle = if m.0 == "Glass" { GLASS } else { 0.0 };
    }
    pub fn world(&self, p: Vec2) -> Vec2 {
        self.pos + turn(p, self.angle)
    }
    pub fn local(&self, p: Vec2) -> Vec2 {
        turn(p - self.pos, -self.angle)
    }
    pub fn ground(&self) -> bool {
        self.form == Form::Ground
    }
    /// Its corners around the middle. Empty for the ground.
    pub fn outline(&self) -> Outline {
        match &self.form {
            Form::Circle { r } => (0..48).map(|i| Vec2::from_angle(i as f32 / 48.0 * TAU) * *r).collect(),
            Form::Box { w, h } => [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Vec2::new(x * w / 2.0, y * h / 2.0)).to_vec(),
            Form::Poly(o) => o.clone(),
            Form::Gear { teeth } => geom::gear(*teeth),
            Form::Ground => vec![],
        }
    }
    pub fn contains(&self, p: Vec2) -> bool {
        let p = self.local(p);
        match &self.form {
            Form::Circle { r } => p.length() <= *r,
            Form::Box { w, h } => p.x.abs() <= w / 2.0 && p.y.abs() <= h / 2.0,
            Form::Poly(o) => geom::inside(o, p),
            Form::Gear { teeth } => p.length() <= geom::gear_radius(*teeth),
            Form::Ground => p.y <= 0.0,
        }
    }
    pub fn mass(&self) -> f32 {
        let a = match &self.form {
            Form::Circle { r } => TAU / 2.0 * r * r,
            Form::Box { w, h } => w * h,
            Form::Poly(o) => geom::area(o),
            Form::Gear { teeth } => geom::area(&geom::gear(*teeth)),
            Form::Ground => 0.0,
        };
        a * self.density
    }
    /// Half the width and height of the shape before it is turned.
    pub fn half(&self) -> Vec2 {
        match &self.form {
            Form::Circle { r } => Vec2::splat(*r),
            Form::Gear { teeth } => Vec2::splat(geom::gear_reach(*teeth)),
            Form::Box { w, h } => Vec2::new(*w, *h) / 2.0,
            Form::Poly(o) => o.iter().fold(Vec2::ZERO, |m, p| m.max(p.abs())),
            Form::Ground => Vec2::ZERO,
        }
    }
    /// Makes the shape reach to `to` from its middle.
    pub fn resize(&mut self, to: Vec2) {
        let old = self.half();
        let to = to.abs().max(Vec2::splat(0.03));
        match &mut self.form {
            Form::Circle { r } => *r = to.max_element(),
            Form::Gear { teeth } => *teeth = geom::gear_teeth(to.max_element()),
            Form::Box { w, h } => (*w, *h) = (to.x * 2.0, to.y * 2.0),
            Form::Poly(o) => {
                let k = (to.length() / old.length().max(1e-6)).clamp(0.05, 20.0);
                o.iter_mut().for_each(|p| *p *= k);
            }
            Form::Ground => {}
        }
    }
}

/// What works a motor or a thruster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Runs {
    #[default]
    Always,
    /// The left and right arrow keys, or up for a thruster.
    Keys,
    /// While a button with this number is touched.
    Button(u8),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Hinge {
        motor: bool,
        /// Turns per second, clockwise.
        speed: f32,
        /// The largest torque in newton metres.
        torque: f32,
        runs: Runs,
    },
    /// `angle`: how much the second body is turned against the first.
    Weld { angle: f32 },
    Spring { length: f32, stiffness: f32, damping: f32 },
    Rope { length: f32 },
    /// Pushes in the direction `angle` of its body.
    Thruster { force: f32, angle: f32, runs: Runs },
    /// Draws a line where it goes.
    Pen,
    /// Shines in the direction `angle` of its body. None is white.
    Laser { angle: f32, color: Option<[u8; 3]> },
}
impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Hinge { motor: false, .. } => "Hinge",
            Kind::Hinge { .. } => "Motor",
            Kind::Weld { .. } => "Weld",
            Kind::Spring { .. } => "Spring",
            Kind::Rope { .. } => "Rope",
            Kind::Thruster { .. } => "Thruster",
            Kind::Pen => "Pen",
            Kind::Laser { .. } => "Laser",
        }
    }
    /// Sits on one body and connects nothing.
    pub fn single(&self) -> bool {
        matches!(self, Kind::Thruster { .. } | Kind::Pen | Kind::Laser { .. })
    }
    /// Holds two bodies in one place against each other.
    pub fn stiff(&self) -> bool {
        matches!(self, Kind::Hinge { .. } | Kind::Weld { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: u64,
    pub kind: Kind,
    pub a: u64,
    /// None is the background.
    pub b: Option<u64>,
    /// The points on `a` and on `b`, each as its body sees it.
    pub pa: Vec2,
    pub pb: Vec2,
    /// It breaks when it is pulled harder than this, in newtons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaks: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    pub p: Vec2,
    pub v: Vec2,
    pub r: f32,
}
pub const MAX_DROPS: usize = 3000;
const MAX_BODIES: usize = 5000;
/// Pieces of glass smaller than this, in square metres, do not break again.
const SMALLEST: f32 = 0.012;
/// With more bodies than this, nothing shatters any more.
const MOST_PIECES: usize = 1200;
pub const MAX_CODE: usize = 200_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    pub bodies: Vec<Body>,
    pub links: Vec<Link>,
    pub water: Vec<Drop>,
    pub gravity: Vec2,
    /// How much the air slows things down.
    pub air: f32,
    /// How strongly bodies attract each other, in thousandths of N·m²/kg². In nature it is far too little to see.
    #[serde(skip_serializing_if = "is_zero")]
    pub attract: f32,
    pub next: u64,
    /// Runs with Play: see `script.rs`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
}
impl Default for Document {
    /// Flat ground to build on.
    fn default() -> Self {
        let mut d = Document { bodies: vec![], links: vec![], water: vec![], gravity: Vec2::new(0.0, -9.81), air: 0.02, attract: 0.0, next: 1, code: String::new() };
        d.add(Body { form: Form::Ground, fixed: true, color: COLORS[9], friction: 0.7, bounce: 0.2, ..Default::default() });
        d
    }
}

impl Document {
    pub fn add(&mut self, mut b: Body) -> u64 {
        b.id = self.next;
        self.next += 1;
        self.bodies.push(b);
        self.next - 1
    }
    pub fn get(&self, id: u64) -> Option<&Body> {
        self.bodies.iter().find(|b| b.id == id)
    }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Body> {
        self.bodies.iter_mut().find(|b| b.id == id)
    }
    pub fn link(&self, id: u64) -> Option<&Link> {
        self.links.iter().find(|l| l.id == id)
    }
    /// Bodies at a point, the front one first.
    pub fn at(&self, p: Vec2) -> impl Iterator<Item = &Body> {
        self.bodies.iter().rev().filter(move |b| b.contains(p))
    }
    /// Both ends of a link in the world. Links on one body have one place.
    pub fn ends(&self, l: &Link) -> [Vec2; 2] {
        let a = self.get(l.a).map_or(l.pa, |b| b.world(l.pa));
        let b = match l.b {
            Some(b) => self.get(b).map_or(l.pb, |b| b.world(l.pb)),
            None if l.kind.single() => a,
            None => l.pb,
        };
        [a, b]
    }
    /// For a new gear: slides well, fits into its neighbour, and hangs on an axle.
    pub fn hang_gear(&mut self, id: u64) {
        if let Some(b) = self.get_mut(id) {
            b.friction = b.friction.min(0.1);
        }
        self.mesh(id);
        if let Some(at) = self.get(id).map(|b| b.pos) {
            self.connect(Kind::Hinge { motor: false, speed: 0.5, torque: 0.0, runs: Runs::Always }, at, at);
        }
    }
    /// Moves and turns a gear so that its teeth fit into those of a gear next to it, if one is close.
    pub fn mesh(&mut self, id: u64) -> bool {
        let Some(b) = self.get(id) else { return false };
        let Form::Gear { teeth } = b.form else { return false };
        let (pos, angle, n) = (b.pos, b.angle, teeth as f32);
        let near = self.bodies.iter().filter(|o| o.id != id && o.solid).filter_map(|o| {
            let Form::Gear { teeth } = o.form else { return None };
            let far = geom::gear_radius(teeth) + geom::gear_radius(n as u32);
            let off = (o.pos.distance(pos) - far).abs();
            (off < 0.25).then_some((off, o.pos, o.angle, teeth as f32, far))
        });
        let Some((_, at, turned, other, far)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else { return false };
        let way = (pos - at).to_angle();
        let to = at + Vec2::from_angle(way) * far;
        // A tooth of one comes where the other has a gap. The smallest turn that does it is enough.
        let step = TAU / n;
        let want = way + TAU / 2.0 - step / 2.0 + other * (way - turned) / n;
        let by = (want - angle + step / 2.0).rem_euclid(step) - step / 2.0;
        let ids = self.group(&[id]);
        self.shift(&ids, to - pos, pos, by);
        true
    }
    /// Connects what is at two points. None if there is nothing to connect.
    pub fn connect(&mut self, mut kind: Kind, p: Vec2, q: Vec2) -> Option<u64> {
        let single = kind.single();
        let (mut p, mut q) = (p, q);
        let (a, b) = if kind.stiff() || single {
            q = p;
            let mut it = self.at(p).filter(|b| !b.ground()).map(|b| b.id);
            (it.next()?, if single { None } else { it.next() })
        } else {
            let top = |p| self.at(p).find(|b| !b.ground()).map(|b| b.id);
            match (top(p), top(q)) {
                (Some(a), b) if b != Some(a) => (a, b),
                (None, Some(b)) => {
                    std::mem::swap(&mut p, &mut q);
                    (b, None)
                }
                _ => return None,
            }
        };
        // A motor for something that hangs there already.
        if let Kind::Hinge { motor: true, speed, torque, runs } = kind {
            let (own, mass) = (self.get(a)?.pos, self.get(a)?.mass() * self.get(a)?.half().max_element());
            let there = |l: &&mut Link| l.a == a && l.b == b && matches!(l.kind, Kind::Hinge { motor: false, .. });
            let place = self.get(a)?.local(p);
            if let Some(l) = self.links.iter_mut().filter(there).find(|l| l.pa.distance(place) < 0.15 || l.pa == Vec2::ZERO && own.distance(p) < 0.3) {
                l.kind = Kind::Hinge { motor: true, speed, torque: if torque == 0.0 { nice(mass * 12.0) } else { torque }, runs };
                return Some(l.id);
            }
        }
        let mass = self.get(a)?.mass();
        let own = self.get(a)?;
        match &mut kind {
            Kind::Weld { angle } => *angle = b.and_then(|b| self.get(b)).map_or(0.0, |b| b.angle) - own.angle,
            Kind::Hinge { torque, .. } if *torque == 0.0 => *torque = nice(mass * own.half().max_element() * 12.0),
            Kind::Thruster { force, .. } if *force == 0.0 => *force = nice(mass * 15.0),
            Kind::Rope { length } => *length = p.distance(q).max(0.05),
            Kind::Spring { length, stiffness, damping } => {
                *length = p.distance(q).max(0.05);
                if *stiffness == 0.0 {
                    // About one swing each second.
                    *stiffness = nice(own.mass() * 45.0);
                    *damping = nice((own.mass() * *stiffness).sqrt() * 0.15);
                }
            }
            _ => {}
        }
        let pb = b.and_then(|b| self.get(b)).map_or(q, |b| b.local(q));
        let l = Link { id: self.next, kind, a, b, pa: own.local(p), pb, breaks: None };
        self.next += 1;
        self.links.push(l);
        Some(self.next - 1)
    }
    /// A load at which this connection breaks when it has to carry about three times its body.
    pub fn some_strength(&self, l: &Link) -> f32 {
        nice(self.get(l.a).map_or(10.0, Body::mass) * 30.0)
    }
    /// These bodies and all that hinges and welds hold on to them.
    pub fn group(&self, ids: &[u64]) -> Vec<u64> {
        let mut out = ids.to_vec();
        let mut i = 0;
        while i < out.len() {
            for l in self.links.iter().filter(|l| l.kind.stiff()) {
                let other = if l.a == out[i] { l.b } else if l.b == Some(out[i]) { Some(l.a) } else { None };
                if let Some(o) = other.filter(|o| !out.contains(o)) {
                    out.push(o);
                }
            }
            i += 1;
        }
        out
    }
    /// Moves and turns bodies, with the places where they hang on the background.
    pub fn shift(&mut self, ids: &[u64], by: Vec2, around: Vec2, angle: f32) {
        let go = |p: Vec2| around + turn(p - around, angle) + by;
        for l in &mut self.links {
            if l.b.is_none() && ids.contains(&l.a) {
                if l.kind.stiff() {
                    l.pb = go(l.pb);
                }
                if let Kind::Weld { angle: w } = &mut l.kind {
                    *w -= angle;
                }
            }
        }
        for b in self.bodies.iter_mut().filter(|b| ids.contains(&b.id)) {
            b.pos = go(b.pos);
            b.angle += angle;
        }
    }
    pub fn remove(&mut self, ids: &[u64]) {
        self.bodies.retain(|b| !ids.contains(&b.id));
        self.links.retain(|l| !ids.contains(&l.id) && !ids.contains(&l.a) && l.b.is_none_or(|b| !ids.contains(&b)));
    }
    /// Copies bodies and the links between them. Returns the new bodies.
    pub fn copy(&mut self, ids: &[u64], by: Vec2) -> Vec<u64> {
        let mut new = vec![];
        for b in self.bodies.clone().into_iter().filter(|b| ids.contains(&b.id)) {
            let old = b.id;
            new.push((old, self.add(Body { pos: b.pos + by, ..b })));
        }
        let find = |id| new.iter().find(|n| n.0 == id).map(|n| n.1);
        for l in self.links.clone() {
            let b = l.b.map(find);
            if let Some(a) = find(l.a)
                && b != Some(None)
            {
                let pb = if l.b.is_none() { l.pb + by } else { l.pb };
                self.links.push(Link { id: self.next, a, b: b.flatten(), pb, ..l });
                self.next += 1;
            }
        }
        new.into_iter().map(|n| n.1).collect()
    }
    /// Cuts everything that a line passes through. Returns how many bodies were cut.
    pub fn cut(&mut self, p: Vec2, q: Vec2) -> usize {
        let mut n = 0;
        for i in 0..self.bodies.len() {
            let b = self.bodies[i].clone();
            let Some(parts) = geom::split(&b.outline(), b.local(p), b.local(q)) else { continue };
            n += 1;
            self.replace(i, parts.to_vec());
        }
        n
    }
    /// Puts pieces in the place of a body. They share its links. Returns the numbers of the pieces.
    fn replace(&mut self, i: usize, parts: Vec<Outline>) -> Vec<u64> {
        let b = self.bodies[i].clone();
        let new = self.next;
        let mid: Vec<Vec2> = parts.iter().map(|o| geom::centroid(o)).collect();
        let ids: Vec<u64> = (0..parts.len()).map(|k| if k == 0 { b.id } else { new + k as u64 - 1 }).collect();
        // The piece that a point is in, or else the nearest one.
        let of = |p: Vec2| parts.iter().position(|o| geom::inside(o, p)).unwrap_or_else(|| (0..parts.len()).min_by(|a, b| mid[*a].distance(p).total_cmp(&mid[*b].distance(p))).unwrap());
        for l in &mut self.links {
            if l.a == b.id {
                let k = of(l.pa);
                l.pa -= mid[k];
                l.a = ids[k];
            }
            if l.b == Some(b.id) {
                let k = of(l.pb);
                l.pb -= mid[k];
                l.b = Some(ids[k]);
            }
        }
        for (k, o) in parts.iter().enumerate() {
            let arm = turn(mid[k], b.angle);
            let part = Body {
                form: Form::Poly(o.iter().map(|p| *p - mid[k]).collect()),
                pos: b.pos + arm,
                vel: b.vel + arm.perp() * b.spin,
                ..b.clone()
            };
            if k == 0 {
                self.bodies[i] = part;
            } else {
                let id = self.add(part);
                debug_assert_eq!(id, ids[k]);
            }
        }
        ids
    }
    /// Breaks a body into pieces around the point where it was hit. Returns them.
    pub fn shatter(&mut self, id: u64, at: Vec2) -> Vec<u64> {
        let Some(i) = self.bodies.iter().position(|b| b.id == id) else { return vec![] };
        let b = &self.bodies[i];
        let mut parts = vec![b.outline()];
        let all = geom::area(&parts[0]);
        let hit = b.local(at);
        // By chance, but the same every time.
        let mut seed = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((at.x.to_bits() as u64) << 32 | at.y.to_bits() as u64) | 1;
        let mut chance = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let (half, size) = (b.half(), b.half().length());
        let turned = chance();
        for k in 0..9 {
            // Cracks run through the point, a little inside, and others cross them anywhere.
            let through = k < 4;
            let angle = if through { (k as f32 + turned + chance() * 0.6) / 4.0 * TAU / 2.0 } else { chance() * TAU };
            let along = Vec2::from_angle(angle);
            let from = if through { hit * 0.75 + along.perp() * (chance() - 0.5) * 0.08 * size } else { Vec2::new(chance() * 1.7 - 0.85, chance() * 1.7 - 0.85) * half };
            parts = parts.into_iter().flat_map(|o| {
                if geom::area(&o) < (all / 40.0).max(SMALLEST) {
                    return vec![o];
                }
                match geom::split(&o, from - along * size * 4.0, from + along * size * 4.0) {
                    Some(two) if two.iter().all(|t| geom::area(t) > SMALLEST / 4.0) => two.to_vec(),
                    _ => vec![o],
                }
            }).collect();
        }
        if parts.len() < 2 || self.bodies.len() + parts.len() > MOST_PIECES {
            return vec![];
        }
        let ids = self.replace(i, parts);
        for b in self.bodies.iter_mut().filter(|b| ids.contains(&b.id)) {
            b.fixed = false;
            // Small pieces are harder to break, and the smallest stay whole.
            b.brittle = if geom::area(&b.outline()) < SMALLEST * 3.0 { 0.0 } else { b.brittle * 1.4 };
            // A little room between them, so that they do not push each other away.
            if let Form::Poly(o) = &mut b.form {
                o.iter_mut().for_each(|p| *p *= 0.985);
            }
        }
        ids
    }
    pub fn splash(&mut self, p: Vec2) -> bool {
        let free = self.water.len() < MAX_DROPS
            && !self.water.iter().any(|d| d.p.distance(p) < DROP * 1.8)
            && !self.bodies.iter().any(|b| b.solid && b.contains(p));
        if free {
            self.water.push(Drop { p, v: Vec2::ZERO, r: DROP });
        }
        free
    }
    /// Checks a file. Broken ones could stop the program.
    pub fn check(&mut self) -> Result<(), String> {
        let bad = || "The file is damaged.".to_string();
        let ok = |v: &[f32]| v.iter().all(|x| x.is_finite() && x.abs() < 1e7);
        if self.bodies.len() > MAX_BODIES || self.links.len() > MAX_BODIES || self.water.len() > MAX_DROPS || self.code.len() > MAX_CODE || !ok(&[self.gravity.x, self.gravity.y, self.air]) {
            return Err(bad());
        }
        self.bodies.iter_mut().for_each(|b| b.button = b.button.min(9));
        for l in &mut self.links {
            if let Kind::Hinge { runs: Runs::Button(n), .. } | Kind::Thruster { runs: Runs::Button(n), .. } = &mut l.kind {
                *n = (*n).clamp(1, 9);
            }
        }
        let mut ids = std::collections::HashSet::new();
        for b in &self.bodies {
            let shape = match &b.form {
                Form::Circle { r } => *r > 0.0 && ok(&[*r]),
                Form::Box { w, h } => *w > 0.0 && *h > 0.0 && ok(&[*w, *h]),
                Form::Poly(o) => (3..=2000).contains(&o.len()) && o.iter().all(|p| ok(&[p.x, p.y])) && geom::area(o) > 0.0,
                Form::Gear { teeth } => geom::TEETH.contains(teeth),
                Form::Ground => true,
            };
            let n = [b.pos.x, b.pos.y, b.angle, b.vel.x, b.vel.y, b.spin, b.density, b.friction, b.bounce];
            if !shape || !ok(&n) || b.density <= 0.0 || !ids.insert(b.id) {
                return Err(bad());
            }
        }
        for l in &self.links {
            let numbers = match &l.kind {
                Kind::Hinge { speed, torque, .. } => ok(&[*speed]) && torque.is_finite(),
                Kind::Weld { angle } => ok(&[*angle]),
                Kind::Spring { length, stiffness, damping } => ok(&[*length]) && stiffness.is_finite() && damping.is_finite(),
                Kind::Rope { length } => ok(&[*length]) && *length > 0.0,
                Kind::Thruster { force, angle, .. } => force.is_finite() && ok(&[*angle]),
                Kind::Laser { angle, .. } => ok(&[*angle]),
                Kind::Pen => true,
            };
            let numbers = numbers && l.breaks.is_none_or(|b| b.is_finite() && b > 0.0);
            if !numbers || !ids.contains(&l.a) || l.b.is_some_and(|b| b == l.a || !ids.contains(&b)) || !ok(&[l.pa.x, l.pa.y, l.pb.x, l.pb.y]) {
                return Err(bad());
            }
        }
        if self.water.iter().any(|d| !ok(&[d.p.x, d.p.y, d.v.x, d.v.y, d.r]) || d.r <= 0.0) {
            return Err(bad());
        }
        let top = self.bodies.iter().map(|b| b.id).chain(self.links.iter().map(|l| l.id)).max().unwrap_or(0);
        self.next = self.next.max(top.saturating_add(1));
        Ok(())
    }
}
/// The usual radius of a drop of water.
pub const DROP: f32 = 0.07;

/// Two digits, which look better in a field.
fn nice(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let k = 10f32.powf(v.log10().floor() - 1.0);
    (v / k).round() * k
}
