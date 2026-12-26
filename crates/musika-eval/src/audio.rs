//! Klang: Beschreibung eines Signalgraphen (`Au`) und sein Ablauf je Abtastwert (`Proc`).
//! Jeder Knoten liefert ein Paar (links, rechts); einkanalige Knoten liefern zweimal denselben Wert.
use crate::arith::Op;
use crate::value::SigV;
use musika_core::{Dim, Time};
use std::collections::HashMap;
use std::rc::Rc;

pub const SR: f64 = 44100.0;

/// Zeit in Takten auf 2^-20 gerundet (hält die Brüche klein).
pub fn quant(x: f64) -> Time {
    Time::new((x * 1_048_576.0).round() as i64, 1_048_576)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Sin,
    Tri,
    Saw,
    Rect(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiltKind {
    Lp,
    Hp,
    Bp,
    Notch,
}

/// Vorläufiger Verweis auf einen Wert, der erst nach seinem Gebrauch fertig wird (Rückkopplung).
#[derive(Default)]
pub struct RecCell(pub std::cell::RefCell<Option<Rc<Au>>>);

pub enum Au {
    /// Verweis auf eine Definition im Kreis; nur über `DelayLoop` (oder `integral`) erreichbar
    Rec(Rc<RecCell>),
    /// Verzögerung im Kreis: Ausgang aus dem Zustand, Eingang `x` wird erst am Schrittende geschrieben;
    /// Zeit mindestens ein Abtastwert
    DelayLoop(Rc<Au>, Rc<Au>, f64),
    /// Zeitintegral: Eingang, Anfangswert (einmal bei Beginn gelesen); Ausgang ist der Zustand
    Integral(Rc<Au>, Rc<Au>),
    Const(f64),
    Gate,
    /// Eingang von außen (Wirkung auf einer Spur)
    Input,
    /// zweiter Eingang einer Spur (Sidechain)
    Input2,
    /// Steuersignal in Songzeit
    Ctl(SigV),
    Bin(Op, Rc<Au>, Dim, Rc<Au>, Dim),
    Neg(Rc<Au>),
    Osc(Form, Rc<Au>),
    /// Rauschen mit festem Strom: (Startwert, ob er unabhängig von der Stimme gilt)
    Noise(u64, bool),
    /// Langsamer Zufall von -1 bis 1: (Rate, Startwert, ob er unabhängig von der Stimme gilt)
    Wander(Rc<Au>, u64, bool),
    Abfall(Rc<Au>, Rc<Au>),
    Adsr {
        gate: Rc<Au>,
        a: Rc<Au>,
        d: Rc<Au>,
        s: Rc<Au>,
        r: Rc<Au>,
    },
    /// Glättung; mit `Some(s)` beginnt sie bei `s`, sonst beim ersten Eingangswert
    Smooth(Rc<Au>, Rc<Au>, Option<f64>),
    Filt(FiltKind, Rc<Au>, Rc<Au>, Rc<Au>),
    Pan(Rc<Au>, Rc<Au>),
    Sum(Vec<Rc<Au>>),
    Echo {
        x: Rc<Au>,
        secs: f64,
        /// Rückgabe, fest oder als Verlauf (je Abtastwert gelesen, auf ±0.99 begrenzt)
        fb: Rc<Au>,
    },
    Hall(Rc<Au>, f64),
    /// Verzögerung um `t` Sekunden (darf ein Verlauf sein), höchstens `max` Sekunden
    Delay(Rc<Au>, Rc<Au>, f64),
    Chorus(Box<ChorusArgs>),
    /// Phaser: Eingang, Rate (Hz), Mitte (Hz), Tiefe (Halbtöne, gesamt), Stufen, Rückkopplung, Mix
    Phaser(Box<PhaserArgs>),
    Limit(Rc<Au>),
    /// Hüllkurvenfolger (Betrag, bei Stereo der größere Kanal): Eingang, Anstieg, Abfall in Sekunden
    Level(Rc<Au>, Rc<Au>, Rc<Au>),
    Comp(Box<CompArgs>),
    /// Mitte/Seite: Seite mal `amount`
    Width(Rc<Au>, Rc<Au>),
    /// Glocke oder Kuhschwanz: Art, Eingang, Frequenz, Güte, Gewinn in dB
    Eq(EqKind, Rc<Au>, Rc<Au>, Rc<Au>, Rc<Au>),
    /// Kennlinie je Abtastwert nach Vorverstärkung (dB) und Pegelausgleich (dB)
    Shape(ShapeKind, Rc<Au>, Rc<Au>),
    Crush(Rc<Au>, Rc<Au>),
    Resample(Rc<Au>, Rc<Au>),
}

impl Au {
    /// Eingänge dieses Knotens (ohne die Eingänge hinter einem Verweis im Kreis).
    fn kids(&self) -> Vec<&Rc<Au>> {
        match self {
            Au::Rec(_) | Au::Const(_) | Au::Gate | Au::Input | Au::Input2 | Au::Ctl(_) | Au::Noise(..) => vec![],
            Au::DelayLoop(_, t, _) => vec![t],
            Au::Integral(_, st) => vec![st],
            Au::Bin(_, a, _, b, _) => vec![a, b],
            Au::Neg(a)
            | Au::Wander(a, _, _)
            | Au::Osc(_, a)
            | Au::Hall(a, _)
            | Au::Limit(a)
            | Au::Echo { x: a, .. } => vec![a],
            Au::Abfall(a, b)
            | Au::Smooth(a, b, _)
            | Au::Pan(a, b)
            | Au::Delay(a, b, _)
            | Au::Width(a, b)
            | Au::Shape(_, a, b)
            | Au::Crush(a, b)
            | Au::Resample(a, b) => vec![a, b],
            Au::Adsr { gate, a, d, s, r } => vec![gate, a, d, s, r],
            Au::Filt(_, a, b, c) | Au::Level(a, b, c) => vec![a, b, c],
            Au::Eq(_, a, b, c, d) => vec![a, b, c, d],
            Au::Sum(v) => v.iter().collect(),
            Au::Chorus(c) => vec![&c.x, &c.rate, &c.mix],
            Au::Phaser(c) => vec![&c.x, &c.rate, &c.center, &c.fb, &c.mix],
            Au::Comp(c) => vec![&c.x, &c.side, &c.threshold, &c.ratio, &c.attack, &c.release, &c.knee, &c.makeup],
        }
    }

    /// Hängt irgendwo ein Verweis im Kreis (`Rec`) im Graphen?
    pub fn has_rec(self: &Rc<Au>) -> bool {
        fn go(a: &Rc<Au>, seen: &mut std::collections::HashSet<*const Au>) -> bool {
            if !seen.insert(Rc::as_ptr(a)) {
                return false;
            }
            matches!(**a, Au::Rec(_)) || a.kids().into_iter().any(|k| go(k, seen))
        }
        go(self, &mut std::collections::HashSet::new())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EqKind {
    Peak,
    Low,
    High,
    Allpass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeKind {
    Tanh,
    Hard,
    Fold,
}

/// Eingänge des Phasers
pub struct PhaserArgs {
    pub x: Rc<Au>,
    pub rate: Rc<Au>,
    pub center: Rc<Au>,
    pub fb: Rc<Au>,
    pub mix: Rc<Au>,
    pub depth: f64,
    pub stages: usize,
}

/// Eingänge des Chorus (Zeiten in Sekunden)
pub struct ChorusArgs {
    pub x: Rc<Au>,
    pub rate: Rc<Au>,
    pub mix: Rc<Au>,
    pub depth: f64,
    pub delay: f64,
    pub voices: usize,
}

/// Eingänge des Kompressors (Schwelle, Knie, Nachpegel in dB; Zeiten in Sekunden)
pub struct CompArgs {
    pub x: Rc<Au>,
    pub side: Rc<Au>,
    pub threshold: Rc<Au>,
    pub ratio: Rc<Au>,
    pub attack: Rc<Au>,
    pub release: Rc<Au>,
    pub knee: Rc<Au>,
    pub makeup: Rc<Au>,
}

#[derive(Clone)]
pub struct AuV {
    pub node: Rc<Au>,
    pub dim: Dim,
}

/// Rechenvorschrift für Zahlen mit Dimension (dieselben Regeln wie `arith`, ohne Allokation).
pub fn ar(op: Op, x: f64, dx: Dim, y: f64, dy: Dim) -> f64 {
    match op {
        Op::Add | Op::Sub => {
            let s = if op == Op::Add { 1.0 } else { -1.0 };
            match (dx, dy) {
                (Dim::FREQ, Dim::Interval) => x * 2f64.powf(s * y / 12.0),
                (Dim::Interval, Dim::FREQ) => y * 2f64.powf(x / 12.0),
                _ => x + s * y,
            }
        }
        Op::Mul => x * y,
        Op::Div => {
            if y == 0.0 {
                0.0
            } else {
                x / y
            }
        }
        Op::Eq => (x == y) as u8 as f64,
        Op::Ne => (x != y) as u8 as f64,
        Op::Lt => (x < y) as u8 as f64,
        Op::Gt => (x > y) as u8 as f64,
        Op::Le => (x <= y) as u8 as f64,
        Op::Ge => (x >= y) as u8 as f64,
    }
}

type P2 = [f64; 2];

enum K {
    Const(f64),
    Gate,
    Input,
    Input2,
    Ctl(SigV),
    Bin(Op, usize, Dim, usize, Dim),
    Neg(usize),
    Osc(Form, usize),
    Noise(bool),
    Wander(usize, bool),
    Abfall(usize, usize),
    Adsr { gate: usize, a: usize, d: usize, s: usize, r: usize },
    Smooth(usize, usize, Option<f64>),
    Filt(FiltKind, usize, usize, usize),
    Pan(usize, usize),
    Sum(Vec<usize>),
    Echo { x: usize, fb: usize },
    Hall(usize),
    Delay(usize, usize, f64),
    DelayOut(usize, f64),
    IntOut(usize),
    Phaser { x: usize, rate: usize, center: usize, fb: usize, mix: usize, depth: f64, stages: usize },
    Chorus { x: usize, rate: usize, mix: usize, depth: f64, delay: f64, voices: usize },
    Limit(usize),
    Level(usize, usize, usize),
    Comp { x: usize, side: usize, a: [usize; 6] },
    Width(usize, usize),
    Eq(EqKind, usize, usize, usize, usize),
    Shape(ShapeKind, usize, usize),
    Crush(usize, usize),
    Resample(usize, usize),
}

impl K {
    /// Knoten, deren Wert dieser im selben Schritt braucht (ohne die Schreibkanten der Kreise).
    fn deps(&self) -> Vec<usize> {
        match self {
            K::Const(_) | K::Gate | K::Input | K::Input2 | K::Ctl(_) | K::Noise(..) => vec![],
            K::Bin(_, a, _, b, _)
            | K::Abfall(a, b)
            | K::Smooth(a, b, _)
            | K::Pan(a, b)
            | K::Width(a, b)
            | K::Shape(_, a, b)
            | K::Crush(a, b)
            | K::Resample(a, b)
            | K::Delay(a, b, _) => vec![*a, *b],
            K::Neg(a)
            | K::Osc(_, a)
            | K::Hall(a)
            | K::Limit(a)
            | K::DelayOut(a, _)
            | K::IntOut(a)
            | K::Wander(a, _) => vec![*a],
            K::Adsr { gate, a, d, s, r } => vec![*gate, *a, *d, *s, *r],
            K::Filt(_, a, b, c) | K::Level(a, b, c) => vec![*a, *b, *c],
            K::Eq(_, a, b, c, d) => vec![*a, *b, *c, *d],
            K::Sum(v) => v.clone(),
            K::Echo { x, fb } => vec![*x, *fb],
            K::Phaser { x, rate, center, fb, mix, .. } => vec![*x, *rate, *center, *fb, *mix],
            K::Chorus { x, rate, mix, .. } => vec![*x, *rate, *mix],
            K::Comp { x, side, a } => {
                let mut v = vec![*x, *side];
                v.extend(a.iter());
                v
            }
        }
    }
}

/// Liest der Knoten `k` den Knoten `dep` als Klangeingang (nicht als Frequenz, Zeit, Güte oder Schwelle)?
fn signal_input(k: &K, dep: usize) -> bool {
    match k {
        K::Bin(..) | K::Neg(_) | K::Sum(_) | K::Hall(_) | K::Limit(_) => true,
        K::Pan(x, _)
        | K::Width(x, _)
        | K::Shape(_, x, _)
        | K::Crush(x, _)
        | K::Resample(x, _)
        | K::Smooth(x, _, _)
        | K::Delay(x, _, _)
        | K::Filt(_, x, _, _)
        | K::Level(x, _, _)
        | K::Eq(_, x, _, _, _)
        | K::Echo { x, .. }
        | K::Chorus { x, .. }
        | K::Phaser { x, .. } => *x == dep,
        K::Comp { x, side, .. } => *x == dep || *side == dep,
        _ => false,
    }
}

/// Liest `d` Abtastwerte zurück (linear interpoliert); der neueste Wert liegt bei `pos`.
fn delay_read(buf: &[f64], pos: usize, d: f64) -> P2 {
    let n = buf.len() / 2;
    let d = d.min((n - 2) as f64);
    let i = d.floor() as usize;
    let f = d - i as f64;
    let at = |k: usize, ch: usize| buf[((pos + n - k) % n) * 2 + ch];
    [at(i, 0) * (1.0 - f) + at(i + 1, 0) * f, at(i, 1) * (1.0 - f) + at(i + 1, 1) * f]
}

#[derive(Default)]
struct St {
    phase: f64,
    t: f64,
    active: bool,
    prev_gate: f64,
    stage: u8,
    val: f64,
    rel_from: f64,
    y: P2,
    init: bool,
    z: [[f64; 2]; 2],
    rng: u64,
    bufs: Vec<(Vec<f64>, usize)>,
}

pub struct Proc {
    nodes: Vec<(K, St)>,
    out: usize,
    vals: Vec<P2>,
    start_bars: f64,
    bars_per_s: f64,
    side: Option<Vec<P2>>,
    cur: usize,
    /// Verzögerungen im Kreis, deren Eingang noch nachgetragen wird: (Rc, Knoten)
    pending: Vec<(Rc<Au>, usize, bool)>,
    /// Schreibstellen am Schrittende: (Knoten der Verzögerung, Knoten des Eingangs)
    sinks: Vec<(usize, usize, bool)>,
    /// Überabtastung des Verbunds (Integrale); der Rest des Graphen rechnet mit der Abtastrate
    os: usize,
    /// Abtastrate je Knoten
    node_sr: Vec<f64>,
    /// im Verbund (rechnet in jedem Teilschritt)
    group: Vec<bool>,
    /// hängt vom Verbund ab, gehört aber nicht dazu (rechnet nach dem Herunterteilen)
    down: Vec<bool>,
    acc: Vec<P2>,
    /// Knoten des Verbunds, die Klang nach außen geben (Wächter über 8)
    bound: Vec<usize>,
    /// letzter gültiger Ausgangswert und verbleibende Ausblendung nach einem Abbruch
    last_out: P2,
    fade: usize,
    resolving: Vec<*const Au>,
    dead: bool,
    /// Ein Knoten lieferte keine endliche Zahl
    bad: bool,
}

impl Proc {
    /// Zweiter Eingang (Sidechain-Spur), Index wie beim ersten Eingang.
    pub fn with_side(mut self, side: Vec<P2>) -> Proc {
        self.side = Some(side);
        self
    }

    /// `start_bars`: Beginn der Stimme in Songzeit; `bars_per_s`: Takte je Sekunde.
    /// Enthält der Graph ein Integral, rechnet er überabgetastet (siehe `set_oversampling`).
    pub fn new(root: &Rc<Au>, start_bars: f64, bars_per_s: f64) -> Proc {
        let p = Proc::build(root, start_bars, bars_per_s, 1);
        if p.sinks.iter().any(|(_, _, int)| *int) {
            let os = OVERSAMPLE.with(|o| o.get()).max(1);
            if os > 1 {
                return Proc::build(root, start_bars, bars_per_s, os);
            }
        }
        p
    }

    fn build(root: &Rc<Au>, start_bars: f64, bars_per_s: f64, os: usize) -> Proc {
        let mut p = Proc {
            nodes: vec![],
            out: 0,
            vals: vec![],
            start_bars,
            bars_per_s,
            side: None,
            cur: 0,
            pending: vec![],
            sinks: vec![],
            resolving: vec![],
            dead: false,
            bad: false,
            os,
            node_sr: vec![],
            group: vec![],
            down: vec![],
            acc: vec![],
            bound: vec![],
            last_out: [0.0; 2],
            fade: 0,
        };
        let mut memo = HashMap::new();
        p.out = p.add(root, &mut memo);
        while let Some((x, d, int)) = p.pending.pop() {
            let xi = p.add(&x, &mut memo);
            p.sinks.push((d, xi, int));
        }
        p.sinks.sort_by_key(|(d, _, int)| (*int, *d));
        let salt = start_bars.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for (k, st) in &mut p.nodes {
            // ein ausdrücklicher Startwert gibt in jeder Stimme denselben Strom
            if matches!(k, K::Noise(true) | K::Wander(_, true)) {
                continue;
            }
            st.rng ^= salt;
            if st.rng == 0 {
                st.rng = 1;
            }
        }
        p.vals = vec![[0.0; 2]; p.nodes.len()];
        p.classify();
        p
    }

    /// Verbund bestimmen: Zustandsknoten (Integrale) und alles, was zwischen ihnen und den Schreibstellen liegt;
    /// dazu die Knoten, die nur davon abhängen (`down`). Alles andere rechnet einmal je Abtastwert.
    fn classify(&mut self) {
        let n = self.nodes.len();
        let deps: Vec<Vec<usize>> = self.nodes.iter().map(|(k, _)| k.deps()).collect();
        // Wurzeln des Verbunds: alle Zustandsknoten, auf die eine Schreibstelle zeigt
        let targets: Vec<usize> = self.sinks.iter().map(|s| s.0).collect();
        let is_root: Vec<bool> = (0..n).map(|i| targets.contains(&i)).collect();
        let mut desc = vec![false; n];
        for i in 0..n {
            desc[i] = is_root[i] || deps[i].iter().any(|&d| desc[d]);
        }
        let mut anc = vec![false; n];
        for (_, xi, _) in &self.sinks {
            anc[*xi] = true;
        }
        for i in (0..n).rev() {
            if anc[i] {
                for &d in &deps[i] {
                    anc[d] = true;
                }
            }
        }
        self.group = (0..n).map(|i| is_root[i] || (desc[i] && anc[i])).collect();
        self.down = (0..n).map(|i| desc[i] && !self.group[i]).collect();
        let hi = SR * self.os as f64;
        self.node_sr = self.group.iter().map(|g| if *g { hi } else { SR }).collect();
        self.acc = vec![[0.0; 2]; n];
        // Ausgänge des Verbunds: was ein Knoten außerhalb als Klangeingang liest, und der Ausgang der Stimme.
        // Zählt nur, wo Klang gemeint ist (nicht als Frequenz, Zeit oder Güte eines anderen Knotens).
        let mut bound = vec![false; n];
        for (i, ds) in deps.iter().enumerate() {
            if self.group[i] {
                continue;
            }
            for &d in ds {
                if self.group[d] && signal_input(&self.nodes[i].0, d) {
                    bound[d] = true;
                }
            }
        }
        if self.out < n && self.group[self.out] {
            bound[self.out] = true;
        }
        self.bound = (0..n).filter(|&i| bound[i]).collect();
    }

    fn add(&mut self, a: &Rc<Au>, memo: &mut HashMap<*const Au, usize>) -> usize {
        let key = Rc::as_ptr(a);
        if let Some(i) = memo.get(&key) {
            return *i;
        }
        if let Au::Rec(cell) = &**a {
            // Verweis auflösen; ein Kreis ohne Verzögerung dazwischen bleibt Stille statt endloser Rekursion
            let target = cell.0.borrow().clone();
            let i = match target {
                Some(t) if !self.resolving.contains(&Rc::as_ptr(&t)) => {
                    self.resolving.push(Rc::as_ptr(&t));
                    let i = self.add(&t, memo);
                    self.resolving.pop();
                    i
                }
                _ => {
                    self.nodes.push((K::Const(0.0), St::default()));
                    self.nodes.len() - 1
                }
            };
            memo.insert(key, i);
            return i;
        }
        let mut st = St {
            rng: 0x2545_F491_4F6C_DD1D ^ (self.nodes.len() as u64).wrapping_mul(0x9E37_79B9),
            ..Default::default()
        };
        let k = match &**a {
            Au::Rec(_) => unreachable!("handled above"),
            Au::Integral(x, start) => {
                let si = self.add(start, memo);
                let me = self.nodes.len();
                self.pending.push((x.clone(), me, true));
                K::IntOut(si)
            }
            Au::DelayLoop(x, t, max) => {
                st.bufs.push((vec![0.0; ((max * SR * self.os as f64) as usize + 3) * 2], 0));
                let ti = self.add(t, memo);
                let me = self.nodes.len();
                self.pending.push((x.clone(), me, false));
                K::DelayOut(ti, *max)
            }
            Au::Const(v) => K::Const(*v),
            Au::Gate => K::Gate,
            Au::Input => K::Input,
            Au::Input2 => K::Input2,
            Au::Ctl(s) => K::Ctl(s.clone()),
            Au::Bin(op, x, dx, y, dy) => K::Bin(*op, self.add(x, memo), *dx, self.add(y, memo), *dy),
            Au::Neg(x) => K::Neg(self.add(x, memo)),
            Au::Osc(f, x) => K::Osc(*f, self.add(x, memo)),
            Au::Noise(seed, fixed) => {
                st.rng = seed_stream(*seed);
                K::Noise(*fixed)
            }
            Au::Wander(r, seed, fixed) => {
                st.rng = seed_stream(*seed);
                K::Wander(self.add(r, memo), *fixed)
            }
            Au::Abfall(t, g) => K::Abfall(self.add(t, memo), self.add(g, memo)),
            Au::Adsr { gate, a, d, s, r } => K::Adsr {
                gate: self.add(gate, memo),
                a: self.add(a, memo),
                d: self.add(d, memo),
                s: self.add(s, memo),
                r: self.add(r, memo),
            },
            Au::Smooth(x, t, s0) => K::Smooth(self.add(x, memo), self.add(t, memo), *s0),
            Au::Filt(k, x, c, q) => K::Filt(*k, self.add(x, memo), self.add(c, memo), self.add(q, memo)),
            Au::Pan(x, l) => K::Pan(self.add(x, memo), self.add(l, memo)),
            Au::Sum(v) => K::Sum(v.iter().map(|x| self.add(x, memo)).collect()),
            Au::Echo { x, secs, fb } => {
                let n = ((secs * SR * self.os as f64) as usize).max(1);
                st.bufs.push((vec![0.0; n * 2], 0));
                K::Echo { x: self.add(x, memo), fb: self.add(fb, memo) }
            }
            Au::Hall(x, size) => {
                let size = size.clamp(0.1, 2.0);
                for ms in [29.7, 37.1, 41.1, 43.7] {
                    st.bufs.push((vec![0.0; ((ms * size / 1000.0 * SR * self.os as f64) as usize).max(2) * 2], 0));
                }
                for ms in [5.0, 1.7] {
                    st.bufs.push((vec![0.0; ((ms / 1000.0 * SR * self.os as f64) as usize).max(2) * 2], 0));
                }
                K::Hall(self.add(x, memo))
            }
            Au::Delay(x, t, max) => {
                st.bufs.push((vec![0.0; ((max * SR * self.os as f64) as usize + 3) * 2], 0));
                K::Delay(self.add(x, memo), self.add(t, memo), *max)
            }
            Au::Chorus(c) => {
                st.bufs.push((vec![0.0; (((c.delay + c.depth) * SR * self.os as f64) as usize + 3) * 2], 0));
                K::Chorus {
                    x: self.add(&c.x, memo),
                    rate: self.add(&c.rate, memo),
                    mix: self.add(&c.mix, memo),
                    depth: c.depth,
                    delay: c.delay,
                    voices: c.voices,
                }
            }
            Au::Phaser(c) => {
                st.bufs.push((vec![0.0; c.stages * 2], 0));
                K::Phaser {
                    x: self.add(&c.x, memo),
                    rate: self.add(&c.rate, memo),
                    center: self.add(&c.center, memo),
                    fb: self.add(&c.fb, memo),
                    mix: self.add(&c.mix, memo),
                    depth: c.depth,
                    stages: c.stages,
                }
            }
            Au::Limit(x) => K::Limit(self.add(x, memo)),
            Au::Level(x, a, d) => K::Level(self.add(x, memo), self.add(a, memo), self.add(d, memo)),
            Au::Comp(c) => K::Comp {
                x: self.add(&c.x, memo),
                side: self.add(&c.side, memo),
                a: [
                    self.add(&c.threshold, memo),
                    self.add(&c.ratio, memo),
                    self.add(&c.attack, memo),
                    self.add(&c.release, memo),
                    self.add(&c.knee, memo),
                    self.add(&c.makeup, memo),
                ],
            },
            Au::Width(x, a) => K::Width(self.add(x, memo), self.add(a, memo)),
            Au::Eq(k, x, c, q, g) => {
                K::Eq(*k, self.add(x, memo), self.add(c, memo), self.add(q, memo), self.add(g, memo))
            }
            Au::Shape(k, x, d) => K::Shape(*k, self.add(x, memo), self.add(d, memo)),
            Au::Crush(x, n) => K::Crush(self.add(x, memo), self.add(n, memo)),
            Au::Resample(x, f) => K::Resample(self.add(x, memo), self.add(f, memo)),
        };
        self.nodes.push((k, st));
        let i = self.nodes.len() - 1;
        memo.insert(key, i);
        i
    }

    /// Längste Verzögerung im Graphen in Abtastwerten (Echo, Hall).
    pub fn max_delay_samples(&self) -> usize {
        self.nodes.iter().flat_map(|(_, st)| st.bufs.iter().map(|(b, _)| b.len() / 2 / self.os)).max().unwrap_or(0)
    }

    /// `n` Abtastwerte rechnen; das Tor ist für die ersten `gate_n` Abtastwerte an. `input` speist `Au::Input`.
    pub fn run(&mut self, n: usize, gate_n: usize, input: Option<&[P2]>) -> Vec<P2> {
        self.run_chunk(0, n, gate_n, input)
    }

    /// Abtastwerte `from..from+n` rechnen (der Zustand läuft zwischen den Aufrufen weiter).
    pub fn run_chunk(&mut self, from: usize, n: usize, gate_n: usize, input: Option<&[P2]>) -> Vec<P2> {
        let mut out = Vec::with_capacity(n);
        let os = self.os;
        let looped = !self.sinks.is_empty();
        for s in 0..n {
            if self.dead {
                // Ausblendung ab dem letzten gültigen Wert, danach rechnet die Stimme mit leeren Zuständen weiter
                let g = self.fade as f64 / (0.005 * SR);
                out.push([self.last_out[0] * g, self.last_out[1] * g]);
                self.fade = self.fade.saturating_sub(1);
                if self.fade == 0 {
                    self.dead = false;
                    self.last_out = [0.0; 2];
                    for (k, st) in self.nodes.iter_mut() {
                        if matches!(k, K::IntOut(_)) {
                            st.init = false;
                        }
                    }
                }
                continue;
            }
            let gate = if from + s < gate_n { 1.0 } else { 0.0 };
            let inp = input.and_then(|b| b.get(from + s)).copied().unwrap_or([0.0; 2]);
            self.cur = from + s;
            if os > 1 {
                self.acc.iter_mut().for_each(|a| *a = [0.0; 2]);
            }
            for sub in 0..os {
                let tsec = (from + s) as f64 / SR + sub as f64 / (SR * os as f64);
                for i in 0..self.nodes.len() {
                    if self.down[i] || (sub > 0 && !self.group[i]) {
                        continue;
                    }
                    self.eval_node(i, gate, tsec, inp);
                }
                // Schutz vor dem Knall: was den Verbund verlässt, ist im Betrag höchstens 8 (18 dB über Vollpegel)
                if self.bound.iter().any(|&b| !(self.vals[b][0].abs() <= 8.0 && self.vals[b][1].abs() <= 8.0)) {
                    self.trip(tsec);
                    break;
                }
                if os > 1 {
                    for i in 0..self.nodes.len() {
                        if self.group[i] {
                            self.acc[i][0] += self.vals[i][0];
                            self.acc[i][1] += self.vals[i][1];
                        }
                    }
                }
                if looped && self.finish_step(tsec) {
                    break;
                }
            }
            if self.dead {
                self.fade = (0.005 * SR) as usize;
                let g = self.fade as f64 / (0.005 * SR);
                out.push([self.last_out[0] * g, self.last_out[1] * g]);
                continue;
            }
            // Herunterteilen: Mittel über die Teilschritte, dann der Rest, der vom Verbund abhängt
            if os > 1 {
                for i in 0..self.nodes.len() {
                    if self.group[i] {
                        self.vals[i] = [self.acc[i][0] / os as f64, self.acc[i][1] / os as f64];
                    }
                }
            }
            let tsec = (from + s) as f64 / SR;
            for i in 0..self.nodes.len() {
                if self.down[i] {
                    self.eval_node(i, gate, tsec, inp);
                }
            }
            let o = self.vals[self.out];
            self.last_out = o;
            out.push(o);
        }
        out
    }

    fn eval_node(&mut self, i: usize, gate: f64, tsec: f64, inp: P2) {
        let v = self.step(i, gate, tsec, inp);
        if !(v[0].is_finite() && v[1].is_finite()) && self.group[i] {
            self.bad = true;
        }
        // Eine entgleiste Stimme darf die Mischung nicht zerstören.
        self.vals[i] = [if v[0].is_finite() { v[0] } else { 0.0 }, if v[1].is_finite() { v[1] } else { 0.0 }];
    }

    /// Verbund auf Stille zurücksetzen und einmal melden.
    fn trip(&mut self, tsec: f64) {
        self.dead = true;
        note(
            "runaway",
            format!(
                "feedback loop grew without bound at bar {:.2}; keep the loop gain below 1 or add damping",
                self.start_bars + tsec * self.bars_per_s
            ),
        );
        for (_, st) in self.nodes.iter_mut() {
            for (b, _) in st.bufs.iter_mut() {
                b.fill(0.0);
            }
            st.val = 0.0;
        }
        self.vals.fill([0.0; 2]);
    }

    /// Schrittende: Verzögerungen im Kreis schreiben ihren Eingang, Integrale schreiten fort (erst alle
    /// Verzögerungen, dann die Integrale in der Reihenfolge ihrer Knoten; reine Rechenknoten werden dazwischen
    /// mit den neuen Zuständen neu gerechnet). Unendlich, keine Zahl oder ein Zustand über 1e9 bricht ab.
    fn finish_step(&mut self, tsec: f64) -> bool {
        let h = 1.0 / (SR * self.os as f64);
        let mut stop = self.bad;
        self.bad = false;
        for j in 0..self.sinks.len() {
            let (d, xi, int) = self.sinks[j];
            let v = self.vals[xi];
            if !(v[0].abs() <= 1e9 && v[1].abs() <= 1e9) {
                stop = true;
            }
            if int || stop {
                continue;
            }
            let (buf, pos) = &mut self.nodes[d].1.bufs[0];
            let n = buf.len() / 2;
            buf[*pos * 2] = v[0];
            buf[*pos * 2 + 1] = v[1];
            *pos = (*pos + 1) % n;
        }
        if !stop {
            for j in 0..self.sinks.len() {
                let (d, xi, int) = self.sinks[j];
                if !int {
                    continue;
                }
                let st = &mut self.nodes[d].1;
                st.val += h * self.vals[xi][0];
                if !st.val.is_finite() || st.val.abs() > 1e9 {
                    stop = true;
                    break;
                }
                self.vals[d] = [st.val; 2];
                self.refresh_pure();
            }
        }
        if stop {
            self.trip(tsec);
        }
        stop
    }

    /// Rechenknoten neu rechnen, die von Integral-Zuständen abhängen (Konstanten, `+ - * /`, Vorzeichen).
    fn refresh_pure(&mut self) {
        for i in 0..self.nodes.len() {
            let v = match &self.nodes[i].0 {
                K::Bin(op, a, da, b, db) => Some([
                    ar(*op, self.vals[*a][0], *da, self.vals[*b][0], *db),
                    ar(*op, self.vals[*a][1], *da, self.vals[*b][1], *db),
                ]),
                K::Neg(a) => Some([-self.vals[*a][0], -self.vals[*a][1]]),
                K::IntOut(_) => Some([self.nodes[i].1.val; 2]),
                _ => None,
            };
            if let Some(v) = v {
                self.vals[i] = v;
            }
        }
    }

    #[allow(clippy::needless_range_loop)] // Kanäle werden in mehreren Feldern gleichzeitig indiziert
    fn step(&mut self, i: usize, gate: f64, tsec: f64, input: P2) -> P2 {
        let sr = self.node_sr[i];
        let vals = &self.vals;
        let m = |j: usize| vals[j][0];
        let (k, st) = &mut self.nodes[i];
        match k {
            K::Const(v) => [*v; 2],
            K::Gate => [gate; 2],
            K::Input => input,
            K::Input2 => self.side.as_ref().and_then(|b| b.get(self.cur)).copied().unwrap_or([0.0; 2]),
            K::Ctl(sig) => {
                let t = quant(self.start_bars + tsec * self.bars_per_s);
                let v = sig.at(t).and_then(|v| v.as_f64()).unwrap_or(0.0);
                [v; 2]
            }
            K::Bin(op, a, da, b, db) => {
                [ar(*op, vals[*a][0], *da, vals[*b][0], *db), ar(*op, vals[*a][1], *da, vals[*b][1], *db)]
            }
            K::Neg(a) => [-vals[*a][0], -vals[*a][1]],
            K::Osc(form, f) => {
                let f = m(*f).abs();
                let dt = limit(f, 0.0, sr * 0.5, "osc-freq", "An oscillator frequency", "Hz") / sr;
                let p = st.phase;
                st.phase = (st.phase + dt).fract();
                let y = match form {
                    Form::Sin => (p * std::f64::consts::TAU).sin(),
                    Form::Tri => 4.0 * (p - 0.5).abs() - 1.0,
                    Form::Saw => 2.0 * p - 1.0 - blep(p, dt),
                    Form::Rect(w) => {
                        let w = w.clamp(0.01, 0.99);
                        (if p < w { 1.0 } else { -1.0 }) + blep(p, dt) - blep((p + 1.0 - w).fract(), dt)
                    }
                };
                [y; 2]
            }
            K::Noise(..) => [next_unit(&mut st.rng); 2],
            K::Wander(rate, ..) => {
                if !st.init {
                    st.init = true;
                    st.y = [next_unit(&mut st.rng), next_unit(&mut st.rng)];
                    st.phase = 0.0;
                }
                st.phase += limit(m(*rate).abs(), 0.0, sr * 0.5, "wander-rate", "A wander rate", "Hz") / sr;
                while st.phase >= 1.0 {
                    st.phase -= 1.0;
                    st.y = [st.y[1], next_unit(&mut st.rng)];
                }
                // zwischen zwei Zufallswerten kubisch (Steigung null an den Werten): bleibt in -1 bis 1
                let t = st.phase;
                let w = t * t * (3.0 - 2.0 * t);
                [st.y[0] + (st.y[1] - st.y[0]) * w; 2]
            }
            K::Abfall(time, g) => {
                let gt = m(*g);
                if gt >= 0.5 && st.prev_gate < 0.5 {
                    st.t = 0.0;
                    st.active = true;
                }
                st.prev_gate = gt;
                let y = if st.active { (-4.6 * st.t / m(*time).max(1e-4)).exp() } else { 0.0 };
                st.t += 1.0 / sr;
                [y; 2]
            }
            K::Adsr { gate: g, a, d, s, r } => {
                let gt = m(*g);
                if gt >= 0.5 && st.prev_gate < 0.5 {
                    st.stage = 1;
                } else if gt < 0.5 && st.prev_gate >= 0.5 {
                    st.stage = 4;
                    st.rel_from = st.val;
                }
                st.prev_gate = gt;
                let sus = m(*s);
                match st.stage {
                    1 => {
                        st.val += 1.0 / (m(*a).max(1e-4) * sr);
                        if st.val >= 1.0 {
                            st.val = 1.0;
                            st.stage = 2;
                        }
                    }
                    2 => {
                        st.val -= (1.0 - sus) / (m(*d).max(1e-4) * sr);
                        if st.val <= sus {
                            st.val = sus;
                            st.stage = 3;
                        }
                    }
                    3 => st.val = sus,
                    4 => {
                        st.val -= st.rel_from / (m(*r).max(1e-4) * sr);
                        if st.val <= 0.0 {
                            st.val = 0.0;
                            st.stage = 0;
                        }
                    }
                    _ => {}
                }
                [st.val; 2]
            }
            K::Smooth(x, t, s0) => {
                let c =
                    (-1.0 / (limit(m(*t), 0.0, f64::MAX, "smooth-time", "A smoothing time", "s").max(1e-5) * sr)).exp();
                if !st.init {
                    st.y = s0.map_or(vals[*x], |s| [s; 2]);
                    st.init = true;
                }
                for ch in 0..2 {
                    st.y[ch] = st.y[ch] * c + vals[*x][ch] * (1.0 - c);
                }
                st.y
            }
            K::Filt(kind, x, c, q) => {
                let fc = limit(m(*c), 0.01, sr * 0.45, "filter-freq", "A filter frequency", "Hz");
                let q = limit(m(*q), 0.05, 30.0, "filter-q", "A filter quality", "");
                let w0 = std::f64::consts::TAU * fc / sr;
                let (sn, cs) = w0.sin_cos();
                let al = sn / (2.0 * q);
                let (b0, b1, b2) = match kind {
                    FiltKind::Lp => ((1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0),
                    FiltKind::Hp => ((1.0 + cs) / 2.0, -(1.0 + cs), (1.0 + cs) / 2.0),
                    FiltKind::Bp => (al, 0.0, -al),
                    FiltKind::Notch => (1.0, -2.0 * cs, 1.0),
                };
                let a0 = 1.0 + al;
                let (a1, a2) = (-2.0 * cs / a0, (1.0 - al) / a0);
                let (b0, b1, b2) = (b0 / a0, b1 / a0, b2 / a0);
                let mut out = [0.0; 2];
                for ch in 0..2 {
                    let xin = vals[*x][ch];
                    let y = b0 * xin + st.z[ch][0];
                    st.z[ch][0] = b1 * xin - a1 * y + st.z[ch][1];
                    st.z[ch][1] = b2 * xin - a2 * y;
                    out[ch] = y;
                }
                out
            }
            K::Pan(x, l) => {
                let l = limit(m(*l), -1.0, 1.0, "pan", "A pan position", "");
                let ang = (l + 1.0) * std::f64::consts::FRAC_PI_4;
                let mono = vals[*x][0];
                [mono * ang.cos() * std::f64::consts::SQRT_2, mono * ang.sin() * std::f64::consts::SQRT_2]
            }
            K::Sum(v) => {
                let mut o = [0.0; 2];
                for j in v.iter() {
                    o[0] += vals[*j][0];
                    o[1] += vals[*j][1];
                }
                o
            }
            K::Echo { x, fb } => {
                let (buf, pos) = &mut st.bufs[0];
                let n = buf.len() / 2;
                let mut o = [0.0; 2];
                for ch in 0..2 {
                    let d = buf[*pos * 2 + ch];
                    o[ch] = vals[*x][ch] + d;
                    buf[*pos * 2 + ch] =
                        vals[*x][ch] + d * limit(vals[*fb][0], -0.99, 0.99, "delay-feedback", "A delay feedback", "");
                }
                *pos = (*pos + 1) % n;
                o
            }
            K::IntOut(start) => {
                if !st.init {
                    st.val = vals[*start][0];
                    st.init = true;
                }
                [st.val; 2]
            }
            K::DelayOut(t, max) => {
                // mindestens ein Abtastwert Umlaufzeit
                let want = vals[*t][0] * sr;
                if want < 1.0 && !st.init {
                    st.init = true;
                    note(
                        "short-delay",
                        format!(
                            "delay in a feedback loop cannot be shorter than one step; pitches above {:.0} Hz are flattened",
                            sr
                        ),
                    );
                }
                let d = if vals[*t][0].is_finite() { want.clamp(1.0, *max * sr) } else { 1.0 };
                let (buf, pos) = &st.bufs[0];
                let n = buf.len() / 2;
                delay_read(buf, (*pos + n - 1) % n, d - 1.0)
            }
            K::Delay(x, t, max) => {
                let d = (if vals[*t][0].is_finite() { vals[*t][0].clamp(0.0, *max) } else { 0.0 }) * sr;
                let (buf, pos) = &mut st.bufs[0];
                let n = buf.len() / 2;
                for ch in 0..2 {
                    buf[*pos * 2 + ch] = vals[*x][ch];
                }
                let o = delay_read(buf, *pos, d);
                *pos = (*pos + 1) % n;
                o
            }
            K::Phaser { x, rate, center, fb, mix, depth, stages } => {
                let ph = st.phase;
                st.phase = (st.phase + vals[*rate][0].abs() / sr).fract();
                let lfo = (ph * std::f64::consts::TAU).sin();
                let f = (vals[*center][0] * 2f64.powf(*depth / 12.0 * 0.5 * lfo)).clamp(20.0, sr * 0.45);
                let t = (std::f64::consts::PI * f / sr).tan();
                let a = (t - 1.0) / (t + 1.0);
                let g = limit(vals[*fb][0], -0.95, 0.95, "phaser-feedback", "A phaser feedback", "");
                let mx = vals[*mix][0].clamp(0.0, 1.0);
                let (z, _) = &mut st.bufs[0];
                let mut o = [0.0; 2];
                for ch in 0..2 {
                    let mut y = vals[*x][ch] + g * st.y[ch];
                    for k in 0..*stages {
                        let zk = &mut z[k * 2 + ch];
                        let out = a * y + *zk;
                        *zk = y - a * out;
                        y = out;
                    }
                    st.y[ch] = y;
                    o[ch] = vals[*x][ch] * (1.0 - mx) + y * mx;
                }
                o
            }
            K::Chorus { x, rate, mix, depth, delay, voices } => {
                let (buf, pos) = &mut st.bufs[0];
                let n = buf.len() / 2;
                for ch in 0..2 {
                    buf[*pos * 2 + ch] = vals[*x][ch];
                }
                let ph = st.phase;
                st.phase = (st.phase + vals[*rate][0].abs() / sr).fract();
                let mut wet = [0.0; 2];
                for v in 0..*voices {
                    let lfo = ((ph + v as f64 / *voices as f64) * std::f64::consts::TAU).sin();
                    let d = (*delay + *depth * lfo).max(0.0) * sr;
                    let y = delay_read(buf, *pos, d);
                    let p = if *voices == 1 { 0.0 } else { -1.0 + 2.0 * v as f64 / (*voices - 1) as f64 };
                    let a = (p + 1.0) * std::f64::consts::FRAC_PI_4;
                    // jeder Kanal behält seine Breite; die Stimme wird im Stereobild gewichtet
                    wet[0] += y[0] * a.cos();
                    wet[1] += y[1] * a.sin();
                }
                let g = std::f64::consts::SQRT_2 / (*voices as f64).sqrt().max(1.0);
                let mx = vals[*mix][0].clamp(0.0, 1.0);
                *pos = (*pos + 1) % n;
                let xin = vals[*x];
                [xin[0] * (1.0 - mx) + wet[0] * g * mx, xin[1] * (1.0 - mx) + wet[1] * g * mx]
            }
            K::Hall(x) => {
                let xin = vals[*x];
                let mut wet = [0.0; 2];
                for b in 0..4 {
                    let (buf, pos) = &mut st.bufs[b];
                    let n = buf.len() / 2;
                    for ch in 0..2 {
                        let d = buf[*pos * 2 + ch];
                        buf[*pos * 2 + ch] = xin[ch] + d * 0.84;
                        wet[ch] += d * 0.04;
                    }
                    *pos = (*pos + 1) % n;
                }
                for b in 4..6 {
                    let (buf, pos) = &mut st.bufs[b];
                    let n = buf.len() / 2;
                    for ch in 0..2 {
                        let d = buf[*pos * 2 + ch];
                        let y = -wet[ch] + d;
                        buf[*pos * 2 + ch] = wet[ch] + d * 0.5;
                        wet[ch] = y;
                    }
                    *pos = (*pos + 1) % n;
                }
                [xin[0] * 0.7 + wet[0] * 0.8, xin[1] * 0.7 + wet[1] * 0.8]
            }
            K::Limit(x) => [vals[*x][0].tanh(), vals[*x][1].tanh()],
            K::Level(x, a, d) => {
                let rect = vals[*x][0].abs().max(vals[*x][1].abs());
                let t = if rect > st.val { m(*a) } else { m(*d) };
                let c = (-1.0 / (t.max(1e-5) * sr)).exp();
                st.val = c * st.val + (1.0 - c) * rect;
                [st.val; 2]
            }
            K::Comp { x, side, a } => {
                let (thr, ratio, att, rel, knee, makeup) =
                    (m(a[0]), m(a[1]).max(1.0), m(a[2]), m(a[3]), m(a[4]), m(a[5]));
                let rect = vals[*side][0].abs().max(vals[*side][1].abs());
                let t = if rect > st.val { att } else { rel };
                let c = (-1.0 / (t.max(1e-5) * sr)).exp();
                st.val = c * st.val + (1.0 - c) * rect;
                let lv = 20.0 * st.val.max(1e-9).log10();
                let over = lv - thr;
                let slope = 1.0 / ratio - 1.0;
                // weiches Knie um die Schwelle
                let red = if 2.0 * over < -knee {
                    0.0
                } else if knee > 0.0 && 2.0 * over.abs() <= knee {
                    slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
                } else {
                    slope * over
                };
                let g = 10f64.powf((red + makeup) / 20.0);
                [vals[*x][0] * g, vals[*x][1] * g]
            }
            K::Width(x, a) => {
                let (l, r) = (vals[*x][0], vals[*x][1]);
                let (mid, side) = ((l + r) / 2.0, (l - r) / 2.0 * m(*a));
                [mid + side, mid - side]
            }
            K::Eq(kind, x, c, q, g) => {
                let fc = limit(m(*c), 0.01, sr * 0.45, "filter-freq", "A filter frequency", "Hz");
                let q = limit(m(*q), 0.05, 30.0, "filter-q", "A filter quality", "");
                let a_lin = 10f64.powf(m(*g) / 40.0);
                let w0 = std::f64::consts::TAU * fc / sr;
                let (sn, cs) = w0.sin_cos();
                let al = sn / (2.0 * q);
                let beta = 2.0 * a_lin.sqrt() * al;
                let ((b0, b1, b2), (a0, a1, a2)) = match kind {
                    EqKind::Allpass => ((1.0 - al, -2.0 * cs, 1.0 + al), (1.0 + al, -2.0 * cs, 1.0 - al)),
                    EqKind::Peak => (
                        (1.0 + al * a_lin, -2.0 * cs, 1.0 - al * a_lin),
                        (1.0 + al / a_lin, -2.0 * cs, 1.0 - al / a_lin),
                    ),
                    EqKind::Low => (
                        (
                            a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cs + beta),
                            2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cs),
                            a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cs - beta),
                        ),
                        (
                            (a_lin + 1.0) + (a_lin - 1.0) * cs + beta,
                            -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cs),
                            (a_lin + 1.0) + (a_lin - 1.0) * cs - beta,
                        ),
                    ),
                    EqKind::High => (
                        (
                            a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cs + beta),
                            -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cs),
                            a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cs - beta),
                        ),
                        (
                            (a_lin + 1.0) - (a_lin - 1.0) * cs + beta,
                            2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cs),
                            (a_lin + 1.0) - (a_lin - 1.0) * cs - beta,
                        ),
                    ),
                };
                let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0);
                let mut out = [0.0; 2];
                for ch in 0..2 {
                    let xin = vals[*x][ch];
                    let y = b0 * xin + st.z[ch][0];
                    st.z[ch][0] = b1 * xin - a1 * y + st.z[ch][1];
                    st.z[ch][1] = b2 * xin - a2 * y;
                    out[ch] = y;
                }
                out
            }
            K::Shape(kind, x, d) => {
                let g = 10f64.powf(m(*d) / 20.0);
                let f = |v: f64| match kind {
                    ShapeKind::Tanh => (v * g).tanh(),
                    ShapeKind::Hard => (v * g).clamp(-1.0, 1.0) * 10f64.powf(-m(*d) / 40.0),
                    ShapeKind::Fold => {
                        let u = (v * g + 1.0).rem_euclid(4.0);
                        if u < 2.0 {
                            u - 1.0
                        } else {
                            3.0 - u
                        }
                    }
                };
                [f(vals[*x][0]), f(vals[*x][1])]
            }
            K::Crush(x, n) => {
                // Stufen symmetrisch um 0 (0 liegt immer auf einer Stufe): k Stufen je Seite
                let k = ((m(*n).max(2.0) - 1.0) / 2.0).max(0.5);
                let f = |v: f64| (v.clamp(-1.0, 1.0) * k).round() / k;
                [f(vals[*x][0]), f(vals[*x][1])]
            }
            K::Resample(x, f) => {
                st.phase += m(*f).max(1.0) / sr;
                if st.phase >= 1.0 || !st.init {
                    st.phase = st.phase.fract();
                    st.y = vals[*x];
                    st.init = true;
                }
                st.y
            }
        }
    }
}

