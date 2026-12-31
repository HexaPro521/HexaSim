//! The language of a scene: Rhai, with functions of our own. It runs when Play is pressed. A script sees only the scene,
//! and it is stopped when it runs too long, because scenes come from other people too.

use crate::geom::{self, Vec2};
use crate::model::*;
use crate::sim::{self, Input, STEP};
use crate::sound::{self, Tone};
use rhai::{AST, Array, Dynamic, Engine, EvalAltResult, FnPtr, FuncArgs, Position};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

type R<T> = Result<T, Box<EvalAltResult>>;
/// How much one call may do.
const START: u64 = 2_000_000;
const CALL: u64 = 200_000;
const MOST: usize = 2000;
/// Two things that let go for fewer steps than this did not really part.
const APART: u64 = 12;

/// What went wrong, and in which line.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub line: Option<usize>,
    pub text: String,
}
/// What a call did to the scene.
#[derive(Default, Debug)]
pub struct Change {
    pub moved: Vec<u64>,
    /// Bodies or connections are new, gone or different.
    pub built: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Thing(u64);
#[derive(Clone, Copy, PartialEq, Debug)]
struct Joint(u64);

struct Timer {
    at: f32,
    every: Option<f32>,
    run: FnPtr,
}
#[derive(Default)]
struct Ctx {
    doc: Document,
    change: Change,
    time: f32,
    input: Input,
    rng: u64,
    said: VecDeque<String>,
    /// To be played.
    tones: Vec<Tone>,
    /// Keys that went down in this step.
    fresh: u64,
    text: String,
    step: Vec<FnPtr>,
    hit: Vec<FnPtr>,
    click: Vec<FnPtr>,
    timers: Vec<Timer>,
}
type Shared = Rc<RefCell<Ctx>>;

impl Ctx {
    /// Too many at once would only be noise.
    fn play(&mut self, t: Vec<Tone>) {
        if self.tones.len() + t.len() <= 32 {
            self.tones.extend(t);
        }
    }
    fn note(&mut self, n: &Dynamic, len: f64) -> R<()> {
        let hz = if n.is_string() {
            let t = n.to_string();
            let Some(p) = sound::pitch(&t) else { return no(format!("\"{t}\" is not a note. Notes look like \"C4\", \"F#3\" or \"Bb5\"")) };
            p
        } else {
            num(n)? as f64
        };
        if !(20.0..=10_000.0).contains(&hz) {
            return no("A note has 20 to 10000 hertz");
        }
        self.play(vec![Tone { start: 0.0, from: hz, to: hz, len: len.clamp(0.02, 5.0), loud: 0.9, wave: 1 }]);
        Ok(())
    }
}
fn of_key(name: &str) -> R<u64> {
    sim::key(&name.to_lowercase()).ok_or_else(|| "There are the keys \"left\", \"right\", \"up\", \"down\", \"space\", \"enter\", \"a\" to \"z\" and \"0\" to \"9\"".into())
}

pub struct Script {
    /// Work of the calls before in this step, of the present one, and how much there may be.
    work: Rc<[Cell<u64>; 3]>,
    engine: Engine,
    ast: AST,
    ctx: Shared,
    steps: u64,
    touched: HashMap<(u64, u64), u64>,
    pressed: bool,
    /// Keys that were held in the last step.
    keys: u64,
}

/// All commands, for the help next to the code.
pub const COMMANDS: &[(&str, &[(&str, &str)])] = &[
    (
        "Make things",
        &[
            ("box(x, y, width, height)", "A box. Keep it: let b = box(0, 5, 1, 1);"),
            ("circle(x, y, radius)", "A circle"),
            ("gear(x, y, teeth)", "A gear with 10 to 300 teeth, on an axle. It fits into a gear next to it"),
            ("polygon([[0,1], [2,1], [1,3]])", "Any shape"),
            ("water(x, y)", "A drop of water"),
            ("find(\"name\")", "A body with this name. It gets one under Properties."),
            ("bodies()", "All bodies, for a loop: for b in bodies() { … }"),
            ("remove(b)", "Takes a body or a connection away"),
            ("exists(b)", "Whether it is still there"),
        ],
    ),
    (
        "Connect",
        &[
            ("hinge(x, y)", "Like the tool: joins what lies at this place"),
            ("motor(x, y, turns)", "Turns so many times a second"),
            ("weld(x, y)", "Holds together what lies at this place"),
            ("rope(x1, y1, x2, y2)", "From one place to another"),
            ("spring(x1, y1, x2, y2)", "From one place to another"),
            ("thruster(x, y, force)", "Pushes up. Change it later: t.force = 200;"),
            ("c.breaks_at = 500;", "The connection breaks under more newtons. 0: never"),
        ],
    ),
    (
        "What a body has",
        &[
            ("b.x  b.y  b.angle", "Place in metres, angle in degrees"),
            ("b.vx  b.vy  b.spin", "Speed, and degrees a second"),
            ("b.width  b.height  b.radius", "Size"),
            ("b.color", "\"red\", \"#ff8800\" or [255, 136, 0]"),
            ("b.material", "\"wood\", \"steel\", \"stone\", \"rubber\", \"ice\", \"foam\", \"super ball\" or \"glass\""),
            ("b.density  b.friction  b.bounce", "Numbers of your own"),
            ("b.belt", "Its surface carries things along, in metres a second"),
            ("b.brittle", "Shatters when a blow changes its speed by more than this; 0 is never"),
            ("b.button", "1 to 9: motors that listen to this number work while it is touched; 0 is none"),
            ("b.fixed  b.solid", "true or false"),
            ("b.name  b.mass  b.is_ground", "Mass and is_ground can only be read"),
            ("b.kick(x, y)", "Adds speed at once"),
            ("b.push(x, y)", "A force in newtons, for one step"),
        ],
    ),
    (
        "When something happens",
        &[
            ("on_step(|| { … })", "120 times a second"),
            ("on_hit(|a, b| { … })", "Two bodies begin to touch"),
            ("on_click(|x, y| { … })", "A click or a tap"),
            ("every(2, || { … })", "Every 2 seconds"),
            ("after(2, || { … })", "Once, 2 seconds from now"),
        ],
    ),
    (
        "Ask and tell",
        &[
            ("key(\"left\")", "Whether a key is held: left, right, up, down, space, enter, a to z, 0 to 9"),
            ("pressed(\"space\")", "Only in the moment when the key goes down"),
            ("mouse_x()  mouse_y()", "Where the mouse is"),
            ("time()", "Seconds since the start"),
            ("random(1, 6)", "A number between the two, with a fraction"),
            ("distance(a, b)", "Between the middles of two bodies"),
            ("gravity(0, -9.81)", "Changes the gravity"),
            ("sound(\"coin\")", "click, pop, coin, wrong, win, lose, wood, steel, stone, rubber, glass, foam or crash"),
            ("note(\"C4\")  note(440, 0.5)", "A note by name or in hertz, and how many seconds it lasts"),
            ("show(\"Score: \" + n)", "Large words in the scene"),
            ("print(n)", "A line below the code"),
        ],
    ),
    (
        "The language",
        &[
            ("let n = 5;", "A variable. Lines end with ;"),
            ("if n > 3 { … } else { … }", "Also ==, !=, &&, || and !"),
            ("for i in 0..10 { … }", "From 0 to 9"),
            ("fn tower(x) { … }", "Your own function. It sees only what it is given."),
            ("7 / 2 is 3, but 7.0 / 2 is 3.5", "Whole numbers stay whole"),
            ("// text", "A note"),
        ],
    ),
];

fn no<T>(t: impl Into<String>) -> R<T> {
    Err(t.into().into())
}
fn num(v: &Dynamic) -> R<f32> {
    let n = if let Ok(i) = v.as_int() { i as f32 } else if let Ok(f) = v.as_float() { f as f32 } else { return no(format!("A number is needed here, not {}", kind(v))) };
    if n.is_finite() && n.abs() < 1e6 { Ok(n) } else { no("This number is too large") }
}
fn kind(v: &Dynamic) -> &'static str {
    if v.is_string() {
        "a text"
    } else if v.is_unit() {
        "nothing"
    } else if v.is_bool() {
        "true or false"
    } else if v.is_array() {
        "a list"
    } else {
        "a thing"
    }
}
fn yes(v: &Dynamic) -> R<bool> {
    v.as_bool().or_else(|_| no("true or false is needed here"))
}
fn point(x: &Dynamic, y: &Dynamic) -> R<Vec2> {
    let p = Vec2::new(num(x)?, num(y)?);
    if p.abs().max_element() < 2500.0 { Ok(p) } else { no("This place is too far away") }
}
fn size(v: &Dynamic) -> R<f32> {
    let n = num(v)?;
    if (0.02..=1000.0).contains(&n) { Ok(n) } else { no("A size must be between 0.02 and 1000 metres") }
}
fn color(v: &Dynamic) -> R<[u8; 3]> {
    if let Some(a) = v.read_lock::<Array>() {
        if a.len() == 3 {
            return Ok([num(&a[0])? as u8, num(&a[1])? as u8, num(&a[2])? as u8]);
        }
        return no("A colour has three numbers: red, green and blue");
    }
    let t = v.clone().into_immutable_string().map(|s| s.to_lowercase()).unwrap_or_default();
    if let Some(h) = t.strip_prefix('#').filter(|h| h.len() == 6)
        && let Ok(n) = u32::from_str_radix(h, 16)
    {
        return Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8]);
    }
    let names = ["orange", "red", "yellow", "green", "teal", "blue", "purple", "pink", "gray", "dark"];
    match (names.iter().position(|n| *n == t), t.as_str()) {
        (Some(i), _) => Ok(COLORS[i]),
        (_, "white") => Ok([0xF4, 0xF4, 0xF5]),
        (_, "black") => Ok([0x10, 0x10, 0x12]),
        (_, "grey") => Ok(COLORS[8]),
        _ => no(format!("There is no colour \"{t}\". There are {}, white, black, or \"#ff8800\".", names.join(", "))),
    }
}
fn text(v: &Dynamic) -> String {
    v.to_string().chars().take(400).collect()
}

