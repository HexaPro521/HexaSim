//! Uses the real program off-screen: with the mouse and the keys.
//! Pictures are left in target/tmp/shots.

use eframe::egui::{Event, Id, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hexasim::geom::Vec2;
use hexasim::model::*;
use hexasim::ui::{Gui, app::App, app::Next, dialogs::Dialog};
use std::path::Path;

type H = Harness<'static, Gui>;

fn start() -> H {
    let mut h = Harness::builder().with_step_dt(1.0 / 60.0).with_size(vec2(1280.0, 800.0)).wgpu().build_eframe(|cc| {
        let mut app = App::new(None);
        app.settings.motion = Some(false);
        Gui::new(cc, app)
    });
    h.run_steps(4);
    h
}
#[test]
fn phone() {
    let mut h = start();
    h.set_size(vec2(390.0, 800.0));
    h.run_steps(4);
    app(&mut h).go(Next::Scene(0));
    app(&mut h).fit = true;
    h.run_steps(4);
    shot(&mut h, "phone");
    press(&mut h, "Properties");
    assert!(app(&mut h).sheet);
    shot(&mut h, "phone-properties");
    for n in ["Play", "Properties", "Undo", "Redo", "Move", "Box"] {
        let r = h.get_by_label(n).rect();
        assert!(r.left() >= 0.0 && r.right() <= 390.0, "{n} sticks out: {r}");
    }
    key(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!app(&mut h).sheet);
    press(&mut h, "Play");
    assert!(app(&mut h).playing);
}

fn shot(h: &mut H, name: &str) {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    std::fs::create_dir_all(&d).unwrap();
    h.render().unwrap().save(d.join(format!("{name}.png"))).unwrap();
}
fn app(h: &mut H) -> &mut App {
    &mut h.state_mut().app
}
fn press(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    h.run_steps(3);
}
fn key(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(3);
}
/// Where a point of the world is on the screen.
fn at(h: &mut H, x: f32, y: f32) -> Pos2 {
    let r = h.ctx.read_response(Id::unique("view")).unwrap().rect;
    app(h).cam.show(Vec2::new(x, y), r)
}
fn button(h: &mut H, p: Pos2, down: bool, m: Modifiers) {
    h.event_modifiers(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: down, modifiers: m }, m);
    h.run_steps(1);
}
fn click(h: &mut H, p: Pos2, m: Modifiers) {
    h.event(Event::PointerMoved(p));
    h.run_steps(1);
    button(h, p, true, m);
    button(h, p, false, m);
    // Two clicks in a row must not count as a double click.
    h.run_steps(12);
}
fn drag(h: &mut H, a: Pos2, b: Pos2) {
    h.event(Event::PointerMoved(a));
    h.run_steps(1);
    button(h, a, true, Modifiers::NONE);
    for i in 1..=5 {
        h.event(Event::PointerMoved(a + (b - a) * i as f32 / 5.0));
        h.run_steps(1);
    }
    button(h, b, false, Modifiers::NONE);
    h.run_steps(12);
}
fn line(h: &mut H, a: (f32, f32), b: (f32, f32)) {
    let (a, b) = (at(h, a.0, a.1), at(h, b.0, b.1));
    drag(h, a, b);
}
fn tap(h: &mut H, x: f32, y: f32) {
    let p = at(h, x, y);
    click(h, p, Modifiers::NONE);
}
fn scene(h: &mut H, name: &str) {
    let i = hexasim::scenes::ALL.iter().position(|s| s.0 == name).unwrap();
    app(h).go(Next::Scene(i));
    h.run_steps(3);
}
fn play(h: &mut H, seconds: f32) {
    key(h, Modifiers::NONE, Key::Space);
    h.run_steps((seconds * 60.0) as usize);
}

