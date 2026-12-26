//! Typprüfer. Funktionen werden an der Aufrufstelle mit den Typen des Aufrufs geprüft (keine
//! allgemeine Typableitung nötig); Meldungen nennen die innere Stelle und den Aufruf (`fehler.md`).
//! Die Auswertung arbeitet dynamisch nach denselben Regeln; ein geprüftes Projekt läuft ohne Typfehler.
use crate::builtins::{self, BuiltinId, BuiltinParam, ParamKind};
use crate::id::Id;
use crate::model::*;
use crate::ty::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Fehler,
    Hinweis,
}

/// Meldung. `{0}`, `{1}` ... in `message` und `hint` stehen für den Text der Knoten in `nodes`.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub def: Id<Def>,
    pub node: Id<Node>,
    pub class: Class,
    pub message: String,
    pub hint: Option<String>,
    /// Ein Ausweg als Text: der Ausdruck an `node` wird zu `(<Ausdruck> | <fix>)`
    pub fix: Option<String>,
    pub nodes: Vec<Id<Node>>,
    /// Aufrufe, über die die Stelle erreicht wurde (innerster zuletzt)
    pub via: Vec<Id<Node>>,
}

#[derive(Debug, Default)]
pub struct Checked {
    pub def_types: HashMap<Id<Def>, Ty>,
    pub diagnostics: Vec<Diagnostic>,
    /// Definitionen, die schweigen (eigener Fehler oder abhängig von einer fehlerhaften)
    pub silent: HashSet<Id<Def>>,
}

impl Checked {
    pub fn errors_of(&self, d: Id<Def>) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(move |x| x.def == d && x.class == Class::Fehler)
    }
}

pub fn check(p: &Project) -> Checked {
    let mut cx = Cx {
        p,
        state: HashMap::new(),
        diags: vec![],
        tolerant: false,
        memory: vec![],
        assumed: vec![],
        cur: Id::new(0),
        via: vec![],
        depth: 0,
        closures: HashMap::new(),
    };
    for d in &p.defs {
        let _ = cx.check_def(d.id);
    }
    let mut out = Checked { diagnostics: cx.diags, ..Default::default() };
    for (id, s) in cx.state {
        match s {
            DefState::Done(Some(t)) => {
                out.def_types.insert(id, t);
            }
            _ => {
                out.silent.insert(id);
            }
        }
    }
    out
}

// --- Gerüst -------------------------------------------------------------------------------

#[derive(Clone)]
enum Slot {
    Ty(Ty),
    Todo(Arc<Node>, Env),
    /// wird gerade geprüft; der Ausdruck dahinter
    Busy(Id<Node>, usize),
}

type Scope = Rc<RefCell<HashMap<Id<Local>, Slot>>>;

#[derive(Clone, Default)]
struct Env {
    scopes: Vec<Scope>,
    ev: Option<EvTy>,
}

impl Env {
    fn with_scope(&self) -> (Env, Scope) {
        let s: Scope = Rc::new(RefCell::new(HashMap::new()));
        let mut e = self.clone();
        e.scopes.push(s.clone());
        (e, s)
    }
}

enum DefState {
    /// wird gerade geprüft; Tiefe von `memory` zu diesem Zeitpunkt
    Busy(usize),
    Done(Option<Ty>),
}

#[derive(Debug)]
enum Fail {
    Reported,
    Silent,
}

type R<T = Ty> = Result<T, Fail>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Assumed {
    Def(Id<Def>),
    Local(Id<Local>),
}

struct Cx<'a> {
    p: &'a Project,
    state: HashMap<Id<Def>, DefState>,
    diags: Vec<Diagnostic>,
    /// Im Eingang von `fallback`: ein fehlendes Ereignisfeld ist erlaubt (die Vorgabe gilt)
    tolerant: bool,
    /// Im Eingang von `delay`/`integral`: ein Rückbezug auf eine noch ungeprüfte Definition ist erlaubt;
    /// er gilt als Signal dieser Einheit (Zahl ohne Einheit, oder die von `start:`)
    memory: Vec<(Dim, Id<Node>)>,
    /// Rückbezüge, die mit einer Annahme beantwortet wurden: (Name, angenommene Einheit)
    assumed: Vec<(Assumed, Dim)>,
    cur: Id<Def>,
    via: Vec<Id<Node>>,
    depth: usize,
    closures: HashMap<Id<Node>, (Arc<Node>, Env)>,
}

/// Eingabe eines Aufrufs mit berechnetem Typ.
#[derive(Clone)]
struct TArg {
    key: ParamKey,
    ty: Ty,
    node: Arc<Node>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Expect {
    Any,
    /// Intervall (`2 oct`)
    Interval,
    NumNone,
    Int,
    Freq,
    Time,
    /// Musikzeit in Takten (`8 bar`, bloße Zahl zählt Takte)
    Bars,
    Level,
    Bool,
    /// Tonsignal: number without unit (als Signal)
    Audio,
}

fn expect_of(b: BuiltinId, p: BuiltinParam) -> Expect {
    use BuiltinId as B;
    use BuiltinParam as P;
    match (b, p) {
        (B::Sinus | B::Säge | B::Dreieck | B::Phase | B::Oszillator, P::Frequenz) => Expect::Freq,
        (B::Rechteck, P::Frequenz) => Expect::Freq,
        (B::Rechteck, P::Breite) => Expect::NumNone,
        (B::Tiefpass | B::Hochpass | B::Bandpass | B::Kerbe | B::Allpass | B::Equalizer, P::Grenze) => Expect::Freq,
        (B::Tiefpass | B::Hochpass | B::Bandpass | B::Kerbe | B::Allpass | B::Equalizer, P::Güte) => Expect::NumNone,
        (B::Tiefpass | B::Hochpass | B::Bandpass | B::Kerbe | B::Allpass | B::Equalizer, P::In) => Expect::Audio,
        (B::Abfall, P::Zeit) => Expect::Time,
        (B::Adsr, P::An | P::Ab | P::Aus) => Expect::Time,
        (B::Adsr, P::Halten) => Expect::NumNone,
        (B::Glätten | B::Verzögerung, P::Zeit) => Expect::Time,
        (B::Verzerren | B::Sättigen | B::Falten, P::Antrieb) => Expect::Level,
        (B::PegelFn | B::Kompressor, P::An | P::Ab | P::Release) => Expect::Time,
        (B::Kompressor, P::Schwelle | P::Knie | P::Nachpegel) => Expect::Level,
        (B::Kompressor, P::Verhältnis) => Expect::NumNone,
        (B::Kompressor, P::Seite) => Expect::Audio,
        (B::Breite, P::Anteil) => Expect::NumNone,
        (B::Equalizer | B::Tiefregal | B::Hochregal, P::Gewinn) => Expect::Level,
        (B::Tiefregal | B::Hochregal, P::Grenze) => Expect::Freq,
        (B::Tiefregal | B::Hochregal, P::Güte) => Expect::NumNone,
        (B::Tiefregal | B::Hochregal, P::In) => Expect::Audio,
        (B::Stufen, P::Anzahl) => Expect::NumNone,
        (B::Abtastrate, P::Frequenz) => Expect::Freq,
        (B::Abtastrate | B::Stufen | B::Sättigen | B::Falten | B::Verzerren | B::PegelFn, P::In) => Expect::Audio,
        (B::Pan, P::Lage) => Expect::NumNone,
        (
            B::Pan | B::Summe | B::Begrenzen | B::Hall | B::Echo | B::Chor | B::Phaser | B::Breite | B::Kompressor,
            P::In,
        ) => Expect::Audio,
        (B::Hall, P::Größe) => Expect::NumNone,
        (B::Gain, P::Pegel) => Expect::Level,
        (B::Chor | B::Phaser | B::Wandern, P::Rate) => Expect::Freq,
        (B::Phaser, P::Mitte) => Expect::Freq,
        (B::Phaser, P::Tiefe) => Expect::Interval,
        (B::Phaser, P::Stufenzahl) => Expect::Int,
        (B::Phaser, P::Rückgabe | P::Mix) => Expect::NumNone,
        (B::Chor, P::Tiefe | P::Vorlauf) => Expect::Time,
        (B::Chor, P::Stimmen) => Expect::Int,
        (B::Chor, P::Mix) => Expect::NumNone,
        (B::Echo, P::Abstand) => Expect::Time,
        (B::Echo, P::Rückgabe) => Expect::NumNone,
        (B::Rauschen, P::Farbe | P::Saat) | (B::Wandern, P::Saat) => Expect::NumNone,
        (B::Skala, P::Grundton) => Expect::Freq,
        (B::Zufall, P::Saat) => Expect::NumNone,
        (B::Rampe, P::Von | P::Bis) => Expect::NumNone,
        (B::Schnell | B::Langsam, P::Faktor) => Expect::NumNone,
        (B::ManchmalWeg, P::P) => Expect::NumNone,
        (B::ManchmalWeg, P::Saat) => Expect::NumNone,
        (B::Jede | B::Drehen, P::N) => Expect::Int,
        (B::Schwung, P::Anteil) => Expect::NumNone,
        (B::Schwung | B::Raster, P::Teilung) => Expect::Bars,
        (B::Raster, P::Anteil) => Expect::NumNone,
        (B::Manchmal, P::P | P::Saat) => Expect::NumNone,
        (B::Vermenschlichen, P::Zeit) => Expect::Time,
        (B::Vermenschlichen, P::Stärke | P::Saat) => Expect::NumNone,
        (B::Bereich, P::In) => Expect::NumNone,
        (B::Fenster, P::Verlauf) => Expect::NumNone,
        (B::Lfo, P::Frequenz) => Expect::Freq,
        (B::Akkordlage, P::Umgebung) => Expect::Freq,
        (B::Spielen, P::Stimmen) => Expect::Int,
        (B::Wenn, P::Bedingung) => Expect::Bool,
        (B::Wo | B::Abschneiden, P::Bedingung | P::Gruppe) => Expect::Bool,
        _ => Expect::Any,
    }
}

fn expect_name(e: Expect) -> &'static str {
    match e {
        Expect::Any => "a value",
        Expect::Interval => "an interval (e.g. `2 oct`)",
        Expect::NumNone => "a number without unit",
        Expect::Int => "an integer",
        Expect::Freq => "a frequency",
        Expect::Time => "a time",
        Expect::Bars => "a musical time (e.g. `8 bar`)",
        Expect::Level => "a level",
        Expect::Bool => "a truth value",
        Expect::Audio => "an audio signal",
    }
}

