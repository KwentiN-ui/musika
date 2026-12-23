//! Typen der Sprache: Zahlen mit Dimension, Listen, Bündel, Signale und Ereignisse.
use crate::builtins::BuiltinId;
use crate::id::Id;
use crate::model::{Def, FieldKey, Node};
use std::fmt;
use std::sync::Arc;

/// Dimension einer Zahl. Frequenz, Zeit und Musikzeit sind Potenzen von Sekunde und Takt;
/// Intervall und Pegel sind logarithmische Größen mit eigener Rechnung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dim {
    /// `s^s * T^t`; `Phys { s: 0, t: 0 }` ist die number without unit.
    Phys {
        s: i8,
        t: i8,
    },
    Interval,
    Level,
}

impl Dim {
    pub const NONE: Dim = Dim::Phys { s: 0, t: 0 };
    pub const TIME: Dim = Dim::Phys { s: 1, t: 0 };
    pub const BARS: Dim = Dim::Phys { s: 0, t: 1 };
    pub const FREQ: Dim = Dim::Phys { s: -1, t: 0 };

    pub fn is_none(self) -> bool {
        self == Dim::NONE
    }

    /// Summe oder Differenz: gleiche Größen, Frequenz mit Intervall, Intervalle, Pegel.
    pub fn add(a: Dim, b: Dim, add: bool) -> Option<Dim> {
        Some(match (a, b) {
            (Dim::Phys { .. }, Dim::Phys { .. }) if a == b => a,
            (Dim::FREQ, Dim::Interval) => Dim::FREQ,
            (Dim::Interval, Dim::FREQ) if add => Dim::FREQ,
            (Dim::Interval, Dim::Interval) => Dim::Interval,
            (Dim::Level, Dim::Level) => Dim::Level,
            _ => return None,
        })
    }

    pub fn times(a: Dim, b: Dim) -> Option<Dim> {
        Some(match (a, b) {
            (Dim::Phys { s: s1, t: t1 }, Dim::Phys { s: s2, t: t2 }) => Dim::Phys { s: s1 + s2, t: t1 + t2 },
            (Dim::Interval, Dim::NONE) | (Dim::NONE, Dim::Interval) => Dim::Interval,
            // dB ist ein Abstand wie `oct`: Zahl mal Pegel skaliert den Pegel (verstärkt wird mit `gain`)
            (Dim::Level, Dim::NONE) | (Dim::NONE, Dim::Level) => Dim::Level,
            _ => return None,
        })
    }

    pub fn over(a: Dim, b: Dim) -> Option<Dim> {
        Some(match (a, b) {
            (Dim::Phys { s: s1, t: t1 }, Dim::Phys { s: s2, t: t2 }) => Dim::Phys { s: s1 - s2, t: t1 - t2 },
            (Dim::Interval, Dim::NONE) => Dim::Interval,
            (Dim::Level, Dim::NONE) => Dim::Level,
            (Dim::Level, Dim::Level) => Dim::NONE,
            _ => return None,
        })
    }

    /// Name für Meldungen, mit Artikel-freier Form.
    pub fn name(self) -> String {
        match self {
            Dim::NONE => "number without unit".into(),
            Dim::TIME => "time".into(),
            Dim::BARS => "musical time".into(),
            Dim::FREQ => "frequency".into(),
            Dim::Interval => "interval".into(),
            Dim::Level => "level".into(),
            Dim::Phys { s, t } => format!("quantity with s^{s} and bar^{t}"),
        }
    }
}

/// Mögliche Funktionswerte hinter einem `Ty::Func`.
#[derive(Clone, Debug)]
pub enum FuncRef {
    Builtin(BuiltinId),
    Def(Id<Def>),
    /// Lambda: Knoten und die Typen der umgebenden Namen werden beim Prüfer gehalten.
    Closure(Id<Node>),
    /// Schwingungsform mit Parametern (`square(0.3)` ohne Frequenz): geht in `oscillator`, ist nicht aufrufbar.
    Shape,
}

impl PartialEq for FuncRef {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (FuncRef::Builtin(a), FuncRef::Builtin(b)) => a == b,
            (FuncRef::Def(a), FuncRef::Def(b)) => a == b,
            (FuncRef::Closure(a), FuncRef::Closure(b)) => a == b,
            (FuncRef::Shape, FuncRef::Shape) => true,
            _ => false,
        }
    }
}

/// Ereignisse: Wert, dazu weitere benannte Felder (`strength` ist immer da).
#[derive(Clone, Debug, PartialEq)]
pub struct EvTy {
    pub value: Ty,
    pub fields: Vec<(FieldKey, Ty)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Int,
    Bool,
    Text,
    /// Art einer Skala (`dur`, `moll`, ...)
    ScaleKind,
    Num(Dim),
    List(Box<Ty>),
    Bundle(Vec<(FieldKey, Ty)>),
    /// Abschnitte hintereinander (`sequence` über Bündel): Felder über die Songzeit, benannte Abschnitte
    Flow(Vec<(FieldKey, Ty)>),
    Func(Arc<Vec<FuncRef>>),
    Sig(Box<Ty>),
    Events(Box<EvTy>),
}

impl Ty {
    pub const NUM: Ty = Ty::Num(Dim::NONE);

    pub fn sig(t: Ty) -> Ty {
        Ty::Sig(Box::new(t))
    }
    pub fn events(value: Ty) -> Ty {
        Ty::Events(Box::new(EvTy { value, fields: vec![] }))
    }
    pub fn func(f: FuncRef) -> Ty {
        Ty::Func(Arc::new(vec![f]))
    }

    /// Kurzname für Meldungen.
    pub fn name(&self) -> String {
        match self {
            Ty::Int => "integer".into(),
            Ty::Bool => "truth value".into(),
            Ty::Text => "text".into(),
            Ty::ScaleKind => "scale kind".into(),
            Ty::Num(d) => d.name(),
            Ty::List(t) => format!("list of {}", t.name_plural()),
            Ty::Bundle(_) => "bundle".into(),
            Ty::Flow(_) => "flow".into(),
            Ty::Func(_) => "function".into(),
            Ty::Sig(t) => format!("signal ({})", t.name()),
            Ty::Events(e) => format!("events ({})", e.value.name()),
        }
    }

    fn name_plural(&self) -> String {
        match self {
            Ty::Int => "integers".into(),
            Ty::Num(Dim::FREQ) => "frequencies".into(),
            Ty::Num(Dim::TIME) => "times".into(),
            Ty::Func(_) => "functions".into(),
            t => t.name(),
        }
    }

    /// Wert, wie er an einem Zeitpunkt aussieht: Signal und Ereignisse (gehalten) geben den inneren Typ.
    pub fn at_time(&self) -> &Ty {
        match self {
            Ty::Sig(t) => t,
            Ty::Events(e) => &e.value,
            t => t,
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}
