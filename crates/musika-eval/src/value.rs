//! Laufzeitwerte. Zahlen tragen ihre Dimension, Muster sind träge abfragbar, Signale sind reine
//! Funktionen der Zeit.
use crate::pat::Pat;
use musika_core::{Dim, FieldKey, Id, Node, Time};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleKind {
    Dur,
    Moll,
    PentatonikDur,
    PentatonikMoll,
    Dorisch,
    Mixolydisch,
    Phrygisch,
    Lydisch,
}

impl ScaleKind {
    pub fn intervals(self) -> &'static [f64] {
        match self {
            ScaleKind::Dur => &[0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0],
            ScaleKind::Moll => &[0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0],
            ScaleKind::PentatonikDur => &[0.0, 2.0, 4.0, 7.0, 9.0],
            ScaleKind::PentatonikMoll => &[0.0, 3.0, 5.0, 7.0, 10.0],
            ScaleKind::Dorisch => &[0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0],
            ScaleKind::Mixolydisch => &[0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 10.0],
            ScaleKind::Phrygisch => &[0.0, 1.0, 3.0, 5.0, 7.0, 8.0, 10.0],
            ScaleKind::Lydisch => &[0.0, 2.0, 4.0, 6.0, 7.0, 9.0, 11.0],
        }
    }
}

/// Liste mit Fortsetzungsregel: Wiederholen, bei Skalen um eine Oktave versetzt.
#[derive(Clone, Debug)]
pub struct ListV {
    pub items: Vec<Value>,
    /// Je Durchlauf um so viele Halbtöne versetzt (Frequenzen); sonst einfach wiederholt.
    pub step_semitones: Option<f64>,
}

impl ListV {
    pub fn plain(items: Vec<Value>) -> ListV {
        ListV { items, step_semitones: None }
    }

    /// Element `n`, gezählt ab 1, in beide Richtungen fortgesetzt.
    pub fn get(&self, n: i64) -> Option<Value> {
        let len = self.items.len() as i64;
        if len == 0 {
            return None;
        }
        let k = (n - 1).div_euclid(len);
        let base = self.items[(n - 1).rem_euclid(len) as usize].clone();
        match (self.step_semitones, &base) {
            (Some(s), Value::Num(v, d)) if k != 0 => Some(Value::Num(v * 2f64.powf(k as f64 * s / 12.0), *d)),
            _ => Some(base),
        }
    }
}

/// Ein Abschnitt im Ablauf: Beginn und Länge in Takten der Songzeit.
pub struct Sect {
    pub label: Option<FieldKey>,
    pub start: Time,
    pub len: Time,
    pub fields: Vec<(FieldKey, Value)>,
}

pub struct FlowV {
    pub sections: Vec<Sect>,
}

impl FlowV {
    pub fn total(&self) -> Time {
        self.sections.last().map_or(Time::from_integer(0), |s| s.start + s.len)
    }
}

#[derive(Clone)]
pub enum FuncV {
    Builtin(musika_core::BuiltinId),
    Def(Id<musika_core::Def>),
    Closure(Arc<Node>, crate::interp::Env),
}

/// Reines Signal: Wert zu jedem Zeitpunkt (in Songzeit, in Takten); `None` = noch nicht definiert.
#[derive(Clone)]
pub struct SigV(pub Rc<dyn Fn(Time) -> Option<Value>>);

impl SigV {
    pub fn new(f: impl Fn(Time) -> Option<Value> + 'static) -> SigV {
        SigV(Rc::new(f))
    }
    pub fn at(&self, t: Time) -> Option<Value> {
        (self.0)(t)
    }
}

#[derive(Clone)]
pub enum Value {
    Int(i64),
    /// Zahl in Grundeinheiten: Sekunden, Hertz, Halbtöne, Dezibel; ohne Einheit als Dim::NONE.
    Num(f64, Dim),
    /// Musikzeit in Takten, exakt
    Takt(Time),
    Bool(bool),
    Text(Rc<str>),
    Scale(ScaleKind),
    List(Rc<ListV>),
    Bundle(Rc<Vec<(FieldKey, Value)>>),
    Func(Rc<FuncV>),
    Events(Pat),
    Sig(SigV),
    /// Klangsignal einer Stimme (Graph, wird je Abtastwert gerechnet)
    Audio(crate::audio::AuV),
    /// Klang über die ganze Zeit (Ergebnis von `spielen`, Summen, Wirkungen)
    Track(Rc<crate::audio::Track>),
    /// Abschnitte hintereinander (`sequence` über Bündel)
    Flow(Rc<FlowV>),
    /// Schwingungsform als Wert (`rechteck(0.3)`)
    Form(crate::audio::Form),
}