/// Eingebaute Funktionen, die Ton erzeugen und deren Eingänge nur geprüft werden.
fn is_audio_fn(b: BuiltinId) -> bool {
    use BuiltinId as B;
    matches!(
        b,
        B::Sinus
            | B::Säge
            | B::Dreieck
            | B::Rechteck
            | B::Phase
            | B::Oszillator
            | B::Rauschen
            | B::Wandern
            | B::Tiefpass
            | B::Hochpass
            | B::Bandpass
            | B::Kerbe
            | B::Allpass
            | B::Equalizer
            | B::Abfall
            | B::Adsr
            | B::Glätten
            | B::Verzerren
            | B::Hall
            | B::Echo
            | B::Chor
            | B::Phaser
            | B::Begrenzen
            | B::Breite
            | B::Kompressor
            | B::Tiefregal
            | B::Hochregal
            | B::Verzögerung
            | B::Hüllkurve
            | B::Auslösen
            | B::PegelFn
            | B::Sättigen
            | B::Falten
            | B::Stufen
            | B::Abtastrate
            | B::Integral
    )
}

fn leaf_of(t: &Ty) -> &Ty {
    match t {
        Ty::Sig(x) => leaf_of(x),
        Ty::Events(e) => leaf_of(&e.value),
        Ty::List(x) => leaf_of(x),
        t => t,
    }
}

fn dim_of(t: &Ty) -> Option<Dim> {
    match t {
        Ty::Int => Some(Dim::NONE),
        Ty::Num(d) => Some(*d),
        _ => None,
    }
}

/// Gemeinsamer Typ zweier Werte (Ganzzahl und Zahl werden Zahl).
fn unify(a: &Ty, b: &Ty) -> Option<Ty> {
    Some(match (a, b) {
        (Ty::Int, Ty::Int) => Ty::Int,
        (Ty::Int, Ty::Num(Dim::NONE)) | (Ty::Num(Dim::NONE), Ty::Int) => Ty::NUM,
        (Ty::Num(x), Ty::Num(y)) if x == y => Ty::Num(*x),
        (Ty::Bool, Ty::Bool) => Ty::Bool,
        (Ty::Text, Ty::Text) => Ty::Text,
        (Ty::ScaleKind, Ty::ScaleKind) => Ty::ScaleKind,
        (Ty::List(x), Ty::List(y)) => Ty::List(Box::new(unify(x, y)?)),
        (Ty::Sig(x), Ty::Sig(y)) => Ty::sig(unify(x, y)?),
        (Ty::Sig(x), y) | (y, Ty::Sig(x)) => Ty::sig(unify(x, y)?),
        (Ty::Events(x), Ty::Events(y)) => {
            let fields =
                x.fields.iter().filter(|(k, t)| y.fields.iter().any(|(k2, t2)| k == k2 && t == t2)).cloned().collect();
            Ty::Events(Box::new(EvTy { value: unify(&x.value, &y.value)?, fields }))
        }
        (Ty::Func(x), Ty::Func(y)) => {
            let mut v: Vec<FuncRef> = (**x).clone();
            for f in y.iter() {
                if !v.contains(f) {
                    v.push(f.clone());
                }
            }
            Ty::Func(Arc::new(v))
        }
        (Ty::Bundle(x), Ty::Bundle(y)) => {
            // nur die gemeinsamen Felder sind sicher da (Abschnitte vereinigt `flow_ty` selbst)
            Ty::Bundle(
                x.iter()
                    .filter_map(|(k, t)| {
                        let (_, t2) = y.iter().find(|(k2, _)| k2 == k)?;
                        Some((*k, unify(t, t2)?))
                    })
                    .collect(),
            )
        }
        _ => return None,
    })
}

#[derive(Clone)]
enum Shape {
    Scalar,
    Sig,
    Events(Vec<(FieldKey, Ty)>),
}

