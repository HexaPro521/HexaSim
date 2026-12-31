//! What the program knows and can do, without drawing it.

use super::dialogs::Dialog;
#[cfg(not(target_arch = "wasm32"))]
use super::recovery::Recovery;
#[cfg(target_arch = "wasm32")]
use super::web::{self, Recovery};
use crate::geom::{Outline, Vec2};
use crate::io;
use crate::model::*;
use crate::script::{Change, Fault, Script};
use crate::sim::{Input, STEP, Sim};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

const TOAST_TIME: f64 = 3.5;
/// Points of a trail, and of the graph.
const TRAIL: usize = 1500;
pub const GRAPH: usize = 600;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// None follows the system.
    pub dark: Option<bool>,
    pub motion: Option<bool>,
    pub grid: bool,
    /// Positions jump to the grid while drawing and moving.
    pub snap: bool,
    pub arrows: bool,
    pub sound: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { dark: Some(true), motion: None, grid: true, snap: false, arrows: false, sound: true }
    }
}

/// What waits until unsaved work is saved or given up.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    New,
    /// One of the ready-made scenes.
    Scene(usize),
    /// None asks for a file.
    Open(Option<PathBuf>),
    Quit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Move,
    Box,
    Circle,
    Gear,
    Draw,
    Water,
    Cut,
    Hinge,
    Motor,
    Weld,
    Spring,
    Rope,
    Thruster,
    Pen,
    Laser,
}

/// What the pointer is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Moves bodies: the pointer's place at the start, and how far they have gone.
    Move { from: Vec2, gone: Vec2 },
    /// Pulls a body while the scene runs: the held point as the body sees it.
    Hold { id: u64, on: Vec2 },
    Turn { last: f32 },
    Size,
    /// Chooses what lies in a box.
    Lasso { from: Vec2 },
    /// Draws something: a box, a line by hand, or from one point to another.
    Shape { line: Vec<Vec2> },
    Water,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub at: Vec2,
    /// Points on the screen for a metre.
    pub scale: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Camera { at: Vec2::new(0.0, 3.0), scale: 60.0 }
    }
}

/// A step that can be undone. A running scene goes back to its own start too.
#[derive(Clone)]
struct State {
    doc: Document,
    rev: u64,
    start: Option<(Document, u64)>,
}

pub struct App {
    pub doc: Document,
    pub playing: bool,
    pub speed: f32,
    /// The scene as it was when Play was pressed, and its number.
    start: Option<(Document, u64)>,
    pub sim: Option<Sim>,
    script: Option<Script>,
    /// What is wrong with the code, what it printed, and its large words.
    pub fault: Option<Fault>,
    pub said: VecDeque<String>,
    pub words: String,
    /// The button of the mouse is down in the scene.
    pub down: bool,
    /// Time that was not simulated yet, and how long the scene has run.
    behind: f32,
    pub time: f32,
    pub input: Input,

    pub tool: Tool,
    pub act: Option<Act>,
    pub chosen: Vec<u64>,
    pub link: Option<u64>,
    /// What will be heard with the next picture.
    pub noises: Vec<crate::sound::Noise>,
    pub tones: Vec<crate::sound::Tone>,
    pub trails: HashMap<u64, VecDeque<Vec2>>,
    /// Speed and height of the chosen body.
    pub graph: VecDeque<[f32; 2]>,
    graph_of: Option<u64>,
    /// Outlines and triangles that were made for drawing.
    pub fills: HashMap<u64, (Form, Outline, Vec<[u32; 3]>)>,
    clipboard: Option<(Document, Vec<u64>)>,
    /// What new bodies get.
    pub style: Body,

    pub cam: Camera,
    pub fit: bool,

    prev: Document,
    undo: Vec<State>,
    redo: Vec<State>,
    /// The field or drag that made the last change. More changes by it are one step.
    last_key: Option<u64>,
    rev: u64,
    next_rev: u64,
    saved: u64,

    pub path: Option<PathBuf>,
    pub settings: Settings,
    stored: Settings,
    #[cfg(not(target_arch = "wasm32"))]
    settings_file: Option<PathBuf>,
    pub recovery: Option<Recovery>,
    pub dialog: Dialog,
    /// On a phone: whether the properties are shown.
    pub sheet: bool,
    /// Whether the code is shown, and whether its commands are instead.
    pub code: bool,
    pub commands: bool,
    pub narrow: bool,
    pub toast: Option<(String, f64)>,
    pub now: f64,
    pub quit: bool,
    /// The browser asks for a file after the frame: these endings.
    pub pick: Option<&'static str>,
    pub graphics: String,
}