#[test]
fn build_a_cart_and_let_it_run() {
    let mut h = start();
    press(&mut h, "Box");
    line(&mut h, (-1.5, 1.0), (1.5, 1.6));
    press(&mut h, "Circle");
    line(&mut h, (-1.0, 1.0), (-0.5, 1.0));
    line(&mut h, (1.0, 1.0), (1.5, 1.0));
    press(&mut h, "Motor");
    tap(&mut h, -1.0, 1.05);
    tap(&mut h, 1.0, 1.05);
    let a = app(&mut h);
    assert_eq!((a.doc.bodies.len(), a.doc.links.len()), (4, 2));
    assert!(a.doc.links.iter().all(|l| l.b == Some(a.doc.bodies[1].id)));
    shot(&mut h, "cart");
    key(&mut h, Modifiers::NONE, Key::Escape);
    let before = app(&mut h).doc.clone();
    play(&mut h, 3.0);
    let a = app(&mut h);
    assert!(a.playing && a.doc.bodies[1].pos.x > 4.0, "{:?}", a.doc.bodies[1]);
    key(&mut h, Modifiers::COMMAND, Key::R);
    let a = app(&mut h);
    assert!(!a.playing && a.doc == before);
    // Running and going back is no change, so Undo removes the second motor.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(app(&mut h).doc.links.len(), 1);
}

#[test]
fn draw_cut_pour_and_connect() {
    let mut h = start();
    press(&mut h, "Draw");
    let ring: Vec<Pos2> = (0..=30).map(|i| Vec2::from_angle(i as f32 * 0.2) * 1.2).map(|v| at(&mut h, v.x - 4.0, v.y + 3.0)).collect();
    h.event(Event::PointerMoved(ring[0]));
    button(&mut h, ring[0], true, Modifiers::NONE);
    for p in &ring {
        h.event(Event::PointerMoved(*p));
        h.run_steps(1);
    }
    button(&mut h, ring[30], false, Modifiers::NONE);
    h.run_steps(3);
    let m = app(&mut h).doc.bodies[1].mass() / 600.0;
    assert!((m - 4.52).abs() < 0.3, "{m}");
    press(&mut h, "Cut");
    line(&mut h, (-4.0, 5.0), (-4.0, 1.0));
    assert_eq!(app(&mut h).doc.bodies.len(), 3);
    press(&mut h, "Rope");
    line(&mut h, (-4.6, 3.0), (-5.5, 6.0));
    press(&mut h, "Spring");
    line(&mut h, (-1.0, 6.0), (-3.4, 3.0));
    let d = &app(&mut h).doc;
    assert!(d.links.len() == 2 && d.links.iter().all(|l| l.b.is_none()));
    press(&mut h, "Water");
    line(&mut h, (1.0, 2.0), (4.0, 2.0));
    assert!(app(&mut h).doc.water.len() > 60);
    shot(&mut h, "tools");
    play(&mut h, 2.0);
    shot(&mut h, "tools-later");
    assert!(app(&mut h).doc.water.iter().all(|w| w.p.y > -0.1));
    // One pour is one step.
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(app(&mut h).doc.water.is_empty());
}

