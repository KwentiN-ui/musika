//! Ausführungsplan: Baum aus `AudioNode`, blockweise ausgewertet.
use crate::consts::{const_number, number_input};
use crate::synth::SynthNode;
use musika_core::{check, CallNode, CheckedProject, Expr, FuncId, Id, InputId, Project, Span, Time, MAIN_INPUT};
use num_rational::Ratio;
use std::any::Any;
use std::marker::PhantomData;
use std::sync::Arc;

/// Größte Blocklänge, die ein Plan in einem Aufruf verarbeitet.
pub const MAX_BLOCK: usize = 4096;
const OFFLINE_BLOCK: usize = 512;

pub struct BlockCtx {
    /// Position des Blocks in Abtastwerten ab Songbeginn.
    pub sample_pos: u64,
    pub sample_rate: f64,
    pub tempo_bpm: f64,
    /// Exakte Zeitspanne des Blocks in Takten.
    pub span: Span,
}

pub trait AudioNode: Send {
    fn node_id(&self) -> Id<CallNode>;
    /// Einmalig vor dem ersten `process`: Puffer anlegen.
    fn prepare(&mut self, sample_rate: f64);
    /// Überschreibt `out`.
    fn process(&mut self, ctx: &BlockCtx, out: &mut [[f32; 2]]);
    /// Zustand vom Vorgänger gleicher ID übernehmen.
    fn adopt(&mut self, old: &mut dyn AudioNode);
    /// Alle Töne sofort beenden (Stopp, Sprung).
    fn reset(&mut self);
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

pub struct Unprepared;
pub struct Prepared;

/// Tempo als exakter Bruch (hundertstel BPM), damit Takt ↔ Abtastwert exakt rechnet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    centi_bpm: i64,
}

impl Tempo {
    pub fn from_bpm(bpm: f64) -> Tempo {
        Tempo { centi_bpm: (bpm.clamp(20.0, 400.0) * 100.0).round() as i64 }
    }
    pub fn centi_bpm(self) -> i64 {
        self.centi_bpm
    }
    pub fn bpm(self) -> f64 {
        self.centi_bpm as f64 / 100.0
    }
    /// Takte seit Songbeginn nach `samples` Abtastwerten (4/4: ein Takt = 4 Schläge).
    pub fn bars_at(self, samples: u64, sample_rate: u32) -> Time {
        Ratio::new(samples as i64 * self.centi_bpm, 24_000 * sample_rate as i64)
    }
    /// Abtastposition eines Zeitpunkts in Takten (gerundet, exakte Bruchrechnung).
    pub fn samples_at(self, bars: Time, sample_rate: u32) -> u64 {
        let r = bars * Ratio::new(24_000 * sample_rate as i64, self.centi_bpm);
        r.round().to_integer().max(0) as u64
    }
    pub fn samples_per_bar(self, sample_rate: f64) -> f64 {
        240.0 * sample_rate / self.bpm()
    }
}

pub struct Plan<S> {
    tracks: Vec<Box<dyn AudioNode>>,
    tempo: Tempo,
    sample_rate: u32,
    scratch: Vec<[f32; 2]>,
    _state: PhantomData<S>,
}

/// Baut aus einem fehlerfreien Projekt den Plan. Fehlerhafte Spuren schweigen.
pub fn compile(cp: &CheckedProject) -> Plan<Unprepared> {
    let p = cp.project();
    let tempo = p
        .binding(p.tempo)
        .and_then(|b| const_number(p, &b.expr))
        .map(Tempo::from_bpm)
        .unwrap_or(Tempo::from_bpm(120.0));
    let tracks =
        cp.playable_tracks().iter().filter_map(|id| p.binding(*id)).filter_map(|b| node_for(p, &b.expr, 0)).collect();
    Plan { tracks, tempo, sample_rate: 0, scratch: vec![], _state: PhantomData }
}

fn node_for(p: &Arc<Project>, e: &Expr, depth: u32) -> Option<Box<dyn AudioNode>> {
    if depth > 32 {
        return None;
    }
    match e {
        Expr::Ref { target, .. } => node_for(p, &p.binding(*target)?.expr, depth + 1),
        Expr::Call { id, func: FuncId::Gain, .. } => {
            let inner = node_for(p, e.input(MAIN_INPUT)?, depth + 1)?;
            let db = number_input(p, e, InputId::Level);
            Some(Box::new(GainNode { id: *id, inner, target: db_to_lin(db), current: None }))
        }
        Expr::Call { id, func: FuncId::Play, .. } => {
            Some(Box::new(crate::drums::PlayNode::new(*id, p.clone(), e.input(MAIN_INPUT)?.clone(), e)))
        }
        Expr::Call { id, func: FuncId::Synth, .. } => Some(Box::new(SynthNode::new(
            *id,
            p.clone(),
            e.input(MAIN_INPUT)?.clone(),
            crate::synth::params_from(p, e),
        ))),
        _ => None,
    }
}