fn blep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// Spur: Klang über die ganze Zeit, abgetastet beim Rendern.
pub enum Track {
    Play {
        events: crate::pat::Pat,
        voice: Option<crate::value::Value>,
        interp: Rc<crate::Interp>,
    },
    Gain(Rc<Track>, crate::value::Value),
    Sum(Vec<Rc<Track>>),
    /// Wirkung: Graph mit `Au::Input`, gespeist von der Spur
    Fx(Rc<Track>, Rc<Au>),
    /// Wirkung mit zweiter Spur als Nebeneingang (`Au::Input2`)
    Fx2(Rc<Track>, Rc<Track>, Rc<Au>),
}

pub type Buf = Vec<P2>;

pub fn add_into(dst: &mut Buf, src: &Buf, at: usize) {
    for (i, s) in src.iter().enumerate() {
        if let Some(d) = dst.get_mut(at + i) {
            d[0] += s[0];
            d[1] += s[1];
        }
    }
}

impl Track {
    /// `secs` Sekunden ab dem Takt `from` (Songzeit; 0 = Song-Beginn); `bar_s`: Sekunden je Takt.
    /// `limit`: nur Ereignisse, die vor diesem Zeitpunkt (Sekunden) beginnen, werden gespielt;
    /// ihr Ausklang läuft bis `secs` weiter (für Schleifen).
    pub fn render(&self, secs: f64, limit: f64, bar_s: f64, from: f64) -> Result<Buf, String> {
        let n = (secs * SR) as usize;
        match self {
            Track::Play { events, voice, interp } => interp.render_play(events, voice.as_ref(), n, limit, bar_s, from),
            Track::Gain(t, g) => {
                let mut b = t.render(secs, limit, bar_s, from)?;
                // feste Verstärkung einmal rechnen, Signale je Abtastwert lesen
                let fixed = match g {
                    crate::value::Value::Sig(_) => None,
                    v => Some(crate::interp::to_gain(v)?),
                };
                for (i, s) in b.iter_mut().enumerate() {
                    let k = match fixed {
                        Some(k) => k,
                        None => {
                            let tb = quant(from + i as f64 / SR / bar_s);
                            crate::interp::sample(g, tb).and_then(|v| crate::interp::to_gain(&v).ok()).unwrap_or(0.0)
                        }
                    };
                    s[0] *= k;
                    s[1] *= k;
                }
                Ok(b)
            }
            Track::Sum(v) => {
                let mut acc = vec![[0.0; 2]; n];
                for t in v {
                    add_into(&mut acc, &t.render(secs, limit, bar_s, from)?, 0);
                }
                Ok(acc)
            }
            Track::Fx2(t, side, g) => {
                let b = t.render(secs, limit, bar_s, from)?;
                let sb = side.render(secs, limit, bar_s, from)?;
                let mut p = Proc::new(g, from, 1.0 / bar_s).with_side(sb);
                Ok(p.run(b.len(), b.len(), Some(&b)))
            }
            Track::Fx(t, g) => {
                let b = t.render(secs, limit, bar_s, from)?;
                let mut p = Proc::new(g, from, 1.0 / bar_s);
                Ok(p.run(b.len(), b.len(), Some(&b)))
            }
        }
    }
}