impl App {
    pub fn new(data: Option<PathBuf>) -> App {
        #[allow(unused_mut)]
        let mut app = App {
            doc: Document::default(),
            playing: false,
            speed: 1.0,
            start: None,
            sim: None,
            script: None,
            fault: None,
            said: VecDeque::new(),
            words: String::new(),
            down: false,
            behind: 0.0,
            time: 0.0,
            input: Input::default(),
            tool: Tool::Move,
            act: None,
            chosen: vec![],
            link: None,
            noises: vec![],
            tones: vec![],
            trails: HashMap::new(),
            graph: VecDeque::new(),
            graph_of: None,
            fills: HashMap::new(),
            clipboard: None,
            style: Body::default(),
            cam: Camera::default(),
            fit: false,
            prev: Document::default(),
            undo: vec![],
            redo: vec![],
            last_key: None,
            rev: 0,
            next_rev: 1,
            saved: 0,
            path: None,
            settings: Settings::default(),
            stored: Settings::default(),
            #[cfg(not(target_arch = "wasm32"))]
            settings_file: None,
            recovery: None,
            dialog: Dialog::None,
            sheet: false,
            code: false,
            commands: false,
            narrow: false,
            toast: None,
            now: 0.0,
            quit: false,
            pick: None,
            graphics: String::new(),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = data {
            let file = dir.join("settings.json");
            app.settings = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            app.stored = app.settings.clone();
            app.settings_file = Some(file);
            let dir = dir.join("recovery");
            let left = Recovery::orphans(&dir);
            if !left.is_empty() {
                app.dialog = Dialog::Recover(left);
            }
            app.recovery = Recovery::new(&dir);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = data;
        app
    }

    pub fn title(&self) -> String {
        format!("{}{} - HexaSim", if self.dirty() { "● " } else { "" }, self.name())
    }
    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string())
    }
    pub fn dirty(&self) -> bool {
        self.rev != self.saved
    }
    pub fn animated(&self) -> bool {
        self.settings.motion.unwrap_or(!super::motion::reduced())
    }
    pub fn say(&mut self, t: impl Into<String>) {
        self.toast = Some((super::theme::keys(&t.into()), self.now + TOAST_TIME));
    }
    pub fn error(&mut self, t: impl Into<String>) {
        self.dialog = Dialog::Message(t.into());
    }
    pub fn store_settings(&mut self) {
        if self.settings == self.stored {
            return;
        }
        self.stored = self.settings.clone();
        #[cfg(target_arch = "wasm32")]
        web::save_settings(&serde_json::to_string(&self.settings).unwrap_or_default());
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = &self.settings_file {
            let _ = io::write_atomic(f, &serde_json::to_vec_pretty(&self.settings).unwrap_or_default());
        }
    }

    // Changes ------------------------------------------------------------------

