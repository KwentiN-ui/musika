//! Subtraktiver Synth: PolyBLEP-Oszillator, ADSR, zustandsvariabler Tiefpass.
//! Eine Stimme je Ereignis, fester Vorrat, keine Speicheranforderung im `process`.
use crate::consts::number_input;
use crate::plan::{AudioNode, BlockCtx};
use crate::query::{query_bounded, Event};
use musika_core::{CallNode, Expr, Id, InputId, Project, Value, Wave};
use std::any::Any;
use std::f64::consts::PI;
use std::sync::Arc;

const VOICES: usize = 32;
const EVENT_CAP: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthParams {
    pub wave: Wave,
    pub cutoff: f64,
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

pub fn params_from(p: &Project, call: &Expr) -> SynthParams {
    SynthParams {
        wave: Wave::from_index(number_input(p, call, InputId::Wave)),
        cutoff: number_input(p, call, InputId::Cutoff),
        attack: number_input(p, call, InputId::Attack).max(0.0),
        decay: number_input(p, call, InputId::Decay).max(0.0),
        sustain: number_input(p, call, InputId::Sustain).clamp(0.0, 1.0),
        release: number_input(p, call, InputId::Release).max(0.0),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy)]
struct Voice {
    stage: Stage,
    /// Abtastwerte bis zum Beginn (Versatz im Block).
    delay: u32,
    /// Abtastwerte bis zum Loslassen (ab Beginn gezählt).
    gate: i64,
    phase: f64,
    inc: f64,
    level: f32,
    strength: f32,
    ic1: f32,
    ic2: f32,
    rel_step: f32,
    /// In diesem Block gestartet (nicht stehlbar).
    fresh: bool,
}

const IDLE: Voice = Voice {
    stage: Stage::Off,
    delay: 0,
    gate: 0,
    phase: 0.0,
    inc: 0.0,
    level: 0.0,
    strength: 0.0,
    ic1: 0.0,
    ic2: 0.0,
    rel_step: 0.0,
    fresh: false,
};

pub struct SynthNode {
    id: Id<CallNode>,
    project: Arc<Project>,
    events: Arc<Expr>,
    params: SynthParams,
    voices: Vec<Voice>,
    ev_buf: Vec<Event>,
    sample_rate: f64,
    /// Filterfaktor `g` am Ende des letzten Blocks (für weiches Nachführen der Grenzfrequenz).
    g_prev: Option<f64>,
}

impl SynthNode {
    pub fn new(id: Id<CallNode>, project: Arc<Project>, events: Arc<Expr>, params: SynthParams) -> Self {
        SynthNode {
            id,
            project,
            events,
            params,
            voices: vec![IDLE; VOICES],
            ev_buf: Vec::with_capacity(EVENT_CAP),
            sample_rate: 48000.0,
            g_prev: None,
        }
    }
}

fn poly_blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn osc(wave: Wave, phase: f64, inc: f64) -> f64 {
    match wave {
        Wave::Sine => (phase * 2.0 * PI).sin(),
        Wave::Saw => 2.0 * phase - 1.0 - poly_blep(phase, inc),
        Wave::Square => {
            let naive = if phase < 0.5 { 1.0 } else { -1.0 };
            naive + poly_blep(phase, inc) - poly_blep((phase + 0.5).fract(), inc)
        }
        Wave::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
    }
}

impl AudioNode for SynthNode {
    fn node_id(&self) -> Id<CallNode> {
        self.id
    }

    fn prepare(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
    }

    fn process(&mut self, ctx: &BlockCtx, out: &mut [[f32; 2]]) {
        out.fill([0.0; 2]);
        let sr = self.sample_rate;
        let pr = self.params;
        let spb = 240.0 * sr / ctx.tempo_bpm;

        // Neue Ereignisse dieses Blocks -> Stimmen mit Versatz
        self.ev_buf.clear();
        query_bounded(&self.project, &self.events, ctx.span, &mut self.ev_buf);
        for ev in &self.ev_buf {
            let Value::Pitch(pitch) = ev.value else { continue };
            let onset = bars_f64(ev.span.start - ctx.span.start) * spb;
            // Gleich `out.len()` heißt: erster Abtastwert des nächsten Blocks.
            let delay = (onset.ceil().max(0.0) as u32).min(out.len() as u32);
            let gate = (bars_f64(ev.span.end - ev.span.start) * spb).round().max(1.0) as i64;
            let freq = 440.0 * 2f64.powf((pitch - 69.0) / 12.0);
            // Freie Stimme, sonst stehlen: erst ausklingende, dann die leiseste; nie eine frisch gestartete.
            let slot = self.voices.iter().position(|v| v.stage == Stage::Off).or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !v.fresh)
                    .min_by(|a, b| {
                        let key = |v: &Voice| (v.stage != Stage::Release, v.level);
                        let (ka, kb) = (key(a.1), key(b.1));
                        ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
                    })
                    .map(|(i, _)| i)
            });
            let Some(slot) = slot else { continue };
            self.voices[slot] = Voice {
                stage: Stage::Attack,
                delay,
                gate,
                phase: 0.0,
                inc: freq / sr,
                level: 0.0,
                strength: ev.strength,
                ic1: 0.0,
                ic2: 0.0,
                rel_step: 0.0,
                fresh: true,
            };
        }

        // (Stimmen bleiben bis Blockende `fresh`)
        // Filterkoeffizienten (einmal je Block, gelten für alle Stimmen)
        let fc = pr.cutoff.clamp(20.0, sr * 0.45);
        let g1 = (PI * fc / sr).tan();
        let g0 = self.g_prev.unwrap_or(g1);
        self.g_prev = Some(g1);
        let k = std::f64::consts::SQRT_2;
        let n_out = out.len().max(1) as f64;

        let att_inc = if pr.attack > 0.0 { (1.0 / (pr.attack * sr)) as f32 } else { 1.0 };
        let dec_dec = if pr.decay > 0.0 { ((1.0 - pr.sustain) / (pr.decay * sr)) as f32 } else { 1.0 };
        let sus = pr.sustain as f32;

        for v in self.voices.iter_mut().filter(|v| v.stage != Stage::Off) {
            for (idx, o) in out.iter_mut().enumerate().skip(v.delay as usize) {
                // Grenzfrequenz linear über den Block nachführen (kein Zipper).
                let g = g0 + (g1 - g0) * (idx + 1) as f64 / n_out;
                let a1 = (1.0 / (1.0 + g * (g + k))) as f32;
                let a2 = g as f32 * a1;
                let a3 = g as f32 * a2;
                // Hüllkurve
                match v.stage {
                    Stage::Attack => {
                        v.level += att_inc;
                        if v.level >= 1.0 {
                            v.level = 1.0;
                            v.stage = Stage::Decay;
                        }
                    }
                    Stage::Decay => {
                        v.level -= dec_dec;
                        if v.level <= sus {
                            v.level = sus;
                            v.stage = Stage::Sustain;
                        }
                    }
                    Stage::Release => {
                        // Loslassen: linear in `release` Sekunden auf 0
                        v.level -= v.rel_step;
                        if v.level <= 0.0 {
                            v.level = 0.0;
                            v.stage = Stage::Off;
                            break;
                        }
                    }
                    _ => {}
                }
                if v.gate > 0 {
                    v.gate -= 1;
                    if v.gate == 0 && v.stage != Stage::Release {
                        v.stage = Stage::Release;
                        v.rel_step = v.level / (pr.release * sr).max(1.0) as f32;
                    }
                }
                // Oszillator + Filter
                let x = osc(pr.wave, v.phase, v.inc) as f32;
                v.phase += v.inc;
                if v.phase >= 1.0 {
                    v.phase -= 1.0;
                }
                let v3 = x - v.ic2;
                let v1 = a1 * v.ic1 + a2 * v3;
                let v2 = v.ic2 + a2 * v.ic1 + a3 * v3;
                v.ic1 = 2.0 * v1 - v.ic1;
                v.ic2 = 2.0 * v2 - v.ic2;
                let s = v2 * v.level * v.strength * 0.25;
                o[0] += s;
                o[1] += s;
            }
            v.delay = 0;
        }
        for v in self.voices.iter_mut() {
            v.fresh = false;
        }
    }

    fn adopt(&mut self, old: &mut dyn AudioNode) {
        if let Some(o) = old.as_any_mut().downcast_mut::<SynthNode>() {
            std::mem::swap(&mut self.voices, &mut o.voices);
            self.g_prev = o.g_prev;
        }
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| *v = IDLE);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn bars_f64(t: musika_core::Time) -> f64 {
    *t.numer() as f64 / *t.denom() as f64
}
