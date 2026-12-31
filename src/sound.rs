//! What the simulation sounds like. All is computed from a few tones, so that nothing has to be stored.

use crate::model::Body;

/// Times are seconds, pitches Hertz. The wave is 0 sine, 1 triangle, 2 square, 3 saw.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tone {
    pub start: f64,
    pub from: f64,
    pub to: f64,
    pub len: f64,
    /// 0 to 1.
    pub loud: f64,
    pub wave: u8,
}

/// Something that can be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub kind: Stuff,
    /// Half of its longer side.
    pub size: f32,
    /// How fast the two came together.
    pub speed: f32,
    /// It went to pieces.
    pub broken: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Metal,
    Glass,
    Stone,
    Wood,
    Rubber,
    Foam,
}
/// Slower ones are not heard, or a pile would never be quiet.
pub const QUIET: f32 = 0.7;
/// What a body is made of, as far as its numbers tell.
pub fn stuff(b: &Body) -> Stuff {
    match b {
        b if b.brittle > 0.0 => Stuff::Glass,
        b if b.density < 150.0 => Stuff::Foam,
        b if b.bounce > 0.6 => Stuff::Rubber,
        b if b.density > 4000.0 => Stuff::Metal,
        b if b.density > 1500.0 => Stuff::Stone,
        _ => Stuff::Wood,
    }
}
impl Noise {
    pub fn new(b: &Body, speed: f32, broken: bool) -> Noise {
        Noise { kind: stuff(b), size: b.half().max_element(), speed, broken }
    }
    pub fn loud(&self) -> f64 {
        if self.broken { 1.0 } else { (self.speed as f64 / 12.0).clamp(0.03, 1.0).powf(0.8) }
    }
    pub fn tones(&self) -> Vec<Tone> {
        // Large things sound lower.
        let deep = (0.5 / self.size.max(0.02) as f64).powf(0.6);
        let loud = self.loud();
        let tone = |hz: f64, end: f64, len: f64, part: f64, wave| {
            let from = (hz * deep).clamp(50.0, 5000.0);
            Tone { start: 0.0, from, to: from * end, len, loud: loud * part, wave }
        };
        if self.broken {
            // Many small pieces that ring one after the other.
            return (0..7).map(|i| Tone { start: i as f64 * 0.028, from: 2100.0 + (i * 1237 % 2600) as f64, to: 2000.0 + (i * 1237 % 2600) as f64, len: 0.12 + 0.03 * (i % 3) as f64, loud: 0.5 - 0.05 * i as f64, wave: 0 }).collect();
        }
        match self.kind {
            Stuff::Metal => vec![tone(620.0, 1.0, 0.55, 0.6, 0), tone(620.0 * 2.76, 1.0, 0.3, 0.3, 0)],
            Stuff::Glass => vec![tone(1500.0, 1.0, 0.22, 0.6, 0)],
            Stuff::Stone => vec![tone(300.0, 0.6, 0.07, 1.0, 1)],
            Stuff::Wood => vec![tone(260.0, 0.75, 0.09, 1.0, 1)],
            Stuff::Rubber => vec![tone(150.0, 1.5, 0.12, 0.9, 0)],
            Stuff::Foam => vec![tone(110.0, 0.7, 0.05, 0.4, 0)],
        }
    }
}
/// Plays the loudest few.
pub fn say(all: &mut Vec<Noise>) {
    all.sort_by(|a, b| b.loud().total_cmp(&a.loud()));
    let tones: Vec<Tone> = all.drain(..).take(5).flat_map(|n| n.tones()).collect();
    if !tones.is_empty() {
        play(&tones);
    }
}

