//! Outlines of flat shapes: corners in a circle, counter-clockwise, without repeating the first.

pub use glam::Vec2;
pub type Outline = Vec<Vec2>;

pub fn turn(v: Vec2, a: f32) -> Vec2 {
    Vec2::from_angle(a).rotate(v)
}
pub fn area(o: &[Vec2]) -> f32 {
    (0..o.len()).map(|i| o[i].perp_dot(o[(i + 1) % o.len()])).sum::<f32>() / 2.0
}
pub fn centroid(o: &[Vec2]) -> Vec2 {
    let a = area(o);
    if a.abs() < 1e-9 {
        return o.iter().sum::<Vec2>() / o.len().max(1) as f32;
    }
    // Relative to a corner, which keeps the sums small.
    let z = o[0];
    let s: Vec2 = (0..o.len()).map(|i| (o[i] - z, o[(i + 1) % o.len()] - z)).map(|(p, q)| (p + q) * p.perp_dot(q)).sum();
    z + s / (6.0 * a)
}
/// Teeth of all gears have the same size, so that every gear fits every other one.
const TOOTH: f32 = 0.1;
pub const TEETH: std::ops::RangeInclusive<u32> = 10..=300;
/// Where the teeth of two gears meet: their middles are as far apart as both of these together.
pub fn gear_radius(teeth: u32) -> f32 {
    teeth as f32 * TOOTH / 2.0
}
/// How far it reaches with its teeth.
pub fn gear_reach(teeth: u32) -> f32 {
    gear_radius(teeth) + TOOTH * 0.8
}
pub fn gear_teeth(radius: f32) -> u32 {
    ((radius * 2.0 / TOOTH).round() as u32).clamp(*TEETH.start(), *TEETH.end())
}
/// The corners of one tooth after the other, eight each. The first tooth points to the right.
/// The flanks are involutes, which push evenly all the way through.
pub fn gear(teeth: u32) -> Outline {
    use std::f32::consts::{PI, TAU};
    let r = gear_radius(teeth);
    let slope = 25f32.to_radians();
    let base = r * slope.cos();
    let roll = |x: f32| if x > base { (base / x).acos() } else { 0.0 };
    let inv = |a: f32| a.tan() - a;
    // A little room between the teeth, or they would jam.
    let half = PI / 2.0 / teeth as f32 * 0.95;
    let (low, high) = (r - TOOTH, gear_reach(teeth));
    let side: [(f32, f32); 4] = [0.0, 0.4, 0.7, 1.0].map(|k| low + (high - low) * k).map(|x| (x, half + inv(slope) - inv(roll(x))));
    let mut o = vec![];
    for i in 0..teeth {
        let mid = i as f32 / teeth as f32 * TAU;
        o.extend(side.iter().map(|(x, a)| Vec2::from_angle(mid - a) * *x));
        o.extend(side.iter().rev().map(|(x, a)| Vec2::from_angle(mid + a) * *x));
    }
    o
}

