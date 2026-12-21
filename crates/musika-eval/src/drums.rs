//! Berechnete Schlagzeugklänge und der Knoten `play`.
//! Eine Stimme je Ereignis, fester Vorrat, keine Speicheranforderung in `process`.
//! Rauschen kommt aus einem festen Startwert je Stimme (Offline-Render deterministisch).
use crate::consts::number_input;
use crate::plan::{AudioNode, BlockCtx};
use crate::query::{query_bounded, Event};
use musika_core::{CallNode, Expr, Id, InputId, Project, Sound, SoundKind, Value};
use std::any::Any;
use std::f64::consts::PI;
use std::sync::Arc;

const VOICES: usize = 32;
const EVENT_CAP: usize = 256;
const BASE_GAIN: f32 = 0.5;

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    None,
    Band,
    High,
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    /// Abtastwerte bis zum Beginn (Versatz im Block).
    delay: u32,
    /// Abtastwerte seit Beginn.
    n: u32,
    /// Ende (Abtastwerte), danach verstummt die Stimme.
    len: u32,
    kind: SoundKind,
    amp: f32,
    tune: f64,
    decay: f64,
    phase: f64,
    rng: u32,
    filter: Filter,
    a1: f32,
    a2: f32,
    a3: f32,
    ic1: f32,
    ic2: f32,
    fresh: bool,
}

const IDLE: Voice = Voice {
    active: false,
    delay: 0,
    n: 0,
    len: 0,
    kind: SoundKind::Kick,
    amp: 0.0,
    tune: 1.0,
    decay: 1.0,
    phase: 0.0,
    rng: 1,
    filter: Filter::None,
    a1: 0.0,
    a2: 0.0,
    a3: 0.0,
    ic1: 0.0,
    ic2: 0.0,
    fresh: false,
};

/// Zeitkonstante des Ausklangs (Sekunden) je Klang bei `decay = 1`.
fn tau(kind: SoundKind) -> f64 {
    match kind {
        SoundKind::Kick => 0.22,
        SoundKind::Tom => 0.28,
        SoundKind::Snare => 0.12,
        SoundKind::Hat => 0.025,
        SoundKind::HatOpen => 0.2,
        SoundKind::Clap => 0.1,
        SoundKind::Rim => 0.01,
    }
}

impl Voice {
    fn start(sound: &Sound, strength: f32, delay: u32, seed: u32, sr: f64) -> Voice {
        let tune = 2f64.powf(sound.tune_semitones as f64 / 12.0);
        let decay = sound.decay.clamp(0.1, 4.0) as f64;
        let amp = BASE_GAIN * strength * 10f32.powf(sound.level_db / 20.0);
        // Filter: (Art, Mittenfrequenz, Güte-Kehrwert k)
        let (filter, fc, k) = match sound.kind {
            SoundKind::Snare => (Filter::Band, 1800.0 * tune, 1.2),
            SoundKind::Hat | SoundKind::HatOpen => (Filter::High, 7000.0 * tune, 1.0),
            SoundKind::Clap => (Filter::Band, 1300.0 * tune, 1.0),
            _ => (Filter::None, 1000.0, 1.0),
        };
        let g = (PI * fc.clamp(20.0, sr * 0.45) / sr).tan();
        let a1 = (1.0 / (1.0 + g * (g + k))) as f32;
        let a2 = g as f32 * a1;
        let a3 = g as f32 * a2;
        // Länge: bis der Ausklang unter -60 dB liegt (7 Zeitkonstanten); Clap hat noch den Vorlauf.
        let len = ((7.0 * tau(sound.kind) * decay + 0.03) * sr) as u32;
        Voice {
            active: true,
            delay,
            n: 0,
            len,
            kind: sound.kind,
            amp,
            tune,
            decay,
            phase: 0.0,
            rng: seed.wrapping_mul(2654435761).max(1),
            filter,
            a1,
            a2,
            a3,
            ic1: 0.0,
            ic2: 0.0,
            fresh: true,
        }
    }

    fn noise(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn filtered(&mut self, x: f32) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match self.filter {
            Filter::Band => v1,
            // Hochpass: x - k*bp - lp, mit k aus a1 abgeleitet ist unhandlich; für k = 1 gilt hp = x - v1 - v2.
            Filter::High => x - v1 - v2,
            Filter::None => x,
        }
    }

