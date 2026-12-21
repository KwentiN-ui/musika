//! Tonausgabe: Echtzeit-Seite (`Rt`), Steuerung (`Control`) und cpal-Anbindung (`Engine`).
//!
//! Der Audio-Callback ruft nur `Rt::render`: keine Sperren, keine Systemaufrufe, keine
//! Speicheranforderung (Pläne kommen fertig vorbereitet über einen `rtrb`-Ring und
//! gehen auf einem zweiten Ring zum Freigeben zurück).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use musika_eval::{Plan, Prepared, Tempo, Unprepared, MAX_BLOCK};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub enum Msg {
    SwapPlan(Box<Plan<Prepared>>),
    Play,
    Stop,
    /// Position in Abtastwerten.
    Seek(u64),
    /// Schleifenbereich in Takten (`None` = keine Schleife).
    Loop(Option<(musika_core::Time, musika_core::Time)>),
}

/// Echtzeit-Seite. Läuft im Audio-Callback (oder in Tests gegen einen Attrappen-Callback).
pub struct Rt {
    plan: Option<Box<Plan<Prepared>>>,
    playing: bool,
    pos: u64,
    loop_bars: Option<(musika_core::Time, musika_core::Time)>,
    rx: Consumer<Msg>,
    ret: Producer<Box<Plan<Prepared>>>,
    position: Arc<AtomicU64>,
    tempo_centi: Arc<AtomicU64>,
    scratch: Vec<[f32; 2]>,
}

/// Steuerseite (GUI-Thread).
pub struct Control {
    tx: Producer<Msg>,
    ret: Consumer<Box<Plan<Prepared>>>,
    position: Arc<AtomicU64>,
    /// Tempo des tatsächlich spielenden Plans (vom Audio-Thread veröffentlicht).
    tempo_centi: Arc<AtomicU64>,
    sample_rate: u32,
}

pub fn create(sample_rate: u32) -> (Control, Rt) {
    let (tx, rx) = RingBuffer::new(64);
    let (ret_tx, ret_rx) = RingBuffer::new(64);
    let position = Arc::new(AtomicU64::new(0));
    let tempo_centi = Arc::new(AtomicU64::new(12000));
    (
        Control { tx, ret: ret_rx, position: position.clone(), tempo_centi: tempo_centi.clone(), sample_rate },
        Rt {
            plan: None,
            playing: false,
            pos: 0,
            loop_bars: None,
            rx,
            ret: ret_tx,
            position,
            tempo_centi,
            scratch: vec![[0.0; 2]; MAX_BLOCK],
        },
    )
}

impl Control {
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Bereitet den Plan vor (hier, nicht im Audio-Thread) und schickt ihn.
    pub fn send_plan(&mut self, plan: Plan<Unprepared>) {
        let plan = Box::new(plan.prepare(self.sample_rate));
        self.send(Msg::SwapPlan(plan));
    }

    pub fn play(&mut self) {
        self.send(Msg::Play)
    }
    pub fn stop(&mut self) {
        self.send(Msg::Stop)
    }
    pub fn seek(&mut self, samples: u64) {
        self.send(Msg::Seek(samples))
    }
    /// Wiedergabe läuft zwischen `start` und `end` (Takte) in Schleife.
    pub fn set_loop(&mut self, range: Option<(musika_core::Time, musika_core::Time)>) {
        self.send(Msg::Loop(range))
    }

    fn send(&mut self, m: Msg) {
        // Ring voll heißt: der Audio-Thread steht; Nachricht verwerfen statt blockieren.
        let _ = self.tx.push(m);
        self.collect();
    }

    /// Gibt zurückgeschickte Pläne frei (im GUI-Thread).
    pub fn collect(&mut self) {
        while self.ret.pop().is_ok() {}
    }

    pub fn position_samples(&self) -> u64 {
        self.position.load(Ordering::Relaxed)
    }

    /// Abspielposition in Takten.
    pub fn position_bars(&self) -> musika_core::Time {
        self.tempo().bars_at(self.position_samples(), self.sample_rate)
    }

    fn tempo(&self) -> Tempo {
        Tempo::from_bpm(self.tempo_centi.load(Ordering::Relaxed) as f64 / 100.0)
    }

