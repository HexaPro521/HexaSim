//! Where the light of a laser goes: straight on, off mirrors, and bent by glass.

use crate::geom::{Vec2, turn};
use crate::model::*;

/// How far a beam reaches, in metres.
const FAR: f32 = 300.0;
/// So that a beam does not meet the edge it just left.
const SKIP: f32 = 2e-4;

/// A straight piece of a beam. `color` is None while white light is still white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub a: Vec2,
    pub b: Vec2,
    pub color: Option<[u8; 3]>,
}
/// The colours in white light, and how strongly glass bends each. Real glass spreads them less.
const RAINBOW: [([u8; 3], f32); 7] = [
    ([0xFF, 0x3B, 0x3B], 1.46),
    ([0xFF, 0x90, 0x2E], 1.475),
    ([0xFF, 0xE0, 0x3A], 1.49),
    ([0x4D, 0xE0, 0x5A], 1.505),
    ([0x3A, 0xD8, 0xE8], 1.52),
    ([0x4C, 0x78, 0xFF], 1.535),
    ([0xB0, 0x5C, 0xFF], 1.55),
];
const GLASS: f32 = 1.5;

/// The first edge of a body on the way: how far, and the direction out of the body there.
fn hit(b: &Body, from: Vec2, dir: Vec2) -> Option<(f32, Vec2)> {
    let (p, d) = (b.local(from), turn(dir, -b.angle));
    let r = match &b.form {
        Form::Circle { r } => {
            let (h, c) = (p.dot(d), p.length_squared() - r * r);
            let root = h * h - c;
            if root < 0.0 {
                return None;
            }
            let t = [-h - root.sqrt(), -h + root.sqrt()].into_iter().find(|t| *t > SKIP)?;
            (t, (p + d * t) / *r)
        }
        Form::Ground => {
            let t = -p.y / d.y;
            if !(t.is_finite() && t > SKIP) {
                return None;
            }
            (t, Vec2::Y)
        }
        _ => {
            let o = b.outline();
            let mut best: Option<(f32, Vec2)> = None;
            for i in 0..o.len() {
                let (a, e) = (o[i], o[(i + 1) % o.len()] - o[i]);
                let k = d.perp_dot(e);
                if k.abs() < 1e-9 {
                    continue;
                }
                let (t, s) = ((a - p).perp_dot(e) / k, (a - p).perp_dot(d) / k);
                if t > SKIP && (0.0..=1.0).contains(&s) && best.is_none_or(|b| t < b.0) {
                    best = Some((t, Vec2::new(e.y, -e.x).normalize_or_zero()));
                }
            }
            best?
        }
    };
    Some((r.0, turn(r.1, b.angle)))
}

/// One beam. `own` is the body the laser sits on; light gets out of it.
fn follow(d: &Document, own: u64, mut at: Vec2, mut dir: Vec2, index: f32, color: [u8; 3], white: bool, out: &mut Vec<Ray>) {
    let mut shown = if white { None } else { Some(color) };
    let mut first = true;
    for _ in 0..60 {
        let next = d.bodies.iter().filter(|b| !(first && b.id == own)).filter_map(|b| hit(b, at, dir).map(|h| (h.0, h.1, b))).min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 < FAR);
        first = false;
        let Some((t, n, b)) = next else {
            out.push(Ray { a: at, b: at + dir * FAR, color: shown });
            return;
        };
        let to = at + dir * t;
        out.push(Ray { a: at, b: to, color: shown });
        let enters = dir.dot(n) < 0.0;
        // Towards the side the light comes from.
        let n = if enters { n } else { -n };
        let back = dir - n * 2.0 * dir.dot(n);
        dir = match b.light {
            Light::Stops => return,
            Light::Mirrors => back,
            Light::Passes => {
                shown = Some(color);
                let k = if enters { 1.0 / index } else { index };
                let c = -dir.dot(n);
                let s = k * k * (1.0 - c * c);
                // At a flat angle, light cannot leave glass.
                if s > 1.0 { back } else { dir * k + n * (k * c - (1.0 - s).sqrt()) }
            }
        }
        .normalize_or_zero();
        at = to;
    }
}