    /// Notices what a person has changed since the last call. `key` names the field or the movement
    /// that is in progress. What the simulation moves is not a change.
    pub fn commit(&mut self, key: Option<u64>) {
        if self.doc == self.prev {
            return;
        }
        let old = std::mem::replace(&mut self.prev, self.doc.clone());
        if key.is_none() || key != self.last_key {
            self.undo.push(State { doc: old, rev: self.rev, start: self.start.clone() });
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.last_key = key;
        self.redo.clear();
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.sim = None;
        self.forget();
    }
    /// Lets go of what is no longer there.
    fn forget(&mut self) {
        let d = &self.doc;
        self.chosen.retain(|c| d.get(*c).is_some());
        self.link = self.link.filter(|l| d.link(*l).is_some());
        self.trails.retain(|l, _| d.link(*l).is_some());
        self.fills.retain(|b, _| d.get(*b).is_some());
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, back: bool) {
        self.commit(None);
        let now = State { doc: self.doc.clone(), rev: self.rev, start: self.start.clone() };
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(s) = from.pop() else { return };
        to.push(now);
        self.prev = s.doc.clone();
        (self.doc, self.rev, self.start, self.last_key) = (s.doc, s.rev, s.start, None);
        (self.playing, self.act, self.sim) = (false, None, None);
        if self.start.is_none() {
            self.script = None;
            self.words.clear();
        }
        self.trails.clear();
        self.forget();
    }

    // Time ---------------------------------------------------------------------

    pub fn play(&mut self, on: bool) {
        self.commit(None);
        if on && self.start.is_some() && self.script.is_none() && !self.doc.code.trim().is_empty() {
            // After a mistake, or after Undo went back into an old run.
            self.reset();
        }
        if on && self.start.is_none() {
            self.start = Some((self.doc.clone(), self.rev));
            self.time = 0.0;
            self.fault = None;
            self.said.clear();
            self.words.clear();
            if !self.doc.code.trim().is_empty() {
                let code = self.doc.code.clone();
                match Script::start(&code, &mut self.doc, &self.input, web_time().to_bits()) {
                    Ok(s) => {
                        self.script = Some(s);
                        self.heard();
                        self.prev.clone_from(&self.doc);
                        (self.sim, self.act) = (None, None);
                    }
                    Err(f) => {
                        self.reset();
                        self.wrong(f);
                        return;
                    }
                }
            }
        }
        (self.playing, self.behind, self.act) = (on, 0.0, None);
    }
    /// Takes over what the script says.
    fn heard(&mut self) {
        let Some(s) = &self.script else { return };
        self.said.extend(s.said());
        while self.said.len() > 200 {
            self.said.pop_front();
        }
        self.words = s.text();
        // Off, or more than can be heard.
        let t = s.tones();
        if self.settings.sound && self.tones.len() < 64 {
            self.tones.extend(t);
        }
    }
    fn wrong(&mut self, f: Fault) {
        (self.fault, self.playing, self.script, self.sim) = (Some(f), false, None, None);
        (self.code, self.commands) = (true, false);
    }
    /// Whether the code of the running scene asks for this key.
    pub fn wants(&self, key: &str) -> bool {
        self.playing && self.script.is_some() && self.doc.code.contains(&format!("\"{key}\""))
    }
    pub fn started(&self) -> bool {
        self.start.is_some()
    }
    /// Whether something was changed by hand after Play.
    fn edited(&self) -> bool {
        self.start.as_ref().is_some_and(|s| s.1 != self.rev)
    }
    /// Back to the scene before Play.
    pub fn reset(&mut self) {
        self.commit(None);
        let edited = self.edited();
        let Some((d, _)) = self.start.clone() else { return };
        self.doc = d;
        if !edited {
            self.prev = self.doc.clone();
        }
        // Changes made on the way can be brought back with Undo.
        self.commit(None);
        (self.start, self.playing, self.act, self.sim, self.script, self.time) = (None, false, None, None, None, 0.0);
        self.words.clear();
        self.trails.clear();
        self.graph.clear();
        self.forget();
    }
    /// Runs for as long as one picture of the screen lasts.
    pub fn advance(&mut self, seconds: f32) {
        if !self.playing {
            return;
        }
        // A slow computer shows slow motion instead of a jump.
        self.behind += seconds.min(0.05) * self.speed;
        let clock = web_time();
        let any = self.behind >= STEP;
        while self.behind >= STEP && self.playing {
            self.behind -= STEP;
            self.step();
            if web_time() - clock > 0.04 {
                self.behind = 0.0;
            }
        }
        crate::sound::say(&mut self.noises, &mut self.tones);
        // A short click lasts until the script has seen it.
        if any && !self.down {
            self.input.press = false;
        }
    }
    /// One step of the simulation.
    pub fn step(&mut self) {
        let sim = self.sim.get_or_insert_with(|| Sim::new(&self.doc));
        sim.listen = self.settings.sound;
        let whole = sim.step(&mut self.doc, &self.input);
        self.noises.append(&mut sim.noises);
        if !whole {
            self.sim = None;
            self.forget();
        }
        self.time += STEP;
        if let Some(s) = &mut self.script {
            let near = match &self.sim {
                Some(sim) if s.feels() => sim.touching(&self.doc),
                _ => vec![],
            };
            match s.step(&mut self.doc, &self.input, near) {
                Ok(Change { built: true, .. }) => {
                    self.sim = None;
                    self.forget();
                }
                Ok(c) => {
                    if let Some(sim) = &mut self.sim {
                        c.moved.iter().for_each(|i| sim.put(&self.doc, *i));
                    }
                }
                Err(f) => self.wrong(f),
            }
            self.heard();
        }
        self.prev.clone_from(&self.doc);
        for l in self.doc.links.iter().filter(|l| l.kind == Kind::Pen) {
            let p = self.doc.ends(l)[0];
            let t = self.trails.entry(l.id).or_default();
            if t.back().is_none_or(|q| q.distance(p) > 0.04) {
                t.push_back(p);
                if t.len() > TRAIL {
                    t.pop_front();
                }
            }
        }
        let one = if let [one] = self.chosen[..] { Some(one) } else { None };
        if one != self.graph_of {
            self.graph_of = one;
            self.graph.clear();
        }
        if let Some(b) = one.and_then(|i| self.doc.get(i))
            && (self.time / STEP).round() as u64 % 2 == 0
        {
            self.graph.push_back([b.vel.length(), b.pos.y]);
            if self.graph.len() > GRAPH {
                self.graph.pop_front();
            }
        }
    }

    // Commands -----------------------------------------------------------------

    pub fn add(&mut self, form: Form, at: Vec2) {
        let id = self.doc.add(Body { form, pos: at, ..self.style.clone() });
        self.chosen = vec![id];
        self.link = None;
        // The next one looks different.
        let i = COLORS.iter().position(|c| *c == self.style.color).unwrap_or(0);
        self.style.color = COLORS[(i + 1) % 8];
    }
    pub fn connect(&mut self, kind: Kind, p: Vec2, q: Vec2) {
        match self.doc.connect(kind, p, q) {
            Some(id) => {
                self.link = Some(id);
                self.chosen.clear();
            }
            None => self.say("There is nothing to connect here. Start on a body."),
        }
    }
    /// The force on a connection now, in newtons.
    pub fn load(&self, id: u64) -> Option<f32> {
        self.sim.as_ref()?.load(&self.doc, id)
    }
    pub fn some(&self) -> bool {
        !self.chosen.is_empty() || self.link.is_some()
    }
    pub fn delete(&mut self) {
        let mut ids = self.chosen.clone();
        ids.extend(self.link);
        self.doc.remove(&ids);
        self.forget();
    }
    pub fn duplicate(&mut self) {
        let ids = self.things();
        if !ids.is_empty() {
            self.chosen = self.doc.copy(&ids, Vec2::new(0.5, 0.5));
        }
    }
    /// The chosen bodies without the ground, which is endless.
    fn things(&self) -> Vec<u64> {
        self.chosen.iter().copied().filter(|i| self.doc.get(*i).is_some_and(|b| !b.ground())).collect()
    }
    pub fn copy(&mut self) {
        let ids = self.things();
        if !ids.is_empty() {
            self.clipboard = Some((self.doc.clone(), ids));
        }
    }
    pub fn paste(&mut self, at: Option<Vec2>) {
        let Some((from, ids)) = &self.clipboard else { return };
        let all: Vec<&Body> = from.bodies.iter().filter(|b| ids.contains(&b.id)).collect();
        let mid = all.iter().map(|b| b.pos).sum::<Vec2>() / all.len() as f32;
        let by = at.map_or(Vec2::new(0.5, 0.5), |a| a - mid);
        // Copied inside the old scene, then brought over with new numbers.
        let mut d = Document { next: self.doc.next.max(from.next), ..from.clone() };
        let new = d.copy(ids, by);
        self.doc.bodies.extend(d.bodies.into_iter().filter(|b| new.contains(&b.id)));
        self.doc.links.extend(d.links.into_iter().filter(|l| new.contains(&l.a)));
        self.doc.next = d.next;
        self.chosen = new;
        self.link = None;
    }
    pub fn choose_all(&mut self) {
        self.chosen = self.doc.bodies.iter().filter(|b| !b.ground()).map(|b| b.id).collect();
        self.link = None;
    }
    /// Draws the chosen bodies in front of the others, or behind them.
    pub fn order(&mut self, front: bool) {
        let c = &self.chosen;
        self.doc.bodies.sort_by_key(|b| c.contains(&b.id) == front);
    }
    /// What moves together with the chosen bodies.
    pub fn group(&self) -> Vec<u64> {
        self.doc.group(&self.things())
    }

    // Files --------------------------------------------------------------------

    /// Asks first if there is unsaved work.
    pub fn guard(&mut self, next: Next) {
        self.commit(None);
        if self.dirty() {
            self.dialog = Dialog::Unsaved(next);
        } else {
            self.go(next);
        }
    }
    pub fn go(&mut self, next: Next) {
        self.dialog = Dialog::None;
        match next {
            Next::New => self.set(Document::default(), None),
            Next::Scene(i) => {
                let (name, make) = crate::scenes::ALL[i];
                self.set(make(), None);
                // On a phone it would cover the scene.
                self.code = !self.doc.code.is_empty() && !self.narrow;
                self.commands = false;
                self.say(match name {
                    "Car on hills" => "Press Space, then drive with the left and right arrow keys".into(),
                    "Rocket" => "Press Space, then fly with the up arrow key".to_string(),
                    "Catch the balls" => "Press Space, then catch with the left and right arrow keys".into(),
                    "Knock it down" => "Press Space, then click to throw a ball".into(),
                    _ => format!("{name}: press Space to start"),
                });
            }
            Next::Open(Some(p)) => self.open(&p),
            Next::Open(None) => self.ask_open(),
            Next::Quit => self.quit = true,
        }
    }
    pub fn set(&mut self, d: Document, path: Option<PathBuf>) {
        self.fit = d.bodies.iter().any(|b| !b.ground());
        self.prev = d.clone();
        (self.doc, self.path) = (d, path);
        (self.undo, self.redo, self.last_key) = (vec![], vec![], None);
        self.rev = self.next_rev;
        self.next_rev += 1;
        self.saved = self.rev;
        (self.start, self.sim, self.script, self.playing, self.act, self.time) = (None, None, None, false, None, 0.0);
        self.fault = None;
        self.said.clear();
        self.words.clear();
        (self.chosen, self.link, self.tool) = (vec![], None, Tool::Move);
        self.trails.clear();
        self.graph.clear();
        self.fills.clear();
        self.cam = Camera::default();
        if let Some(r) = &self.recovery {
            r.clear();
        }
    }
    fn read(p: &Path) -> Result<Vec<u8>, String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = p;
            Ok(web::take_file())
        }
        #[cfg(not(target_arch = "wasm32"))]
        std::fs::read(p).map_err(|e| e.to_string())
    }
    pub fn open(&mut self, p: &Path) {
        match Self::read(p).and_then(|b| io::decode(&b)) {
            Ok(d) => self.set(d, Some(p.into())),
            Err(e) => self.error(format!("Cannot open {}.\n{e}", p.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    /// A file that was dropped or picked.
    pub fn arrive(&mut self, p: &Path, ask: bool) {
        if ask { self.guard(Next::Open(Some(p.into()))) } else { self.open(p) }
    }
    pub fn ask_open(&mut self) {
        #[cfg(target_arch = "wasm32")]
        {
            self.pick = Some(".hexasim");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = rfd::FileDialog::new().add_filter("HexaSim scenes", &[io::EXT]).pick_file() {
            self.open(&p);
        }
    }
    /// The scene before Play, unless it was changed since.
    fn to_save(&self) -> &Document {
        match &self.start {
            Some((d, _)) if !self.edited() => d,
            _ => &self.doc,
        }
    }
    /// Returns whether the file was written.
    pub fn save(&mut self, elsewhere: bool) -> bool {
        self.commit(None);
        let p = match &self.path {
            Some(p) if !elsewhere => p.clone(),
            _ => {
                let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("Untitled".into(), |n| n.to_string_lossy().to_string());
                match ask_save(&name) {
                    Some(p) => p,
                    None => return false,
                }
            }
        };
        self.save_to(&p)
    }
    pub fn save_to(&mut self, p: &Path) -> bool {
        let write = |b: Vec<u8>| {
            #[cfg(target_arch = "wasm32")]
            {
                web::save_file(p, &b);
                Ok(())
            }
            #[cfg(not(target_arch = "wasm32"))]
            io::write_atomic(p, &b)
        };
        match io::encode(self.to_save()).and_then(write) {
            Ok(()) => {
                self.saved = self.rev;
                self.path = Some(p.into());
                if let Some(r) = &self.recovery {
                    r.clear();
                }
                self.say(format!("Saved {}", self.name()));
                true
            }
            Err(e) => {
                self.error(e);
                false
            }
        }
    }
    pub fn autosave(&mut self) {
        let (rev, now) = (self.rev, self.now);
        if !self.dirty() || !self.recovery.as_ref().is_some_and(|r| r.rev != rev && now - r.at > 30.0) {
            return;
        }
        let Ok(b) = io::encode(self.to_save()) else { return };
        if let Some(r) = &mut self.recovery
            && r.store(&b)
        {
            (r.rev, r.at) = (rev, now);
        }
    }
    pub fn recover(&mut self, file: &Path) {
        match Recovery::read(file).and_then(|b| io::decode(&b)) {
            Ok(d) => {
                self.set(d, None);
                // It is not saved anywhere the user knows.
                self.saved = 0;
                Recovery::discard(file);
            }
            Err(e) => self.error(format!("This work cannot be recovered: {e}")),
        }
    }
}

/// Seconds, also in the browser, where the usual clock does not exist.
fn web_time() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() / 1000.0;
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

fn ask_save(name: &str) -> Option<PathBuf> {
    let name = format!("{name}.{}", io::EXT);
    #[cfg(target_arch = "wasm32")]
    return Some(name.into());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let p = rfd::FileDialog::new().add_filter("HexaSim scenes", &[io::EXT]).set_file_name(name).save_file()?;
        Some(if io::extension(&p) == io::EXT {
            p
        } else {
            let mut n = p.into_os_string();
            n.push(format!(".{}", io::EXT));
            n.into()
        })
    }
}