    /// Abtastposition für einen Zeitpunkt in Takten (nach dem aktuellen Tempo).
    pub fn samples_at(&self, bars: musika_core::Time) -> u64 {
        let spb = self.tempo().samples_per_bar(self.sample_rate as f64);
        (*bars.numer() as f64 / *bars.denom() as f64 * spb).round().max(0.0) as u64
    }
}

impl Rt {
    fn handle(&mut self, m: Msg) {
        match m {
            Msg::SwapPlan(mut new) => {
                if let Some(mut old) = self.plan.take() {
                    // Taktposition halten, wenn sich das Tempo ändert.
                    if old.tempo() != new.tempo() {
                        let sr = new.sample_rate() as f64;
                        let ratio = new.tempo().samples_per_bar(sr) / old.tempo().samples_per_bar(sr);
                        self.pos = (self.pos as f64 * ratio).round() as u64;
                    }
                    new.adopt(&mut old);
                    // Voll: `old` wird hier freigegeben (selten; Ring fasst 64).
                    let _ = self.ret.push(old);
                }
                self.plan = Some(new);
            }
            Msg::Play => self.playing = true,
            Msg::Stop => {
                self.playing = false;
                if let Some(p) = &mut self.plan {
                    p.reset();
                }
            }
            Msg::Loop(l) => self.loop_bars = l,
            Msg::Seek(s) => {
                self.pos = s;
                if let Some(p) = &mut self.plan {
                    p.reset();
                }
            }
        }
    }

    /// Füllt `out` (verschachtelt, `channels` Kanäle). Genau das tut der Audio-Callback.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        while let Ok(m) = self.rx.pop() {
            self.handle(m);
        }
        out.fill(0.0);
        if channels == 0 {
            return;
        }
        if let (true, Some(plan)) = (self.playing, self.plan.as_mut()) {
            let sr = plan.sample_rate();
            let tempo = plan.tempo();
            // Schleife in Abtastwerten; Position vor dem Bereich läuft normal bis zum Ende, ab dem Ende geht es zum Anfang.
            let range =
                self.loop_bars.map(|(a, b)| (tempo.samples_at(a, sr), tempo.samples_at(b, sr))).filter(|(a, b)| b > a);
            let total = out.len() / channels;
            let mut done = 0;
            while done < total {
                // Position hinter dem Ende (z. B. Bereich wurde verkürzt): zurück zum Anfang.
                if let Some((start, end)) = range {
                    if self.pos >= end {
                        self.pos = start;
                    }
                }
                let mut n = (total - done).min(MAX_BLOCK);
                if let Some((_, end)) = range {
                    n = n.min((end - self.pos) as usize);
                }
                let buf = &mut self.scratch[..n];
                plan.process(self.pos, buf);
                self.pos += n as u64;
                if let Some((start, end)) = range {
                    if self.pos >= end {
                        self.pos = start;
                    }
                }
                let dst = &mut out[done * channels..(done + n) * channels];
                for (frame, s) in dst.chunks_mut(channels).zip(buf.iter()) {
                    if channels == 1 {
                        frame[0] = 0.5 * (s[0] + s[1]);
                    } else {
                        frame[0] = s[0];
                        frame[1] = s[1];
                    }
                }
                done += n;
            }
        }
        self.position.store(self.pos, Ordering::Relaxed);
        if let Some(p) = &self.plan {
            self.tempo_centi.store(p.tempo().centi_bpm() as u64, Ordering::Relaxed);
        }
    }
}

/// Ausgabegerät mit laufendem Strom.
pub struct Engine {
    pub control: Control,
    _stream: cpal::Stream,
}