/// Weicher Begrenzer: linear bis 0,6, darüber sanft gegen ±1.
fn soft_clip(x: f32) -> f32 {
    const T: f32 = 0.6;
    let a = x.abs();
    if a <= T {
        x
    } else {
        x.signum() * (T + (1.0 - T) * ((a - T) / (1.0 - T)).tanh())
    }
}

fn db_to_lin(db: f64) -> f32 {
    10f64.powf(db / 20.0) as f32
}

impl Plan<Unprepared> {
    /// Legt alle Puffer an; erst danach darf verarbeitet werden.
    pub fn prepare(mut self, sample_rate: u32) -> Plan<Prepared> {
        for t in &mut self.tracks {
            t.prepare(sample_rate as f64);
        }
        Plan {
            tracks: self.tracks,
            tempo: self.tempo,
            sample_rate,
            scratch: vec![[0.0; 2]; MAX_BLOCK],
            _state: PhantomData,
        }
    }
}

impl Plan<Prepared> {
    pub fn tempo(&self) -> Tempo {
        self.tempo
    }
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Summiert alle Spuren in `out` (überschreibt). Keine Speicheranforderung.
    pub fn process(&mut self, sample_pos: u64, out: &mut [[f32; 2]]) {
        let mut pos = sample_pos;
        for chunk in out.chunks_mut(MAX_BLOCK) {
            chunk.fill([0.0; 2]);
            let ctx = BlockCtx {
                sample_pos: pos,
                sample_rate: self.sample_rate as f64,
                tempo_bpm: self.tempo.bpm(),
                span: Span::new(
                    self.tempo.bars_at(pos, self.sample_rate),
                    self.tempo.bars_at(pos + chunk.len() as u64, self.sample_rate),
                ),
            };
            for t in &mut self.tracks {
                let buf = &mut self.scratch[..chunk.len()];
                t.process(&ctx, buf);
                for (o, s) in chunk.iter_mut().zip(buf.iter()) {
                    o[0] += s[0];
                    o[1] += s[1];
                }
            }
            for o in chunk.iter_mut() {
                o[0] = soft_clip(o[0]);
                o[1] = soft_clip(o[1]);
            }
            pos += chunk.len() as u64;
        }
    }

    /// Zustand (laufende Töne, Pegel) vom Vorgängerplan übernehmen, Knoten mit gleicher ID.
    pub fn adopt(&mut self, old: &mut Plan<Prepared>) {
        for t in &mut self.tracks {
            if let Some(o) = old.tracks.iter_mut().find(|o| o.node_id() == t.node_id()) {
                t.adopt(o.as_mut());
            }
        }
    }

    pub fn reset(&mut self) {
        for t in &mut self.tracks {
            t.reset();
        }
    }
}

/// Rendert `span` (in Takten) offline mit demselben Plan wie die Wiedergabe.
pub fn render_offline(project: &Arc<Project>, span: Span, sample_rate: u32) -> Vec<[f32; 2]> {
    let cp = check(project);
    let mut plan = compile(&cp).prepare(sample_rate);
    let spb = plan.tempo().samples_per_bar(sample_rate as f64);
    let start = (span.start.numer().to_owned() as f64 / *span.start.denom() as f64 * spb).round() as u64;
    let n = ((span.len().numer().to_owned() as f64 / *span.len().denom() as f64) * spb).ceil() as usize;
    let mut out = vec![[0.0f32; 2]; n];
    let mut pos = start;
    for chunk in out.chunks_mut(OFFLINE_BLOCK) {
        plan.process(pos, chunk);
        pos += chunk.len() as u64;
    }
    out
}

struct GainNode {
    id: Id<CallNode>,
    inner: Box<dyn AudioNode>,
    target: f32,
    /// Pegel am Ende des letzten Blocks; `None` vor dem ersten Block.
    current: Option<f32>,
}

impl AudioNode for GainNode {
    fn node_id(&self) -> Id<CallNode> {
        self.id
    }
    fn prepare(&mut self, sr: f64) {
        self.inner.prepare(sr)
    }
    fn process(&mut self, ctx: &BlockCtx, out: &mut [[f32; 2]]) {
        self.inner.process(ctx, out);
        let from = self.current.unwrap_or(self.target);
        let n = out.len().max(1) as f32;
        for (i, s) in out.iter_mut().enumerate() {
            // Lineare Rampe über den Block gegen Knacken bei Pegeländerung.
            let g = from + (self.target - from) * (i + 1) as f32 / n;
            s[0] *= g;
            s[1] *= g;
        }
        self.current = Some(self.target);
    }
    fn adopt(&mut self, old: &mut dyn AudioNode) {
        if let Some(o) = old.as_any_mut().downcast_mut::<GainNode>() {
            self.current = o.current;
            if self.inner.node_id() == o.inner.node_id() {
                self.inner.adopt(o.inner.as_mut());
            }
        }
    }
    fn reset(&mut self) {
        self.inner.reset()
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