fn shape_leaf(t: &Ty) -> (Shape, Ty) {
    match t {
        Ty::Events(e) => (Shape::Events(e.fields.clone()), e.value.clone()),
        Ty::Sig(x) => (Shape::Sig, (**x).clone()),
        t => (Shape::Scalar, t.clone()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Cmp,
    Eq,
}

fn op_of(b: BuiltinId) -> Option<Op> {
    Some(match b {
        BuiltinId::Add => Op::Add,
        BuiltinId::Sub => Op::Sub,
        BuiltinId::Mul => Op::Mul,
        BuiltinId::Div => Op::Div,
        BuiltinId::Lt | BuiltinId::Gt | BuiltinId::Le | BuiltinId::Ge => Op::Cmp,
        BuiltinId::Eq | BuiltinId::Ne => Op::Eq,
        _ => return None,
    })
}

struct OpErr {
    message: String,
    hint: Option<String>,
}

fn op_err(m: impl Into<String>, h: Option<String>) -> OpErr {
    OpErr { message: m.into(), hint: h }
}

/// Rechnen auf Blättern; Listen verteilen (Regel 4).
fn leaf_op(op: Op, a: &Ty, b: &Ty) -> Result<Ty, OpErr> {
    match (a, b) {
        (Ty::List(x), Ty::List(y)) => return Ok(Ty::List(Box::new(leaf_op(op, x, y)?))),
        (Ty::List(x), y) => return Ok(Ty::List(Box::new(leaf_op(op, x, y)?))),
        (x, Ty::List(y)) => return Ok(Ty::List(Box::new(leaf_op(op, x, y)?))),
        _ => {}
    }
    if op == Op::Eq {
        return if unify(a, b).is_some() {
            Ok(Ty::Bool)
        } else {
            Err(op_err(format!("{} and {} cannot be compared", a.name(), b.name()), None))
        };
    }
    let (Some(da), Some(db)) = (dim_of(a), dim_of(b)) else {
        return Err(op_err(format!("Arithmetic on {} and {} is not defined", a.name(), b.name()), None));
    };
    let both_int = matches!((a, b), (Ty::Int, Ty::Int));
    let mk = |d: Dim| if d.is_none() && both_int { Ty::Int } else { Ty::Num(d) };
    match op {
        Op::Add | Op::Sub => match Dim::add(da, db, op == Op::Add) {
            Some(d) => Ok(mk(d)),
            None => {
                let verb = if op == Op::Add { "plus" } else { "minus" };
                let hint = (da == Dim::FREQ && db.is_none())
                    .then(|| "Did you mean `{1} ht`, `{1} Hz` or `* {1}`?".to_string());
                Err(op_err(format!("{} {verb} {} is not defined", da.name(), db.name()), hint))
            }
        },
        Op::Mul => Dim::times(da, db)
            .map(mk)
            .ok_or_else(|| op_err(format!("{} times {} is not defined", da.name(), db.name()), None)),
        Op::Div => Dim::over(da, db)
            .map(|d| if both_int { Ty::NUM } else { Ty::Num(d) })
            .ok_or_else(|| op_err(format!("{} over {} is not defined", da.name(), db.name()), None)),
        Op::Cmp => {
            if da == db {
                Ok(Ty::Bool)
            } else {
                Err(op_err(format!("{} and {} cannot be compared", da.name(), db.name()), None))
            }
        }
        Op::Eq => unreachable!(),
    }
}

/// Typ eines eingebauten Feldes in einem Bündeltyp.
fn bundle_field(fs: &[(FieldKey, Ty)], f: crate::builtins::BuiltinField) -> Option<&Ty> {
    fs.iter().find(|(k, _)| *k == FieldKey::Builtin(f)).map(|(_, t)| t)
}

/// Musikzeit in Takten: `8 bar` oder eine bloße Zahl.
fn is_bars(t: &Ty) -> bool {
    matches!(dim_of(t), Some(Dim::BARS | Dim::NONE))
}

/// Skalenarten (Konstanten vom Typ `ScaleKind`); Meldungen lesen die Namen aus der Builtin-Tabelle.
const SCALE_KINDS: &[BuiltinId] = &[
    BuiltinId::Dur,
    BuiltinId::Moll,
    BuiltinId::PentatonikDur,
    BuiltinId::PentatonikMoll,
    BuiltinId::Dorisch,
    BuiltinId::Mixolydisch,
    BuiltinId::Phrygisch,
    BuiltinId::Lydisch,
];

fn is_mixable(elem: &Ty) -> bool {
    match elem {
        Ty::Num(_) => true,
        // Formen sind mischbar (Wavetable), Klänge nicht
        Ty::Func(f) => f.iter().all(|r| matches!(r, FuncRef::Builtin(_) | FuncRef::Shape)),
        _ => false,
    }
}

impl Cx<'_> {
    fn report(&mut self, node: &Node, message: impl Into<String>, hint: Option<String>, nodes: Vec<Id<Node>>) -> Fail {
        self.diags.push(Diagnostic {
            def: self.cur,
            node: node.id,
            class: Class::Fehler,
            message: message.into(),
            hint,
            fix: None,
            nodes,
            via: self.via.clone(),
        });
        Fail::Reported
    }

    fn check_def(&mut self, id: Id<Def>) -> R {
        match self.state.get(&id) {
            Some(DefState::Done(Some(t))) => return Ok(t.clone()),
            Some(DefState::Done(None)) => return Err(Fail::Silent),
            Some(DefState::Busy(depth)) if self.memory.len() > *depth => {
                let body = self.p.def(id).map(|d| d.body.id);
                let dim = self.assumed_dim(body);
                self.assumed.push((Assumed::Def(id), dim));
                return Ok(Ty::sig(Ty::Num(dim)));
            }
            Some(DefState::Busy(_)) => {
                let d = self.p.def(id).cloned();
                if let Some(d) = d {
                    let name = d.name.clone();
                    self.report(
                        &d.body,
                        format!("Cycle without memory: `{name}` depends on itself"),
                        Some("A cycle needs `delay` or `integral`.".into()),
                        vec![],
                    );
                }
                return Err(Fail::Reported);
            }
            None => {}
        }
        let Some(def) = self.p.def(id).cloned() else { return Err(Fail::Silent) };
        self.state.insert(id, DefState::Busy(self.memory.len()));
        let saved = (self.cur, std::mem::take(&mut self.via));
        self.cur = id;
        let r = match &def.body.expr {
            Expr::Invalid(_) => Err(Fail::Silent),
            Expr::Lambda { .. } => Ok(Ty::func(FuncRef::Def(id))),
            _ => self.ty_of(&def.body, &Env::default()),
        };
        self.cur = saved.0;
        self.via = saved.1;
        if let (Ok(t), Some(d)) = (&r, self.p.def(id)) {
            self.verify_assumed(Assumed::Def(id), t, &d.body.clone());
            // Ein Pegel ist kein Klang: `sound * -6 dB` verstärkt nicht (verstärkt wird mit `gain`)
            let auto = d.name.strip_prefix('_').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
            if (d.name == "output" || auto) && dim_of(leaf_of(t)) == Some(Dim::Level) {
                let node = d.body.clone();
                let keep = std::mem::replace(&mut self.cur, id);
                self.report(
                    &node,
                    "The sound is a level (dB), not an audio signal",
                    Some(
                        "A level is a distance, not a factor; amplify with `gain(...)`, e.g. `x | gain(-6 dB)`".into(),
                    ),
                    vec![],
                );
                self.cur = keep;
            }
        }
        self.state.insert(id, DefState::Done(r.as_ref().ok().cloned()));
        r
    }

    /// Angenommene Einheit eines Rückbezugs: die `start:`-Einheit des Integrals, das ihn selbst definiert,
    /// sonst Zahl ohne Einheit.
    fn assumed_dim(&self, body: Option<Id<Node>>) -> Dim {
        match body {
            Some(b) => self.memory.iter().rev().find(|(_, n)| *n == b).map_or(Dim::NONE, |(d, _)| *d),
            None => Dim::NONE,
        }
    }

    /// Stimmt die Einheit, die ein Rückbezug angenommen hat, mit dem Ergebnis überein?
    fn verify_assumed(&mut self, key: Assumed, t: &Ty, node: &Arc<Node>) {
        let got = dim_of(leaf_of(t));
        let wrong: Vec<Dim> =
            self.assumed.iter().filter(|(k, d)| *k == key && Some(*d) != got).map(|(_, d)| *d).collect();
        self.assumed.retain(|(k, _)| *k != key);
        if let (Some(d), Some(g)) = (wrong.first(), got) {
            self.report(
                node,
                format!("Feedback: used before it is defined as a {}, but it is a {}", d.name(), g.name()),
                Some("Fix the unit with `start:` of the `integral` in the loop.".into()),
                vec![],
            );
        }
    }

    fn lookup_local(&mut self, node: &Node, id: Id<Local>, env: &Env) -> R {
        for s in env.scopes.iter().rev() {
            let slot = s.borrow().get(&id).cloned();
            match slot {
                Some(Slot::Ty(t)) => return Ok(t),
                Some(Slot::Busy(body, depth)) if self.memory.len() > depth => {
                    let dim = self.assumed_dim(Some(body));
                    self.assumed.push((Assumed::Local(id), dim));
                    return Ok(Ty::sig(Ty::Num(dim)));
                }
                Some(Slot::Busy(..)) => {
                    return Err(self.report(
                        node,
                        "Cycle without memory in local definitions",
                        Some("A cycle needs `delay` or `integral`.".into()),
                        vec![],
                    ))
                }
                Some(Slot::Todo(value, denv)) => {
                    s.borrow_mut().insert(id, Slot::Busy(value.id, self.memory.len()));
                    let r = self.ty_of(&value, &denv);
                    if let Ok(t) = &r {
                        self.verify_assumed(Assumed::Local(id), t, &value);
                    }
                    match &r {
                        Ok(t) => {
                            s.borrow_mut().insert(id, Slot::Ty(t.clone()));
                        }
                        Err(_) => {
                            s.borrow_mut().remove(&id);
                        }
                    }
                    return r;
                }
                None => {}
            }
        }
        Err(Fail::Silent)
    }

    fn ty_of(&mut self, n: &Arc<Node>, env: &Env) -> R {
        match &n.expr {
            Expr::Lit(l) => Ok(match l {
                Lit::Int(_) | Lit::Signed(..) => Ty::Int,
                Lit::Num(_, u) => Ty::Num(match u {
                    Unit::None | Unit::Percent => Dim::NONE,
                    Unit::Ms | Unit::S => Dim::TIME,
                    Unit::Hz | Unit::KHz => Dim::FREQ,
                    Unit::Ht | Unit::Okt | Unit::Cent => Dim::Interval,
                    Unit::Db => Dim::Level,
                }),
                Lit::Takt(_) => Ty::Num(Dim::BARS),
                Lit::Note(_) => Ty::Num(Dim::FREQ),
                Lit::Bool(_) => Ty::Bool,
                Lit::Text(_) => Ty::Text,
            }),
            Expr::Pattern(t) => self.pattern_ty(t, env),
            Expr::List(items) => {
                let mut acc: Option<Ty> = None;
                for i in items {
                    let t = self.ty_of(&i.value, env)?;
                    acc = Some(match acc {
                        None => t,
                        Some(a) => match unify(&a, &t) {
                            Some(u) => u,
                            None => {
                                return Err(self.report(
                                    &i.value,
                                    format!("The list mixes {} and {}", a.name(), t.name()),
                                    None,
                                    vec![],
                                ))
                            }
                        },
                    });
                }
                Ok(Ty::List(Box::new(acc.unwrap_or(Ty::Int))))
            }
            Expr::Bundle(fs) => {
                let mut v = vec![];
                for (k, x) in fs {
                    v.push((*k, self.ty_of(x, env)?));
                }
                Ok(Ty::Bundle(v))
            }
            Expr::Def(id) => self.check_def(*id),
            Expr::Builtin(b) => {
                let info = builtins::info(*b);
                if info.params.is_empty() {
                    self.builtin_call(n, *b, &[], env)
                } else {
                    Ok(Ty::func(FuncRef::Builtin(*b)))
                }
            }
            Expr::Local(id) => self.lookup_local(n, *id, env),
            Expr::Call { func, args } => self.call(n, func, args, env),
            Expr::Lambda { .. } => {
                self.closures.insert(n.id, (n.clone(), env.clone()));
                Ok(Ty::func(FuncRef::Closure(n.id)))
            }
            Expr::Block { lets, result } => {
                let (benv, scope) = env.with_scope();
                for l in lets {
                    scope.borrow_mut().insert(l.id, Slot::Todo(l.value.clone(), benv.clone()));
                }
                // Alle Definitionen des Blocks prüfen, auch unbenutzte
                for l in lets {
                    if matches!(l.value.expr, Expr::Lambda { .. }) {
                        continue;
                    }
                    self.lookup_local(&l.value, l.id, &benv)?;
                }
                for l in lets {
                    if let Expr::Lambda { .. } = l.value.expr {
                        self.closures.insert(l.value.id, (l.value.clone(), benv.clone()));
                        scope.borrow_mut().insert(l.id, Slot::Ty(Ty::func(FuncRef::Closure(l.value.id))));
                    }
                }
                self.ty_of(result, &benv)
            }
            Expr::Field { of, field } => {
                let t = self.ty_of(of, env)?;
                self.field_of(n, &t, *field)
            }
            Expr::EventField(k) => match &env.ev {
                Some(ev) => {
                    let ev = ev.clone();
                    self.event_field(n, &ev, *k)
                }
                None => Err(self.report(n, "An event field exists only in expressions over events", None, vec![])),
            },
            Expr::FieldName(_) => Ok(Ty::Text),
            Expr::Invalid(_) => Err(Fail::Silent),
        }
    }

    fn field_name(&self, k: FieldKey) -> String {
        match k {
            FieldKey::Builtin(b) => b.label().into(),
            FieldKey::User(id) => self.p.field(id).map_or_else(|| "?".into(), |f| f.name.clone()),
        }
    }

    fn field_of(&mut self, n: &Node, t: &Ty, k: FieldKey) -> R {
        match t {
            Ty::Bundle(fs) => match fs.iter().find(|(x, _)| *x == k) {
                Some((_, t)) => Ok(t.clone()),
                None if self.tolerant => Ok(Ty::NUM),
                None => {
                    let name = self.field_name(k);
                    let fail = self.report(
                        n,
                        format!("Field `{name}` is missing"),
                        Some(format!("`with({name}: 0)` on the pattern or `e.{name} | fallback(0)` in the voice.")),
                        vec![],
                    );
                    if let Some(d) = self.diags.last_mut() {
                        d.fix = Some("fallback(0)".into());
                    }
                    Err(fail)
                }
            },
            Ty::Flow(fs) => match fs.iter().find(|(x, _)| *x == k) {
                Some((_, t)) => Ok(t.clone()),
                None => {
                    let name = self.field_name(k);
                    Err(self.report(n, format!("No section has the field `{name}`"), None, vec![]))
                }
            },
            t => {
                let name = self.field_name(k);
                Err(self.report(n, format!("`.{name}` needs a bundle, found: {}", t.name()), None, vec![]))
            }
        }
    }

    fn event_field(&mut self, n: &Node, ev: &EvTy, k: FieldKey) -> R {
        use crate::builtins::BuiltinField as F;
        match k {
            FieldKey::Builtin(F::Wert) => Ok(ev.value.clone()),
            FieldKey::Builtin(F::Stärke) => Ok(Ty::NUM),
            FieldKey::Builtin(F::Beginn | F::Dauer | F::Ende) => Ok(Ty::Num(Dim::BARS)),
            k => match ev.fields.iter().find(|(x, _)| *x == k) {
                Some((_, t)) => Ok(t.clone()),
                None => {
                    let name = self.field_name(k);
                    Err(self.report(
                        n,
                        format!("Field `{name}` is missing"),
                        Some(format!("Add `with({name}: 0)` to the pattern.")),
                        vec![],
                    ))
                }
            },
        }
    }

    fn pattern_ty(&mut self, t: &Tiles, env: &Env) -> R {
        let mut leaves: Vec<Arc<Node>> = vec![];
        fn collect(t: &Tiles, out: &mut Vec<Arc<Node>>) {
            match t {
                Tiles::Atom(n) => out.push(n.clone()),
                Tiles::Seq(s) => s.iter().for_each(|s| collect(&s.tile, out)),
                Tiles::Stack(v) | Tiles::Alt(v) | Tiles::Bars(v) => v.iter().for_each(|t| collect(t, out)),
                Tiles::Fast(t, _) | Tiles::Slow(t, _) | Tiles::Maybe(t, _) => collect(t, out),
                Tiles::Euclid { tile, .. } => collect(tile, out),
                Tiles::Rest(_) => {}
            }
        }
        collect(t, &mut leaves);
        let mut acc: Option<Ty> = None;
        for l in &leaves {
            let lt = self.ty_of(l, env)?;
            if !matches!(lt, Ty::Int | Ty::Num(_) | Ty::Bool) {
                return Err(self.report(
                    l,
                    format!("The pattern holds {}, expected: a number", lt.name()),
                    None,
                    vec![],
                ));
            }
            acc = Some(match acc {
                None => lt,
                Some(a) => match unify(&a, &lt) {
                    Some(u) => u,
                    None => {
                        return Err(self.report(
                            l,
                            format!("The pattern mixes {} and {}", a.name(), lt.name()),
                            None,
                            vec![],
                        ))
                    }
                },
            });
        }
        let mut ev = Ty::events(acc.unwrap_or(Ty::Int));
        // Vorzeichen setzen das Feld `offset` (ganze Halbtöne)
        if leaves.iter().any(|l| matches!(l.expr, Expr::Lit(Lit::Signed(..)))) {
            if let Ty::Events(e) = &mut ev {
                e.fields.push((FieldKey::Builtin(crate::builtins::BuiltinField::Versatz), Ty::Int));
            }
        }
        Ok(ev)
    }

    // --- Aufrufe ------------------------------------------------------------------------------

    fn call(&mut self, n: &Arc<Node>, func: &Arc<Node>, args: &[Arg], env: &Env) -> R {
        // Eingebaut und eigene Funktionen unterscheiden sich nur in der Regelquelle.
        match &func.expr {
            Expr::Builtin(b) => {
                let tys = self.builtin_args(n, *b, args, env)?;
                self.builtin_call(n, *b, &tys, env)
            }
            _ => {
                let ft = self.ty_of(func, env)?;
                let Ty::Func(cands) = &ft else {
                    return Err(self.report(
                        func,
                        format!("{} is called here, not a function", ft.name()),
                        None,
                        vec![],
                    ));
                };
                let mut tys = vec![];
                for a in args {
                    tys.push(TArg { key: a.key, ty: self.ty_of(&a.value, env)?, node: a.value.clone() });
                }
                let mut acc: Option<Ty> = None;
                for c in cands.iter() {
                    let t = self.apply(n, c, &tys)?;
                    acc = Some(match acc {
                        None => t,
                        Some(a) => unify(&a, &t).unwrap_or(t),
                    });
                }
                acc.ok_or(Fail::Silent)
            }
        }
    }

    /// Typen der Argumente einer eingebauten Funktion; Ereignisausdrücke sehen die Felder von `in`.
    fn builtin_args(&mut self, n: &Arc<Node>, b: BuiltinId, args: &[Arg], env: &Env) -> R<Vec<TArg>> {
        let info = builtins::info(b);
        let mut out = vec![];
        let mut main_ev: Option<EvTy> = None;
        for a in args {
            let ParamKey::Builtin(pk) = a.key else {
                // Feldargument (`mit(feld: ...)`): normaler Ausdruck
                let t = self.ty_of(&a.value, env)?;
                out.push(TArg { key: a.key, ty: t, node: a.value.clone() });
                continue;
            };
            let kind = info.param(pk).map_or(ParamKind::Value, |p| p.kind);
            let ty = match kind {
                ParamKind::FieldName | ParamKind::Text => Ty::Text,
                ParamKind::Event => {
                    // `in` muss vorher bekannt sein
                    if main_ev.is_none() {
                        if let Some(m) = args.iter().find(|x| x.key == ParamKey::Builtin(info.params[0].id)) {
                            if let Ty::Events(e) = self.ty_of(&m.value, env)? {
                                main_ev = Some(*e);
                            }
                        }
                    }
                    let Some(ev) = main_ev.clone() else {
                        return Err(self.report(
                            n,
                            format!("`{}` needs events as input", info.name),
                            Some("A pattern in quotes yields events.".into()),
                            vec![],
                        ));
                    };
                    let mut e2 = env.clone();
                    e2.ev = Some(ev);
                    self.ty_of(&a.value, &e2)?
                }
                ParamKind::Value if b == BuiltinId::Sonst && pk == BuiltinParam::In => {
                    let saved = std::mem::replace(&mut self.tolerant, true);
                    let t = self.ty_of(&a.value, env);
                    self.tolerant = saved;
                    t?
                }
                ParamKind::Value
                    if matches!(b, BuiltinId::Verzögerung | BuiltinId::Integral) && pk == BuiltinParam::In =>
                {
                    // Rückbezüge im Eingang gelten als Signal; `start:` gibt die Einheit vor
                    let dim = match args.iter().find(|x| x.key == ParamKey::Builtin(BuiltinParam::Start)) {
                        Some(st) => dim_of(leaf_of(&self.ty_of(&st.value, env)?)).unwrap_or(Dim::NONE),
                        None => Dim::NONE,
                    };
                    self.memory.push((dim, n.id));
                    let t = self.ty_of(&a.value, env);
                    self.memory.pop();
                    t?
                }
                ParamKind::Value => self.ty_of(&a.value, env)?,
            };
            out.push(TArg { key: a.key, ty, node: a.value.clone() });
        }
        Ok(out)
    }

    fn apply(&mut self, call: &Arc<Node>, f: &FuncRef, args: &[TArg]) -> R {
        match f {
            FuncRef::Builtin(b) => {
                // Eingänge in Reihenfolge der Funktion
                let info = builtins::info(*b);
                let fixed: Vec<TArg> = args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| match (a.key, info.params.get(i)) {
                        (ParamKey::User(_), Some(p)) => TArg { key: ParamKey::Builtin(p.id), ..a.clone() },
                        _ => a.clone(),
                    })
                    .collect();
                self.builtin_call(call, *b, &fixed, &Env::default())
            }
            FuncRef::Def(id) => {
                let Some(def) = self.p.def(*id).cloned() else { return Err(Fail::Silent) };
                let Expr::Lambda { params, body } = &def.body.expr else { return Err(Fail::Silent) };
                self.user_call(call, params, body, args, &Env::default())
            }
            FuncRef::Shape => Err(self.report(
                call,
                "A shape cannot be called; give it a frequency with `oscillator(freq, shape)`",
                None,
                vec![],
            )),
            FuncRef::Closure(id) => {
                let Some((node, cenv)) = self.closures.get(id).cloned() else { return Err(Fail::Silent) };
                let Expr::Lambda { params, body } = &node.expr else { return Err(Fail::Silent) };
                self.user_call(call, params, body, args, &cenv)
            }
        }
    }

    fn user_call(&mut self, call: &Arc<Node>, params: &[Param], body: &Arc<Node>, args: &[TArg], env: &Env) -> R {
        if self.depth > 40 {
            return Err(self.report(
                call,
                "Recursion without memory: the function calls itself endlessly",
                None,
                vec![],
            ));
        }
        let (fenv, scope) = env.with_scope();
        let mut positional = args.iter().filter(|a| !matches!(a.key, ParamKey::User(_)));
        for p in params {
            let given =
                args.iter().find(|a| a.key == ParamKey::User(p.id)).cloned().or_else(|| positional.next().cloned());
            let ty = match given {
                Some(a) => a.ty,
                None => match &p.default {
                    Some(d) => self.ty_of(d, env)?,
                    None => {
                        let name = p.name.clone();
                        return Err(self.report(call, format!("The input `{name}` is missing"), None, vec![]));
                    }
                },
            };
            scope.borrow_mut().insert(p.id, Slot::Ty(ty));
        }
        self.depth += 1;
        self.via.push(call.id);
        let r = self.ty_of(body, &fenv);
        self.via.pop();
        self.depth -= 1;
        r
    }

    // --- Prüfen einzelner Eingänge --------------------------------------------------------------

    fn expect(&mut self, fname: &str, a: &TArg, pname: BuiltinParam, e: Expect) -> R<()> {
        let leaf = leaf_of(&a.ty);
        let ok = match e {
            Expect::Any => true,
            Expect::Interval => dim_of(leaf) == Some(Dim::Interval),
            Expect::NumNone | Expect::Audio => dim_of(leaf) == Some(Dim::NONE),
            Expect::Int => matches!(leaf, Ty::Int),
            Expect::Freq => dim_of(leaf) == Some(Dim::FREQ),
            Expect::Time => matches!(dim_of(leaf), Some(Dim::TIME | Dim::BARS)),
            Expect::Bars => matches!(dim_of(leaf), Some(Dim::BARS | Dim::NONE)),
            Expect::Level => dim_of(leaf) == Some(Dim::Level),
            Expect::Bool => matches!(leaf, Ty::Bool),
        };
        if ok {
            return Ok(());
        }
        let found = leaf.name();
        let msg = format!("`{fname}` expects {} for `{}`, found: {found}", expect_name(e), pname.label());
        let node = a.node.clone();
        let hint = match (e, leaf) {
            (Expect::Freq, Ty::Num(Dim::TIME)) => Some(match &node.expr {
                Expr::Lit(Lit::Num(v, u @ (Unit::Ms | Unit::S))) => {
                    let secs = if *u == Unit::Ms { v / 1000.0 } else { *v };
                    format!("did you mean `1 / {{0}}` (= {} Hz)?", fmt_num(1.0 / secs))
                }
                _ => "did you mean `1 / {0}`?".to_string(),
            }),
            (Expect::Freq, Ty::Int) => {
                Some("Missing `pick(key)` or a scale, e.g. `| scale(c4, minor)` before the instrument?".to_string())
            }
            (Expect::NumNone | Expect::Audio, Ty::Num(Dim::Level)) => {
                Some("A level is a distance in dB, not a factor; amplify with `gain(...)`".to_string())
            }
            (Expect::Bool, Ty::Int | Ty::Num(_)) => Some("Comparison missing, e.g. `{0} > 0.5`".to_string()),
            _ => None,
        };
        Err(self.report(&node, msg, hint, vec![node.id]))
    }

    fn get(tys: &[TArg], p: BuiltinParam) -> Option<&TArg> {
        tys.iter().find(|a| a.key == ParamKey::Builtin(p))
    }

    fn need<'t>(&mut self, call: &Node, b: BuiltinId, tys: &'t [TArg], p: BuiltinParam) -> R<&'t TArg> {
        match Self::get(tys, p) {
            Some(a) => Ok(a),
            None => Err(self.report(
                call,
                format!("`{}` is missing the input `{}`", builtins::info(b).name, p.label()),
                None,
                vec![],
            )),
        }
    }

    fn events_of<'t>(&mut self, b: BuiltinId, a: &'t TArg) -> R<&'t EvTy> {
        match &a.ty {
            Ty::Events(e) => Ok(e),
            t => Err(self.report(
                &a.node,
                format!("`{}` expects events, found: {}", builtins::info(b).name, t.name()),
                Some("A pattern in quotes yields events.".into()),
                vec![],
            )),
        }
    }

    fn bin(&mut self, call: &Arc<Node>, b: BuiltinId, tys: &[TArg]) -> R {
        let op = op_of(b).expect("Operator");
        let (Some(x), Some(y)) = (Self::get(tys, BuiltinParam::In), Self::get(tys, BuiltinParam::B)) else {
            return Err(self.report(call, "Operator without two sides", None, vec![]));
        };
        let (sa, la) = shape_leaf(&x.ty);
        let (sb, lb) = shape_leaf(&y.ty);
        let leaf = match leaf_op(op, &la, &lb) {
            Ok(t) => t,
            Err(e) => {
                let hint = e.hint;
                return Err(self.report(call, e.message, hint, vec![x.node.id, y.node.id]));
            }
        };
        Ok(match (sa, sb) {
            (Shape::Events(fields), _) => Ty::Events(Box::new(EvTy { value: leaf, fields })),
            // Regel 1: ein fester Wert zerstört die Struktur des Musters nicht.
            (Shape::Scalar, Shape::Events(fields)) => Ty::Events(Box::new(EvTy { value: leaf, fields })),
            (Shape::Scalar, Shape::Scalar) => leaf,
            _ => Ty::sig(leaf),
        })
    }

    // --- Eingebaute Funktionen ----------------------------------------------------------------

    fn builtin_call(&mut self, call: &Arc<Node>, b: BuiltinId, tys: &[TArg], env: &Env) -> R {
        use BuiltinId as B;
        use BuiltinParam as P;
        let info = builtins::info(b);
        let name = info.name;
        if op_of(b).is_some() {
            return self.bin(call, b, tys);
        }
        match b {
            B::Neg => {
                let a = self.need(call, b, tys, P::In)?;
                let (s, l) = shape_leaf(&a.ty);
                let leaf = match &l {
                    Ty::Int => Ty::Int,
                    Ty::Num(d) => Ty::Num(*d),
                    t => return Err(self.report(call, format!("Sign on {} is not defined", t.name()), None, vec![])),
                };
                Ok(match s {
                    Shape::Scalar => leaf,
                    Shape::Sig => Ty::sig(leaf),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: leaf, fields })),
                })
            }
            b if SCALE_KINDS.contains(&b) => Ok(Ty::ScaleKind),
            B::Pi => Ok(Ty::NUM),
            B::Fortschritt => Ok(Ty::sig(Ty::NUM)),
            B::BehälterLänge => Ok(Ty::sig(Ty::Num(Dim::BARS))),
            B::Instanz => Ok(Ty::sig(Ty::Int)),
            B::Länge => {
                let a = self.need(call, b, tys, P::In)?;
                match &a.ty {
                    Ty::List(_) => Ok(Ty::Int),
                    t => {
                        Err(self.report(&a.node, format!("`count` expects a list, found: {}", t.name()), None, vec![]))
                    }
                }
            }
            B::Skala => {
                let g = self.need(call, b, tys, P::Grundton)?;
                self.expect(name, g, P::Grundton, Expect::Freq)?;
                let a = self.need(call, b, tys, P::Art)?;
                if !matches!(a.ty, Ty::ScaleKind) {
                    return Err(self.report(
                        &a.node,
                        format!("`scale` expects a scale kind for `kind`, found: {}", a.ty.name()),
                        Some(format!(
                            "Available: {}",
                            SCALE_KINDS
                                .iter()
                                .map(|k| format!("`{}`", builtins::info(*k).name))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )),
                        vec![],
                    ));
                }
                Ok(Ty::List(Box::new(Ty::Num(Dim::FREQ))))
            }
            B::Schnell | B::Langsam | B::ManchmalWeg => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?;
                let p = if b == B::ManchmalWeg { P::P } else { P::Faktor };
                let f = self.need(call, b, tys, p)?;
                self.expect(name, f, p, Expect::NumNone)?;
                if let Some(s) = Self::get(tys, P::Saat) {
                    self.expect(name, s, P::Saat, Expect::NumNone)?;
                }
                Ok(Ty::Events(Box::new(ev.clone())))
            }
            B::Schwung | B::Vermenschlichen | B::Raster => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                for a in tys {
                    if let ParamKey::Builtin(pk) = a.key {
                        if pk != P::In {
                            self.expect(name, a, pk, expect_of(b, pk))?;
                        }
                    }
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Lfo => {
                let f = self.need(call, b, tys, P::Frequenz)?;
                self.expect(name, f, P::Frequenz, Expect::Freq)?;
                if matches!(shape_leaf(&f.ty).0, Shape::Sig) {
                    return Err(self.report(
                        call,
                        "`lfo` needs a fixed frequency",
                        Some("A changing frequency is not supported yet.".into()),
                        vec![],
                    ));
                }
                Ok(Ty::sig(Ty::NUM))
            }
            B::Fenster => {
                let a = self.need(call, b, tys, P::Verlauf)?;
                self.expect(name, a, P::Verlauf, Expect::NumNone)?;
                let (s, _) = shape_leaf(&a.ty);
                Ok(match s {
                    Shape::Scalar => Ty::NUM,
                    Shape::Sig => Ty::sig(Ty::NUM),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: Ty::NUM, fields })),
                })
            }
            B::Akkordlage => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                if let Some(u) = Self::get(tys, P::Umgebung) {
                    self.expect(name, u, P::Umgebung, Expect::Freq)?;
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Drehen => {
                let a = self.need(call, b, tys, P::In)?;
                let n = self.need(call, b, tys, P::N)?;
                self.expect(name, n, P::N, Expect::Int)?;
                match &a.ty {
                    Ty::List(_) => Ok(a.ty.clone()),
                    t => {
                        Err(self.report(&a.node, format!("`rotate` expects a list, found: {}", t.name()), None, vec![]))
                    }
                }
            }
            B::Mittel => {
                let a = self.need(call, b, tys, P::In)?;
                match &a.ty {
                    Ty::List(e) if dim_of(e).is_some() => Ok((**e).clone()),
                    t => Err(self.report(
                        &a.node,
                        format!("`mean` expects a list of numbers, found: {}", t.name()),
                        None,
                        vec![],
                    )),
                }
            }
            B::Bereich => {
                let a = self.need(call, b, tys, P::In)?;
                let (from, to) = (self.need(call, b, tys, P::Von)?, self.need(call, b, tys, P::Bis)?);
                self.expect(name, a, P::In, Expect::NumNone)?;
                let Some(u) = unify(leaf_of(&from.ty), leaf_of(&to.ty)) else {
                    return Err(self.report(
                        &to.node,
                        format!("`range` mixes {} and {}", leaf_of(&from.ty).name(), leaf_of(&to.ty).name()),
                        None,
                        vec![],
                    ));
                };
                let (s, _) = shape_leaf(&a.ty);
                Ok(match s {
                    Shape::Scalar => u,
                    Shape::Sig => Ty::sig(u),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: u, fields })),
                })
            }
            B::Versetzen => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let u = self.need(call, b, tys, P::Um)?;
                if !matches!(dim_of(leaf_of(&u.ty)), Some(Dim::NONE | Dim::BARS)) {
                    let found = leaf_of(&u.ty).name();
                    return Err(self.report(
                        &u.node,
                        format!("`shift` expects a number without unit or a musical time for `by`, found: {found}"),
                        None,
                        vec![],
                    ));
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Umkehren => {
                let a = self.need(call, b, tys, P::In)?;
                Ok(Ty::Events(Box::new(self.events_of(b, a)?.clone())))
            }
            B::Stapeln => {
                let mut acc: Option<EvTy> = None;
                for a in tys.iter().filter(|a| a.key == ParamKey::Builtin(P::Elemente)) {
                    let e = self.events_of(b, a)?.clone();
                    acc = Some(match acc {
                        None => e,
                        Some(x) => match unify(&Ty::Events(Box::new(x.clone())), &Ty::Events(Box::new(e.clone()))) {
                            Some(Ty::Events(u)) => *u,
                            _ => {
                                return Err(self.report(
                                    &a.node,
                                    format!("`stack` mixes {} and {}", x.value.name(), e.value.name()),
                                    None,
                                    vec![],
                                ))
                            }
                        },
                    });
                }
                match acc {
                    Some(e) => Ok(Ty::Events(Box::new(e))),
                    None => Err(self.report(call, "`stack` needs at least one pattern", None, vec![])),
                }
            }
            B::Wo | B::Abschneiden => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let p = if b == B::Wo { P::Bedingung } else { P::Gruppe };
                let c = self.need(call, b, tys, p)?;
                self.expect(name, c, p, Expect::Bool)?;
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Jede | B::Manchmal => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                if b == B::Jede {
                    let n = self.need(call, b, tys, P::N)?;
                    self.expect(name, n, P::N, Expect::Int)?;
                } else {
                    let n = self.need(call, b, tys, P::P)?;
                    self.expect(name, n, P::P, Expect::NumNone)?;
                    if let Some(s) = Self::get(tys, P::Saat) {
                        self.expect(name, s, P::Saat, Expect::NumNone)?;
                    }
                }
                let f = self.need(call, b, tys, P::F)?;
                let Ty::Func(cands) = &f.ty else {
                    return Err(self.report(
                        &f.node,
                        format!("`every` expects a function for `f`, found: {}", f.ty.name()),
                        None,
                        vec![],
                    ));
                };
                let mut acc: Option<Ty> = None;
                for c in cands.iter() {
                    let t = self.apply(
                        call,
                        c,
                        &[TArg {
                            key: ParamKey::Builtin(P::In),
                            ty: Ty::Events(Box::new(ev.clone())),
                            node: a.node.clone(),
                        }],
                    )?;
                    let Ty::Events(_) = &t else {
                        return Err(self.report(
                            &f.node,
                            format!("The function in `every` must yield events, yields: {}", t.name()),
                            None,
                            vec![],
                        ));
                    };
                    acc = Some(match acc {
                        None => t,
                        Some(x) => unify(&x, &t).unwrap_or(t),
                    });
                }
                acc.ok_or(Fail::Silent)
            }
            B::Zufall => {
                let s = self.need(call, b, tys, P::Saat)?;
                self.expect(name, s, P::Saat, Expect::NumNone)?;
                Ok(Ty::sig(Ty::NUM))
            }
            B::Rampe => {
                for p in [P::Von, P::Bis] {
                    let a = self.need(call, b, tys, p)?;
                    self.expect(name, a, p, Expect::NumNone)?;
                }
                Ok(Ty::sig(Ty::NUM))
            }
            B::Regler => {
                let v = self.need(call, b, tys, P::Vorgabe)?;
                Ok(v.ty.clone())
            }
            B::Runden => {
                let a = self.need(call, b, tys, P::In)?;
                let (s, l) = shape_leaf(&a.ty);
                if dim_of(&l) != Some(Dim::NONE) {
                    self.expect(name, a, P::In, Expect::NumNone)?;
                }
                Ok(match s {
                    Shape::Scalar => Ty::Int,
                    Shape::Sig => Ty::sig(Ty::Int),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: Ty::Int, fields })),
                })
            }
            B::Sonst => {
                let a = self.need(call, b, tys, P::In)?;
                let v = self.need(call, b, tys, P::Vorgabe)?;
                let (s, l) = shape_leaf(&a.ty);
                let Some(u) = unify(&l, &shape_leaf(&v.ty).1) else {
                    return Err(self.report(
                        &v.node,
                        format!("`fallback` mixes {} and {}", l.name(), v.ty.name()),
                        None,
                        vec![],
                    ));
                };
                Ok(match s {
                    Shape::Scalar => u,
                    Shape::Sig => Ty::sig(u),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: u, fields })),
                })
            }
            B::Wenn => {
                let c = self.need(call, b, tys, P::Bedingung)?;
                self.expect(name, c, P::Bedingung, Expect::Bool)?;
                let d = self.need(call, b, tys, P::Dann)?;
                let s = self.need(call, b, tys, P::Sonst)?;
                let Some(u) = unify(&d.ty, &s.ty) else {
                    return Err(self.report(
                        &s.node,
                        format!("`if` yields {} and {}", d.ty.name(), s.ty.name()),
                        Some("Both branches need the same type.".into()),
                        vec![],
                    ));
                };
                Ok(if matches!(c.ty, Ty::Sig(_)) && !matches!(u, Ty::Sig(_)) { Ty::sig(u) } else { u })
            }
            B::Tonhöhe => {
                let remap: Vec<TArg> = tys
                    .iter()
                    .map(|t| {
                        let key = match t.key {
                            ParamKey::Builtin(P::In) => ParamKey::Builtin(P::Nummer),
                            ParamKey::Builtin(P::Tonart) => ParamKey::Builtin(P::Aus),
                            k => k,
                        };
                        TArg { key, ty: t.ty.clone(), node: t.node.clone() }
                    })
                    .collect();
                self.builtin_call(call, B::Wählen, &remap, env)
            }
            B::Wählen => {
                let n = self.need(call, b, tys, P::Nummer)?;
                let l = self.need(call, b, tys, P::Aus)?;
                let (nshape, nleaf) = shape_leaf(&n.ty);
                // eine Liste von Nummern wählt je Nummer (Regel 4: die Liste bleibt innen)
                let (nleaf, listy) = match nleaf {
                    Ty::List(x) => (*x, true),
                    t => (t, false),
                };
                let Some(Ty::List(elem)) = (match &l.ty {
                    Ty::List(e) => Some(Ty::List(e.clone())),
                    Ty::Sig(x) if matches!(**x, Ty::List(_)) => Some((**x).clone()),
                    Ty::Events(e) if matches!(e.value, Ty::List(_)) => Some(e.value.clone()),
                    _ => None,
                }) else {
                    return Err(self.report(
                        &l.node,
                        format!("`pick` expects a list for `of`, found: {}", l.ty.name()),
                        Some("A key is `scale(a3, minor)`, a kit is a list of sounds.".into()),
                        vec![],
                    ));
                };
                match nleaf {
                    Ty::Int => {}
                    Ty::Num(Dim::NONE) => {
                        if !is_mixable(&elem) {
                            return Err(self.report(
                                &n.node,
                                format!(
                                    "`pick` with a fractional index needs mixable elements; {} cannot be mixed",
                                    if matches!(*elem, Ty::Func(_)) { "sounds".to_string() } else { elem.name() }
                                ),
                                Some("Did you mean `round`?".into()),
                                vec![],
                            ));
                        }
                    }
                    t => {
                        return Err(self.report(
                            &n.node,
                            format!("`pick` expects a number for `index`, found: {}", t.name()),
                            None,
                            vec![],
                        ));
                    }
                }
                let elem = if listy { Ty::List(elem) } else { *elem };
                let timed = matches!(l.ty, Ty::Sig(_) | Ty::Events(_));
                Ok(match nshape {
                    Shape::Scalar if timed => Ty::sig(elem),
                    Shape::Scalar => elem,
                    Shape::Sig => Ty::sig(elem),
                    Shape::Events(fields) => Ty::Events(Box::new(EvTy { value: elem, fields })),
                })
            }
            B::Binden => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let f = self.need(call, b, tys, P::Feld)?;
                if let Expr::FieldName(k) = &f.node.expr {
                    self.event_field(&f.node, &ev, *k)?;
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Mit => {
                let a = self.need(call, b, tys, P::In)?;
                let mut ev = self.events_of(b, a)?.clone();
                for t in tys {
                    let ParamKey::Field(k) = t.key else { continue };
                    let v = shape_leaf(&t.ty).1;
                    use crate::builtins::BuiltinField as F;
                    match k {
                        FieldKey::Builtin(F::Wert) => ev.value = v,
                        FieldKey::Builtin(F::Stärke) => {
                            if dim_of(&v) != Some(Dim::NONE) {
                                return Err(self.report(
                                    &t.node,
                                    format!("`strength` is a number without unit, found: {}", v.name()),
                                    None,
                                    vec![],
                                ));
                            }
                        }
                        k => {
                            ev.fields.retain(|(x, _)| *x != k);
                            ev.fields.push((k, v));
                        }
                    }
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Folge => {
                let l = self.need(call, b, tys, P::Liste)?;
                match &l.ty {
                    Ty::List(e) => match &**e {
                        Ty::Events(_) => Ok((**e).clone()),
                        Ty::Bundle(_) => self.flow_ty(&l.node, env),
                        t => Err(self.report(
                            &l.node,
                            format!("`sequence` chains patterns or bundles, found: {}", t.name()),
                            None,
                            vec![],
                        )),
                    },
                    t => Err(self.report(
                        &l.node,
                        format!("`sequence` expects a list, found: {}", t.name()),
                        None,
                        vec![],
                    )),
                }
            }
            B::Ändern => {
                let a = self.need(call, b, tys, P::In)?;
                let Ty::Bundle(mut fs) = a.ty.clone() else {
                    return Err(self.report(
                        &a.node,
                        format!("`change` expects a bundle, found: {}", a.ty.name()),
                        None,
                        vec![],
                    ));
                };
                for t in tys {
                    if let ParamKey::Field(k) = t.key {
                        // neue Felder sind erlaubt (`ending = hook | change(key: ...)`); `length` bleibt eine Länge
                        if k == FieldKey::Builtin(crate::builtins::BuiltinField::Länge)
                            && !matches!(t.ty, Ty::Int | Ty::Num(Dim::BARS))
                        {
                            return Err(self.report(
                                &t.node,
                                format!("`length` is a musical time (e.g. `8 bar`), found: {}", t.ty.name()),
                                None,
                                vec![],
                            ));
                        }
                        fs.retain(|(x, _)| *x != k);
                        fs.push((k, t.ty.clone()));
                    }
                }
                Ok(Ty::Bundle(fs))
            }
            B::Ersetzen => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let from = self.need(call, b, tys, P::Von)?;
                self.expect(name, from, P::Von, Expect::Bars)?;
                if let Some(to) = Self::get(tys, P::Bis) {
                    self.expect(name, to, P::Bis, Expect::Bars)?;
                }
                let r = self.need(call, b, tys, P::Durch)?;
                let rev = self.events_of(b, r)?.clone();
                self.join_events(&r.node, ev, rev, name)
            }
            B::Überlagern => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let o = self.need(call, b, tys, P::B)?;
                let oev = self.events_of(b, o)?.clone();
                self.join_events(&o.node, ev, oev, name)
            }
            B::Bei => {
                let t = self.need(call, b, tys, P::Zeit)?;
                self.expect(name, t, P::Zeit, Expect::Bars)?;
                let v = self.need(call, b, tys, P::Wert)?;
                use crate::builtins::BuiltinField as F;
                Ok(Ty::Bundle(vec![
                    (FieldKey::Builtin(F::Beginn), Ty::Num(Dim::BARS)),
                    (FieldKey::Builtin(F::Wert), v.ty.clone()),
                ]))
            }
            B::Anordnung => {
                let l = self.need(call, b, tys, P::Liste)?;
                let Ty::List(e) = &l.ty else {
                    return Err(self.report(
                        &l.node,
                        format!("`arrangement` expects a list of `at(...)`, found: {}", l.ty.name()),
                        None,
                        vec![],
                    ));
                };
                use crate::builtins::BuiltinField as F;
                match &**e {
                    Ty::Bundle(fs) => match fs.iter().find(|(k, _)| *k == FieldKey::Builtin(F::Wert)) {
                        Some((_, Ty::Events(ev))) => Ok(Ty::Events(ev.clone())),
                        _ => Err(self.report(
                            &l.node,
                            "`arrangement` expects a list of `at(time, pattern)`",
                            None,
                            vec![],
                        )),
                    },
                    t => Err(self.report(
                        &l.node,
                        format!("`arrangement` expects a list of `at(...)`, found list of {}", t.name()),
                        None,
                        vec![],
                    )),
                }
            }
            B::AmEnde | B::AmAnfang => {
                let a = self.need(call, b, tys, P::In)?;
                let Ty::Bundle(mut fs) = a.ty.clone() else {
                    return Err(self.report(
                        &a.node,
                        format!("`{name}` expects a bundle, found: {}", a.ty.name()),
                        None,
                        vec![],
                    ));
                };
                let d = self.need(call, b, tys, P::Dauer)?;
                self.expect(name, d, P::Dauer, Expect::Bars)?;
                for t in tys {
                    let ParamKey::Field(k) = t.key else { continue };
                    let new = match fs.iter().find(|(x, _)| *x == k) {
                        Some((_, old)) => match (old, &t.ty) {
                            (Ty::Events(x), Ty::Events(y)) => {
                                let value = unify(&x.value, &y.value).ok_or_else(|| {
                                    self.report(
                                        &t.node,
                                        format!("`{name}` mixes {} and {}", old.name(), t.ty.name()),
                                        None,
                                        vec![],
                                    )
                                })?;
                                let fields = x.fields.iter().filter(|f| y.fields.contains(f)).cloned().collect();
                                Ty::Events(Box::new(EvTy { value, fields }))
                            }
                            (o, n) => unify(o, n).unwrap_or_else(|| n.clone()),
                        },
                        None => t.ty.clone(),
                    };
                    fs.retain(|(x, _)| *x != k);
                    fs.push((k, new));
                }
                Ok(Ty::Bundle(fs))
            }
            B::Jeder => {
                let a = self.need(call, b, tys, P::In)?;
                let Ty::List(elem) = &a.ty else {
                    return Err(self.report(
                        &a.node,
                        format!("`each` expects a list, found: {}", a.ty.name()),
                        Some("Apply `each` to the list of sections before `sequence`.".into()),
                        vec![],
                    ));
                };
                let f = self.need(call, b, tys, P::F)?;
                let Ty::Func(cands) = &f.ty else {
                    return Err(self.report(
                        &f.node,
                        format!("`each` expects a function for `f`, found: {}", f.ty.name()),
                        None,
                        vec![],
                    ));
                };
                let mut acc: Option<Ty> = None;
                for c in cands.iter() {
                    let t = self.apply(
                        call,
                        c,
                        &[TArg { key: ParamKey::Builtin(P::In), ty: (**elem).clone(), node: a.node.clone() }],
                    )?;
                    acc = Some(match acc {
                        None => t,
                        Some(x) => unify(&x, &t).unwrap_or(t),
                    });
                }
                Ok(Ty::List(Box::new(acc.ok_or(Fail::Silent)?)))
            }
            B::Kurve => {
                let l = self.need(call, b, tys, P::Punkte)?;
                use crate::builtins::BuiltinField as F;
                let point = match &l.ty {
                    Ty::List(e) => match &**e {
                        Ty::Bundle(fs) => match (bundle_field(fs, F::Beginn), bundle_field(fs, F::Wert)) {
                            (Some(t), Some(v)) if is_bars(t) && dim_of(v).is_some() => Some(v.clone()),
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                };
                let Some(v) = point else {
                    return Err(self.report(
                        &l.node,
                        format!("`{name}` expects a list of `at(time, number)`, found: {}", l.ty.name()),
                        Some(format!("Write the points as `{name}([at(0 bar, 0), at(8 bar, 1)])`.")),
                        vec![],
                    ));
                };
                Ok(Ty::sig(if matches!(v, Ty::Int) { Ty::NUM } else { v }))
            }
            B::Zwischen | B::Ausschnitt => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                for p in [P::Von, P::Bis] {
                    let t = self.need(call, b, tys, p)?;
                    self.expect(name, t, p, Expect::Bars)?;
                }
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Noten => {
                use crate::builtins::BuiltinField as F;
                let mut acc: Option<Ty> = None;
                for t in tys.iter().filter(|t| t.key == ParamKey::Builtin(P::Elemente)) {
                    let Ty::Bundle(fs) = &t.ty else {
                        return Err(self.report(
                            &t.node,
                            format!("`{name}` expects bundles `{{ start, duration, value }}`, found: {}", t.ty.name()),
                            None,
                            vec![],
                        ));
                    };
                    let (Some(v), true) = (
                        bundle_field(fs, F::Wert),
                        bundle_field(fs, F::Beginn)
                            .zip(bundle_field(fs, F::Dauer))
                            .is_some_and(|(a, b)| is_bars(a) && is_bars(b)),
                    ) else {
                        return Err(self.report(
                            &t.node,
                            "A note needs `start` and `duration` (musical times) and a `value`",
                            Some("Example: `{ start: 0 bar, duration: 1/4 bar, value: 5 }`".into()),
                            vec![],
                        ));
                    };
                    acc = Some(match acc {
                        None => v.clone(),
                        Some(a) => unify(&a, v).ok_or_else(|| {
                            self.report(&t.node, format!("`{name}` mixes {} and {}", a.name(), v.name()), None, vec![])
                        })?,
                    });
                }
                Ok(Ty::events(acc.unwrap_or(Ty::Int)))
            }
            B::Euklid => {
                for p in [P::K, P::N] {
                    let t = self.need(call, b, tys, p)?;
                    self.expect(name, t, p, Expect::NumNone)?;
                }
                // `n` gilt von 1 bis 64, `k` von 0 bis `n` (die Auswertung begrenzt still)
                if let Some(Expr::Lit(Lit::Num(n, _))) = Self::get(tys, P::N).map(|t| &t.node.expr) {
                    if *n > 64.0 {
                        return Err(self.report(call, format!("`{name}` supports at most 64 steps"), None, vec![]));
                    }
                }
                Ok(Ty::events(Ty::Int))
            }
            B::Schrittweite => {
                let a = self.need(call, b, tys, P::In)?;
                let ev = self.events_of(b, a)?.clone();
                let d = self.need(call, b, tys, P::Dauer)?;
                self.expect(name, d, P::Dauer, Expect::Bars)?;
                Ok(Ty::Events(Box::new(ev)))
            }
            B::Überblenden => {
                let x = self.need(call, b, tys, P::A)?;
                let y = self.need(call, b, tys, P::B)?;
                let (ex, ey) = (self.events_of(b, x)?.clone(), self.events_of(b, y)?.clone());
                let am = self.need(call, b, tys, P::Anteil)?;
                self.expect(name, am, P::Anteil, Expect::NumNone)?;
                if let Some(s) = Self::get(tys, P::Saat) {
                    self.expect(name, s, P::Saat, Expect::NumNone)?;
                }
                self.join_events(&y.node, ex, ey, name)
            }
            B::Nur | B::Ohne => {
                let a = self.need(call, b, tys, P::In)?;
                let Ty::Bundle(mut fs) = a.ty.clone() else {
                    return Err(self.report(
                        &a.node,
                        format!("`{name}` expects a bundle, found: {}", a.ty.name()),
                        None,
                        vec![],
                    ));
                };
                let mut named = vec![];
                for t in tys.iter().filter(|t| t.key == ParamKey::Builtin(P::Felder)) {
                    let Expr::FieldName(k) = &t.node.expr else {
                        return Err(self.report(&t.node, format!("`{name}` expects field names"), None, vec![]));
                    };
                    if !fs.iter().any(|(x, _)| x == k) {
                        let fname = self.field_name(*k);
                        return Err(self.report(&t.node, format!("The bundle has no field `{fname}`"), None, vec![]));
                    }
                    named.push(*k);
                }
                fs.retain(|(k, _)| named.contains(k) == (b == B::Nur));
                Ok(Ty::Bundle(fs))
            }
            B::Summe => {
                let a = self.need(call, b, tys, P::In)?;
                match &a.ty {
                    Ty::List(e) if dim_of(leaf_of(e)) == Some(Dim::NONE) => Ok(match &**e {
                        Ty::List(_) => (**e).clone(),
                        _ => Ty::sig(Ty::NUM),
                    }),
                    t => Err(self.report(
                        &a.node,
                        format!("`sum` expects a list of signals, found: {}", t.name()),
                        None,
                        vec![],
                    )),
                }
            }
            B::Integral => {
                // Einheit: Einheit von `in` mal Sekunde (Hz gilt als 1/s); `start:` muss dazu passen
                let a = self.need(call, b, tys, P::In)?;
                let Some(d) = dim_of(leaf_of(&a.ty)) else {
                    return Err(self.report(&a.node, "`integral` expects a number or signal as input", None, vec![]));
                };
                let Some(out) = Dim::times(d, Dim::TIME) else {
                    return Err(self.report(
                        &a.node,
                        format!("`integral` cannot integrate a {}", d.name()),
                        None,
                        vec![],
                    ));
                };
                if let Some(st) = Self::get(tys, P::Start) {
                    if dim_of(leaf_of(&st.ty)) != Some(out) {
                        return Err(self.report(
                            &st.node,
                            format!(
                                "`start` of `integral` must be a {} (input unit times seconds), found: {}",
                                out.name(),
                                leaf_of(&st.ty).name()
                            ),
                            None,
                            vec![],
                        ));
                    }
                }
                Ok(Ty::sig(Ty::Num(out)))
            }
            B::Gain => {
                let a = self.need(call, b, tys, P::In)?;
                let l = self.need(call, b, tys, P::Pegel)?;
                self.expect(name, l, P::Pegel, Expect::Level)?;
                self.expect(name, a, P::In, Expect::NumNone)?;
                Ok(match &a.ty {
                    Ty::Int => Ty::NUM,
                    t => t.clone(),
                })
            }
            B::ZuDb => {
                let a = self.need(call, b, tys, P::In)?;
                self.expect(name, a, P::In, Expect::NumNone)?;
                Ok(match shape_leaf(&a.ty).0 {
                    Shape::Sig => Ty::sig(Ty::Num(Dim::Level)),
                    _ => Ty::Num(Dim::Level),
                })
            }
            B::Spielen => self.spielen(call, tys),
            b if is_audio_fn(b) => {
                let mut listy = false;
                for a in tys {
                    let ParamKey::Builtin(pk) = a.key else { continue };
                    let e = expect_of(b, pk);
                    self.expect(name, a, pk, e)?;
                    if matches!(a.ty, Ty::List(_)) {
                        listy = true;
                    }
                }
                // `square(0.3)` ohne Frequenz ist eine Schwingungsform (Funktion), kein Signal
                if b == B::Rechteck && Self::get(tys, P::Frequenz).is_none() {
                    return Ok(Ty::func(FuncRef::Shape));
                }
                // Glätten ändert die Größe nicht: eine geglättete Frequenz bleibt eine Frequenz
                let base = match (b, Self::get(tys, P::In).and_then(|a| dim_of(leaf_of(&a.ty)))) {
                    (B::Glätten, Some(d)) => Ty::Num(d),
                    _ => Ty::NUM,
                };
                Ok(if listy { Ty::List(Box::new(Ty::sig(base))) } else { Ty::sig(base) })
            }
            B::Pan => {
                for a in tys {
                    if let ParamKey::Builtin(pk) = a.key {
                        self.expect(name, a, pk, expect_of(b, pk))?;
                    }
                }
                Ok(Ty::List(Box::new(Ty::sig(Ty::NUM))))
            }
            _ => {
                let _ = env;
                Err(self.report(call, format!("`{name}` is not built in yet in this version"), None, vec![]))
            }
        }
    }

    /// Typ von `sequence` über Bündel: Felder über die Songzeit, benannte Abschnitte, Gesamtlänge.
    /// Jeder Abschnitt braucht `length`; Felder dürfen in einzelnen Abschnitten fehlen.
    /// Typ eines Abschnitts nach `each(f)`: `f` wird auf den Typ des Elements angewandt.
    fn map_section(&mut self, call: &Arc<Node>, f: &Arc<Node>, elem: Ty, node: &Arc<Node>, env: &Env) -> R {
        let ft = self.ty_of(f, env)?;
        let Ty::Func(cands) = &ft else {
            return Err(self.report(
                f,
                format!("`each` expects a function for `f`, found: {}", ft.name()),
                None,
                vec![],
            ));
        };
        let mut acc: Option<Ty> = None;
        for c in cands.iter() {
            let t = self.apply(
                call,
                c,
                &[TArg { key: ParamKey::Builtin(BuiltinParam::In), ty: elem.clone(), node: node.clone() }],
            )?;
            acc = Some(match acc {
                None => t,
                Some(x) => unify(&x, &t).unwrap_or(t),
            });
        }
        acc.ok_or(Fail::Silent)
    }

    fn flow_ty(&mut self, list: &Arc<Node>, env: &Env) -> R {
        use crate::builtins::BuiltinField as F;
        let bars = Ty::Num(Dim::BARS);
        let Some((items, func)) = flow_source(list) else {
            return Err(self.report(
                list,
                "`sequence` over bundles needs the sections written out as a list",
                Some("Name the sections in the list itself: `sequence([intro: a, b])`, optionally `[..] | each(f) | sequence`.".into()),
                vec![],
            ));
        };
        let len_key = FieldKey::Builtin(F::Länge);
        let meta = [F::Beginn, F::Ende, F::Länge].map(FieldKey::Builtin);
        let taken = "is already taken by another section or a field";
        let mut out: Vec<(FieldKey, Ty)> = vec![];
        let mut labels: Vec<(FieldKey, Arc<Node>)> = vec![];
        for i in items {
            let mut t = self.ty_of(&i.value, env)?;
            if let Some(f) = &func {
                t = self.map_section(list, f, t, &i.value, env)?;
            }
            let label = i.label.or_else(|| implicit_label(self.p, &i.value));
            let Ty::Bundle(fs) = t else {
                return Err(self.report(&i.value, format!("`sequence` mixes bundles and {}", t.name()), None, vec![]));
            };
            match fs.iter().find(|(k, _)| *k == len_key) {
                Some((_, Ty::Int | Ty::Num(Dim::BARS))) => {}
                Some((_, t)) => {
                    let msg = format!("`length` of a section is a musical time (e.g. `8 bar`), found: {}", t.name());
                    return Err(self.report(&i.value, msg, None, vec![]));
                }
                None => {
                    return Err(self.report(&i.value, "A section needs a `length`, e.g. `length: 8 bar`", None, vec![]))
                }
            }
            for (k, t) in fs.iter().filter(|(k, _)| !meta.contains(k)) {
                let t = match t {
                    Ty::Events(_) | Ty::Sig(_) => t.clone(),
                    Ty::Func(_) | Ty::Bundle(_) | Ty::Flow(_) => {
                        let fname = self.field_name(*k);
                        let msg = format!("Section field `{fname}` holds {}, which a flow cannot carry yet", t.name());
                        return Err(self.report(&i.value, msg, None, vec![]));
                    }
                    t => Ty::sig(t.clone()),
                };
                match out.iter_mut().find(|(x, _)| x == k) {
                    Some((_, t0)) => match unify(t0, &t) {
                        Some(u) => *t0 = u,
                        None => {
                            let fname = self.field_name(*k);
                            let msg =
                                format!("Field `{fname}` is {} in one section and {} in another", t0.name(), t.name());
                            return Err(self.report(&i.value, msg, None, vec![]));
                        }
                    },
                    None => out.push((*k, t)),
                }
            }
            if let Some(l) = label {
                if labels.iter().any(|(x, _)| *x == l) || meta.contains(&l) {
                    let lname = self.field_name(l);
                    return Err(self.report(&i.value, format!("The section name `{lname}` {taken}"), None, vec![]));
                }
                labels.push((l, i.value.clone()));
            }
        }
        for (l, node) in &labels {
            if out.iter().any(|(k, _)| k == l) {
                let lname = self.field_name(*l);
                return Err(self.report(node, format!("The section name `{lname}` {taken}"), None, vec![]));
            }
        }
        let section = Ty::Bundle(meta.map(|k| (k, bars.clone())).to_vec());
        out.extend(labels.into_iter().map(|(l, _)| (l, section.clone())));
        out.extend(meta.map(|k| (k, bars.clone())));
        Ok(Ty::Flow(out))
    }

    fn join_events(&mut self, node: &Node, a: EvTy, b: EvTy, what: &str) -> R {
        let Some(value) = unify(&a.value, &b.value) else {
            return Err(self.report(
                node,
                format!("`{what}` mixes events of {} and {}", a.value.name(), b.value.name()),
                None,
                vec![],
            ));
        };
        let fields = a.fields.iter().filter(|f| b.fields.contains(f)).cloned().collect();
        Ok(Ty::Events(Box::new(EvTy { value, fields })))
    }

    fn spielen(&mut self, call: &Arc<Node>, tys: &[TArg]) -> R {
        use BuiltinParam as P;
        let a = self.need(call, BuiltinId::Spielen, tys, P::In)?;
        let mut ev = self.events_of(BuiltinId::Spielen, a)?.clone();
        // ein Akkord (Liste) spielt jedes Element als eigene Stimme
        if let Ty::List(x) = ev.value.clone() {
            ev.value = *x;
        }
        if let Some(s) = Self::get(tys, P::Stimmen) {
            self.expect("spielen", s, P::Stimmen, Expect::Int)?;
        }
        // Die Stimme sieht ihr Ereignis als Bündel von Signalen mit Tor
        let sig = |t: Ty| Ty::sig(t);
        use crate::builtins::BuiltinField as F;
        let mut fields: Vec<(FieldKey, Ty)> = vec![
            (FieldKey::Builtin(F::Stärke), sig(Ty::NUM)),
            (FieldKey::Builtin(F::Tor), sig(Ty::NUM)),
            (FieldKey::Builtin(F::Dauer), Ty::Num(Dim::BARS)),
            (FieldKey::Builtin(F::Verlauf), sig(Ty::NUM)),
        ];
        let cands: Vec<FuncRef> = match Self::get(tys, P::Stimme) {
            Some(s) => match &s.ty {
                Ty::Func(c) => {
                    fields.push((FieldKey::Builtin(F::Wert), sig(ev.value.clone())));
                    c.to_vec()
                }
                t => {
                    return Err(self.report(
                        &s.node,
                        format!("`play` expects a function for `voice`, found: {}", t.name()),
                        None,
                        vec![],
                    ))
                }
            },
            None => match &ev.value {
                Ty::Func(c) => {
                    fields.push((FieldKey::Builtin(F::Wert), Ty::Int));
                    c.to_vec()
                }
                t => {
                    return Err(self.report(
                        &a.node,
                        format!("`play` without a voice needs sounds as value, found: {}", t.name()),
                        Some("Missing `pick(kit)` or a voice, e.g. `play(glass)`?".into()),
                        vec![],
                    ))
                }
            },
        };
        for (k, t) in &ev.fields {
            fields.push((*k, sig(t.clone())));
        }
        let bundle = Ty::Bundle(fields);
        for c in cands {
            let r = self.apply(
                call,
                &c,
                &[TArg { key: ParamKey::Builtin(P::In), ty: bundle.clone(), node: a.node.clone() }],
            )?;
            if dim_of(leaf_of(&r)) != Some(Dim::NONE) && !matches!(leaf_of(&r), Ty::List(_)) {
                return Err(self.report(
                    call,
                    format!("The voice yields {}, expected: an audio signal", r.name()),
                    None,
                    vec![],
                ));
            }
        }
        Ok(Ty::sig(Ty::NUM))
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}")
    }
}

/// Elemente und ggf. Abbildungsfunktion einer Ablaufquelle: `[a, s: b]` oder `[a, s: b] | each(f)`.
pub fn flow_source(list: &Arc<Node>) -> Option<(&Vec<ListItem>, Option<Arc<Node>>)> {
    match &list.expr {
        Expr::List(items) => Some((items, None)),
        Expr::Call { func, args } if matches!(func.expr, Expr::Builtin(BuiltinId::Jeder)) => {
            let get = |p| args.iter().find(|a| a.key == ParamKey::Builtin(p)).map(|a| &a.value);
            match (&get(BuiltinParam::In)?.expr, get(BuiltinParam::F)?) {
                (Expr::List(items), f) => Some((items, Some(f.clone()))),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Ein Element, das nur auf eine Definition verweist, trägt deren Namen als Abschnittsnamen
/// (nur wenn dieser Name als Feld vorkommt, z. B. durch `flow.bridge`).
pub fn implicit_label(p: &Project, n: &Node) -> Option<FieldKey> {
    let Expr::Def(id) = &n.expr else { return None };
    let name = &p.defs.iter().find(|d| d.id == *id)?.name;
    p.fields.iter().find(|f| &f.name == name).map(|f| FieldKey::User(f.id))
}