impl Engine {
    pub fn start() -> Result<Engine, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("Kein Ausgabegerät gefunden")?;
        let default = device.default_output_config().map_err(|e| e.to_string())?;
        let rate = default.sample_rate();
        // Bevorzugt F32 bei der Standardrate, sonst das Standardformat (I16/U16 werden gewandelt).
        let f32_cfg = device.supported_output_configs().ok().and_then(|mut it| {
            it.find(|c| {
                c.sample_format() == cpal::SampleFormat::F32
                    && c.min_sample_rate() <= rate
                    && rate <= c.max_sample_rate()
            })
        });
        let (config, format) = match f32_cfg {
            Some(c) => (c.with_sample_rate(rate).config(), cpal::SampleFormat::F32),
            None => (default.config(), default.sample_format()),
        };
        let channels = config.channels as usize;
        let (control, mut rt) = create(config.sample_rate);
        let err = |e| eprintln!("Audio: {e}");
        let stream = match format {
            cpal::SampleFormat::F32 => {
                device.build_output_stream(config, move |d: &mut [f32], _| rt.render(d, channels), err, None)
            }
            cpal::SampleFormat::I16 => {
                let mut tmp = vec![0.0f32; MAX_BLOCK * channels * 4];
                device.build_output_stream(
                    config,
                    move |d: &mut [i16], _| {
                        for chunk in d.chunks_mut(tmp.len()) {
                            let t = &mut tmp[..chunk.len()];
                            rt.render(t, channels);
                            for (o, x) in chunk.iter_mut().zip(t.iter()) {
                                *o = (x.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            }
                        }
                    },
                    err,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut tmp = vec![0.0f32; MAX_BLOCK * channels * 4];
                device.build_output_stream(
                    config,
                    move |d: &mut [u16], _| {
                        for chunk in d.chunks_mut(tmp.len()) {
                            let t = &mut tmp[..chunk.len()];
                            rt.render(t, channels);
                            for (o, x) in chunk.iter_mut().zip(t.iter()) {
                                *o = ((x.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16;
                            }
                        }
                    },
                    err,
                    None,
                )
            }
            other => return Err(format!("Nicht unterstütztes Sampleformat: {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Engine { control, _stream: stream })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musika_core::*;
    use std::sync::Arc;

    fn plan(p: &Project) -> Plan<Unprepared> {
        musika_eval::compile(&check(&Arc::new(p.clone())))
    }

    /// Ein Projekt mit einer langen Note je Takt (2 s bei 120 BPM).
    fn held_note() -> Project {
        apply_many(Project::startup())
    }

    fn apply_many(mut p: Project) -> Project {
        fn collect(e: &Expr, tiles: &mut Vec<Id<Tile>>, entry: &mut Option<Id<Entry>>) {
            match e {
                Expr::Source { source: Source::Tiles(t), .. } => {
                    if let TileKind::Seq(k) = &t.root.kind {
                        tiles.extend(k.iter().map(|x| x.id));
                    }
                }
                Expr::Source { source: Source::Arrangement(a), .. } => {
                    *entry = Some(a.entries[0].id);
                    a.entries.iter().for_each(|x| collect(&x.content, tiles, entry));
                }
                Expr::Call { inputs, .. } => inputs.iter().for_each(|(_, x)| collect(x, tiles, entry)),
                _ => {}
            }
        }
        let (mut tiles, mut entry) = (vec![], None);
        collect(&p.binding(p.tracks[0]).unwrap().expr, &mut tiles, &mut entry);
        for t in &tiles[1..] {
            p = apply(&p, &Command::DeleteTile { tile: *t }).unwrap();
        }
        p
    }

    fn run(blocks: usize, swap_at: Option<(usize, Plan<Unprepared>)>, first: Plan<Unprepared>) -> Vec<f32> {
        let (mut ctl, mut rt) = create(48000);
        ctl.send_plan(first);
        ctl.play();
        let mut swap = swap_at;
        let mut out = vec![];
        let mut buf = vec![0.0f32; 256 * 2];
        for b in 0..blocks {
            if swap.as_ref().is_some_and(|(at, _)| *at == b) {
                ctl.send_plan(swap.take().unwrap().1);
            }
            rt.render(&mut buf, 2);
            out.extend(buf.iter().step_by(2));
        }
        out
    }

    #[test]
    fn plan_swap_keeps_held_note_continuous() {
        let p = held_note();
        // Referenz ohne Tausch: 60 Blöcke (~0.32 s) einer gehaltenen Note
        let reference = run(60, None, plan(&p));
        assert!(reference[5000..6000].iter().any(|x| x.abs() > 0.01), "Note klingt");
        // Tausch mit identischem Projekt mitten in der Note: Zustand wird übernommen
        let swapped = run(60, Some((30, plan(&p))), plan(&p));
        let maxdiff = reference.iter().zip(&swapped).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(maxdiff < 1e-6, "identischer Tausch ist unhörbar: {maxdiff}");
    }

    #[test]
    fn plan_swap_with_changed_level_has_no_click() {
        let p = held_note();
        let mut q = p.clone();
        // Pegel von -6 dB auf -12 dB
        fn level_src(e: &Expr) -> Option<Id<SourceNode>> {
            match e {
                Expr::Call { func: FuncId::Gain, inputs, .. } => {
                    inputs.iter().find(|(n, _)| *n == InputId::Level).and_then(|(_, x)| match &**x {
                        Expr::Source { id, .. } => Some(*id),
                        _ => None,
                    })
                }
                _ => None,
            }
        }
        let src = level_src(&p.binding(p.tracks[0]).unwrap().expr).unwrap();
        q = apply(&q, &Command::SetNumber { source: src, value: -12.0 }).unwrap();
        let out = run(60, Some((30, plan(&q))), plan(&p));
        let max_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(max_step < 0.06, "Sprung zwischen Abtastwerten: {max_step}");
        let loud = |a: usize, b: usize| out[a..b].iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(loud(14000, 15000) < 0.75 * loud(1000, 2000), "Pegel sinkt nach dem Tausch");
    }

    #[test]
    fn tempo_change_keeps_bar_position() {
        let p = held_note();
        let src = match &*p.binding(p.tempo).unwrap().expr {
            Expr::Source { id, .. } => *id,
            _ => panic!(),
        };
        let q = apply(&p, &Command::SetNumber { source: src, value: 130.0 }).unwrap();
        let (mut ctl, mut rt) = create(48000);
        ctl.send_plan(plan(&p));
        ctl.play();
        let mut buf = vec![0.0f32; 512];
        for _ in 0..100 {
            rt.render(&mut buf, 2);
        }
        let before = ctl.position_samples();
        let bars_before = ctl.position_bars();
        ctl.send_plan(plan(&q));
        rt.render(&mut buf, 2);
        let after = ctl.position_samples();
        let bars_after = ctl.position_bars();
        let f = |t: musika_core::Time| *t.numer() as f64 / *t.denom() as f64;
        // Ein Block (256 Abtastwerte) ist vergangen; Takte laufen nur um diesen Block weiter.
        let block_bars = 256.0 / Tempo::from_bpm(130.0).samples_per_bar(48000.0);
        assert!(
            (f(bars_after) - f(bars_before) - block_bars).abs() < 2.0 / Tempo::from_bpm(130.0).samples_per_bar(48000.0),
            "{bars_before} -> {bars_after} ({before} -> {after})"
        );
        assert_eq!(ctl.position_samples(), after);
    }

    #[test]
    fn loop_wraps_at_range_end_and_runs_through_before_it() {
        use musika_core::time::t;
        let p = held_note();
        let (mut ctl, mut rt) = create(48000);
        ctl.send_plan(plan(&p));
        ctl.set_loop(Some((t(1, 1), t(2, 1)))); // 96000..192000 bei 120 BPM
        ctl.play();
        let mut buf = vec![0.0f32; 2 * 4800];
        let mut seen_before_start = false;
        for _ in 0..60 {
            rt.render(&mut buf, 2);
            let pos = ctl.position_samples();
            assert!(pos < 192_000, "nie auf oder hinter dem Ende: {pos}");
            if pos < 96_000 {
                seen_before_start = true; // läuft vor dem Bereich normal weiter
            }
        }
        assert!(seen_before_start);
        let pos = ctl.position_samples();
        assert!((96_000..192_000).contains(&pos), "in der Schleife: {pos}");
    }

    #[test]
    fn stopped_is_silent_and_position_advances() {
        let p = held_note();
        let (mut ctl, mut rt) = create(48000);
        ctl.send_plan(plan(&p));
        let mut buf = vec![1.0f32; 512];
        rt.render(&mut buf, 2);
        assert!(buf.iter().all(|x| *x == 0.0));
        ctl.play();
        rt.render(&mut buf, 2);
        assert_eq!(ctl.position_samples(), 256);
        ctl.stop();
        rt.render(&mut buf, 2);
        assert!(buf.iter().all(|x| *x == 0.0));
        assert_eq!(ctl.position_samples(), 256);
    }
}
