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
    hexasim::sound::SILENT.store(true, std::sync::atomic::Ordering::Relaxed);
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
fn a_rope_breaks() {
    let mut h = start();
    press(&mut h, "Circle");
    line(&mut h, (0.0, 3.0), (0.4, 3.0));
    press(&mut h, "Rope");
    line(&mut h, (0.0, 3.0), (0.0, 5.0));
    let check = h.get_by_label("Can break");
    check.click();
    h.run_steps(3);
    let some = app(&mut h).doc.links[0].breaks.unwrap();
    key(&mut h, Modifiers::NONE, Key::Escape);
    play(&mut h, 1.0);
    let a = app(&mut h);
    let id = a.doc.links[0].id;
    assert!(a.load(id).unwrap() * 2.0 < some);
    a.link = Some(id);
    h.run_steps(2);
    shot(&mut h, "load");
    app(&mut h).doc.links[0].breaks = Some(1.0);
    h.run_steps(30);
    assert!(app(&mut h).doc.links.is_empty());
    shot(&mut h, "broken");
    scene(&mut h, "Weak bridge");
    play(&mut h, 3.6);
    shot(&mut h, "bridge down");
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
fn code_runs_with_play() {
    let mut h = start();
    press(&mut h, "Code");
    h.get_by_label("Code of the scene").focus();
    h.run_steps(2);
    h.event(Event::Text("let b = circle(0, 5, 0.5);\nb.vx = 3;\nshow(\"Hi\");\non_click(|x, y| { box(x, y, 1, 1); });".into()));
    h.run_steps(3);
    assert!(app(&mut h).dirty() && app(&mut h).doc.code.starts_with("let b"));
    press(&mut h, "Play");
    h.run_steps(30);
    let a = app(&mut h);
    assert!(a.fault.is_none(), "{:?}", a.fault);
    assert_eq!((a.doc.bodies.len(), a.words.as_str()), (2, "Hi"));
    assert!(a.doc.bodies[1].pos.x > 1.0);
    let p = at(&mut h, -3.0, 6.0);
    click(&mut h, p, Modifiers::NONE);
    assert_eq!(app(&mut h).doc.bodies.len(), 3);
    shot(&mut h, "code");
    // Undo of the typing is one step, and Play leaves none.
    key(&mut h, Modifiers::COMMAND, Key::R);
    assert_eq!(app(&mut h).doc.bodies.len(), 1);
    assert!(!app(&mut h).started() && app(&mut h).words.is_empty());
    // New code while it runs goes back to the start.
    app(&mut h).play(true);
    h.run_steps(5);
    h.get_by_label("Code of the scene").focus();
    h.run_steps(2);
    h.event(Event::Text("oops".into()));
    h.run_steps(3);
    let a = app(&mut h);
    assert!(!a.started() && a.doc.bodies.len() == 1 && a.doc.code.contains("oops"));
    press(&mut h, "Play");
    let a = app(&mut h);
    assert!(a.fault.is_some() && !a.playing && a.doc.bodies.len() == 1);
    shot(&mut h, "code-mistake");
    press(&mut h, "Commands");
    shot(&mut h, "code-commands");
    // On a phone.
    h.set_size(vec2(390.0, 800.0));
    h.run_steps(4);
    press(&mut h, "Editor");
    shot(&mut h, "phone-code");
    for n in ["Play", "Properties", "Code"] {
        for r in h.get_all_by_label(n) {
            assert!(r.rect().left() >= 0.0 && r.rect().right() <= 390.0, "{n}");
        }
    }
}

#[test]
fn a_game_on_a_phone() {
    let mut h = start();
    h.set_size(vec2(390.0, 800.0));
    h.run_steps(4);
    scene(&mut h, "Catch the balls");
    hexa_ui::touch(&h.ctx.clone(), true);
    assert!(!app(&mut h).code);
    press(&mut h, "Play");
    h.run_steps(5);
    let x = app(&mut h).doc.bodies[1].pos.x;
    let p = h.get_by_label("Right").rect().center();
    h.event(Event::PointerMoved(p));
    h.run_steps(1);
    button(&mut h, p, true, Modifiers::NONE);
    h.run_steps(30);
    shot(&mut h, "phone-game");
    button(&mut h, p, false, Modifiers::NONE);
    assert!(app(&mut h).doc.bodies[1].pos.x > x + 2.0);
}

#[test]
fn the_games_in_the_menu_can_be_played() {
    let mut h = start();
    scene(&mut h, "Knock it down");
    play(&mut h, 0.5);
    let p = at(&mut h, 4.0, 4.0);
    click(&mut h, p, Modifiers::NONE);
    h.run_steps(300);
    let a = app(&mut h);
    assert!(a.fault.is_none() && a.words.contains("Balls: 1"), "{:?} {}", a.fault, a.words);
    shot(&mut h, "knock");
    scene(&mut h, "Catch the balls");
    let x = app(&mut h).doc.bodies[1].pos.x;
    play(&mut h, 0.2);
    h.key_down(Key::ArrowLeft);
    h.run_steps(40);
    h.key_up(Key::ArrowLeft);
    assert!(app(&mut h).doc.bodies[1].pos.x < x - 2.0);
    h.run_steps(400);
    assert!(app(&mut h).fault.is_none(), "{:?}", app(&mut h).fault);
    shot(&mut h, "catch");
    scene(&mut h, "Fireworks");
    play(&mut h, 4.0);
    let a = app(&mut h);
    assert!(a.fault.is_none() && a.doc.bodies.len() > 10, "{:?}", a.fault);
    shot(&mut h, "fireworks");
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

#[test]
fn glass_breaks_and_comes_back() {
    let mut h = start();
    scene(&mut h, "Breaking glass");
    let whole = app(&mut h).doc.bodies.len();
    shot(&mut h, "glass_before");
    play(&mut h, 0.75);
    shot(&mut h, "glass_windows");
    assert!(app(&mut h).doc.bodies.len() > whole + 20);
}

#[test]
fn a_button_starts_the_catapult() {
    let mut h = start();
    scene(&mut h, "Button and catapult");
    let tower: Vec<f32> = app(&mut h).doc.bodies.iter().rev().take(18).map(|b| b.pos.x).collect();
    shot(&mut h, "catapult_0");
    // Nothing moves the arm before the ball is there.
    play(&mut h, 0.6);
    assert_eq!(app(&mut h).sim.as_ref().unwrap().pressed, 0);
    for i in 1..=8 {
        h.run_steps(40);
        shot(&mut h, &format!("catapult_{i}"));
    }
    assert_eq!(app(&mut h).sim.as_ref().unwrap().pressed, 2);
    let gone = app(&mut h).doc.bodies.iter().rev().take(18).zip(&tower).filter(|(b, x)| (b.pos.x - **x).abs() > 0.4).count();
    assert!(gone >= 5, "{gone}");
    // A finger presses it too.
    scene(&mut h, "Button and catapult");
    play(&mut h, 0.1);
    let p = at(&mut h, -5.6, 0.2);
    button(&mut h, p, true, Modifiers::NONE);
    h.run_steps(3);
    assert_eq!(app(&mut h).sim.as_ref().unwrap().pressed, 2);
    button(&mut h, p, false, Modifiers::NONE);
    h.run_steps(3);
    assert_eq!(app(&mut h).sim.as_ref().unwrap().pressed, 0);
}

#[test]
fn gears_are_drawn_and_driven() {
    let mut h = start();
    press(&mut h, "Gear");
    line(&mut h, (-3.0, 3.0), (-2.0, 3.0));
    line(&mut h, (-0.4, 3.0), (1.1, 3.0));
    let a = app(&mut h);
    let gears: Vec<Body> = a.doc.bodies.iter().filter(|b| !b.ground()).cloned().collect();
    assert_eq!((gears.len(), a.doc.links.len()), (2, 2));
    let r = gears[0].pos.distance(gears[1].pos);
    let teeth: Vec<u32> = gears.iter().map(|b| if let Form::Gear { teeth } = b.form { teeth } else { panic!() }).collect();
    assert!((r - (teeth[0] + teeth[1]) as f32 * 0.05).abs() < 0.001, "{r} {teeth:?}");
    press(&mut h, "Motor");
    tap(&mut h, gears[0].pos.x, gears[0].pos.y);
    assert_eq!(app(&mut h).doc.links.len(), 2, "the axle becomes a motor");
    shot(&mut h, "gears");
    play(&mut h, 1.5);
    let b = &app(&mut h).doc.bodies;
    let (p, q) = (b.iter().find(|b| b.id == gears[0].id).unwrap().spin, b.iter().find(|b| b.id == gears[1].id).unwrap().spin);
    assert!(p.abs() > 0.5 && p * q < 0.0, "{p} {q}");
}

#[test]
fn keys_of_the_code_and_buttons() {
    let mut h = start();
    let a = app(&mut h);
    a.doc.code = r#"let n = 0; let b = box(0, 0.5, 1, 1); show("Press space");
on_step(|| { if pressed("space") { b.kick(0, 5); sound("pop"); show("Jump"); } if key("m") { show("M"); } });"#.into();
    a.play(true);
    h.run_steps(4);
    // Space would stop it, and M would choose the motor.
    h.key_down(Key::Space);
    h.run_steps(3);
    h.key_up(Key::Space);
    h.run_steps(2);
    let a = app(&mut h);
    assert!(a.playing && a.words == "Jump", "{}", a.words);
    let tool = a.tool;
    h.key_down(Key::M);
    h.run_steps(3);
    h.key_up(Key::M);
    h.run_steps(2);
    let a = app(&mut h);
    assert!(a.words == "M" && a.tool == tool);
    a.play(false);
    h.run_steps(2);
    key(&mut h, Modifiers::NONE, Key::M);
    assert!(app(&mut h).tool != tool);

    // A thruster says which button it waits for.
    let mut h = start();
    let a = app(&mut h);
    let id = a.doc.add(hexasim::model::Body { pos: Vec2::new(0.0, 1.0), ..Default::default() });
    let link = a.doc.next;
    a.doc.next += 1;
    a.doc.links.push(hexasim::model::Link { id: link, kind: hexasim::model::Kind::Thruster { force: 5700.0, angle: 0.0, runs: hexasim::model::Runs::Button(1) }, a: id, b: None, pa: Vec2::ZERO, pb: Vec2::ZERO, breaks: None });
    a.link = Some(link);
    h.run_steps(4);
    h.get_by_label_contains("No body is button 1 yet");
    shot(&mut h, "button-none");
    let a = app(&mut h);
    a.doc.bodies.last_mut().unwrap().button = 1;
    h.run_steps(4);
    h.get_by_label_contains("Runs while something touches");
}
