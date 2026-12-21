use crate::id::Id;
use crate::time::Time;
use num_rational::Ratio;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Markertypen für `Id<..>` der Ausdrucksknoten.
#[derive(Clone, Copy, Debug)]
pub struct SourceNode;
#[derive(Clone, Copy, Debug)]
pub struct CallNode;
#[derive(Clone, Copy, Debug)]
pub struct RefNode;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub bindings: Vec<Arc<Binding>>,
    pub tracks: Vec<Id<Binding>>,
    pub next_id: u64,
    /// Globale Bindings `tempo` und `key`.
    pub tempo: Id<Binding>,
    pub key: Id<Binding>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub id: Id<Binding>,
    pub name: String,
    pub expr: Arc<Expr>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Expr {
    Source { id: Id<SourceNode>, source: Source },
    Call { id: Id<CallNode>, func: FuncId, inputs: Vec<(String, Arc<Expr>)> },
    Ref { id: Id<RefNode>, target: Id<Binding> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Source {
    Number(f64, Unit),
    Key(Key),
    Tiles(Tiles),
    Arrangement(Arrangement),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    None,
    Hz,
    Seconds,
    Db,
    /// Anteil 0..1
    Fraction,
    Bpm,
}

impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Unit::None => "",
            Unit::Hz => "Hz",
            Unit::Seconds => "s",
            Unit::Db => "dB",
            Unit::Fraction => "",
            Unit::Bpm => "BPM",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scale {
    Major,
    Minor,
}

impl Scale {
    pub fn intervals(self) -> [i32; 7] {
        match self {
            Scale::Major => [0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => [0, 2, 3, 5, 7, 8, 10],
        }
    }
}

/// Tonart = Grundton (0 = C … 11 = H) + Skala.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Key {
    pub root: u8,
    pub scale: Scale,
}

impl Key {
    /// Stufe (1 = Grundton, durchlaufend über Oktaven, 0 = Septime darunter)
    /// in Halbtonzahl (MIDI) bei gegebener Oktave (4 = Oktave ab C4 = 60).
    pub fn pitch_of(self, degree: i32, octave: i32) -> f64 {
        let idx = degree - 1;
        let oct = idx.div_euclid(7);
        let step = idx.rem_euclid(7) as usize;
        (12 * (octave + 1) + self.root as i32 + self.scale.intervals()[step] + 12 * oct) as f64
    }
}

/// Funktionsregister (Stufe 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FuncId {
    InKey,
    Synth,
    Gain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Wave {
    Sine = 0,
    Saw = 1,
    Square = 2,
    Triangle = 3,
}

impl Wave {
    pub const ALL: [Wave; 4] = [Wave::Sine, Wave::Saw, Wave::Square, Wave::Triangle];
    pub fn from_index(i: f64) -> Wave {
        Wave::ALL[(i.round().clamp(0.0, 3.0)) as usize]
    }
    pub fn label(self) -> &'static str {
        match self {
            Wave::Sine => "Sinus",
            Wave::Saw => "Säge",
            Wave::Square => "Rechteck",
            Wave::Triangle => "Dreieck",
        }
    }
}

// ---- Kacheln ----

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tiles {
    pub root: Tile,
    /// Natürliche Länge in Takten; danach wiederholt sich das Muster.
    pub length: Time,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tile {
    pub id: Id<Tile>,
    pub weight: u32,
    pub kind: TileKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum TileKind {
    Rest,
    /// Stufe der Tonart.
    Value {
        value: Value,
        strength: f32,
    },
    /// Folge: teilt die Zeit im Verhältnis der Gewichte.
    Seq(Vec<Tile>),
    /// Wechsel: Kind `n mod Anzahl` im n-ten Durchlauf.
    Alt(Vec<Tile>),
    /// Gleichzeitig.
    Stack(Vec<Tile>),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Number(f64),
    Degree(i32),
    Pitch(f64),
}

// ---- Anordnung ----

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Arrangement {
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: Id<Entry>,
    pub start: Time,
    pub length: Time,
    pub content: Arc<Expr>,
}

// ---- Typen ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Content {
    Number(Unit),
    Degree,
    Pitch,
    Key,
    Amplitude,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeForm {
    Const,
    Continuous,
    Events,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Type {
    pub content: Content,
    pub form: TimeForm,
}

#[derive(Clone, Debug)]
pub struct InputSpec {
    pub name: &'static str,
    pub content: Content,
    pub accepts: &'static [TimeForm],
    /// Vorgabe als Zahl (Zahlen-Eingänge), sonst `None`.
    pub default: Option<f64>,
    pub label: &'static str,
}

#[derive(Clone, Debug)]
pub struct FuncSig {
    pub label: &'static str,
    pub inputs: Vec<InputSpec>,
    pub output: Type,
}

pub const MAIN_INPUT: &str = "in";

const EV: &[TimeForm] = &[TimeForm::Events];
const CT: &[TimeForm] = &[TimeForm::Continuous];
const KONST: &[TimeForm] = &[TimeForm::Const];

fn num(name: &'static str, label: &'static str, u: Unit, default: f64) -> InputSpec {
    InputSpec { name, content: Content::Number(u), accepts: KONST, default: Some(default), label }
}

impl FuncId {
    pub fn sig(self) -> FuncSig {
        use Content::*;
        let n = Number(Unit::None);
        match self {
            FuncId::InKey => FuncSig {
                label: "Tonart",
                inputs: vec![
                    InputSpec { name: "in", content: Degree, accepts: EV, default: None, label: "Stufen" },
                    InputSpec { name: "key", content: Key, accepts: KONST, default: None, label: "Tonart" },
                    InputSpec { name: "octave", content: n, accepts: KONST, default: Some(4.0), label: "Oktave" },
                ],
                output: Type { content: Pitch, form: TimeForm::Events },
            },
            FuncId::Synth => FuncSig {
                label: "Synth",
                inputs: vec![
                    InputSpec { name: "in", content: Pitch, accepts: EV, default: None, label: "Töne" },
                    num("wave", "Welle", Unit::None, 1.0),
                    num("cutoff", "Grenzfrequenz", Unit::Hz, 2000.0),
                    num("attack", "Attack", Unit::Seconds, 0.01),
                    num("decay", "Decay", Unit::Seconds, 0.15),
                    num("sustain", "Sustain", Unit::Fraction, 0.6),
                    num("release", "Release", Unit::Seconds, 0.2),
                ],
                output: Type { content: Amplitude, form: TimeForm::Continuous },
            },
            FuncId::Gain => FuncSig {
                label: "Lautstärke",
                inputs: vec![
                    InputSpec { name: "in", content: Amplitude, accepts: CT, default: None, label: "Signal" },
                    num("level", "Pegel", Unit::Db, 0.0),
                ],
                output: Type { content: Amplitude, form: TimeForm::Continuous },
            },
        }
    }
}

impl Expr {
    pub fn input(&self, name: &str) -> Option<&Arc<Expr>> {
        match self {
            Expr::Call { inputs, .. } => inputs.iter().find(|(n, _)| n == name).map(|(_, e)| e),
            _ => None,
        }
    }
}

impl Project {
    pub fn binding(&self, id: Id<Binding>) -> Option<&Arc<Binding>> {
        self.bindings.iter().find(|b| b.id == id)
    }

    pub fn fresh<T>(&mut self) -> Id<T> {
        let id = Id::new(self.next_id);
        self.next_id += 1;
        id
    }

    fn call(&mut self, func: FuncId, input: Arc<Expr>, nums: &[(&str, f64)]) -> Arc<Expr> {
        let sig = func.sig();
        let mut inputs = vec![(MAIN_INPUT.to_string(), input)];
        for spec in sig.inputs.iter().skip(1) {
            let Content::Number(u) = spec.content else { continue };
            let v = nums.iter().find(|(n, _)| *n == spec.name).map(|x| x.1).or(spec.default).unwrap_or(0.0);
            let id = self.fresh();
            inputs.push((spec.name.to_string(), Arc::new(Expr::Source { id, source: Source::Number(v, u) })));
        }
        let id = self.fresh();
        Arc::new(Expr::Call { id, func, inputs })
    }

    pub fn new_tile(&mut self, kind: TileKind) -> Tile {
        Tile { id: self.fresh(), weight: 1, kind }
    }

    pub fn degree_tile(&mut self, degree: i32) -> Tile {
        self.new_tile(TileKind::Value { value: Value::Degree(degree), strength: 1.0 })
    }

    pub fn new_tiles_expr(&mut self, degrees: &[Option<i32>], length: Time) -> Arc<Expr> {
        let kids = degrees
            .iter()
            .map(|d| match d {
                Some(d) => self.degree_tile(*d),
                None => self.new_tile(TileKind::Rest),
            })
            .collect();
        let root = self.new_tile(TileKind::Seq(kids));
        let id = self.fresh();
        Arc::new(Expr::Source { id, source: Source::Tiles(Tiles { root, length }) })
    }

    /// Startprojekt: eine Spur, zwei Einträge à 4 Takte (Kacheln `1 3 5 3` und `6 5 3 _ 4 3 2 1`).
    pub fn startup() -> Project {
        let mut p = Project { bindings: vec![], tracks: vec![], next_id: 1, tempo: Id::new(0), key: Id::new(0) };
        // Globale Bindings
        let tempo_id = p.fresh();
        let sid = p.fresh();
        p.bindings.push(Arc::new(Binding {
            id: tempo_id,
            name: "tempo".into(),
            expr: Arc::new(Expr::Source { id: sid, source: Source::Number(120.0, Unit::Bpm) }),
        }));
        let key_id = p.fresh();
        let sid = p.fresh();
        p.bindings.push(Arc::new(Binding {
            id: key_id,
            name: "key".into(),
            expr: Arc::new(Expr::Source { id: sid, source: Source::Key(Key { root: 0, scale: Scale::Major }) }),
        }));
        p.tempo = tempo_id;
        p.key = key_id;

        // Spur 1: Anordnung -> Tonart -> Synth -> Lautstärke
        let tiles = p.new_tiles_expr(&[Some(1), Some(3), Some(5), Some(3)], Ratio::from_integer(1));
        let entry =
            Entry { id: p.fresh(), start: Time::from_integer(0), length: Time::from_integer(4), content: tiles };
        // Zweiter Eintrag mit anderem Muster (acht Kacheln, eine Pause), damit Kachel- und Eintragsgrenzen sichtbar sind.
        let tiles2 = p.new_tiles_expr(
            &[Some(6), Some(5), Some(3), None, Some(4), Some(3), Some(2), Some(1)],
            Ratio::from_integer(1),
        );
        let entry2 =
            Entry { id: p.fresh(), start: Time::from_integer(4), length: Time::from_integer(4), content: tiles2 };
        let aid = p.fresh();
        let arr = Arc::new(Expr::Source {
            id: aid,
            source: Source::Arrangement(Arrangement { entries: vec![entry, entry2] }),
        });
        let rid = p.fresh();
        let key_ref = Arc::new(Expr::Ref { id: rid, target: key_id });
        let in_key = {
            let c = p.call(FuncId::InKey, arr, &[("octave", 4.0)]);
            let Expr::Call { id, func, mut inputs } = (*c).clone() else { unreachable!() };
            // `key` ist eine Referenz auf das globale Binding.
            inputs.retain(|(n, _)| n != "key");
            inputs.insert(1, ("key".into(), key_ref));
            Arc::new(Expr::Call { id, func, inputs })
        };
        let synth = p.call(FuncId::Synth, in_key, &[]);
        let gain = p.call(FuncId::Gain, synth, &[("level", -6.0)]);
        let bid = p.fresh();
        p.bindings.push(Arc::new(Binding { id: bid, name: "Spur 1".into(), expr: gain }));
        p.tracks.push(bid);
        p
    }
}