/// Set by tests, which must not make a noise.
pub static SILENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// More tones at once are not started.
#[cfg(not(target_arch = "wasm32"))]
const MOST: usize = 32;
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Voices(Vec<(Tone, f64, f64)>);
#[cfg(not(target_arch = "wasm32"))]
impl Voices {
    fn next(&mut self, dt: f64) -> f32 {
        let mut x = 0f64;
        for (Tone { start, from, to, len, loud, wave }, t, phase) in &mut self.0 {
            let at = *t - *start;
            *t += dt;
            if at < 0.0 || at >= *len {
                continue;
            }
            *phase = (*phase + (*from + (*to - *from) * at / *len) * dt).fract();
            let p = *phase;
            // Loudness falls to nothing, so that no end clicks.
            x += (at / 0.005).min(1.0) * (1.0 - at / *len).powi(2) * *loud * match wave {
                0 => (p * std::f64::consts::TAU).sin() * 0.4,
                1 => (1.0 - 4.0 * (p - 0.5).abs()) * 0.4,
                2 => if p < 0.5 { 0.12 } else { -0.12 },
                _ => (p * 2.0 - 1.0) * 0.2,
            };
        }
        self.0.retain(|(Tone { start, len, .. }, t, _)| *t - start < *len);
        x.tanh() as f32
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod speaker {
    use super::{MOST, Tone, Voices};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::cell::RefCell;
    use std::sync::Mutex;
    static VOICES: Mutex<Voices> = Mutex::new(Voices(vec![]));
    thread_local! {
        static STREAM: RefCell<Option<cpal::Stream>> = const { RefCell::new(None) };
    }
    pub fn play(tones: &[Tone]) {
        if super::SILENT.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        // Without a speaker it goes on in silence.
        if !STREAM.with_borrow_mut(|s| { if s.is_none() { *s = open() } s.is_some() }) {
            return;
        }
        let mut v = VOICES.lock().unwrap_or_else(|e| e.into_inner());
        let room = MOST.saturating_sub(v.0.len());
        v.0.extend(tones.iter().take(room).map(|t| (*t, 0.0, 0.0)));
    }
    fn open() -> Option<cpal::Stream> {
        let dev = cpal::default_host().default_output_device()?;
        let cfg = dev.default_output_config().ok()?;
        if cfg.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let config: cpal::StreamConfig = cfg.into();
        let (channels, dt) = ((config.channels as usize).max(1), 1.0 / config.sample_rate as f64);
        let s = dev.build_output_stream(config, move |o: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut v = VOICES.lock().unwrap_or_else(|e| e.into_inner());
            for f in o.chunks_mut(channels) {
                f.fill(v.next(dt));
            }
        }, |_| {}, None).ok()?;
        s.play().ok()?;
        Some(s)
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use speaker::play;
#[cfg(target_arch = "wasm32")]
pub fn play(tones: &[Tone]) {
    let flat: Vec<f64> = tones.iter().flat_map(|t| [t.start, t.from, t.to, t.len, t.wave as f64, t.loud]).collect();
    crate::ui::web::play_tones(&flat);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MATERIALS;
    #[test]
    fn everything_can_be_heard_and_ends() {
        let mut kinds = vec![];
        for (name, density, _, bounce) in MATERIALS {
            for (size, speed, broken) in [(0.05, 1.0, false), (0.5, 50.0, false), (20.0, 5.0, false), (1.0, 5.0, true)] {
                let mut b = Body { density, bounce, form: crate::model::Form::Circle { r: size }, ..Default::default() };
                b.brittle = if name == "Glass" { 4.0 } else { 0.0 };
                let n = Noise::new(&b, speed, broken);
                kinds.push(n.kind);
                let mut v = Voices(n.tones().into_iter().map(|t| (t, 0.0, 0.0)).collect());
                let (mut loud, mut count) = (0f32, 0);
                while !v.0.is_empty() {
                    let x = v.next(1.0 / 48000.0);
                    loud = loud.max(x.abs());
                    count += 1;
                    assert!(x.is_finite() && count < 48000, "{name}");
                }
                assert!((0.002..0.9).contains(&loud), "{name} {loud}");
            }
        }
        for k in [Stuff::Metal, Stuff::Glass, Stuff::Stone, Stuff::Wood, Stuff::Rubber, Stuff::Foam] {
            assert!(kinds.contains(&k), "{k:?}");
        }
    }
}