/// What a changed property means for the simulation.
enum Then {
    Nothing,
    Moved,
    Built,
}
type Get = fn(&Body) -> R<Dynamic>;
type Set = fn(&mut Body, &Dynamic) -> R<Then>;
fn f(v: f32) -> R<Dynamic> {
    Ok(Dynamic::from_float(v as f64))
}
const PROPS: &[(&str, Get, Option<Set>)] = &[
    ("x", |b| f(b.pos.x), Some(|b, v| point(v, &Dynamic::from_float(0.0)).map(|p| b.pos.x = p.x).map(|_| Then::Moved))),
    ("y", |b| f(b.pos.y), Some(|b, v| point(v, &Dynamic::from_float(0.0)).map(|p| b.pos.y = p.x).map(|_| Then::Moved))),
    ("angle", |b| f(b.angle.to_degrees()), Some(|b, v| num(v).map(|n| b.angle = n.to_radians()).map(|_| Then::Moved))),
    ("vx", |b| f(b.vel.x), Some(|b, v| num(v).map(|n| b.vel.x = n.clamp(-500.0, 500.0)).map(|_| Then::Moved))),
    ("vy", |b| f(b.vel.y), Some(|b, v| num(v).map(|n| b.vel.y = n.clamp(-500.0, 500.0)).map(|_| Then::Moved))),
    ("spin", |b| f(b.spin.to_degrees()), Some(|b, v| num(v).map(|n| b.spin = n.to_radians().clamp(-400.0, 400.0)).map(|_| Then::Moved))),
    ("speed", |b| f(b.vel.length()), None),
    ("mass", |b| f(b.mass()), None),
    ("is_ground", |b| Ok(b.ground().into()), None),
    ("width", |b| f(b.half().x * 2.0), Some(|b, v| resize(b, v, 0))),
    ("height", |b| f(b.half().y * 2.0), Some(|b, v| resize(b, v, 1))),
    ("radius", |b| f(b.half().x), Some(|b, v| resize(b, v, 2))),
    ("fixed", |b| Ok(b.fixed.into()), Some(|b, v| {
        if b.ground() {
            return no("The ground is always fixed");
        }
        b.fixed = yes(v)?;
        Ok(Then::Built)
    })),
    ("solid", |b| Ok(b.solid.into()), Some(|b, v| yes(v).map(|x| b.solid = x).map(|_| Then::Built))),
    ("color", |b| Ok(format!("#{:02x}{:02x}{:02x}", b.color[0], b.color[1], b.color[2]).into()), Some(|b, v| color(v).map(|c| b.color = c).map(|_| Then::Nothing))),
    ("density", |b| f(b.density), Some(|b, v| num(v).map(|n| b.density = n.clamp(1.0, 1e5)).map(|_| Then::Built))),
    ("friction", |b| f(b.friction), Some(|b, v| num(v).map(|n| b.friction = n.clamp(0.0, 5.0)).map(|_| Then::Built))),
    ("bounce", |b| f(b.bounce), Some(|b, v| num(v).map(|n| b.bounce = n.clamp(0.0, 1.0)).map(|_| Then::Built))),
    ("belt", |b| f(b.belt), Some(|b, v| num(v).map(|n| b.belt = n.clamp(-20.0, 20.0)).map(|_| Then::Built))),
    ("brittle", |b| f(b.brittle), Some(|b, v| num(v).map(|n| b.brittle = n.clamp(0.0, 100.0)).map(|_| Then::Built))),
    ("button", |b| Ok((b.button as i64).into()), Some(|b, v| num(v).map(|n| b.button = n.clamp(0.0, 9.0) as u8).map(|_| Then::Built))),
    ("name", |b| Ok(b.name.clone().into()), Some(|b, v| {
        b.name = text(v).chars().take(60).collect();
        Ok(Then::Nothing)
    })),
    ("material", |b| Ok(MATERIALS.iter().find(|m| (b.density, b.friction, b.bounce) == (m.1, m.2, m.3)).map_or("own".to_string(), |m| m.0.to_lowercase()).into()), Some(|b, v| {
        let t = text(v).to_lowercase();
        let Some(m) = MATERIALS.iter().find(|m| m.0.to_lowercase() == t) else {
            return no(format!("There is no material \"{t}\". There are {}.", MATERIALS.map(|m| m.0.to_lowercase()).join(", ")));
        };
        b.made_of(m);
        Ok(Then::Built)
    })),
];
fn resize(b: &mut Body, v: &Dynamic, what: u8) -> R<Then> {
    let n = size(v)?;
    match (&mut b.form, what) {
        (Form::Box { w, .. }, 0) => *w = n,
        (Form::Box { h, .. }, 1) => *h = n,
        (Form::Circle { r }, 2) => *r = n,
        (Form::Circle { r }, _) => *r = n / 2.0,
        (Form::Gear { teeth }, 2) => *teeth = geom::gear_teeth(n),
        (Form::Gear { teeth }, _) => *teeth = geom::gear_teeth(n / 2.0),
        (Form::Box { .. }, _) => return no("A box has a width and a height, no radius"),
        _ => return no("The size of this shape cannot be changed"),
    }
    Ok(Then::Built)
}

