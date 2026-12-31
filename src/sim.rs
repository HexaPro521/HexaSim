//! Moves a scene with the Rapier physics engine. The document stays the truth: every step writes back to it,
//! and after a change by hand a new `Sim` is made from it.

use crate::geom::{self, Vec2};
use crate::model::{Body, Document, Drop, Form, Kind, Runs};
use std::f32::consts::{PI, TAU};
use crate::sound::{Noise, QUIET};
use rapier2d::prelude::*;
use std::collections::HashSet;

/// Seconds in one step.
pub const STEP: f32 = 1.0 / 120.0;
/// Only this many of the heaviest bodies attract others.
const PULLERS: usize = 200;
/// What moves farther away than this is gone.
const EDGE: f32 = 3000.0;

/// Keys with names for scripts. The arrow keys come first and are kept in `turn`, `up` and `down`.
pub const KEYS: [&str; 42] = [
    "left", "right", "up", "down", "space", "enter", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "0", "1", "2", "3", "4", "5",
    "6", "7", "8", "9",
];
/// The bit of a key.
pub fn key(name: &str) -> Option<u64> {
    KEYS.iter().position(|k| *k == name).map(|i| 1 << i)
}
/// What the person does while it runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// A body, the held point on it, and where the pointer is.
    pub hold: Option<(u64, Vec2, Vec2)>,
    /// -1 for the left arrow key, 1 for the right one.
    pub turn: f32,
    pub up: bool,
    /// Only for scripts: the other arrow key, the mouse, and whether it is pressed.
    pub down: bool,
    pub mouse: Vec2,
    pub press: bool,
    /// The other keys that scripts can ask for, a bit for each of `KEYS`.
    pub held: u64,
    /// The body under the finger or the pressed mouse.
    pub finger: Option<u64>,
}

impl Input {
    /// All keys that are held.
    pub fn keys(&self) -> u64 {
        self.held | (self.turn < 0.0) as u64 | ((self.turn > 0.0) as u64) << 1 | (self.up as u64) << 2 | (self.down as u64) << 3
    }
}

pub struct Sim {
    world: PhysicsWorld,
    bodies: Vec<RigidBodyHandle>,
    drops: Vec<RigidBodyHandle>,
    /// Hinges with a motor: their number in the document.
    motors: Vec<(usize, ImpulseJointHandle)>,
    /// All connections that carry something: their number in the document and the force on them now.
    loads: Vec<(usize, ImpulseJointHandle, f32)>,
    /// Gears on axles whose teeth are in each other.
    pairs: Vec<[Gear; 2]>,
    /// The buttons that are touched now, a bit for each number.
    pub pressed: u16,
    /// Whether to look for things that can be heard, and what was found.
    pub listen: bool,
    pub noises: Vec<Noise>,
    /// Bodies that touch each other.
    near: HashSet<(usize, usize)>,
}

/// A gear that is held by an axle. Two of them are coupled exactly, because many heavy teeth in a row
/// would slip through each other. Loose gears only have their teeth.
#[derive(Clone, Copy)]
struct Gear {
    body: RigidBodyHandle,
    /// What the axle is on. None is the background.
    on: Option<RigidBodyHandle>,
    teeth: f32,
    r: f32,
}

const GROUND: Group = Group::GROUP_1;
const THINGS: Group = Group::GROUP_2;
const GHOSTS: Group = Group::GROUP_3;
const WATER: Group = Group::GROUP_4;

/// Drops push each other within this distance.
const REACH: f32 = 0.26;
/// Mass of a drop by the size of its collider, so that a pool weighs as much as water.
const WET: f32 = 1000.0;
/// How close drops like to be, how hard they push back, and how much they rub.
const REST: f32 = 1.2;
const PUSH: f32 = 70.0;
const PUSH_NEAR: f32 = 100.0;
const RUB: f32 = 6.0;

/// Pressure and friction inside the water: double density relaxation (Clavet and others, 2005), as changes of speed.
fn flow(w: &mut [Drop]) {
    let cell = |p: Vec2| (p / REACH).floor().as_ivec2();
    let key = |c: glam::IVec2| ((c.y as i64) << 32) + c.x as i64;
    let mut order: Vec<(i64, u32)> = w.iter().enumerate().map(|(i, d)| (key(cell(d.p)), i as u32)).collect();
    order.sort_unstable();
    let mut pairs = vec![];
    // Each pair once: the rest of the own cell, the next one, and the three above.
    let mut above = 0;
    for (n, &(k, i)) in order.iter().enumerate() {
        let p = w[i as usize].p;
        let mut look = |j: u32| {
            let d = w[j as usize].p - p;
            let l = d.length();
            if l < REACH {
                pairs.push((i as usize, j as usize, if l > 1e-5 { d / l } else { Vec2::Y }, 1.0 - l / REACH));
            }
        };
        order[n + 1..].iter().take_while(|o| o.0 <= k + 1).for_each(|o| look(o.1));
        let c = cell(p);
        let from = key(glam::IVec2::new(c.x - 1, c.y + 1));
        while above < order.len() && order[above].0 < from {
            above += 1;
        }
        order[above..].iter().take_while(|o| o.0 <= from + 2).for_each(|o| look(o.1));
    }
    let mut dense = vec![(0f32, 0f32); w.len()];
    for &(i, j, _, q) in &pairs {
        for k in [i, j] {
            dense[k].0 += q * q;
            dense[k].1 += q * q * q;
        }
    }
    for (i, j, n, q) in pairs {
        let press = |k: usize| ((dense[k].0 - REST) * PUSH).max(-8.0);
        let push = (press(i) + press(j)) * q + (dense[i].1 + dense[j].1) * PUSH_NEAR * q * q;
        let rub = (w[i].v - w[j].v).dot(n) * RUB * q;
        let v = n * ((push + rub) * STEP / 2.0);
        w[i].v -= v;
        w[j].v += v;
    }
}

/// How far the teeth are from the middle of the gaps, as a part of a tooth: from -PI to PI, 0 is exact.
fn phase(g: &Gear, h: &Gear, p: Vec2, q: Vec2, a: f32, b: f32) -> f32 {
    let way = (q - p).to_angle();
    let e = g.teeth * (a - way) + h.teeth * (b - way - PI) + PI;
    (e + PI).rem_euclid(TAU) - PI
}

fn shape(b: &Body) -> Option<SharedShape> {
    Some(match &b.form {
        Form::Circle { r } => SharedShape::ball(*r),
        Form::Box { w, h } => SharedShape::cuboid(w / 2.0, h / 2.0),
        Form::Ground => SharedShape::halfspace(Vector::Y),
        Form::Gear { teeth } => {
            let o = geom::gear(*teeth);
            let middle: Vec<Vec2> = o.chunks(8).flat_map(|t| [t[0], t[7]]).collect();
            let parts = std::iter::once(middle).chain(o.chunks(8).map(<[Vec2]>::to_vec));
            SharedShape::compound(parts.filter_map(|p| Some((Pose::IDENTITY, SharedShape::convex_polyline(p)?))).collect())
        }
        Form::Poly(o) if geom::convex(o) => SharedShape::convex_polyline(o.clone())?,
        Form::Poly(o) => {
            let parts: Vec<_> = geom::triangles(o)
                .into_iter()
                .map(|t| t.map(|i| o[i as usize]))
                .filter(|t| geom::area(t) > 1e-7)
                .filter_map(|t| Some((Pose::IDENTITY, SharedShape::convex_polyline(t.to_vec())?)))
                .collect();
            if parts.is_empty() {
                return None;
            }
            SharedShape::compound(parts)
        }
    })
}
fn drop_body(d: &Drop, air: f32) -> (RigidBodyBuilder, ColliderBuilder) {
    (
        RigidBodyBuilder::dynamic().can_sleep(false).translation(d.p).linvel(d.v).linear_damping(air),
        // Between each other, drops are moved by `flow`.
        ColliderBuilder::ball(d.r).density(WET).friction(0.0).friction_combine_rule(CoefficientCombineRule::Min).restitution(0.0).collision_groups(InteractionGroups::new(WATER, GROUND | THINGS, InteractionTestMode::And)),
    )
}