thread_local! {
    static OVERSAMPLE: std::cell::Cell<usize> = const { std::cell::Cell::new(4) };
}

/// Überabtastung für Graphen mit Integral im Kreis: live 4, Export 16 (gilt je Thread).
pub fn set_oversampling(n: usize) {
    OVERSAMPLE.with(|o| o.set(n.max(1)));
}

/// Anfangszustand eines Zufallsstroms aus einem Startwert (nie null).
fn seed_stream(seed: u64) -> u64 {
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) | 1
}

/// Nächster Zufallswert von -1 bis 1 (xorshift).
fn next_unit(rng: &mut u64) -> f64 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

/// Schlüssel der Grenzmeldungen; je Schlüssel ein Bit in `REPORTED`, damit nur die erste Überschreitung
/// Zeit kostet (kein Formatieren und kein Sperren je Abtastwert).
const LIMIT_KEYS: [&str; 16] = [
    "filter-freq",
    "filter-q",
    "pan",
    "delay-feedback",
    "phaser-feedback",
    "osc-freq",
    "smooth-time",
    "wander-rate",
    "echo-gap",
    "echo-feedback",
    "delay-time",
    "chorus-time",
    "grid-amount",
    "",
    "",
    "",
];
static REPORTED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Wert auf `lo..=hi` begrenzen und es einmal melden (keine stillen Grenzen).
pub(crate) fn limit(v: f64, lo: f64, hi: f64, key: &str, what: &str, unit: &str) -> f64 {
    use std::sync::atomic::Ordering::Relaxed;
    if v >= lo && v <= hi {
        return v;
    }
    if v.is_finite() {
        let bit = LIMIT_KEYS.iter().position(|k| *k == key).map_or(0, |i| 1u32 << i);
        if bit == 0 || REPORTED.load(Relaxed) & bit == 0 {
            REPORTED.fetch_or(bit, Relaxed);
            let u = if unit.is_empty() { String::new() } else { format!(" {unit}") };
            let shown = |x: f64| format!("{}{u}", (x * 1000.0).round() / 1000.0);
            note(key, format!("{what} of {} is limited to {} .. {}", shown(v), shown(lo), shown(hi)));
        }
    }
    v.clamp(lo, hi)
}

static NOTES: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// Laufzeitmeldung merken; je `key` nur die erste.
fn note(key: &str, m: String) {
    if let Ok(mut n) = NOTES.lock() {
        if !n.iter().any(|(k, _)| k == key) {
            n.push((key.to_string(), m));
        }
    }
}

/// Gesammelte Laufzeitmeldungen (aller Threads) holen und leeren.
pub fn take_notes() -> Vec<String> {
    REPORTED.store(0, std::sync::atomic::Ordering::Relaxed);
    NOTES.lock().map(|mut n| std::mem::take(&mut *n).into_iter().map(|(_, m)| m).collect()).unwrap_or_default()
}