    /// Nächster Abtastwert.
    fn next(&mut self, sr: f64) -> f32 {
        let t = self.n as f64 / sr;
        self.n += 1;
        let d = self.decay;
        let s = match self.kind {
            SoundKind::Kick | SoundKind::Tom => {
                let (base, sweep, tf, ta) =
                    if self.kind == SoundKind::Kick { (50.0, 100.0, 0.04, 0.22) } else { (110.0, 90.0, 0.07, 0.28) };
                let f = (base + sweep * (-t / tf).exp()) * self.tune;
                self.phase += f / sr;
                let mut x = (self.phase * 2.0 * PI).sin() * (-t / (ta * d)).exp();
                if self.kind == SoundKind::Kick && t < 0.002 {
                    x += 0.4 * self.noise() as f64 * (1.0 - t / 0.002);
                }
                x as f32
            }
            SoundKind::Snare => {
                let n = self.noise();
                let body = self.filtered(n) * (-t / (0.12 * d)).exp() as f32 * 2.0;
                self.phase += 180.0 * self.tune / sr;
                let tone = (self.phase * 2.0 * PI).sin() * (-t / (0.06 * d)).exp();
                body + 0.6 * tone as f32
            }
            SoundKind::Hat | SoundKind::HatOpen => {
                let tt = if self.kind == SoundKind::Hat { 0.025 } else { 0.2 };
                let n = self.noise();
                self.filtered(n) * (-t / (tt * d)).exp() as f32
            }
            SoundKind::Clap => {
                // Drei kurze Stöße, dann der Ausklang.
                let mut env = 0.0f64;
                for k in 0..3 {
                    let t0 = 0.01 * k as f64;
                    if t >= t0 {
                        env = env.max((-(t - t0) / 0.004).exp());
                    }
                }
                if t >= 0.03 {
                    env = env.max((-(t - 0.03) / (0.1 * d)).exp() * 0.8);
                }
                let n = self.noise();
                self.filtered(n) * env as f32 * 2.0
            }
            SoundKind::Rim => {
                self.phase += 1700.0 * self.tune / sr;
                let tone = (self.phase * 2.0 * PI).sin() * (-t / (0.008 * d)).exp();
                let n = self.noise() as f64 * (-t / 0.002).exp() * 0.3;
                (tone + n) as f32
            }
        };
        s * self.amp
    }
}

pub struct PlayNode {
    id: Id<CallNode>,
    project: Arc<Project>,
    events: Arc<Expr>,
    level: f32,
    current: Option<f32>,
    voices: Vec<Voice>,
    ev_buf: Vec<Event>,
    sample_rate: f64,
    started: u32,
}

impl PlayNode {
    pub fn new(id: Id<CallNode>, project: Arc<Project>, events: Arc<Expr>, call: &Expr) -> Self {
        let level = 10f64.powf(number_input(&project, call, InputId::Level) / 20.0) as f32;
        PlayNode {
            id,
            project,
            events,
            level,
            current: None,
            voices: vec![IDLE; VOICES],
            ev_buf: Vec::with_capacity(EVENT_CAP),
            sample_rate: 48000.0,
            started: 0,
        }
    }
}

impl AudioNode for PlayNode {
    fn node_id(&self) -> Id<CallNode> {
        self.id
    }

    fn prepare(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
    }

    fn process(&mut self, ctx: &BlockCtx, out: &mut [[f32; 2]]) {
        out.fill([0.0; 2]);
        let sr = self.sample_rate;
        let spb = 240.0 * sr / ctx.tempo_bpm;

        self.ev_buf.clear();
        query_bounded(&self.project, &self.events, ctx.span, &mut self.ev_buf);
        for ev in &self.ev_buf {
            let Value::Sound(sound) = ev.value else { continue };
            let onset = ((*(ev.span.start - ctx.span.start).numer() as f64)
                / *(ev.span.start - ctx.span.start).denom() as f64)
                * spb;
            let delay = (onset.ceil().max(0.0) as u32).min(out.len() as u32);
            // Freie Stimme, sonst die älteste nicht frisch gestartete stehlen.
            let slot = self.voices.iter().position(|v| !v.active).or_else(|| {
                self.voices.iter().enumerate().filter(|(_, v)| !v.fresh).max_by_key(|(_, v)| v.n).map(|(i, _)| i)
            });
            let Some(slot) = slot else { continue };
            self.started = self.started.wrapping_add(1);
            self.voices[slot] = Voice::start(&sound, ev.strength, delay, self.started, sr);
        }

        let from = self.current.unwrap_or(self.level);
        let n_out = out.len().max(1) as f32;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            for (i, o) in out.iter_mut().enumerate().skip(v.delay as usize) {
                if v.n >= v.len {
                    v.active = false;
                    break;
                }
                let g = from + (self.level - from) * (i + 1) as f32 / n_out;
                let s = v.next(sr) * g;
                o[0] += s;
                o[1] += s;
            }
            v.delay = 0;
        }
        for v in self.voices.iter_mut() {
            v.fresh = false;
        }
        self.current = Some(self.level);
    }

    fn adopt(&mut self, old: &mut dyn AudioNode) {
        if let Some(o) = old.as_any_mut().downcast_mut::<PlayNode>() {
            std::mem::swap(&mut self.voices, &mut o.voices);
            self.current = o.current;
            self.started = o.started;
        }
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| *v = IDLE);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