/// All beams in a scene.
pub fn beams(d: &Document) -> Vec<Ray> {
    let mut out = vec![];
    for l in &d.links {
        let (Kind::Laser { angle, color }, Some(b)) = (&l.kind, d.get(l.a)) else { continue };
        let (at, dir) = (b.world(l.pa), Vec2::from_angle(b.angle + angle));
        match color {
            Some(c) => follow(d, l.a, at, dir, GLASS, *c, false, &mut out),
            None => {
                for (i, (c, index)) in RAINBOW.iter().enumerate() {
                    let start = out.len();
                    follow(d, l.a, at, dir, *index, *c, true, &mut out);
                    if i > 0 {
                        // White is there once, not seven times.
                        let mut k = 0;
                        out.retain(|r| {
                            k += 1;
                            k <= start || r.color.is_some()
                        });
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }
    /// A laser at the left that shines to the right, and one body in its way.
    fn scene(b: Body, white: bool) -> Vec<Ray> {
        let mut d = Document { bodies: vec![], ..Default::default() };
        let id = d.add(Body { form: Form::Box { w: 1.0, h: 1.0 }, ..Default::default() });
        d.add(b);
        let l = d.connect(Kind::Laser { angle: 0.0, color: (!white).then_some([255, 0, 0]) }, v(0.0, 0.0), v(0.0, 0.0)).unwrap();
        assert_eq!(d.link(l).unwrap().a, id);
        d.check().unwrap();
        beams(&d)
    }
    fn body(form: Form, x: f32, angle: f32, light: Light) -> Body {
        Body { form, pos: v(x, 0.0), angle, light, ..Default::default() }
    }

    #[test]
    fn stops_and_mirrors() {
        let wall = Form::Box { w: 1.0, h: 9.0 };
        let r = scene(body(wall.clone(), 5.0, 0.0, Light::Stops), false);
        assert_eq!(r.len(), 1);
        assert!(r[0].a.distance(v(0.0, 0.0)) < 1e-4 && r[0].b.distance(v(4.5, 0.0)) < 1e-4);
        // A mirror at 45 degrees sends it straight up or down.
        let r = scene(body(wall, 5.0, std::f32::consts::FRAC_PI_4, Light::Mirrors), false);
        let d = (r[1].b - r[1].a).normalize();
        assert!(r.len() == 2 && d.x.abs() < 1e-3 && d.y.abs() > 0.999, "{r:?}");
    }
    #[test]
    fn glass_bends_as_snell_says() {
        // A tilted pane: inside, the angle follows Snell's law; behind it, the old direction is back.
        let tilt = 0.5f32;
        let r = scene(body(Form::Box { w: 1.0, h: 9.0 }, 5.0, tilt, Light::Passes), false);
        assert_eq!(r.len(), 3);
        let n = Vec2::from_angle(tilt);
        let sin = |r: &Ray| (r.b - r.a).normalize().perp_dot(n).abs();
        assert!((sin(&r[0]) / sin(&r[1]) - 1.5).abs() < 0.01);
        assert!((r[2].b - r[2].a).normalize().distance(Vec2::X) < 1e-3 && r[2].a.y.abs() > 0.1);
        // Through the middle of a ball it goes straight on.
        let r = scene(body(Form::Circle { r: 1.0 }, 5.0, 0.0, Light::Passes), false);
        assert!(r.len() == 3 && r.iter().all(|r| r.b.y.abs() < 1e-2));
    }
    #[test]
    fn a_prism_makes_a_rainbow() {
        let tri = |x: f32| Form::Poly((0..3).map(|i| Vec2::from_angle(std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0) * x).collect());
        let r = scene(Body { pos: v(5.0, 0.0), ..body(tri(1.5), 5.0, -0.35, Light::Passes) }, true);
        let white = r.iter().filter(|r| r.color.is_none()).count();
        assert_eq!(white, 1);
        // Violet is bent more than red.
        let end = |c: [u8; 3]| r.iter().rev().find(|r| r.color == Some(c)).map(|r| (r.b - r.a).normalize().y).unwrap();
        assert!(end(RAINBOW[6].0) < end(RAINBOW[0].0) - 0.05, "{r:?}");
    }
    #[test]
    fn endless_reflections_end() {
        let mut d = Document { bodies: vec![], ..Default::default() };
        let id = d.add(Body { form: Form::Circle { r: 0.2 }, ..Default::default() });
        d.add(body(Form::Circle { r: 5.0 }, 0.0, 0.0, Light::Mirrors));
        d.connect(Kind::Laser { angle: 0.3, color: None }, v(0.0, 0.1), v(0.0, 0.1));
        d.links[0].a = id;
        assert!(beams(&d).len() <= 60 * 7);
    }
}
