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
    /// Globale Bindings `tempo`, `key` (Tonart-Liste) und `kit` (Klangliste).
    pub tempo: Id<Binding>,
    pub key: Id<Binding>,
    pub kit: Id<Binding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackTemplate {
    Melody,
    Drums,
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
    Tiles(Tiles),
    Arrangement(Arrangement),
    List(List),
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

/// Grundoktave von `List::Scale`: Nummer 1 ist der Grundton in dieser Oktave (4 = C4 = 60).
pub const BASE_OCTAVE: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SoundKind {
    Kick,
    Snare,
    Hat,
    HatOpen,
    Clap,
    Tom,
    Rim,
}

impl SoundKind {
    pub const ALL: [SoundKind; 7] = [
        SoundKind::Kick,
        SoundKind::Snare,
        SoundKind::Hat,
        SoundKind::HatOpen,
        SoundKind::Clap,
        SoundKind::Tom,
        SoundKind::Rim,
    ];
    pub fn label(self) -> &'static str {
        match self {
            SoundKind::Kick => "Bassdrum",
            SoundKind::Snare => "Snare",
            SoundKind::Hat => "Hi-Hat",
            SoundKind::HatOpen => "Hi-Hat offen",
            SoundKind::Clap => "Klatschen",
            SoundKind::Tom => "Tom",
            SoundKind::Rim => "Rimshot",
        }
    }
}

/// Berechneter Schlagzeugklang mit seinen Reglern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub kind: SoundKind,
    pub level_db: f32,
    pub tune_semitones: f32,
    /// Faktor auf den Ausklang (1 = Vorgabe).
    pub decay: f32,
}

impl Sound {
    pub fn new(kind: SoundKind) -> Sound {
        Sound { kind, level_db: 0.0, tune_semitones: 0.0, decay: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub sounds: Vec<Sound>,
}

impl Kit {
    /// Mitgeliefertes Standardkit; die Reihenfolge entspricht `SoundKind::ALL`.
    pub fn standard() -> Kit {
        Kit { sounds: SoundKind::ALL.iter().map(|k| Sound::new(*k)).collect() }
    }
}

/// Art der Elemente einer Liste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elem {
    Number,
    Index,
    Pitch,
    Sound,
}

impl Elem {
    pub fn content(self) -> Content {
        match self {
            Elem::Number => Content::Number(Unit::None),
            Elem::Index => Content::Index,
            Elem::Pitch => Content::Pitch,
            Elem::Sound => Content::Sound,
        }
    }
}

/// Liste: Elemente werden ab 1 gezählt und setzen sich nach beiden Seiten fort.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum List {
    /// `List<Pitch>`; Fortsetzung: versetzt wiederholen (+12 Halbtöne je Umlauf).
    Scale(Key),
    /// `List<Sound>`; Fortsetzung: wiederholen.
    Kit(Kit),
    /// Gleichartige Werte; Fortsetzung: wiederholen.
    Values(Vec<Value>),
}

impl List {
    /// Elementart, `None` bei leerer oder gemischter `Values`-Liste.
    pub fn elem(&self) -> Option<Elem> {
        match self {
            List::Scale(_) => Some(Elem::Pitch),
            List::Kit(_) => Some(Elem::Sound),
            List::Values(v) => {
                let kind = |x: &Value| match x {
                    Value::Number(_) => Elem::Number,
                    Value::Index(_) => Elem::Index,
                    Value::Pitch(_) => Elem::Pitch,
                    Value::Sound(_) => Elem::Sound,
                };
                let first = kind(v.first()?);
                v.iter().all(|x| kind(x) == first).then_some(first)
            }
        }
    }

    /// Länge eines Umlaufs (Skala: 7 Stufen).
    pub fn cycle_len(&self) -> usize {
        match self {
            List::Scale(_) => 7,
            List::Kit(k) => k.sounds.len(),
            List::Values(v) => v.len(),
        }
    }