impl Ctx {
    fn body(&mut self, t: Thing) -> R<&mut Body> {
        match self.doc.get_mut(t.0) {
            Some(b) => Ok(b),
            None => no("This body is gone. Ask exists(b) first."),
        }
    }
    fn joint(&mut self, j: Joint) -> R<&mut Kind> {
        match self.doc.links.iter_mut().find(|l| l.id == j.0) {
            Some(l) => Ok(&mut l.kind),
            None => no("This connection is gone. Ask exists(c) first."),
        }
    }
    fn add(&mut self, form: Form, pos: Vec2) -> R<Thing> {
        if self.doc.bodies.len() >= MOST {
            return no(format!("There are {MOST} bodies already. Take old ones away with remove(b)."));
        }
        let color = COLORS[self.doc.next as usize % 8];
        self.change.built = true;
        Ok(Thing(self.doc.add(Body { form, pos, color, ..Default::default() })))
    }
    fn link(&mut self, kind: Kind, p: Vec2, q: Vec2) -> R<Joint> {
        if self.doc.links.len() >= MOST {
            return no("There are too many connections");
        }
        self.change.built = true;
        self.doc.connect(kind, p, q).map_or_else(|| no("There is no body to connect at this place"), |id| Ok(Joint(id)))
    }
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn engine(ctx: &Shared) -> Engine {
    let mut e = Engine::new();
    e.set_max_call_levels(32).set_max_expr_depths(64, 32).set_max_string_size(20_000).set_max_array_size(10_000).set_max_map_size(2_000).set_max_variables(1_000);
    e.disable_symbol("eval");
    let c = ctx.clone();
    let say = move |t: &str| {
        let mut c = c.borrow_mut();
        c.said.push_back(t.chars().take(300).collect());
        if c.said.len() > 200 {
            c.said.pop_front();
        }
    };
    let say = Rc::new(say);
    let s = say.clone();
    e.on_print(move |t| s(t));
    e.on_debug(move |t, _, p| say(&format!("{t} ({p})")));
    e.register_type_with_name::<Thing>("body").register_type_with_name::<Joint>("connection");
    e.register_fn("==", |a: Thing, b: Thing| a == b).register_fn("!=", |a: Thing, b: Thing| a != b);
    e.register_fn("to_string", |a: &mut Thing| format!("body {}", a.0)).register_fn("to_debug", |a: &mut Thing| format!("body {}", a.0));
    e.register_fn("to_string", |a: &mut Joint| format!("connection {}", a.0)).register_fn("to_debug", |a: &mut Joint| format!("connection {}", a.0));

    /// Registers a function that gets the scene first.
    macro_rules! add {
        ($name:literal, |$c:ident $(, $a:ident : $t:ty)*| -> $r:ty $body:block) => {{
            let shared = ctx.clone();
            e.register_fn($name, move |$($a: $t),*| -> R<$r> {
                #[allow(unused_mut)]
                let mut $c = shared.borrow_mut();
                $body
            });
        }};
    }
    add!("box", |c, x: Dynamic, y: Dynamic, w: Dynamic, h: Dynamic| -> Thing { c.add(Form::Box { w: size(&w)?, h: size(&h)? }, point(&x, &y)?) });
    add!("circle", |c, x: Dynamic, y: Dynamic, r: Dynamic| -> Thing { c.add(Form::Circle { r: size(&r)? }, point(&x, &y)?) });
    add!("gear", |c, x: Dynamic, y: Dynamic, teeth: Dynamic| -> Thing {
        let teeth = size(&teeth)?.round() as u32;
        if !geom::TEETH.contains(&teeth) {
            return no("A gear has 10 to 300 teeth");
        }
        let t = c.add(Form::Gear { teeth }, point(&x, &y)?)?;
        c.doc.hang_gear(t.0);
        Ok(t)
    });
    add!("polygon", |c, points: Array| -> Thing {
        let mut o = vec![];
        for p in points.iter().take(500) {
            let Some(p) = p.read_lock::<Array>() else { return no("Every corner needs two numbers: [x, y]") };
            let [x, y] = &p[..] else { return no("Every corner needs two numbers: [x, y]") };
            o.push(point(x, y)?);
        }
        let Some(o) = geom::from_line(&o, 0.002) else { return no("These corners make no shape") };
        let m = geom::centroid(&o);
        c.add(Form::Poly(o.iter().map(|p| *p - m).collect()), m)
    });
    add!("water", |c, x: Dynamic, y: Dynamic| -> bool { Ok(c.doc.splash(point(&x, &y)?)) });
    add!("find", |c, name: &str| -> Thing {
        match c.doc.bodies.iter().find(|b| b.name == name) {
            Some(b) => Ok(Thing(b.id)),
            None => no(format!("No body has the name \"{name}\"")),
        }
    });
    add!("bodies", |c| -> Array { Ok(c.doc.bodies.iter().filter(|b| !b.ground()).map(|b| Dynamic::from(Thing(b.id))).collect()) });
    add!("remove", |c, t: Thing| -> () {
        c.doc.remove(&[t.0]);
        c.change.built = true;
        Ok(())
    });
    add!("remove", |c, t: Joint| -> () {
        c.doc.remove(&[t.0]);
        c.change.built = true;
        Ok(())
    });
    add!("exists", |c, t: Thing| -> bool { Ok(c.doc.get(t.0).is_some()) });
    add!("exists", |c, t: Joint| -> bool { Ok(c.doc.link(t.0).is_some()) });
    let hinge = |motor, speed| Kind::Hinge { motor, speed, torque: 0.0, runs: Runs::Always };
    add!("hinge", |c, x: Dynamic, y: Dynamic| -> Joint {
        let p = point(&x, &y)?;
        c.link(hinge(false, 1.0), p, p)
    });
    add!("motor", |c, x: Dynamic, y: Dynamic, turns: Dynamic| -> Joint {
        let p = point(&x, &y)?;
        c.link(hinge(true, num(&turns)?.clamp(-50.0, 50.0)), p, p)
    });
    add!("weld", |c, x: Dynamic, y: Dynamic| -> Joint {
        let p = point(&x, &y)?;
        c.link(Kind::Weld { angle: 0.0 }, p, p)
    });
    add!("thruster", |c, x: Dynamic, y: Dynamic, force: Dynamic| -> Joint {
        let p = point(&x, &y)?;
        c.link(Kind::Thruster { force: num(&force)?.max(0.001), angle: std::f32::consts::FRAC_PI_2, runs: Runs::Always }, p, p)
    });
    add!("rope", |c, x: Dynamic, y: Dynamic, x2: Dynamic, y2: Dynamic| -> Joint { c.link(Kind::Rope { length: 0.0 }, point(&x, &y)?, point(&x2, &y2)?) });
    add!("spring", |c, x: Dynamic, y: Dynamic, x2: Dynamic, y2: Dynamic| -> Joint { c.link(Kind::Spring { length: 0.0, stiffness: 0.0, damping: 0.0 }, point(&x, &y)?, point(&x2, &y2)?) });

    for &(name, get, set) in PROPS {
        let c = ctx.clone();
        e.register_get(name, move |t: &mut Thing| -> R<Dynamic> { get(c.borrow_mut().body(*t)?) });
        let c = ctx.clone();
        e.register_set(name, move |t: &mut Thing, v: Dynamic| -> R<()> {
            let Some(set) = set else { return no(format!("{name} can only be read")) };
            let mut c = c.borrow_mut();
            match set(c.body(*t)?, &v)? {
                Then::Nothing => {}
                Then::Moved => c.change.moved.push(t.0),
                Then::Built => c.change.built = true,
            }
            Ok(())
        });
    }
    add!("kick", |c, t: &mut Thing, x: Dynamic, y: Dynamic| -> () {
        let by = Vec2::new(num(&x)?, num(&y)?);
        let b = c.body(*t)?;
        b.vel = (b.vel + by).clamp_length_max(500.0);
        c.change.moved.push(t.0);
        Ok(())
    });
    add!("push", |c, t: &mut Thing, x: Dynamic, y: Dynamic| -> () {
        let by = Vec2::new(num(&x)?, num(&y)?);
        let b = c.body(*t)?;
        b.vel = (b.vel + by / b.mass().max(1e-6) * STEP).clamp_length_max(500.0);
        c.change.moved.push(t.0);
        Ok(())
    });
    macro_rules! joint {
        ($name:literal, $built:literal, $($p:pat => $v:ident),+) => {{
            let c = ctx.clone();
            e.register_get($name, move |j: &mut Joint| -> R<Dynamic> {
                match c.borrow_mut().joint(*j)? { $($p => f(*$v),)+ _ => no(concat!("This connection has no ", $name)) }
            });
            let c = ctx.clone();
            e.register_set($name, move |j: &mut Joint, n: Dynamic| -> R<()> {
                let n = num(&n)?;
                let mut c = c.borrow_mut();
                match c.joint(*j)? { $($p => *$v = n,)+ _ => return no(concat!("This connection has no ", $name)) }
                c.change.built |= $built;
                Ok(())
            });
        }};
    }
    joint!("speed", false, Kind::Hinge { speed, .. } => speed);
    joint!("force", false, Kind::Thruster { force, .. } => force, Kind::Hinge { torque, .. } => torque);
    joint!("length", true, Kind::Rope { length } => length, Kind::Spring { length, .. } => length);
    joint!("stiffness", true, Kind::Spring { stiffness, .. } => stiffness);

    let c = ctx.clone();
    e.register_get("breaks_at", move |j: &mut Joint| -> R<Dynamic> {
        c.borrow_mut().joint(*j)?;
        f(c.borrow().doc.link(j.0).and_then(|l| l.breaks).unwrap_or(0.0))
    });
    let c = ctx.clone();
    e.register_set("breaks_at", move |j: &mut Joint, n: Dynamic| -> R<()> {
        let n = num(&n)?;
        let mut c = c.borrow_mut();
        if c.joint(*j)?.single() {
            return no("This connection holds nothing, so it cannot break");
        }
        if let Some(l) = c.doc.links.iter_mut().find(|l| l.id == j.0) {
            l.breaks = (n > 0.0).then_some(n);
        }
        Ok(())
    });

    fn full(n: usize) -> R<()> {
        if n < 100 { Ok(()) } else { no("This was set up too often. Put it outside of loops and of on_step.") }
    }
    add!("on_step", |c, run: FnPtr| -> () {
        full(c.step.len())?;
        c.step.push(run);
        Ok(())
    });
    add!("on_hit", |c, run: FnPtr| -> () {
        full(c.hit.len())?;
        c.hit.push(run);
        Ok(())
    });
    add!("on_click", |c, run: FnPtr| -> () {
        full(c.click.len())?;
        c.click.push(run);
        Ok(())
    });
    add!("every", |c, s: Dynamic, run: FnPtr| -> () {
        full(c.timers.len())?;
        let s = num(&s)?.max(STEP);
        let at = c.time + s;
        c.timers.push(Timer { at, every: Some(s), run });
        Ok(())
    });
    add!("after", |c, s: Dynamic, run: FnPtr| -> () {
        if c.timers.len() >= 1000 {
            return no("Too much is waiting already");
        }
        let at = c.time + num(&s)?.max(0.0);
        c.timers.push(Timer { at, every: None, run });
        Ok(())
    });
    add!("key", |c, name: &str| -> bool {
        Ok(c.input.keys() & of_key(name)? != 0)
    });
    add!("pressed", |c, name: &str| -> bool { Ok(c.fresh & of_key(name)? != 0) });
    add!("sound", |c, name: &str| -> () {
        let Some(t) = sound::named(name) else { return no(format!("There is no sound \"{name}\". There are {}", sound::NAMES.join(", "))) };
        c.play(t);
        Ok(())
    });
    add!("note", |c, n: Dynamic| -> () {
        c.note(&n, 0.3)
    });
    add!("note", |c, n: Dynamic, len: Dynamic| -> () {
        let len = num(&len)?;
        c.note(&n, len as f64)
    });
    add!("mouse_x", |c| -> f64 { Ok(c.input.mouse.x as f64) });
    add!("mouse_y", |c| -> f64 { Ok(c.input.mouse.y as f64) });
    add!("time", |c| -> f64 { Ok(c.time as f64) });
    add!("random", |c, a: Dynamic, b: Dynamic| -> f64 {
        let (a, b) = (num(&a)?, num(&b)?);
        Ok((a + (b - a) * c.random()) as f64)
    });
    add!("distance", |c, a: Thing, b: Thing| -> f64 {
        let p = c.body(a)?.pos;
        Ok(p.distance(c.body(b)?.pos) as f64)
    });
    add!("gravity", |c, x: Dynamic, y: Dynamic| -> () {
        c.doc.gravity = Vec2::new(num(&x)?, num(&y)?).clamp_length_max(1000.0);
        Ok(())
    });
    add!("show", |c, t: Dynamic| -> () {
        c.text = text(&t);
        Ok(())
    });
    e
}

/// In simple words, with the line.
fn fault(mut e: Box<EvalAltResult>) -> Fault {
    let mut line = None;
    let mut at = |p: Position| {
        if let Some(l) = p.line() {
            line = Some(l);
        }
    };
    loop {
        at(e.position());
        match *e {
            EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => e = inner,
            _ => break,
        }
    }
    let _ = e.take_position();
    let text = match &*e {
        EvalAltResult::ErrorTooManyOperations(_) | EvalAltResult::ErrorTerminated(..) => "This takes too long. Is there a loop that never ends?".into(),
        EvalAltResult::ErrorVariableNotFound(n, _) => format!("\"{n}\" is not known here. Make it first with let, and give it to functions of your own."),
        EvalAltResult::ErrorFunctionNotFound(n, _) => format!("There is no command {}. Look at its name and at what stands in the brackets.", n.replace("i64", "number").replace("f64", "number").replace("&str | ImmutableString | String", "text").replace("string", "text")),
        EvalAltResult::ErrorPropertyNotFound(n, _) | EvalAltResult::ErrorDotExpr(n, _) => format!("There is nothing called {n} here"),
        EvalAltResult::ErrorRuntime(t, _) => t.to_string(),
        o => o.to_string(),
    };
    Fault { line, text }
}

impl Script {
    /// Reads the code and runs it once. `random` makes each run different.
    pub fn start(code: &str, doc: &mut Document, input: &Input, random: u64) -> Result<Script, Fault> {
        let ctx = Shared::default();
        ctx.borrow_mut().rng = random | 1;
        let mut engine = engine(&ctx);
        let work = Rc::new([Cell::new(0), Cell::new(0), Cell::new(START)]);
        let w = work.clone();
        engine.on_progress(move |n| {
            w[1].set(n);
            (w[0].get() + n > w[2].get()).then_some(Dynamic::UNIT)
        });
        let ast = engine.compile(code).map_err(|e| {
            let p = e.position();
            Fault { line: p.line(), text: e.err_type().to_string() }
        })?;
        let mut s = Script { work, engine, ast, ctx, steps: 0, touched: HashMap::new(), pressed: input.press, keys: input.keys() };
        s.inside(doc, input, |s| s.engine.run_ast(&s.ast))?;
        s.work[2].set(CALL);
        Ok(s)
    }
    fn inside(&mut self, doc: &mut Document, input: &Input, run: impl FnOnce(&Script) -> R<()>) -> Result<Change, Fault> {
        {
            let c = &mut *self.ctx.borrow_mut();
            std::mem::swap(doc, &mut c.doc);
            (c.input, c.change) = (*input, Change::default());
        }
        (self.work[0].set(0), self.work[1].set(0));
        let r = run(self);
        let c = &mut *self.ctx.borrow_mut();
        std::mem::swap(doc, &mut c.doc);
        r.map_err(fault)?;
        Ok(std::mem::take(&mut c.change))
    }
    fn call(&self, f: &FnPtr, args: impl FuncArgs) -> R<()> {
        self.work[0].set(self.work[0].get() + self.work[1].replace(0));
        f.call::<Dynamic>(&self.engine, &self.ast, args).map(|_| ())
    }
    /// Whether it wants to know what touches.
    pub fn feels(&self) -> bool {
        !self.ctx.borrow().hit.is_empty()
    }
    /// After each step of the simulation. `touching`: bodies that touch each other now.
    pub fn step(&mut self, doc: &mut Document, input: &Input, touching: Vec<(u64, u64)>) -> Result<Change, Fault> {
        self.steps += 1;
        let now = self.steps;
        let mut hits = vec![];
        for (a, b) in touching {
            let k = (a.min(b), a.max(b));
            if self.touched.insert(k, now).is_none_or(|t| now - t > APART) {
                hits.push(k);
            }
        }
        if now.is_multiple_of(600) {
            self.touched.retain(|_, t| now - *t <= APART);
        }
        // In the same order every time.
        hits.sort_unstable();
        let click = input.press && !self.pressed;
        self.pressed = input.press;
        let fresh = input.keys() & !self.keys;
        self.keys = input.keys();
        let time = now as f32 * STEP;
        let (step, hit, clicks, due) = {
            let c = &mut *self.ctx.borrow_mut();
            c.time = time;
            c.fresh = fresh;
            let mut due = vec![];
            c.timers.retain_mut(|t| {
                if t.at > time {
                    return true;
                }
                due.push(t.run.clone());
                t.every.is_some_and(|e| {
                    t.at += e;
                    true
                })
            });
            (c.step.clone(), if hits.is_empty() { vec![] } else { c.hit.clone() }, if click { c.click.clone() } else { vec![] }, due)
        };
        if step.is_empty() && hit.is_empty() && clicks.is_empty() && due.is_empty() {
            return Ok(Change::default());
        }
        self.inside(doc, input, |s| {
            for f in step.iter().chain(&due) {
                s.call(f, ())?;
            }
            for f in &clicks {
                s.call(f, (input.mouse.x as f64, input.mouse.y as f64))?;
            }
            for f in &hit {
                for (a, b) in &hits {
                    let there = |i| s.ctx.borrow().doc.get(i).is_some();
                    if there(*a) && there(*b) {
                        s.call(f, (Thing(*a), Thing(*b)))?;
                    }
                }
            }
            Ok(())
        })
    }
    /// Large words for the scene.
    pub fn text(&self) -> String {
        self.ctx.borrow().text.clone()
    }
    /// Takes what is to be played.
    pub fn tones(&self) -> Vec<Tone> {
        std::mem::take(&mut self.ctx.borrow_mut().tones)
    }
    /// Takes what was printed since the last time.
    pub fn said(&self) -> Vec<String> {
        self.ctx.borrow_mut().said.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sim;

    fn run(code: &str, seconds: f32, input: Input) -> Result<(Document, Vec<String>, String), Fault> {
        let mut d = Document::default();
        let mut s = Script::start(code, &mut d, &input, 7)?;
        let mut sim = Sim::new(&d);
        let mut out = s.said();
        for _ in 0..(seconds / STEP) as usize {
            if !sim.step(&mut d, &input) {
                sim = Sim::new(&d);
            }
            let near = if s.feels() { sim.touching(&d) } else { vec![] };
            let c = s.step(&mut d, &input, near)?;
            if c.built {
                sim = Sim::new(&d);
            } else {
                c.moved.iter().for_each(|i| sim.put(&d, *i));
            }
            out.extend(s.said());
        }
        Ok((d, out, s.text()))
    }
    #[test]
    fn keys_and_sounds() {
        let mut d = Document::default();
        let code = r#"on_step(|| { if key("a") { print("held"); } if pressed("space") { print("jump"); sound("coin"); note("A4", 0.5); } });"#;
        let mut s = Script::start(code, &mut d, &Input::default(), 1).unwrap();
        let mut held = |names: &[&str]| {
            let input = Input { held: names.iter().map(|n| sim::key(n).unwrap()).sum(), ..Default::default() };
            s.step(&mut d, &input, vec![]).unwrap();
            (s.said().join(" "), s.tones().len())
        };
        assert_eq!(held(&["space"]), ("jump".into(), 3));
        assert_eq!(held(&["space", "a"]), ("held".into(), 0));
        assert_eq!(held(&[]), ("".into(), 0));
        assert_eq!(held(&["space"]), ("jump".into(), 3));
        assert_eq!(Input { turn: -1.0, down: true, ..Default::default() }.keys(), 0b1001);
        assert!(wrong("sound(\"moo\");").text.contains("coin"));
        assert!(wrong("note(\"H9\");").text.contains("C4"));
        assert!(wrong("key(\"shift\");").text.contains("space"));
        // A loop full of sounds stays bearable.
        let s = Script::start("for i in 0..500 { sound(\"pop\"); }", &mut Document::default(), &Input::default(), 1).unwrap();
        assert_eq!(s.tones().len(), 32);
    }
    fn wrong(code: &str) -> Fault {
        run(code, 0.2, Input::default()).map(|_| ()).unwrap_err()
    }

    #[test]
    fn builds_and_reads() {
        let (d, out, text) = run(
            r##"let b = box(1, 2.5, 2, 1); b.color = "#ff8800"; b.material = "steel"; b.name = "crate"; b.angle = 90;
            let c = circle(4, 5, 0.5); c.color = "blue"; c.fixed = true;
            for i in 0..3 { polygon([[10 + i, 1], [11 + i, 1], [10.5 + i, 2]]); }
            print(find("crate").material + " " + find("crate") .width); print(b == find("crate")); print(bodies().len());
            show("Hello " + bodies().len());"##,
            0.0,
            Input::default(),
        )
        .unwrap();
        assert_eq!(out, ["steel 2.0", "true", "5"]);
        assert_eq!(text, "Hello 5");
        assert_eq!((d.bodies.len(), d.bodies[1].color, d.bodies[1].density), (6, [255, 136, 0], 7800.0));
        assert!(d.bodies[2].fixed && d.clone().check().is_ok());
    }
    #[test]
    fn things_happen() {
        let code = r#"let n = 0; let ball = circle(0, 3, 0.5); ball.name = "ball";
            on_hit(|a, b| { if a.is_ground || b.is_ground { n += 1; print("hit " + n); if n == 1 { ball.vy = 8; } } });
            every(0.5, || print("tick"));
            after(1, || print("once " + time()));
            on_click(|x, y| { circle(x, y, 0.2); });"#;
        let (d, out, _) = run(code, 2.05, Input { press: false, ..Default::default() }).unwrap();
        assert_eq!(out.iter().filter(|o| *o == "tick").count(), 4, "{out:?}");
        assert_eq!(out.iter().filter(|o| o.starts_with("once")).count(), 1);
        assert_eq!(out.iter().filter(|o| *o == "hit 1").count(), 1);
        assert_eq!(d.bodies.len(), 2);
        // It rolls when a key is held, and lies still otherwise.
        let code = r#"let b = box(0, 0.5, 1, 1); b.friction = 0; on_step(|| { if key("right") { b.push(6000, 0); } });"#;
        let x = |turn| run(code, 1.0, Input { turn, ..Default::default() }).unwrap().0.bodies[1].pos.x;
        assert!(x(1.0) > 1.0 && x(0.0).abs() < 0.01, "{} {}", x(1.0), x(0.0));
    }
    #[test]
    fn functions_share_what_they_use() {
        let code = r#"let n = 0; let all = []; after(0.1, || { n += 1; all.push(n); }); after(0.2, || { n += 1; show("" + n + all.len()); });"#;
        assert_eq!(run(code, 0.5, Input::default()).unwrap().2, "21");
    }
    #[test]
    fn connections_can_be_changed() {
        let code = r#"let b = box(0, 5, 4, 0.3); let m = motor(0, 5, 1); after(1, || { m.speed = -2; });
            let c = circle(10, 5, 0.3); let r = rope(10, 5, 10, 8); print(r.length); after(1.5, || remove(r));"#;
        let (d, out, _) = run(code, 3.0, Input::default()).unwrap();
        assert_eq!(out, ["3.0"]);
        assert!((d.bodies[1].spin / std::f32::consts::TAU - 2.0).abs() < 0.1, "{}", d.bodies[1].spin);
        assert!(d.links.len() == 1 && d.bodies[2].pos.y < 1.0, "{} {}", d.links.len(), d.bodies[2].pos);
    }
    #[test]
    fn connections_break_in_code() {
        let code = r#"circle(0, 5, 0.3); let r = rope(0, 5, 0, 8); r.breaks_at = 10; print(r.breaks_at); after(1, || print(exists(r)));"#;
        let (d, out, _) = run(code, 2.0, Input::default()).unwrap();
        assert_eq!((out, d.links.len()), (vec!["10.0".to_string(), "false".into()], 0));
    }
    #[test]
    fn mistakes_are_explained_and_cannot_hang() {
        for (code, line, part) in [
            ("let a = 1;\nlet b = c;", 2, "\"c\" is not known"),
            ("\n\ncircle(1, 2);", 3, "no command circle"),
            ("loop { }", 1, "never ends"),
            ("on_step(|| {\n while true { let a = 1; } });", 2, "never ends"),
            ("let b = circle(0, 1, 0.5);\nremove(b);\nb.x = 3;", 3, "gone"),
            ("let b = circle(0, 1, 0.5);\non_step(||{\n b.color = \"reddish\"; });", 3, "no colour"),
            ("let b = circle(0, 1, -2);", 1, "between"),
            ("let b = circle(\"a\", 1, 2);", 1, "number is needed"),
            ("let b = box(1, 1, 1, 1);\nb.mass = 3;", 2, "only be read"),
            ("let a = [];\nloop { a.push(a); }", 2, ""),
            ("let s = \"abcdefgh\";\nloop { s += s; }", 2, ""),
            ("for i in 0..5000 { circle(i % 50, i, 0.1); }", 1, "already"),
            ("fn f() { f(); }\nf();", 2, ""),
            ("circle(1, 2, 3)\ncircle(1, 2, 3)", 1, ";"),
            ("import \"std::fs\" as f;", 1, ""),
            ("eval(\"1\");", 1, ""),
        ] {
            let e = wrong(code);
            println!("{code:?} -> {e:?}");
            // A loop that never ends cannot say where it is.
            assert!((e.line == Some(line) || e.line.is_none() && part == "never ends") && e.text.contains(part), "{code} {e:?}");
        }
    }
}