pub fn inside(o: &[Vec2], p: Vec2) -> bool {
    let mut on = false;
    for i in 0..o.len() {
        let (a, b) = (o[i], o[(i + 1) % o.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            on = !on;
        }
    }
    on
}
pub fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + d * t)
}
/// Where two lines cross, as parts of the way along each.
fn cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(f32, f32)> {
    let (r, s) = (b - a, d - c);
    let k = r.perp_dot(s);
    (k.abs() > 1e-12).then(|| ((c - a).perp_dot(s) / k, (c - a).perp_dot(r) / k))
}
fn tangled(o: &[Vec2]) -> bool {
    let n = o.len();
    (0..n).any(|i| {
        (i + 2..n).any(|j| {
            (j + 1) % n != i && cross(o[i], o[(i + 1) % n], o[j], o[(j + 1) % n]).is_some_and(|(t, u)| (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u))
        })
    })
}
pub fn hull(pts: &[Vec2]) -> Outline {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let half = |it: &mut dyn Iterator<Item = &Vec2>| {
        let mut h: Outline = vec![];
        for &q in it {
            while h.len() > 1 && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 1]) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut low = half(&mut p.iter());
    low.extend(half(&mut p.iter().rev()));
    low
}
/// Leaves out points that are nearer than `by` to the line without them.
pub fn simplify(p: &[Vec2], by: f32) -> Outline {
    if p.len() < 3 {
        return p.to_vec();
    }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (i, d) = (1..p.len() - 1).map(|i| (i, to_segment(p[i], a, b))).max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
    if d <= by {
        return vec![a, b];
    }
    let mut l = simplify(&p[..=i], by);
    l.pop();
    l.extend(simplify(&p[i..], by));
    l
}
/// Makes a clean outline out of a line drawn by hand. None if it encloses nearly nothing.
pub fn from_line(line: &[Vec2], by: f32) -> Option<Outline> {
    // The two ends meet, so a closed line is simplified in two halves.
    let far = (0..line.len()).max_by(|i, j| line[*i].distance(line[0]).total_cmp(&line[*j].distance(line[0])))?;
    let mut o = simplify(&line[..=far], by);
    let mut back = line[far..].to_vec();
    back.push(line[0]);
    o.pop();
    o.extend(simplify(&back, by));
    o.pop();
    o.dedup_by(|a, b| a.distance(*b) < by);
    if o.len() < 3 {
        return None;
    }
    if tangled(&o) {
        o = hull(&o);
    }
    let a = area(&o);
    if a < 0.0 {
        o.reverse();
    }
    (o.len() >= 3 && a.abs() > by * by * 4.0).then_some(o)
}
pub fn convex(o: &[Vec2]) -> bool {
    let n = o.len();
    (0..n).all(|i| (o[(i + 1) % n] - o[i]).perp_dot(o[(i + 2) % n] - o[(i + 1) % n]) >= 0.0)
}
/// Triangles that fill the outline.
pub fn triangles(o: &[Vec2]) -> Vec<[u32; 3]> {
    let mut left: Vec<usize> = (0..o.len()).collect();
    let mut out = vec![];
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            let (pa, pb, pc) = (o[a], o[b], o[c]);
            (pb - pa).perp_dot(pc - pb) > 0.0
                && left.iter().filter(|&&j| j != a && j != b && j != c).all(|&j| {
                    let p = o[j];
                    (pb - pa).perp_dot(p - pa) < 0.0 || (pc - pb).perp_dot(p - pb) < 0.0 || (pa - pc).perp_dot(p - pc) < 0.0
                })
        });
        // Straight corners have no ear; leaving one out changes nothing.
        let i = ear.unwrap_or_else(|| {
            let bend = |i: usize| (o[left[i]] - o[left[(i + n - 1) % n]]).perp_dot(o[left[(i + 1) % n]] - o[left[i]]).abs();
            (0..n).min_by(|a, b| bend(*a).total_cmp(&bend(*b))).unwrap()
        });
        if ear.is_some() {
            out.push([left[(i + n - 1) % n] as u32, left[i] as u32, left[(i + 1) % n] as u32]);
        }
        left.remove(i);
    }
    if left.len() == 3 {
        out.push([left[0] as u32, left[1] as u32, left[2] as u32]);
    }
    out
}
/// Cuts along a line that passes all the way through. None if it does not, or makes more than two pieces.
pub fn split(o: &[Vec2], a: Vec2, b: Vec2) -> Option<[Outline; 2]> {
    let n = o.len();
    let mut hits = vec![];
    for i in 0..n {
        if let Some((t, u)) = cross(a, b, o[i], o[(i + 1) % n])
            && (0.0..=1.0).contains(&t)
            && (0.0..1.0).contains(&u)
        {
            hits.push((i, a + (b - a) * t));
        }
    }
    let [(i, p), (j, q)] = hits[..] else { return None };
    let mut one = vec![p];
    one.extend(&o[i + 1..=j]);
    one.push(q);
    let mut two = vec![q];
    two.extend(o[j + 1..].iter().chain(&o[..=i]));
    two.push(p);
    for s in [&mut one, &mut two] {
        s.dedup_by(|a, b| a.distance(*b) < 1e-4);
        if s.len() < 3 || area(s) < 1e-4 {
            return None;
        }
    }
    Some([one, two])
}

#[cfg(test)]
mod tests {
    use super::*;
    const L: [Vec2; 6] = [Vec2::new(0.0, 0.0), Vec2::new(3.0, 0.0), Vec2::new(3.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 3.0), Vec2::new(0.0, 3.0)];

    #[test]
    fn triangles_fill_the_shape() {
        let sum: f32 = triangles(&L).iter().map(|t| area(&t.map(|i| L[i as usize]))).sum();
        assert_eq!((area(&L), sum, convex(&L)), (5.0, 5.0, false));
        assert!(inside(&L, Vec2::new(0.5, 2.5)) && !inside(&L, Vec2::new(2.0, 2.0)));
    }
    #[test]
    fn a_cut_keeps_the_area() {
        let [a, b] = split(&L, Vec2::new(2.0, -1.0), Vec2::new(2.0, 5.0)).unwrap();
        assert!((area(&a) + area(&b) - 5.0).abs() < 1e-5 && area(&a).min(area(&b)) == 1.0);
        // A cut that stops inside is no cut.
        assert!(split(&L, Vec2::new(2.0, -1.0), Vec2::new(2.0, 0.5)).is_none());
    }
    #[test]
    fn drawn_lines_become_shapes() {
        let ring: Vec<Vec2> = (0..200).map(|i| Vec2::from_angle(-i as f32 / 200.0 * std::f32::consts::TAU)).collect();
        let o = from_line(&ring, 0.01).unwrap();
        assert!(o.len() < 60 && (area(&o) - std::f32::consts::PI).abs() < 0.1, "{} {}", o.len(), area(&o));
        // A figure of eight has no inside of its own.
        let eight = [Vec2::new(0.0, 0.0), Vec2::new(2.0, 2.0), Vec2::new(2.0, 0.0), Vec2::new(0.0, 2.0)];
        assert_eq!(area(&from_line(&eight, 0.01).unwrap()), 4.0);
        assert!(from_line(&[Vec2::ZERO, Vec2::X, Vec2::X * 2.0], 0.01).is_none());
    }
}