impl Value {
    pub fn num(v: f64) -> Value {
        Value::Num(v, Dim::NONE)
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(ListV::plain(items)))
    }

    /// Als Gleitkommazahl, wo das sinnvoll ist.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Num(v, _) => Some(*v),
            Value::Takt(t) => Some(*t.numer() as f64 / *t.denom() as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Value::Int(_) => "integer",
            Value::Num(..) => "number",
            Value::Takt(_) => "musical time",
            Value::Bool(_) => "truth value",
            Value::Text(_) => "text",
            Value::Scale(_) => "scale kind",
            Value::List(_) => "list",
            Value::Bundle(_) => "bundle",
            Value::Flow(_) => "flow",
            Value::Func(_) => "function",
            Value::Events(_) => "events",
            Value::Sig(_) => "signal",
            Value::Audio(_) => "audio signal",
            Value::Track(_) => "track",
            Value::Form(_) => "shape",
        }
    }
}

fn fmt_f(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Num(v, d) => match *d {
                Dim::NONE => write!(f, "{}", fmt_f(*v)),
                Dim::FREQ => write!(f, "{} Hz", fmt_f(*v)),
                Dim::TIME => write!(f, "{} s", fmt_f(*v)),
                Dim::Interval => write!(f, "{} ht", fmt_f(*v)),
                Dim::Level => write!(f, "{} dB", fmt_f(*v)),
                _ => write!(f, "{}", fmt_f(*v)),
            },
            Value::Takt(t) => write!(f, "{} bar", fmt_time(*t)),
            Value::Bool(b) => write!(f, "{}", if *b { "true" } else { "false" }),
            Value::Text(s) => write!(f, "\"{s}\""),
            Value::Scale(_) => write!(f, "<Skalenart>"),
            Value::List(l) => {
                write!(f, "[")?;
                for (i, x) in l.items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{x}")?;
                }
                write!(f, "]")
            }
            Value::Bundle(_) => write!(f, "<bundle>"),
            Value::Flow(_) => write!(f, "<flow>"),
            Value::Func(_) => write!(f, "<function>"),
            Value::Events(_) => write!(f, "<Ereignisse>"),
            Value::Sig(_) => write!(f, "<Signal>"),
            Value::Audio(_) => write!(f, "<audio signal>"),
            Value::Track(_) => write!(f, "<Spur>"),
            Value::Form(_) => write!(f, "<Form>"),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl PartialEq for Value {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Num(a, x), Value::Num(b, y)) => x == y && a == b,
            (Value::Takt(a), Value::Takt(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::List(a), Value::List(b)) => a.items == b.items,
            (Value::Int(a), Value::Num(b, Dim::NONE)) | (Value::Num(b, Dim::NONE), Value::Int(a)) => *a as f64 == *b,
            _ => false,
        }
    }
}

pub fn fmt_time(t: Time) -> String {
    if *t.denom() == 1 {
        format!("{}", t.numer())
    } else {
        format!("{}/{}", t.numer(), t.denom())
    }
}

/// Ein Ereignis: Beginn und Dauer in Takten, Wert und weitere Felder.
#[derive(Clone, Debug)]
pub struct Event {
    pub start: Time,
    pub dur: Time,
    pub value: Value,
    pub fields: Vec<(FieldKey, Value)>,
}

impl Event {
    pub fn field(&self, k: FieldKey) -> Option<&Value> {
        self.fields.iter().find(|(x, _)| *x == k).map(|(_, v)| v)
    }

    pub fn set(&mut self, k: FieldKey, v: Value) {
        self.fields.retain(|(x, _)| *x != k);
        self.fields.push((k, v));
    }

    /// `strength`, 1 wenn nicht gesetzt.
    pub fn strength(&self) -> Value {
        self.field(FieldKey::Builtin(musika_core::BuiltinField::Stärke)).cloned().unwrap_or(Value::num(1.0))
    }
}