    /// Element Nummer `n` (1-basiert, beliebige ganze Zahl), `None` bei leerer Liste.
    pub fn get(&self, n: i32) -> Option<Value> {
        let i = n as i64 - 1;
        match self {
            List::Scale(k) => Some(Value::Pitch(k.pitch_of(n, BASE_OCTAVE))),
            List::Kit(k) => k.sounds.get(i.rem_euclid(k.sounds.len().max(1) as i64) as usize).map(|s| Value::Sound(*s)),
            List::Values(v) => v.get(i.rem_euclid(v.len().max(1) as i64) as usize).copied(),
        }
    }
}

/// Funktionsregister.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FuncId {
    Pick,
    Synth,
    Play,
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
    /// Nummer in einer Liste (1-basiert).
    Index(i32),
    Pitch(f64),
    Sound(Sound),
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
    Index,
    Pitch,
    Sound,
    Amplitude,
    List(Elem),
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
            // Ausgang hängt vom Elementtyp von `from` ab; der Typprüfer setzt ihn ein.
            FuncId::Pick => FuncSig {
                label: "Wählen",
                inputs: vec![
                    InputSpec { name: "in", content: Index, accepts: EV, default: None, label: "Nummern" },
                    InputSpec {
                        name: "from",
                        content: List(Elem::Pitch),
                        accepts: KONST,
                        default: None,
                        label: "Liste",
                    },
                    InputSpec { name: "shift", content: n, accepts: KONST, default: Some(0.0), label: "Umläufe" },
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
            FuncId::Play => FuncSig {
                label: "Schlagzeug",
                inputs: vec![
                    InputSpec { name: "in", content: Sound, accepts: EV, default: None, label: "Klänge" },
                    num("level", "Pegel", Unit::Db, 0.0),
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
        self.new_tile(TileKind::Value { value: Value::Index(degree), strength: 1.0 })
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

    fn global(&mut self, name: &str, source: Source) -> Id<Binding> {
        let id = self.fresh();
        let sid = self.fresh();
        self.bindings.push(Arc::new(Binding {
            id,
            name: name.into(),
            expr: Arc::new(Expr::Source { id: sid, source }),
        }));
        id
    }

    /// `pick(in, from: <Ref auf Liste>)`.
    pub fn pick_call(&mut self, input: Arc<Expr>, from: Id<Binding>) -> Arc<Expr> {
        let c = self.call(FuncId::Pick, input, &[]);
        let Expr::Call { id, func, mut inputs } = (*c).clone() else { unreachable!() };
        let rid = self.fresh();
        inputs.insert(1, ("from".into(), Arc::new(Expr::Ref { id: rid, target: from })));
        Arc::new(Expr::Call { id, func, inputs })
    }

    fn arrangement(&mut self, entries: Vec<(Time, Arc<Expr>)>) -> Arc<Expr> {
        let entries = entries
            .into_iter()
            .map(|(start, content)| Entry { id: self.fresh(), start, length: Time::from_integer(4), content })
            .collect();
        let id = self.fresh();
        Arc::new(Expr::Source { id, source: Source::Arrangement(Arrangement { entries }) })
    }

    /// Neue Spur aus Vorlage; liefert den Namen der Spur.
    pub fn add_track(&mut self, template: TrackTemplate) -> Id<Binding> {
        let one = Ratio::from_integer(1);
        let (arr, out) = match template {
            TrackTemplate::Melody => {
                let tiles = self.new_tiles_expr(&[Some(1), Some(3), Some(5), Some(3)], one);
                let arr = self.arrangement(vec![(Time::from_integer(0), tiles)]);
                let picked = self.pick_call(arr, self.key);
                let synth = self.call(FuncId::Synth, picked, &[]);
                (synth, -6.0)
            }
            TrackTemplate::Drums => {
                // Bassdrum, Hi-Hat, Snare, Hi-Hat (Nummern im Standardkit)
                let tiles = self.new_tiles_expr(&[Some(1), Some(3), Some(2), Some(3)], one);
                let arr = self.arrangement(vec![(Time::from_integer(0), tiles)]);
                let picked = self.pick_call(arr, self.kit);
                let play = self.call(FuncId::Play, picked, &[]);
                (play, -6.0)
            }
        };
        let gain = self.call(FuncId::Gain, arr, &[("level", out)]);
        let id = self.fresh();
        let name = format!("Spur {}", self.tracks.len() + 1);
        self.bindings.push(Arc::new(Binding { id, name, expr: gain }));
        self.tracks.push(id);
        id
    }

    /// Startprojekt: eine Melodiespur, zwei Einträge à 4 Takte (Kacheln `1 3 5 3` und `6 5 3 _ 4 3 2 1`).
    pub fn startup() -> Project {
        let mut p = Project {
            bindings: vec![],
            tracks: vec![],
            next_id: 1,
            tempo: Id::new(0),
            key: Id::new(0),
            kit: Id::new(0),
        };
        p.tempo = p.global("tempo", Source::Number(120.0, Unit::Bpm));
        p.key = p.global("key", Source::List(List::Scale(Key { root: 0, scale: Scale::Major })));
        p.kit = p.global("kit", Source::List(List::Kit(Kit::standard())));

        let one = Ratio::from_integer(1);
        let tiles = p.new_tiles_expr(&[Some(1), Some(3), Some(5), Some(3)], one);
        // Zweiter Eintrag mit anderem Muster (acht Kacheln, eine Pause), damit Kachel- und Eintragsgrenzen sichtbar sind.
        let tiles2 = p.new_tiles_expr(&[Some(6), Some(5), Some(3), None, Some(4), Some(3), Some(2), Some(1)], one);
        let arr = p.arrangement(vec![(Time::from_integer(0), tiles), (Time::from_integer(4), tiles2)]);
        let picked = p.pick_call(arr, p.key);
        let synth = p.call(FuncId::Synth, picked, &[]);
        let gain = p.call(FuncId::Gain, synth, &[("level", -6.0)]);
        let bid = p.fresh();
        p.bindings.push(Arc::new(Binding { id: bid, name: "Spur 1".into(), expr: gain }));
        p.tracks.push(bid);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c_major() -> List {
        List::Scale(Key { root: 0, scale: Scale::Major })
    }

    #[test]
    fn scale_continues_by_octaves_in_both_directions() {
        let s = c_major();
        assert_eq!(s.get(1), Some(Value::Pitch(60.0)));
        assert_eq!(s.get(3), Some(Value::Pitch(64.0)));
        assert_eq!(s.get(8), Some(Value::Pitch(72.0)), "8 = Grundton eine Oktave höher");
        assert_eq!(s.get(0), Some(Value::Pitch(59.0)), "0 = Septime darunter");
        assert_eq!(s.get(-6), Some(Value::Pitch(48.0)), "-6 = Grundton eine Oktave darunter");
        let minor = List::Scale(Key { root: 9, scale: Scale::Minor });
        assert_eq!(minor.get(1), Some(Value::Pitch(69.0)));
        assert_eq!(minor.get(3), Some(Value::Pitch(72.0)));
    }

    #[test]
    fn kit_and_values_repeat() {
        let kit = List::Kit(Kit::standard());
        let Some(Value::Sound(a)) = kit.get(1) else { panic!() };
        assert_eq!(a.kind, SoundKind::Kick);
        assert_eq!(kit.get(8), kit.get(1));
        assert_eq!(kit.get(0), kit.get(7));
        let v = List::Values(vec![Value::Index(3), Value::Index(1), Value::Index(2)]);
        assert_eq!(v.get(4), Some(Value::Index(3)));
        assert_eq!(v.get(-1), Some(Value::Index(1)));
        assert_eq!(List::Values(vec![]).get(1), None);
    }

    #[test]
    fn list_element_kinds() {
        assert_eq!(c_major().elem(), Some(Elem::Pitch));
        assert_eq!(List::Kit(Kit::standard()).elem(), Some(Elem::Sound));
        assert_eq!(List::Values(vec![Value::Index(1), Value::Number(2.0)]).elem(), None, "gemischt");
        assert_eq!(List::Values(vec![]).elem(), None, "leer");
    }
}