#[test]
fn choose_move_turn_copy_and_delete() {
    let mut h = start();
    press(&mut h, "Box");
    tap(&mut h, 0.0, 2.0);
    key(&mut h, Modifiers::NONE, Key::Num1);
    line(&mut h, (0.1, 2.1), (3.1, 4.1));
    let b = app(&mut h).doc.bodies[1].clone();
    assert!(b.pos.distance(Vec2::new(3.0, 4.0)) < 0.05, "{}", b.pos);
    // The grip above the box turns it.
    let grip = at(&mut h, 3.0, 4.5) - vec2(0.0, 26.0);
    let to = at(&mut h, 5.0, 4.0);
    drag(&mut h, grip, to);
    let turned = app(&mut h).doc.bodies[1].angle.to_degrees();
    assert!((turned + 90.0).abs() < 3.0, "{turned}");
    key(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!((app(&mut h).doc.bodies.len(), app(&mut h).chosen.len()), (3, 1));
    key(&mut h, Modifiers::COMMAND, Key::A);
    assert_eq!(app(&mut h).chosen.len(), 2);
    h.event(Event::Copy);
    h.run_steps(2);
    key(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(app(&mut h).doc.bodies.len(), 1);
    h.event(Event::Paste("HexaSim".into()));
    h.run_steps(2);
    assert_eq!(app(&mut h).doc.bodies.len(), 3);
    app(&mut h).settings.dark = Some(false);
    h.run_steps(2);
    shot(&mut h, "light");
}

#[test]
fn every_scene_runs() {
    let mut h = start();
    for (name, _) in hexasim::scenes::ALL {
        scene(&mut h, name);
        shot(&mut h, &format!("{name} 0"));
        play(&mut h, 2.5);
        let a = app(&mut h);
        assert!(a.doc.bodies.iter().all(|b| b.pos.is_finite() && b.pos.length() < 200.0), "{name}");
        assert!(!a.dirty(), "{name}");
        shot(&mut h, &format!("{name} 1"));
    }
}

#[test]
fn drive_and_pull() {
    let mut h = start();
    scene(&mut h, "Car on hills");
    let x = app(&mut h).doc.bodies[2].pos.x;
    play(&mut h, 0.5);
    h.key_down(Key::ArrowRight);
    h.run_steps(120);
    let after = app(&mut h).doc.bodies[2].pos.x;
    assert!(after > x + 3.0, "{x} {after}");
    h.key_up(Key::ArrowRight);
    key(&mut h, Modifiers::COMMAND, Key::R);
    scene(&mut h, "Dominoes");
    play(&mut h, 0.1);
    let last = app(&mut h).doc.bodies[24].pos;
    let (a, b) = (at(&mut h, last.x, last.y), at(&mut h, last.x + 2.0, last.y + 3.0));
    h.event(Event::PointerMoved(a));
    h.run_steps(1);
    button(&mut h, a, true, Modifiers::NONE);
    h.event(Event::PointerMoved(b));
    h.run_steps(90);
    assert!(app(&mut h).doc.bodies[24].pos.y > 3.0);
    button(&mut h, b, false, Modifiers::NONE);
    h.run_steps(120);
    assert!(app(&mut h).doc.bodies[24].pos.y < 2.0);
}

#[test]
fn files_keep_the_start_and_unsaved_work_is_asked_for() {
    let mut h = start();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join("scene.hexasim");
    scene(&mut h, "Dominoes");
    let start = app(&mut h).doc.clone();
    play(&mut h, 2.0);
    assert!(app(&mut h).doc != start && app(&mut h).save_to(&file));
    let a = app(&mut h);
    a.open(&file);
    assert_eq!(a.doc, start);
    // A change on the way keeps what is on the screen.
    play(&mut h, 1.0);
    press(&mut h, "Box");
    tap(&mut h, 0.0, 6.0);
    assert!(app(&mut h).dirty());
    key(&mut h, Modifiers::COMMAND, Key::N);
    assert_eq!(app(&mut h).dialog, Dialog::Unsaved(Next::New));
    shot(&mut h, "unsaved");
    press(&mut h, "Cancel");
    let a = app(&mut h);
    a.playing = false;
    assert!(a.save_to(&file));
    a.open(&file);
    assert_eq!(app(&mut h).doc.bodies.len(), start.bodies.len() + 1);
    key(&mut h, Modifiers::NONE, Key::F1);
    shot(&mut h, "help");
}

#[test]
fn a_full_pool_is_fast_enough() {
    let mut d = Document::default();
    for i in 0..MAX_DROPS {
        d.splash(Vec2::new((i % 100) as f32 * 0.135, (i / 100) as f32 * 0.135 + 0.1));
    }
    let mut s = hexasim::sim::Sim::new(&d);
    let t = std::time::Instant::now();
    for _ in 0..120 {
        s.step(&mut d, &Default::default());
    }
    println!("{} drops: {:.2} ms a step", d.water.len(), t.elapsed().as_secs_f64() * 1000.0 / 120.0);
}