/// Lets the surface of bodies run like a conveyor belt.
struct Belts(Vec<f32>);
impl PhysicsHooks for Belts {
    fn modify_solver_contacts(&self, c: &mut ContactModificationContext) {
        let speed = |h| c.colliders.get(h).and_then(|c| self.0.get((c.user_data as usize).wrapping_sub(1))).copied().unwrap_or(0.0);
        // Clockwise around both, so they add up where they touch.
        let v = speed(c.collider1) + speed(c.collider2);
        if let Some(m) = c.rigid_mut().filter(|_| v != 0.0) {
            // The normal points away from the first one.
            let along = Vec2::new(m.normal.y, -m.normal.x) * v;
            m.solver_contacts.iter_mut().for_each(|k| k.tangent_velocity = along);
        }
    }
}

/// The pull of the heaviest bodies on a place, as acceleration.
fn pull(from: &[(Vec2, f32, f32)], k: f32, p: Vec2) -> Vec2 {
    from.iter()
        .map(|(at, mass, r)| {
            let d = *at - p;
            // Inside a body its pull gets weaker.
            let l = d.length().max(*r);
            d * (k * mass / (l * l * l).max(1e-6))
        })
        .sum()
}

impl Sim {
    pub fn new(d: &Document) -> Sim {
        let mut world = PhysicsWorld::new();
        world.gravity = d.gravity;
        world.integration_parameters.dt = STEP;
        let bodies: Vec<_> = d
            .bodies
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let still = b.fixed || b.ground();
                let r = if still { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic() };
                let r = r.translation(b.pos).rotation(b.angle).linvel(b.vel).angvel(b.spin).linear_damping(d.air).angular_damping(d.air).ccd_enabled(!still);
                let h = world.insert_body(r);
                if let Some(s) = shape(b) {
                    let (own, with) = match (b.ground(), b.solid) {
                        (true, _) => (GROUND, THINGS | GHOSTS | WATER),
                        _ if b.zone() => (THINGS, THINGS | WATER),
                        (_, true) => (THINGS, GROUND | THINGS | WATER),
                        _ => (GHOSTS, GROUND),
                    };
                    let c = ColliderBuilder::new(s).density(b.density).friction(b.friction).restitution(b.bounce).restitution_combine_rule(CoefficientCombineRule::Max).user_data(i as u128 + 1);
                    let c = if b.belt != 0.0 { c.active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS) } else { c };
                    let c = c.sensor(b.zone());
                    world.insert_collider(c.collision_groups(InteractionGroups::new(own, with, InteractionTestMode::And)), Some(h));
                }
                h
            })
            .collect();
        let back = world.insert_body(RigidBodyBuilder::fixed());
        let find = |id: u64| d.bodies.iter().position(|b| b.id == id).map(|i| bodies[i]);
        let (mut motors, mut loads) = (vec![], vec![]);
        for (i, l) in d.links.iter().enumerate() {
            let Some(a) = find(l.a) else { continue };
            let Some(b) = l.b.map_or(Some(back), find) else { continue };
            // The first body of the joint is the one that the other turns on.
            let joint: GenericJoint = match &l.kind {
                Kind::Hinge { .. } => RevoluteJointBuilder::new().local_anchor1(l.pb).local_anchor2(l.pa).contacts_enabled(false).build().into(),
                Kind::Weld { angle } => FixedJointBuilder::new().local_frame1(Pose::new(l.pb, 0.0)).local_frame2(Pose::new(l.pa, *angle)).contacts_enabled(false).build().into(),
                Kind::Spring { length, stiffness, damping } => SpringJointBuilder::new(*length, *stiffness, *damping).local_anchor1(l.pb).local_anchor2(l.pa).build().into(),
                Kind::Rope { length } => RopeJointBuilder::new(*length).local_anchor1(l.pb).local_anchor2(l.pa).build().into(),
                Kind::Thruster { .. } | Kind::Pen | Kind::Laser { .. } => continue,
            };
            let h = world.insert_impulse_joint(b, a, joint);
            loads.push((i, h, 0.0));
            if matches!(l.kind, Kind::Hinge { motor: true, .. }) {
                motors.push((i, h));
            }
        }
        // Gears that turn around their middle, and those that fit into each other.
        let gears: Vec<(Gear, &Body)> = d.bodies.iter().zip(&bodies).filter(|(b, _)| b.solid).filter_map(|(b, h)| {
            let Form::Gear { teeth } = b.form else { return None };
            let axle = d.links.iter().filter(|l| matches!(l.kind, Kind::Hinge { .. })).find_map(|l| {
                if l.a == b.id && l.pa.length() < 0.02 {
                    Some(l.b.and_then(find))
                } else if l.b == Some(b.id) && l.pb.length() < 0.02 {
                    Some(find(l.a))
                } else {
                    None
                }
            });
            let on = if b.fixed { None } else { axle? };
            Some((Gear { body: *h, on, teeth: teeth as f32, r: geom::gear_radius(teeth) }, b))
        }).collect();
        let mut pairs = vec![];
        for (i, (g, a)) in gears.iter().enumerate() {
            for (h, b) in &gears[i + 1..] {
                if (a.pos.distance(b.pos) - g.r - h.r).abs() < 0.02 && phase(g, h, a.pos, b.pos, a.angle, b.angle).abs() < 0.9 && !(a.fixed && b.fixed) {
                    // Holds nothing, but the teeth do not touch any more.
                    world.insert_impulse_joint(g.body, h.body, GenericJointBuilder::new(JointAxesMask::empty()).contacts_enabled(false).build());
                    pairs.push([*g, *h]);
                }
            }
        }
        let drops = d.water.iter().map(|w| drop_body(w, d.air)).map(|(b, c)| world.insert(b, c).0).collect();
        Sim { world, bodies, drops, motors, loads, pairs, pressed: 0, listen: false, noises: vec![], near: HashSet::new() }
    }
    /// Makes the teeth of coupled gears go equally fast, with the force that they put on each other.
    /// `back`: also brings them back to where they belong.
    fn couple(&mut self, back: bool) {
        if self.pairs.is_empty() {
            return;
        }
        let bodies = &mut self.world.bodies;
        // What a push between two teeth does to the bodies: which one, sideways, and turning.
        let mut moved: Vec<RigidBodyHandle> = vec![];
        let mut rows: Vec<Vec<(usize, Vec2, f32)>> = vec![];
        let mut slip = vec![];
        for [g, h] in &self.pairs {
            let (a, b) = (&bodies[g.body], &bodies[h.body]);
            let (p, q) = (a.translation(), b.translation());
            if (p.distance(q) - g.r - h.r).abs() > 0.05 {
                continue;
            }
            let t = (q - p).normalize_or_zero().perp();
            let off = phase(g, h, p, q, a.rotation().angle(), b.rotation().angle()) * g.r / g.teeth;
            let mut now = if back { (off * 0.2 / STEP).clamp(-2.0, 2.0) } else { 0.0 };
            let mut row = vec![];
            for (g, at, t) in [(g, p, t), (h, q, -t)] {
                let on = g.on.map(|o| (o, t, (at - bodies[o].center_of_mass()).perp_dot(t)));
                for (body, side, turn) in [(g.body, Vec2::ZERO, g.r)].into_iter().chain(on) {
                    now += bodies[body].linvel().dot(side) + bodies[body].angvel() * turn;
                    let i = moved.iter().position(|m| *m == body).unwrap_or_else(|| {
                        moved.push(body);
                        moved.len() - 1
                    });
                    row.push((i, side, turn));
                }
            }
            rows.push(row);
            slip.push(now);
        }
        let ease: Vec<(f32, f32)> = moved.iter().map(|m| bodies[*m].mass_properties()).map(|m| (m.effective_inv_mass.x, m.effective_world_inv_inertia)).collect();
        // The change of speed of every body from these pushes.
        let change = |push: &[f32]| {
            let mut v = vec![(Vec2::ZERO, 0.0); ease.len()];
            for (row, x) in rows.iter().zip(push) {
                for (i, side, turn) in row {
                    v[*i].0 += *side * *x * ease[*i].0;
                    v[*i].1 += turn * x * ease[*i].1;
                }
            }
            v
        };
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a * b) as f64).sum::<f64>();
        // All at once (conjugate gradients): one after the other is too slow with a light gear between heavy ones.
        let scale: Vec<f32> = rows.iter().map(|r| r.iter().map(|(i, side, turn)| side.length_squared() * ease[*i].0 + turn * turn * ease[*i].1).sum::<f32>().max(1e-12)).collect();
        let small = dot(&slip, &slip) * 1e-10 + 1e-12;
        let mut push = vec![0.0f32; slip.len()];
        let mut rest = slip;
        let ready = |r: &[f32]| r.iter().zip(&scale).map(|(r, s)| r / s).collect::<Vec<f32>>();
        let mut way = ready(&rest);
        let mut size = dot(&rest, &way);
        for _ in 0..push.len() * 2 + 4 {
            if dot(&rest, &rest) <= small {
                break;
            }
            let v = change(&way);
            let does: Vec<f32> = rows.iter().map(|r| r.iter().map(|(i, side, turn)| v[*i].0.dot(*side) + v[*i].1 * turn).sum()).collect();
            let k = size / dot(&way, &does);
            // Gears in a ring can block each other.
            if !k.is_finite() || k <= 0.0 {
                break;
            }
            for i in 0..push.len() {
                push[i] += way[i] * k as f32;
                rest[i] -= does[i] * k as f32;
            }
            let z = ready(&rest);
            let new = dot(&rest, &z);
            way = z.iter().zip(&way).map(|(z, w)| z + w * (new / size) as f32).collect();
            size = new;
        }
        for (m, (v, w)) in moved.iter().zip(change(&push)) {
            let b = &mut bodies[*m];
            if b.is_dynamic() {
                b.set_linvel(b.linvel() - v, true);
                b.set_angvel(b.angvel() - w, true);
            }
        }
    }

    /// The force on a connection in newtons.
    pub fn load(&self, d: &Document, id: u64) -> Option<f32> {
        self.loads.iter().find(|l| d.links.get(l.0).is_some_and(|k| k.id == id)).map(|l| l.2)
    }
    fn touched(&self, d: &Document, finger: Option<u64>) -> u16 {
        if d.bodies.iter().all(|b| b.button == 0) {
            return 0;
        }
        let bit = |b: &Body| if (1..=9).contains(&b.button) { 1u16 << b.button } else { 0 };
        let mut all = finger.and_then(|f| d.get(f)).map_or(0, bit);
        let near = &self.world.narrow_phase;
        let pairs = near.contact_pairs().filter(|p| p.has_any_active_contact()).map(|p| (p.collider1, p.collider2));
        for (a, b) in pairs.chain(near.intersection_pairs().filter(|p| p.2).map(|p| (p.0, p.1))) {
            let of = |c| self.world.colliders.get(c).and_then(|c| d.bodies.get((c.user_data as usize).wrapping_sub(1)));
            let (a, b) = (of(a), of(b));
            for (me, other) in [(a, b), (b, a)] {
                // A button that lies on the ground is not pressed by that. Water has no body.
                all |= me.filter(|_| other.is_none_or(|o| !o.ground())).map_or(0, bit);
            }
        }
        all
    }
    /// Bodies that touch each other.
    pub fn touching(&self, d: &Document) -> Vec<(u64, u64)> {
        let body = |c| self.world.colliders.get(c).and_then(|c| d.bodies.get((c.user_data as usize).wrapping_sub(1))).map(|b| b.id);
        let near = self.world.narrow_phase.contact_pairs().filter(|p| p.has_any_active_contact());
        near.filter_map(|p| Some((body(p.collider1)?, body(p.collider2)?))).collect()
    }
    /// Takes over the place and speed of a body that a script has moved.
    pub fn put(&mut self, d: &Document, id: u64) {
        let Some(i) = d.bodies.iter().position(|b| b.id == id) else { return };
        let b = &d.bodies[i];
        let Some(r) = self.bodies.get(i).and_then(|h| self.world.bodies.get_mut(*h)) else { return };
        r.set_position(Pose::new(b.pos, b.angle), true);
        r.set_linvel(b.vel, true);
        r.set_angvel(b.spin, true);
    }

    /// Goes on by one step. The document must be the one it was made from. Returns false if something
    /// has left the world, or a connection or a body broke, and a new `Sim` is needed.
    pub fn step(&mut self, d: &mut Document, input: &Input) -> bool {
        if self.world.gravity != d.gravity {
            self.world.gravity = d.gravity;
            for h in &self.bodies {
                self.world.bodies[*h].wake_up(true);
            }
        }
        // Drops that were added since.
        for w in &d.water[self.drops.len().min(d.water.len())..] {
            let (b, c) = drop_body(w, d.air);
            self.drops.push(self.world.insert(b, c).0);
        }
        let mut from: Vec<(Vec2, f32, f32)> = vec![];
        if d.attract != 0.0 {
            from = d.bodies.iter().filter(|b| !b.ground()).map(|b| (b.pos, b.mass(), b.half().min_element())).collect();
            from.sort_by(|a, b| b.1.total_cmp(&a.1));
            from.truncate(PULLERS);
            d.water.iter_mut().for_each(|w| w.v += pull(&from, d.attract / 1000.0, w.p) * STEP);
        }
        if !d.water.is_empty() {
            flow(&mut d.water);
            for (w, h) in d.water.iter().zip(&self.drops) {
                self.world.bodies[*h].set_linvel(w.v.clamp_length_max(40.0), true);
            }
        }
        self.pressed = self.touched(d, input.finger);
        let pressed = self.pressed;
        for (i, h) in &self.motors {
            let Kind::Hinge { speed, torque, runs, .. } = &d.links[*i].kind else { continue };
            let (go, on) = match runs {
                Runs::Always => (*speed, true),
                Runs::Keys => (*speed * input.turn, input.turn != 0.0),
                Runs::Button(n) => (*speed, pressed >> n & 1 == 1),
            };
            if let Some(j) = self.world.impulse_joints.get_mut(*h, on) {
                j.data.set_motor(JointAxis::AngX, 0.0, -go * std::f32::consts::TAU, 0.0, if on { 60.0 } else { 0.0 });
                // Without the button it turns freely. With the keys it brakes.
                let free = !on && matches!(runs, Runs::Button(_));
                j.data.set_motor_max_force(JointAxis::AngX, if free { 0.0 } else { *torque });
            }
        }
        for h in &self.bodies {
            let b = &mut self.world.bodies[*h];
            if b.is_dynamic() && b.user_force() != Vector::ZERO {
                b.reset_forces(false);
                b.reset_torques(false);
            }
        }
        if !from.is_empty() {
            for (b, h) in d.bodies.iter().zip(&self.bodies).filter(|(b, _)| !b.fixed && !b.ground()) {
                let r = &mut self.world.bodies[*h];
                // All at once and not as a force in parts, which would let orbits grow.
                let v = r.linvel() + pull(&from, d.attract / 1000.0, b.pos) * STEP;
                r.set_linvel(v, true);
            }
        }
        // What the pointer does to the speed is not a blow.
        let mut held = None;
        let index = |id: u64| d.bodies.iter().position(|b| b.id == id);
        for l in &d.links {
            if let Kind::Thruster { force, angle, runs } = &l.kind
                && match runs {
                    Runs::Always => true,
                    Runs::Keys => input.up,
                    Runs::Button(n) => pressed >> n & 1 == 1,
                }
                && let Some(i) = index(l.a)
                && !d.bodies[i].fixed
            {
                let b = &d.bodies[i];
                self.world.bodies[self.bodies[i]].add_force_at_point(Vec2::from_angle(b.angle + angle) * *force, b.world(l.pa), true);
            }
        }
        if let Some((id, on, to)) = input.hold
            && let Some(i) = index(id)
            && !d.bodies[i].fixed
        {
            let at = d.bodies[i].world(on);
            let b = &mut self.world.bodies[self.bodies[i]];
            // A soft spring that is too weak to push things through walls.
            let mass = b.mass();
            let pull = ((to - at) * 120.0 - b.velocity_at_point(at) * 14.0).clamp_length_max(600.0) * mass;
            b.add_force_at_point(pull, at, true);
            held = Some((i, pull / mass * STEP));
            let spin = b.angvel();
            b.set_angvel(spin * 0.98, true);
        }
        self.couple(true);
        if d.bodies.iter().any(|b| b.belt != 0.0) {
            self.world.step_with_events(&Belts(d.bodies.iter().map(|b| b.belt).collect()), &());
        } else {
            self.world.step();
        }
        self.couple(false);

        // The impulses are those of one of the parts that a step is made of.
        let parts = self.world.integration_parameters.num_solver_iterations as f32;
        for (_, h, load) in &mut self.loads {
            let Some(j) = self.world.impulse_joints.get(*h) else { continue };
            // Ropes and springs keep their share apart from the rest.
            let part = |a: usize| j.impulses[a] + j.data.limits[a].impulse + j.data.motors[a].impulse;
            let now = Vec2::new(part(0), part(1)).length() * parts / STEP;
            // The mean of a moment, because single steps jump. Real blows still count.
            *load += (now - *load) * 0.35;
        }
        let broken: Vec<u64> = self.loads.iter().filter_map(|l| d.links.get(l.0).filter(|k| k.breaks.is_some_and(|b| l.2 > b))).map(|k| k.id).collect();

        let blows = self.blows(d, held);
        if self.listen {
            self.hear(d);
        }
        let mut whole = broken.is_empty();
        d.links.retain(|l| !broken.contains(&l.id));
        for (b, h) in d.bodies.iter_mut().zip(&self.bodies) {
            let r = &self.world.bodies[*h];
            if r.is_dynamic() {
                (b.pos, b.angle, b.vel, b.spin) = (r.translation(), r.rotation().angle(), r.linvel(), r.angvel());
                whole &= near(b.pos);
            }
        }
        for (w, h) in d.water.iter_mut().zip(&self.drops) {
            let r = &self.world.bodies[*h];
            (w.p, w.v) = (r.translation(), r.linvel());
            whole &= near(w.p);
        }
        for (id, at, by) in blows {
            let Some(old) = d.get(id).map(|b| b.vel) else { continue };
            let sound = d.get(id).map(|b| Noise::new(b, 0.0, true));
            let pieces = d.shatter(id, at);
            if pieces.is_empty() {
                continue;
            }
            self.noises.extend(sound.filter(|_| self.listen));
            whole = false;
            // What broke it flies on, only slower, and takes the pieces along a little.
            let through = by.filter(|(i, _)| *i < d.bodies.len()).map(|(i, v)| {
                d.bodies[i].vel = v * 0.85;
                v * 0.25
            });
            for b in d.bodies.iter_mut().filter(|b| pieces.contains(&b.id)) {
                let away = (b.pos - at).normalize_or_zero();
                b.vel = b.vel - old * 0.2 + through.unwrap_or(Vec2::ZERO) + away * 0.6;
            }
        }
        if !whole {
            let gone: Vec<u64> = d.bodies.iter().filter(|b| !near(b.pos)).map(|b| b.id).collect();
            if !gone.is_empty() {
                d.remove(&gone);
            }
            d.water.retain(|w| near(w.p));
        }
        whole
    }
}
impl Sim {
    /// Bodies that began to touch in this step, fast enough. The document still has the speeds before it.
    fn hear(&mut self, d: &Document) {
        let mut near = HashSet::new();
        for p in self.world.narrow_phase.contact_pairs().filter(|p| p.has_any_active_contact()) {
            let of = |c| self.world.colliders.get(c).map(|c| ((c.user_data as usize).wrapping_sub(1), c));
            let (Some((a, ca)), Some((b, _))) = (of(p.collider1), of(p.collider2)) else { continue };
            let (Some(x), Some(y)) = (d.bodies.get(a), d.bodies.get(b)) else { continue };
            let pair = (a.min(b), a.max(b));
            // A form can have several parts.
            if !near.insert(pair) || self.near.contains(&pair) {
                continue;
            }
            let Some((m, c)) = p.find_deepest_contact() else { continue };
            let at = ca.position() * c.local_p1;
            let n = ca.position().rotation * m.local_n1;
            let speed = |b: &Body| if b.fixed || b.ground() { Vec2::ZERO } else { b.vel + (at - b.pos).perp() * b.spin };
            let speed = (speed(x) - speed(y)).dot(n).abs();
            if speed > QUIET {
                self.noises.extend([x, y].into_iter().filter(|b| !b.ground()).map(|b| Noise::new(b, speed, false)));
            }
        }
        self.near = near;
    }
    /// Brittle bodies that were hit too hard in this step: which, where, and what flew into it, with its place
    /// in the list and its speed before. The document still has the speeds before the step.
    fn blows(&self, d: &Document, held: Option<(usize, Vec2)>) -> Vec<(u64, Vec2, Option<(usize, Vec2)>)> {
        if d.bodies.iter().all(|b| b.brittle == 0.0) {
            return vec![];
        }
        let changed = |i: usize| {
            let r = &self.world.bodies[self.bodies[i]];
            if !r.is_dynamic() {
                return None;
            }
            let given = held.filter(|h| h.0 == i).map_or(Vec2::ZERO, |h| h.1);
            Some((r.linvel() - d.bodies[i].vel - d.gravity * STEP - given).length())
        };
        let mut out: Vec<(u64, Vec2, Option<(usize, Vec2)>)> = vec![];
        for p in self.world.narrow_phase.contact_pairs().filter(|p| p.has_any_active_contact()) {
            let of = |c| self.world.colliders.get(c).map(|c| ((c.user_data as usize).wrapping_sub(1), c));
            let (Some((a, ca)), Some((b, _))) = (of(p.collider1), of(p.collider2)) else { continue };
            for (me, other) in [(a, b), (b, a)] {
                let Some(m) = d.bodies.get(me).filter(|m| m.brittle > 0.0 && !out.iter().any(|o| o.0 == m.id)) else { continue };
                // A fixed body feels what the other one loses.
                let blow = changed(me).or_else(|| Some(changed(other)? * d.bodies.get(other)?.mass() / m.mass().max(1e-6))).unwrap_or(0.0);
                if blow > m.brittle && let Some((_, c)) = p.find_deepest_contact() {
                    let at = ca.position() * c.local_p1;
                    let mover = d.bodies.get(other).filter(|o| !o.fixed && !o.ground() && o.vel.length() > m.vel.length()).map(|o| (other, o.vel));
                    out.push((m.id, at, mover));
                }
            }
        }
        out
    }
}
/// Also false for a place that is not a number.
fn near(p: Vec2) -> bool {
    p.length() < EDGE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{COLORS, MATERIALS};
    use crate::sound::Stuff;

    fn run(d: &mut Document, seconds: f32, input: Input) {
        let mut s = Sim::new(d);
        for _ in 0..(seconds / STEP).round() as usize {
            if !s.step(d, &input) {
                s = Sim::new(d);
            }
        }
    }
    fn body(form: Form, x: f32, y: f32) -> Body {
        Body { form, pos: Vec2::new(x, y), color: COLORS[1], ..Default::default() }
    }
    const HINGE: Kind = Kind::Hinge { motor: false, speed: 1.0, torque: 0.0, runs: Runs::Always };

    #[test]
    fn what_falls_can_be_heard() {
        let mut d = Document { air: 0.0, ..Default::default() };
        d.add(Body { density: 7800.0, bounce: 0.2, ..body(Form::Circle { r: 0.5 }, 0.0, 3.0) });
        let mut s = Sim::new(&d);
        s.listen = true;
        let mut all = vec![];
        for _ in 0..(6.0 / STEP) as usize {
            s.step(&mut d, &Input::default());
            all.append(&mut s.noises);
        }
        // Once hard, then a few times more gently, then it lies still.
        assert!((1..=4).contains(&all.len()), "{all:?}");
        assert!(all[0].kind == Stuff::Metal && (all[0].speed - 7.0).abs() < 0.3, "{:?}", all[0]);
        assert!(all.windows(2).all(|w| w[1].speed < w[0].speed));
        // Glass goes to pieces.
        let mut d = Document::default();
        d.add(Body { brittle: 4.0, ..body(Form::Circle { r: 0.5 }, 0.0, 6.0) });
        let mut s = Sim::new(&d);
        s.listen = true;
        while s.step(&mut d, &Input::default()) {
            assert!(d.bodies.iter().any(|b| b.pos.y > 0.2));
        }
        assert!(s.noises.iter().any(|n| n.broken));
    }
    #[test]
    fn things_fall_like_in_a_book() {
        let mut d = Document { air: 0.0, ..Default::default() };
        let id = d.add(body(Form::Circle { r: 0.5 }, 0.0, 100.0));
        run(&mut d, 2.0, Input::default());
        let b = d.get(id).unwrap();
        assert!((100.0 - b.pos.y - 19.62).abs() < 0.2 && (b.vel.y + 19.62).abs() < 0.05, "{b:?}");
        // On the ground it comes to rest.
        run(&mut d, 20.0, Input::default());
        let b = d.get(id).unwrap();
        assert!((b.pos.y - 0.5).abs() < 0.02 && b.vel.length() < 0.05, "{b:?}");
    }
    #[test]
    fn a_pendulum_keeps_its_length_and_time() {
        let mut d = Document { air: 0.0, ..Default::default() };
        let id = d.add(body(Form::Circle { r: 0.05 }, 0.2, 5.0));
        d.connect(Kind::Rope { length: 0.0 }, Vec2::new(0.2, 5.0), Vec2::new(0.0, 7.0)).unwrap();
        let mut s = Sim::new(&d);
        let (mut last, mut back) = (0.2, vec![]);
        for i in 0..2400 {
            s.step(&mut d, &Input::default());
            let x = d.get(id).unwrap().pos.x;
            if last < 0.0 && x >= 0.0 {
                back.push(i as f32 * STEP);
            }
            last = x;
        }
        let time = (back[back.len() - 1] - back[0]) / (back.len() - 1) as f32;
        let want = std::f32::consts::TAU * (4.04f32.sqrt() / 9.81).sqrt();
        assert!((time - want).abs() < want * 0.03, "{time} {want}");
        assert!((d.get(id).unwrap().pos.distance(Vec2::new(0.0, 7.0)) - 4.04f32.sqrt()).abs() < 0.03);
    }
    #[test]
    fn buttons_switch_motors_and_thrusters() {
        let wheel = |button: Body| {
            let mut d = Document::default();
            let id = d.add(Body { form: Form::Box { w: 2.0, h: 0.2 }, pos: Vec2::new(0.0, 5.0), ..Default::default() });
            d.connect(Kind::Hinge { motor: true, speed: 1.0, torque: 0.0, runs: Runs::Button(2) }, Vec2::new(0.0, 5.0), Vec2::new(0.0, 5.0)).unwrap();
            let b = d.add(button);
            (d, id, b)
        };
        let pad = Body { form: Form::Box { w: 1.0, h: 0.2 }, pos: Vec2::new(6.0, 0.1), button: 2, ..Default::default() };
        let spin = |d: &Document, id| d.get(id).unwrap().spin.abs();
        // It lies on the ground: that alone does nothing. Another number does nothing either.
        let (mut d, id, b) = wheel(pad.clone());
        run(&mut d, 1.0, Input::default());
        assert!(spin(&d, id) < 0.01);
        run(&mut d, 1.0, Input { finger: Some(b), ..Default::default() });
        assert!(spin(&d, id) > 5.0, "{}", spin(&d, id));
        let (mut d, id, _) = wheel(Body { button: 3, ..pad.clone() });
        d.add(Body { form: Form::Circle { r: 0.3 }, pos: Vec2::new(6.0, 0.6), ..Default::default() });
        run(&mut d, 1.0, Input::default());
        assert!(spin(&d, id) < 0.01);
        // Things and water press it, and a zone lets them through.
        for (water, button) in [(false, pad.clone()), (true, pad.clone()), (false, Body { fixed: true, solid: false, pos: Vec2::new(6.0, 0.5), ..pad.clone() })] {
            let zone = button.zone();
            let (mut d, id, _) = wheel(button);
            let start = Vec2::new(6.0, 1.0);
            let ball = if water { d.splash(start); 0 } else { d.add(Body { form: Form::Circle { r: 0.3 }, pos: start, ..Default::default() }) };
            run(&mut d, 1.2, Input::default());
            assert!(spin(&d, id) > 5.0 || water, "{water} {zone}");
            if zone {
                assert!((d.get(ball).unwrap().pos.y - 0.3).abs() < 0.02);
            }
        }
        let mut d = Document::default();
        let r = d.add(Body { form: Form::Box { w: 0.5, h: 1.0 }, pos: Vec2::new(0.0, 0.5), ..Default::default() });
        d.connect(Kind::Thruster { force: 1e5, angle: std::f32::consts::FRAC_PI_2, runs: Runs::Button(1) }, Vec2::new(0.0, 0.5), Vec2::ZERO).unwrap();
        d.add(Body { fixed: true, solid: false, button: 1, pos: Vec2::new(0.0, 0.5), ..Default::default() });
        run(&mut d, 0.5, Input::default());
        assert!(d.get(r).unwrap().pos.y > 1.0);
    }
    #[test]
    fn a_motor_turns_clockwise_and_obeys_the_keys() {
        for runs in [Runs::Always, Runs::Keys] {
            let mut d = Document::default();
            let id = d.add(body(Form::Circle { r: 0.5 }, 0.0, 5.0));
            d.connect(Kind::Hinge { motor: true, speed: 2.0, torque: 0.0, runs }, Vec2::new(0.0, 5.0), Vec2::new(0.0, 5.0)).unwrap();
            run(&mut d, 3.0, Input::default());
            let spin = d.get(id).unwrap().spin / std::f32::consts::TAU;
            let want = if runs == Runs::Always { -2.0 } else { 0.0 };
            assert!((spin - want).abs() < 0.1, "{runs:?} {spin}");
            run(&mut d, 3.0, Input { turn: -1.0, ..Default::default() });
            let spin = d.get(id).unwrap().spin / std::f32::consts::TAU;
            assert!((spin - if runs == Runs::Keys { 2.0 } else { -2.0 }).abs() < 0.1, "{runs:?} {spin}");
        }
    }
    #[test]
    fn belts_carry_things_along() {
        for (speed, turned) in [(2.0, 0.0), (-1.0, 0.0), (2.0, std::f32::consts::PI)] {
            let mut d = Document::default();
            // Upside down it carries just the same: clockwise is clockwise.
            d.add(Body { belt: speed, fixed: true, friction: 1.0, angle: turned, ..body(Form::Box { w: 60.0, h: 0.4 }, 0.0, 2.0) });
            let id = d.add(body(Form::Box { w: 0.6, h: 0.6 }, 0.0, 2.6));
            run(&mut d, 4.0, Input::default());
            let b = d.get(id).unwrap();
            assert!((b.vel.x - speed).abs() < 0.05 && b.vel.y.abs() < 0.05 && b.pos.x * speed > 2.0, "{speed} {turned} {b:?}");
        }
        // Also when the thing is older than the belt.
        let mut d = Document::default();
        let id = d.add(body(Form::Box { w: 0.6, h: 0.6 }, 0.0, 2.6));
        d.add(Body { belt: 2.0, fixed: true, friction: 1.0, ..body(Form::Box { w: 60.0, h: 0.4 }, 0.0, 2.0) });
        run(&mut d, 4.0, Input::default());
        assert!((d.get(id).unwrap().vel.x - 2.0).abs() < 0.05);
    }
    #[test]
    fn a_planet_comes_back_around() {
        let mut d = Document { air: 0.0, attract: 10.0, gravity: Vec2::ZERO, ..Default::default() };
        d.bodies.clear();
        let sun = Body { density: 5000.0, fixed: true, ..body(Form::Circle { r: 1.5 }, 0.0, 0.0) };
        let (g, r) = (0.01 * sun.mass(), 8.0f32);
        d.add(sun);
        let id = d.add(Body { vel: Vec2::new(0.0, (g / r).sqrt()), ..body(Form::Circle { r: 0.2 }, r, 0.0) });
        let year = std::f32::consts::TAU * (r * r * r / g).sqrt();
        run(&mut d, year / 2.0, Input::default());
        assert!(d.get(id).unwrap().pos.distance(Vec2::new(-r, 0.0)) < 0.3, "{:?}", d.get(id));
        run(&mut d, year / 2.0, Input::default());
        assert!(d.get(id).unwrap().pos.distance(Vec2::new(r, 0.0)) < 0.5, "{:?}", d.get(id));
    }
    #[test]
    fn the_planets_keep_their_orbits() {
        let mut d = crate::scenes::ALL.iter().find(|s| s.0 == "Planets").unwrap().1();
        let far = |d: &Document| d.bodies[1..5].iter().map(|b| b.pos.length()).collect::<Vec<_>>();
        let before = far(&d);
        run(&mut d, 60.0, Input::default());
        assert!(far(&d).iter().zip(&before).all(|(a, b)| (a - b).abs() < b * 0.05), "{:?} {before:?}", far(&d));
    }
    #[test]
    fn welds_hold_turned_bodies() {
        let mut d = Document::default();
        let a = d.add(Body { angle: 0.4, ..body(Form::Box { w: 2.0, h: 0.4 }, 0.0, 6.0) });
        let b = d.add(Body { angle: -0.7, ..body(Form::Box { w: 2.0, h: 0.4 }, 0.6, 6.0) });
        d.connect(Kind::Weld { angle: 0.0 }, Vec2::new(0.3, 6.0), Vec2::new(0.3, 6.0)).unwrap();
        let gap = |d: &Document| (d.get(a).unwrap().local(d.get(b).unwrap().pos), geom::turn(Vec2::X, d.get(b).unwrap().angle - d.get(a).unwrap().angle));
        let old = gap(&d);
        run(&mut d, 4.0, Input::default());
        let new = gap(&d);
        assert!(old.0.distance(new.0) < 0.05 && old.1.distance(new.1) < 0.05, "{old:?} {new:?}");
        assert!(d.get(a).unwrap().pos.y < 2.0);
    }
    #[test]
    fn a_wheel_and_axle_stay_together() {
        let mut d = Document::default();
        let car = d.add(body(Form::Box { w: 3.0, h: 0.5 }, 0.0, 1.0));
        for x in [-1.0, 1.0] {
            d.add(Body { friction: 1.0, ..body(Form::Circle { r: 0.5 }, x, 0.8) });
            d.connect(Kind::Hinge { motor: true, speed: 1.0, torque: 0.0, runs: Runs::Always }, Vec2::new(x, 0.8), Vec2::ZERO).unwrap();
        }
        assert_eq!(d.links[0].b, Some(car));
        run(&mut d, 5.0, Input::default());
        let x = d.get(car).unwrap().pos.x;
        assert!((8.0..18.0).contains(&x), "{x}");
    }
    #[test]
    fn wood_floats_and_steel_sinks() {
        let mut d = Document::default();
        for x in [-2.1, 2.1] {
            d.add(Body { fixed: true, ..body(Form::Box { w: 0.2, h: 4.0 }, x, 2.0) });
        }
        for i in 0..26 * 16 {
            assert!(d.splash(Vec2::new((i % 26) as f32 * 0.15 - 1.87, (i / 26) as f32 * 0.14 + 0.1)));
        }
        let wood = d.add(body(Form::Box { w: 0.8, h: 0.4 }, -0.9, 3.0));
        let steel = d.add(Body { density: MATERIALS[1].1, ..body(Form::Box { w: 0.8, h: 0.4 }, 0.9, 3.0) });
        run(&mut d, 8.0, Input::default());
        let y = |id| d.get(id).unwrap().pos.y;
        // The surface is level, and nothing got out.
        let top = |r: std::ops::Range<f32>| d.water.iter().filter(|w| r.contains(&w.p.x)).map(|w| w.p.y).fold(0.0, f32::max);
        assert!(y(wood) > 1.2 && y(steel) < 0.45, "{} {}", y(wood), y(steel));
        assert!((top(-2.0..-1.4) - top(1.4..2.0)).abs() < 0.3);
        assert_eq!(d.water.iter().filter(|w| w.p.x.abs() < 2.1).count(), 26 * 16);
    }
    #[test]
    fn holding_and_pushing() {
        let mut d = Document::default();
        let id = d.add(body(Form::Box { w: 1.0, h: 1.0 }, 0.0, 0.5));
        let to = Vec2::new(3.0, 4.0);
        run(&mut d, 4.0, Input { hold: Some((id, Vec2::ZERO, to)), ..Default::default() });
        assert!(d.get(id).unwrap().pos.distance(to) < 0.3);
        // A thruster lifts more than the weight.
        d.connect(Kind::Thruster { force: 0.0, angle: std::f32::consts::FRAC_PI_2, runs: Runs::Keys }, d.get(id).unwrap().pos, Vec2::ZERO).unwrap();
        let y = d.get(id).unwrap().pos.y;
        d.get_mut(id).unwrap().angle = 0.0;
        run(&mut d, 1.0, Input { up: true, ..Default::default() });
        assert!(d.get(id).unwrap().pos.y > y + 1.0);
    }
    #[test]
    fn connections_break_under_load() {
        let weight = 1000.0 * 0.6 * 9.81;
        for kind in [HINGE, Kind::Weld { angle: 0.0 }, Kind::Rope { length: 0.0 }, Kind::Spring { length: 0.0, stiffness: 0.0, damping: 0.0 }] {
            for (breaks, holds) in [(None, true), (Some(weight * 2.4), true), (Some(weight * 0.7), false)] {
                let mut d = Document::default();
                let id = d.add(Body { density: 1000.0, ..body(Form::Box { w: 1.0, h: 0.6 }, 0.0, 6.0) });
                // A spring swings to twice the weight before it hangs still.
                // Hinges and welds hold at one point, the others above it.
                let up = if kind.stiff() { 6.0 } else { 7.0 };
                let l = d.connect(kind.clone(), Vec2::new(0.0, 6.0), Vec2::new(0.0, up)).unwrap();
                d.links[0].breaks = breaks;
                let mut s = Sim::new(&d);
                for _ in 0..600 {
                    if !s.step(&mut d, &Input::default()) {
                        s = Sim::new(&d);
                    }
                }
                let y = d.get(id).unwrap().pos.y;
                assert_eq!((d.links.len() == 1, y > 3.0), (holds, holds), "{kind:?} {breaks:?} {y} {:?}", s.load(&d, l));
                if holds {
                    let load = s.load(&d, l).unwrap();
                    assert!((load - weight).abs() < weight * 0.05, "{kind:?} {load} {weight}");
                }
            }
        }
    }
    #[test]
    fn glass_shatters_and_wood_does_not() {
        let fall = |h: f32, m: usize| {
            let mut d = Document { air: 0.0, ..Default::default() };
            let mut b = body(Form::Box { w: 1.0, h: 1.0 }, 0.0, 0.5 + h);
            b.made_of(&MATERIALS[m]);
            d.add(b);
            run(&mut d, 3.0, Input::default());
            let mass: f32 = d.bodies.iter().map(Body::mass).sum();
            (d.bodies.len() - 1, mass / MATERIALS[m].1)
        };
        // From 0.3 m it is 2.4 m/s fast, from 3 m 7.7 m/s.
        assert_eq!((fall(0.3, 7).0, fall(3.0, 0).0), (1, 1));
        let (n, left) = fall(3.0, 7);
        assert!(n > 5 && (0.95..1.0).contains(&left), "{n} {left}");
        // A heavy load that only lies there breaks nothing.
        let mut d = Document::default();
        let mut b = body(Form::Box { w: 2.0, h: 0.5 }, 0.0, 0.25);
        b.made_of(&MATERIALS[7]);
        d.add(b);
        d.add(Body { density: 20000.0, ..body(Form::Box { w: 2.0, h: 2.0 }, 0.0, 1.51) });
        run(&mut d, 3.0, Input::default());
        assert_eq!(d.bodies.len(), 3);
        // And the same scene ends the same every time.
        assert_eq!(fall(3.0, 7), (n, left));
    }
    #[test]
    fn a_ball_flies_through_a_window() {
        for (speed, through) in [(12.0, true), (1.0, false)] {
            let mut d = Document { gravity: Vec2::ZERO, air: 0.0, ..Default::default() };
            let mut pane = Body { fixed: true, ..body(Form::Box { w: 0.1, h: 3.0 }, 0.0, 5.0) };
            pane.made_of(&MATERIALS[7]);
            let id = d.add(pane);
            d.connect(Kind::Pen, Vec2::new(0.0, 6.0), Vec2::ZERO).unwrap();
            let ball = d.add(Body { density: 7800.0, vel: Vec2::new(speed, 0.0), ..body(Form::Circle { r: 0.3 }, -3.0, 5.0) });
            run(&mut d, if through { 1.0 } else { 4.0 }, Input::default());
            let b = d.get(ball).unwrap();
            assert_eq!((b.vel.x > speed * 0.5, d.bodies.len() > 6), (through, through), "{b:?} {}", d.bodies.len());
            // What hung on the pane hangs on a piece of it.
            assert!(d.get(d.links[0].a).is_some() && (d.links[0].a != id || !through || d.get(id).is_some()));
            assert!(d.bodies.iter().all(|b| b.pos.is_finite() && b.vel.length() < speed * 2.0));
        }
    }
    #[test]
    fn gears_turn_each_other() {
        for (n, m, way, turned) in [(10, 30, 0.0, 0.0), (20, 20, 1.0, 0.3), (45, 12, -2.4, 1.1), (16, 80, 3.0, -0.7)] {
            let mut d = Document::default();
            let gear = |teeth, pos| Body { pos, friction: 0.1, ..body(Form::Gear { teeth }, 0.0, 0.0) };
            let at = Vec2::new(0.0, 20.0);
            let a = d.add(Body { angle: turned, ..gear(n, at) });
            // Put down by hand, not exactly.
            let far = geom::gear_radius(n) + geom::gear_radius(m) + 0.1;
            let b = d.add(gear(m, at + Vec2::from_angle(way) * far));
            assert!(d.mesh(b));
            let [p, q] = [a, b].map(|i| d.get(i).unwrap().clone());
            for (p, q) in [(&p, &q), (&q, &p)] {
                let o = q.outline();
                assert!(!p.outline().iter().any(|c| geom::inside(&o, q.local(p.world(*c)))), "{n} and {m} overlap");
            }
            assert!((p.mass() / (p.density * std::f32::consts::PI * geom::gear_radius(n).powi(2)) - 1.0).abs() < 0.12);
            d.connect(Kind::Hinge { motor: true, speed: 0.5, torque: 1e6, runs: Runs::Always }, p.pos, Vec2::ZERO).unwrap();
            d.connect(Kind::Hinge { motor: false, speed: 0.0, torque: 0.0, runs: Runs::Always }, q.pos, Vec2::ZERO).unwrap();
            let (mut s, mut gone, mut last) = (Sim::new(&d), [0.0f32; 2], [p.angle, q.angle]);
            for _ in 0..600 {
                assert!(s.step(&mut d, &Input::default()));
                for (k, i) in [a, b].into_iter().enumerate() {
                    let now = d.get(i).unwrap().angle;
                    gone[k] += Vec2::from_angle(last[k]).angle_to(Vec2::from_angle(now));
                    last[k] = now;
                }
            }
            println!("{n} and {m}: {gone:?}");
            // Never more than the room between two teeth away from the exact ratio.
            assert!(gone[0] < -12.0, "{gone:?}");
            assert!((gone[0] * n as f32 + gone[1] * m as f32).abs() < 0.6, "{n} {m} {gone:?}");
        }
    }
    #[test]
    fn a_long_train_and_a_planet_gear() {
        let mut d = Document::default();
        let gear = |teeth, pos| Body { pos, friction: 0.1, ..body(Form::Gear { teeth }, 0.0, 0.0) };
        let axle = |motor| Kind::Hinge { motor, speed: 0.5, torque: 1e7, runs: Runs::Always };
        let (mut at, mut ids) = (Vec2::new(0.0, 30.0), vec![]);
        for (i, n) in [20, 60, 15, 80, 30, 50].into_iter().enumerate() {
            at.x += geom::gear_radius(n);
            let id = d.add(gear(n, at));
            assert_eq!(d.mesh(id), i > 0);
            d.connect(axle(i == 0), d.get(id).unwrap().pos, Vec2::ZERO);
            ids.push((id, n as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }));
            at.x += geom::gear_radius(n);
        }
        run(&mut d, 4.0, Input::default());
        let s: Vec<f32> = ids.iter().map(|(i, n)| d.get(*i).unwrap().spin * n).collect();
        assert!(s.iter().all(|x| (x / s[0] - 1.0).abs() < 0.03) && (s[0] / 20.0 + PI).abs() < 0.2, "{s:?}");
        // A gear on an arm rolls around one that stands still.
        let mut d = Document { gravity: Vec2::ZERO, ..Default::default() };
        let mid = Vec2::new(0.0, 30.0);
        d.add(Body { fixed: true, ..gear(40, mid) });
        let arm = d.add(Body { solid: false, ..body(Form::Box { w: 7.0, h: 0.3 }, 0.0, 30.0) });
        let planet = d.add(gear(20, mid + Vec2::new(3.0, 0.0)));
        assert!(d.mesh(planet));
        let to = d.get(planet).unwrap().pos;
        d.links.push(crate::model::Link { id: 900, kind: axle(true), a: arm, b: None, pa: Vec2::ZERO, pb: mid, breaks: None });
        d.links.push(crate::model::Link { id: 901, kind: axle(false), a: planet, b: Some(arm), pa: Vec2::ZERO, pb: to - mid, breaks: None });
        let mut s = Sim::new(&d);
        assert_eq!(s.pairs.len(), 1);
        for _ in 0..480 {
            assert!(s.step(&mut d, &Input::default()));
        }
        let (a, p) = (d.get(arm).unwrap(), d.get(planet).unwrap());
        assert!((a.spin + PI).abs() < 0.2 && (p.spin / a.spin - 3.0).abs() < 0.05, "{} {}", a.spin, p.spin);
        assert!((p.pos.distance(mid) - 3.0).abs() < 0.02);
    }
    #[test]
    fn the_gears_move_the_piston() {
        let mut d = crate::scenes::ALL.iter().find(|s| s.0 == "Gears").unwrap().1();
        let block = d.bodies.iter().find(|b| matches!(b.form, Form::Box { w: 1.0, .. })).unwrap().id;
        let start = d.get(block).unwrap().pos;
        let (mut s, mut lo, mut hi) = (Sim::new(&d), start.x, start.x);
        for _ in 0..(14.0 / STEP) as usize {
            assert!(s.step(&mut d, &Input::default()));
            let p = d.get(block).unwrap().pos;
            assert!((p.y - start.y).abs() < 0.1, "it stays between the rails: {p}");
            (lo, hi) = (lo.min(p.x), hi.max(p.x));
        }
        // Twice as far as the pin is from the middle of the gear.
        assert!((hi - lo - 3.2).abs() < 0.2, "{lo} to {hi}");
    }
    #[test]
    fn a_scene_full_of_glass_stays_quick() {
        let mut d = crate::scenes::ALL.iter().find(|s| s.0 == "Breaking glass").unwrap().1();
        let first = d.bodies.len();
        let t = std::time::Instant::now();
        run(&mut d, 6.0, Input::default());
        println!("{} of {first} bodies, {:?} for 6 s", d.bodies.len(), t.elapsed());
        assert!(d.bodies.len() > first + 20 && d.bodies.len() < 1200);
        assert!(t.elapsed().as_secs_f32() < 6.0);
    }
    #[test]
    fn the_bridge_holds_the_first_and_not_the_last() {
        let mut d = crate::scenes::ALL.iter().find(|s| s.0 == "Weak bridge").unwrap().1();
        let all = d.links.len();
        let mut s = Sim::new(&d);
        for i in 0..(8.0 / STEP) as usize {
            if !s.step(&mut d, &Input::default()) {
                s = Sim::new(&d);
            }
            if i == (3.0 / STEP) as usize {
                assert_eq!(d.links.len(), all);
            }
        }
        assert!(d.links.len() < all);
    }
    #[test]
    fn cuts_share_out_the_links() {
        let mut d = Document::default();
        let id = d.add(body(Form::Box { w: 4.0, h: 1.0 }, 0.0, 5.0));
        d.connect(HINGE, Vec2::new(-1.5, 5.0), Vec2::ZERO).unwrap();
        d.connect(HINGE, Vec2::new(1.5, 5.0), Vec2::ZERO).unwrap();
        let old: Vec<_> = d.links.iter().map(|l| d.ends(l)).collect();
        assert_eq!(d.cut(Vec2::new(0.5, 8.0), Vec2::new(0.5, 3.0)), 1);
        let new: Vec<_> = d.links.iter().map(|l| d.ends(l)).collect();
        assert!(old.iter().flatten().zip(new.iter().flatten()).all(|(a, b)| a.distance(*b) < 0.1), "{old:?} {new:?}");
        assert_ne!(d.links[0].a, d.links[1].a);
        let mass: f32 = d.bodies.iter().map(Body::mass).sum();
        assert!((mass - 2400.0).abs() < 0.1 && d.get(id).is_some());
        run(&mut d, 1.0, Input::default());
    }
    #[test]
    fn a_cradle_sends_out_one_ball() {
        let mut d = crate::scenes::ALL.iter().find(|s| s.0 == "Newton's cradle").unwrap().1();
        let mut s = Sim::new(&d);
        let mut far = 0f32;
        for _ in 0..200 {
            s.step(&mut d, &Input::default());
            let v: Vec<f32> = d.bodies[1..6].iter().map(|b| b.vel.x).collect();
            if v[4] > 1.0 {
                println!("Some {v:?}");
                far = far.max(v[3].abs() / v[4]);
                break;
            }
        }
        assert!(far > 0.0 && far < 0.2, "{far}");
    }
    #[test]
    fn hollow_shapes_hold_things() {
        // A bowl, which is not convex.
        let bowl = [(-2.0, 2.0), (-2.0, 0.0), (2.0, 0.0), (2.0, 2.0), (1.6, 2.0), (1.6, 0.4), (-1.6, 0.4), (-1.6, 2.0)].map(|(x, y)| Vec2::new(x, y));
        let c = geom::centroid(&bowl);
        let mut d = Document::default();
        d.add(Body { form: Form::Poly(bowl.iter().map(|p| *p - c).collect()), pos: c, ..Default::default() });
        let ball = d.add(body(Form::Circle { r: 0.3 }, 0.5, 3.0));
        run(&mut d, 5.0, Input::default());
        let p = d.get(ball).unwrap().pos;
        assert!(p.x.abs() < 1.4 && (p.y - 0.7).abs() < 0.05, "{p}");
    }
    #[test]
    fn what_falls_forever_is_removed() {
        let mut d = Document::default();
        d.bodies.clear();
        d.add(body(Form::Circle { r: 0.5 }, 0.0, -2990.0));
        d.splash(Vec2::new(0.0, -2995.0));
        run(&mut d, 5.0, Input::default());
        assert!(d.bodies.is_empty() && d.water.is_empty());
    }
}
