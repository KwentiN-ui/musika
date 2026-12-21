//! Ausdrücke auswerten. Verweise laufen nur über IDs.
use crate::arith::{arith, neg, op_of, plain, to_ratio, Op, R};
use crate::pat::{floor_t, hash01, one, Pat};
use crate::value::{Event, FuncV, ListV, ScaleKind, SigV, Value};
use musika_core::{
    BuiltinField, BuiltinId, BuiltinParam as P, Dim, Expr, FieldKey, Id, Lit, Local, Node, ParamKey, Project, Span,
    Time, Unit,
};
use num_rational::Ratio;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Namen (als IDs) und das laufende Ereignis.
#[derive(Clone, Default)]
pub struct Env {
    locals: Rc<Vec<(Id<Local>, Value)>>,
    ev: Option<Rc<Event>>,
}

impl Env {
    fn with(&self, id: Id<Local>, v: Value) -> Env {
        let mut l = (*self.locals).clone();
        l.push((id, v));
        Env { locals: Rc::new(l), ev: self.ev.clone() }
    }
    fn with_ev(&self, e: Event) -> Env {
        Env { locals: self.locals.clone(), ev: Some(Rc::new(e)) }
    }
}

/// Quelle eines Arguments: noch nicht gerechneter Ausdruck oder fertiger Wert.
#[derive(Clone)]
enum Src {
    Node(Arc<Node>, Env),
    Val(Value),
}

pub struct Interp {
    project: Project,
    cache: RefCell<HashMap<Id<musika_core::Def>, Value>>,
    active: RefCell<Vec<Id<musika_core::Def>>>,
}

type Args = Vec<(ParamKey, Src)>;

impl Interp {
    pub fn new(project: Project) -> Rc<Interp> {
        Rc::new(Interp { project, cache: RefCell::new(HashMap::new()), active: RefCell::new(vec![]) })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn def_value(self: &Rc<Self>, id: Id<musika_core::Def>) -> R {
        if let Some(v) = self.cache.borrow().get(&id) {
            return Ok(v.clone());
        }
        if self.active.borrow().contains(&id) {
            return Err("Kreis ohne Gedächtnis".into());
        }
        let d = self.project.def(id).ok_or("Definition fehlt")?.clone();
        self.active.borrow_mut().push(id);
        let v = self.eval(&d.body, &Env::default());
        self.active.borrow_mut().pop();
        let v = v?;
        self.cache.borrow_mut().insert(id, v.clone());
        Ok(v)
    }

    pub fn eval(self: &Rc<Self>, n: &Arc<Node>, env: &Env) -> R {
        match &n.expr {
            Expr::Lit(l) => Ok(lit(l)),
            Expr::Pattern(t) => {
                let tv = t.clone().try_map(&mut |leaf: Arc<Node>| self.eval(&leaf, env))?;
                Ok(Value::Events(Pat::from_tiles(&tv)))
            }
            Expr::List(items) => {
                let v: R<Vec<Value>> = items.iter().map(|i| self.eval(&i.value, env)).collect();
                Ok(Value::list(v?))
            }
            Expr::Bundle(fs) => {
                let mut out = vec![];
                for (k, v) in fs {
                    out.push((*k, self.eval(v, env)?));
                }
                Ok(Value::Bundle(Rc::new(out)))
            }
            Expr::Def(id) => self.def_value(*id),
            Expr::Builtin(b) => Ok(Value::Func(Rc::new(FuncV::Builtin(*b)))),
            Expr::Local(id) => env
                .locals
                .iter()
                .rev()
                .find(|(i, _)| i == id)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| "Name nicht gebunden".to_string()),
            Expr::Lambda { .. } => Ok(Value::Func(Rc::new(FuncV::Closure(n.clone(), env.clone())))),
            Expr::Block { lets, result } => {
                let mut e = env.clone();
                for l in lets {
                    let v = self.eval(&l.value, &e)?;
                    e = e.with(l.id, v);
                }
                self.eval(result, &e)
            }
            Expr::Field { of, field } => match self.eval(of, env)? {
                Value::Bundle(b) => {
                    b.iter().find(|(k, _)| k == field).map(|(_, v)| v.clone()).ok_or_else(|| "Feld fehlt".to_string())
                }
                v => Err(format!("Feld von {}", v.kind())),
            },
            Expr::EventField(k) => {
                let e = env.ev.as_ref().ok_or("Kein Ereignis im Blick")?;
                event_field(e, *k).ok_or_else(|| "Feld fehlt".to_string())
            }
            Expr::FieldName(_) => Err("Feldname als Wert".into()),
            Expr::Invalid(m) => Err(m.clone()),
            Expr::Call { func, args } => {
                let a: Args = args.iter().map(|a| (a.key, Src::Node(a.value.clone(), env.clone()))).collect();
                match &func.expr {
                    Expr::Builtin(b) => self.builtin(*b, a, env),
                    _ => {
                        let f = self.eval(func, env)?;
                        self.apply(&f, a, env)
                    }
                }
            }
        }
    }

    fn apply(self: &Rc<Self>, f: &Value, args: Args, env: &Env) -> R {
        let Value::Func(fv) = f else { return Err(format!("{} lässt sich nicht aufrufen", f.kind())) };
        match &**fv {
            FuncV::Builtin(b) => self.builtin(*b, args, env),
            FuncV::Def(id) => {
                let v = self.def_value(*id)?;
                self.apply(&v, args, env)
            }
            FuncV::Closure(node, cenv) => {
                let Expr::Lambda { params, body } = &node.expr else { return Err("keine Lambda".into()) };
                let mut e = cenv.clone();
                e.ev = env.ev.clone().or(e.ev);
                let mut positional = args.iter().filter(|(k, _)| matches!(k, ParamKey::Builtin(P::In)));
                for (i, p) in params.iter().enumerate() {
                    let given = args.iter().find(|(k, _)| *k == ParamKey::User(p.id)).or(if i == 0 {
                        positional.next()
                    } else {
                        None
                    });
                    let v = match given {
                        Some((_, s)) => self.src(s)?,
                        None => match &p.default {
                            Some(d) => self.eval(d, &e)?,
                            None => return Err(format!("Eingang `{}` fehlt", p.name)),
                        },
                    };
                    e = e.with(p.id, v);
                }
                self.eval(body, &e)
            }
        }
    }

    /// Funktionswert mit einem Eingang aufrufen.
    fn call1(self: &Rc<Self>, f: &Value, x: Value) -> R {
        self.apply(f, vec![(ParamKey::Builtin(P::In), Src::Val(x))], &Env::default())
    }

    fn src(self: &Rc<Self>, s: &Src) -> R {
        match s {
            Src::Val(v) => Ok(v.clone()),
            Src::Node(n, e) => self.eval(n, e),
        }
    }

    fn arg(self: &Rc<Self>, args: &Args, p: P) -> R<Option<Value>> {
        match args.iter().find(|(k, _)| *k == ParamKey::Builtin(p)) {
            Some((_, s)) => Ok(Some(self.src(s)?)),
            None => Ok(None),
        }
    }

    fn need(self: &Rc<Self>, args: &Args, p: P) -> R {
        self.arg(args, p)?.ok_or_else(|| format!("Eingang `{}` fehlt", p.label()))
    }

    fn raw(args: &Args, p: P) -> Option<&Src> {
        args.iter().find(|(k, _)| *k == ParamKey::Builtin(p)).map(|(_, s)| s)
    }

    /// Ausdruck über Ereignisse für ein Ereignis auswerten.
    fn at_event(self: &Rc<Self>, s: &Src, e: &Event) -> R {
        match s {
            Src::Node(n, env) => self.eval(n, &env.with_ev(e.clone())),
            Src::Val(v) => Ok(v.clone()),
        }
    }

    fn builtin(self: &Rc<Self>, b: BuiltinId, args: Args, env: &Env) -> R {
        let _ = env;
        use BuiltinId as B;
        if let Some(op) = op_of(b) {
            let x = self.need(&args, P::In)?;
            let y = self.need(&args, P::B)?;
            return bin(op, &x, &y);
        }
        match b {
            B::Neg => lift1(&self.need(&args, P::In)?, Rc::new(neg)),
            B::Dur => Ok(Value::Scale(ScaleKind::Dur)),
            B::Moll => Ok(Value::Scale(ScaleKind::Moll)),
            B::PentatonikDur => Ok(Value::Scale(ScaleKind::PentatonikDur)),
            B::PentatonikMoll => Ok(Value::Scale(ScaleKind::PentatonikMoll)),
            B::Pi => Ok(plain(std::f64::consts::PI)),
            B::Regler => self.need(&args, P::Vorgabe),
            B::Skala => {
                let g = self.need(&args, P::Grundton)?;
                let Value::Scale(k) = self.need(&args, P::Art)? else { return Err("Skalenart erwartet".into()) };
                let Value::Num(f, Dim::FREQ) = g else { return Err("Grundton muss eine Frequenz sein".into()) };
                let items = k.intervals().iter().map(|s| Value::Num(f * 2f64.powf(s / 12.0), Dim::FREQ)).collect();
                Ok(Value::List(Rc::new(ListV { items, step_semitones: Some(12.0) })))
            }
            B::Zufall => {
                let seed = self.need(&args, P::Saat)?.as_f64().ok_or("Saat muss eine Zahl sein")? as u64;
                Ok(Value::Sig(SigV::new(move |t| Some(plain(hash01(seed, t, 0))))))
            }
            B::Rampe => {
                let (v, w) = (self.need(&args, P::Von)?, self.need(&args, P::Bis)?);
                let (v, w) = (v.as_f64().ok_or("rampe braucht Zahlen")?, w.as_f64().ok_or("rampe braucht Zahlen")?);
                Ok(Value::Sig(SigV::new(move |t| {
                    let frac = (t - Ratio::from_integer(floor_t(t))).to_f();
                    Some(plain(v + (w - v) * frac))
                })))
            }
            B::Runden => lift1(
                &self.need(&args, P::In)?,
                Rc::new(|v| match v {
                    Value::Int(i) => Ok(Value::Int(*i)),
                    Value::Num(x, Dim::NONE) => Ok(Value::Int(x.round() as i64)),
                    v => Err(format!("runden auf {}", v.kind())),
                }),
            ),
            B::Sonst => {
                let x = self.need(&args, P::In)?;
                let d = self.need(&args, P::Vorgabe)?;
                Ok(match x {
                    Value::Sig(s) => Value::Sig(SigV::new(move |t| s.at(t).or_else(|| Some(d.clone())))),
                    v => v,
                })
            }
            B::Wenn => {
                let c = self.need(&args, P::Bedingung)?;
                let (d, s) = (self.need(&args, P::Dann)?, self.need(&args, P::Sonst)?);
                match c {
                    Value::Bool(true) => Ok(d),
                    Value::Bool(false) => Ok(s),
                    Value::Sig(cs) => Ok(Value::Sig(SigV::new(move |t| match cs.at(t)? {
                        Value::Bool(true) => sample(&d, t),
                        _ => sample(&s, t),
                    }))),
                    v => Err(format!("wenn braucht einen Wahrheitswert, gefunden: {}", v.kind())),
                }
            }
            B::Wählen => {
                let n = self.need(&args, P::Nummer)?;
                let Value::List(l) = self.need(&args, P::Aus)? else { return Err("wählen braucht eine Liste".into()) };
                lift1(&n, Rc::new(move |v| choose(&l, v)))
            }
            B::Folge => {
                let Value::List(l) = self.need(&args, P::Liste)? else { return Err("folge braucht eine Liste".into()) };
                let parts: Vec<Pat> = l.items.iter().map(to_pat).collect::<R<_>>()?;
                let n = parts.len() as i64;
                Ok(Value::Events(Pat::new(move |span, out| {
                    for c in floor_t(span.start)..=floor_t(span.end) {
                        if c < 0 || c >= n {
                            continue;
                        }
                        let a = Ratio::from_integer(c);
                        let mut tmp = vec![];
                        (parts[c as usize].clone().shift(a).0)(
                            Span::new(a.max(span.start), (a + one()).min(span.end)),
                            &mut tmp,
                        );
                        out.extend(tmp);
                    }
                })))
            }
            B::Schnell | B::Langsam => {
                let x = self.need(&args, P::In)?;
                let f = self.need(&args, P::Faktor)?.as_f64().ok_or("Faktor muss eine Zahl sein")?;
                if f <= 0.0 {
                    return Err("Faktor muss größer als null sein".into());
                }
                let f = if b == B::Schnell { to_ratio(f) } else { to_ratio(f).recip() };
                match x {
                    Value::Events(p) => Ok(Value::Events(p.fast(f))),
                    Value::Sig(s) => Ok(Value::Sig(SigV::new(move |t| s.at(t * f)))),
                    v => Ok(v),
                }
            }
            B::Versetzen => {
                let x = self.need(&args, P::In)?;
                let u = self.need(&args, P::Um)?;
                let u = match u {
                    Value::Takt(t) => t,
                    v => to_ratio(v.as_f64().ok_or("versetzen braucht eine Zahl oder Musikzeit")?),
                };
                match x {
                    Value::Events(p) => Ok(Value::Events(p.shift(u))),
                    Value::Sig(s) => Ok(Value::Sig(SigV::new(move |t| s.at(t - u)))),
                    v => Ok(v),
                }
            }
            B::Umkehren => match self.need(&args, P::In)? {
                Value::Events(p) => Ok(Value::Events(p.reverse())),
                v => Err(format!("umkehren auf {}", v.kind())),
            },
            B::Stapeln => {
                let mut parts = vec![];
                for (k, s) in &args {
                    if *k == ParamKey::Builtin(P::Elemente) {
                        parts.push(to_pat(&self.src(s)?)?);
                    }
                }
                Ok(Value::Events(Pat::stack(parts)))
            }
            B::Wo => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("wo braucht Ereignisse".into()) };
                let cond = Self::raw(&args, P::Bedingung).ok_or("Bedingung fehlt")?.clone();
                let me = self.clone();
                Ok(Value::Events(p.map_events(move |e| match me.at_event(&cond, &e) {
                    Ok(Value::Bool(true)) => Some(e),
                    _ => None,
                })))
            }
            B::Jede => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("jede braucht Ereignisse".into()) };
                let n = self.need(&args, P::N)?.as_f64().ok_or("n muss eine Zahl sein")? as i64;
                if n < 1 {
                    return Err("n muss mindestens 1 sein".into());
                }
                let f = self.need(&args, P::F)?;
                let Value::Events(g) = self.call1(&f, Value::Events(p.clone()))? else {
                    return Err("jede: f muss Ereignisse liefern".into());
                };
                Ok(Value::Events(Pat::new(move |span, out| {
                    for c in floor_t(span.start)..=floor_t(span.end) {
                        let (a, bb) = (Ratio::from_integer(c), Ratio::from_integer(c + 1));
                        let s = Span::new(a.max(span.start), bb.min(span.end));
                        if s.is_empty() {
                            continue;
                        }
                        let src = if c.rem_euclid(n) == 0 { &g } else { &p };
                        (src.0)(s, out);
                    }
                })))
            }
            B::ManchmalWeg => {
                let Value::Events(p) = self.need(&args, P::In)? else {
                    return Err("manchmal_weg braucht Ereignisse".into());
                };
                let pr = self.need(&args, P::P)?.as_f64().ok_or("p muss eine Zahl sein")?;
                let seed = self.arg(&args, P::Saat)?.and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
                Ok(Value::Events(p.map_events(move |e| (hash01(seed, e.start, 7) >= pr).then_some(e))))
            }
            B::Abschneiden | B::Binden => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("braucht Ereignisse".into()) };
                let cut = b == B::Abschneiden;
                let sel = if cut { Self::raw(&args, P::Gruppe).cloned() } else { None };
                let field = if cut {
                    None
                } else {
                    match Self::raw(&args, P::Feld) {
                        Some(Src::Node(n, _)) => match &n.expr {
                            Expr::FieldName(k) => Some(*k),
                            _ => None,
                        },
                        _ => None,
                    }
                };
                let me = self.clone();
                Ok(Value::Events(Pat::new(move |span, out| {
                    let ahead = Span::new(span.start, span.end + one());
                    let evs = p.query(ahead);
                    let member = |e: &Event| -> bool {
                        match (&sel, field) {
                            (Some(s), _) => matches!(me.at_event(s, e), Ok(Value::Bool(true))),
                            (_, Some(k)) => event_field(e, k)
                                .is_some_and(|v| v.as_f64().is_some_and(|x| x != 0.0) || v == Value::Bool(true)),
                            _ => false,
                        }
                    };
                    for (i, e) in evs.iter().enumerate() {
                        if !span.contains(e.start) {
                            continue;
                        }
                        let mut e2 = e.clone();
                        if member(e) {
                            let next = if cut {
                                evs[i + 1..].iter().find(|x| x.start > e.start && member(x))
                            } else {
                                evs[i + 1..].iter().find(|x| x.start > e.start)
                            };
                            if let Some(nx) = next {
                                if cut {
                                    e2.dur = e2.dur.min(nx.start - e.start);
                                } else {
                                    e2.dur = e2.dur.max(nx.start - e.start + nx.dur.min(Ratio::new(1, 64)));
                                }
                            }
                        }
                        out.push(e2);
                    }
                })))
            }
            B::Mit => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("mit braucht Ereignisse".into()) };
                let mut fields = vec![];
                for (k, s) in &args {
                    if let ParamKey::Field(f) = k {
                        fields.push((*f, self.src(s)?));
                    }
                }
                Ok(Value::Events(p.map_events(move |mut e| {
                    for (k, v) in &fields {
                        let x = sample(v, e.start)?;
                        match k {
                            FieldKey::Builtin(BuiltinField::Wert) => e.value = x,
                            k => e.set(*k, x),
                        }
                    }
                    Some(e)
                })))
            }
            _ => Err(format!("`{}` ist in dieser Fassung noch nicht eingebaut", b.name())),
        }
    }
}

trait ToF {
    fn to_f(&self) -> f64;
}
impl ToF for Time {
    fn to_f(&self) -> f64 {
        *self.numer() as f64 / *self.denom() as f64
    }
}

fn lit(l: &Lit) -> Value {
    match l {
        Lit::Int(i) => Value::Int(*i),
        Lit::Num(x, u) => match u {
            Unit::None => plain(*x),
            Unit::Percent => plain(x / 100.0),
            Unit::Ms => Value::Num(x / 1000.0, Dim::TIME),
            Unit::S => Value::Num(*x, Dim::TIME),
            Unit::Hz => Value::Num(*x, Dim::FREQ),
            Unit::KHz => Value::Num(x * 1000.0, Dim::FREQ),
            Unit::Ht => Value::Num(*x, Dim::Interval),
            Unit::Okt => Value::Num(x * 12.0, Dim::Interval),
            Unit::Cent => Value::Num(x / 100.0, Dim::Interval),
            Unit::Db => Value::Num(*x, Dim::Level),
        },
        Lit::Takt(t) => Value::Takt(*t),
        Lit::Note(n) => Value::Num(440.0 * 2f64.powf((*n as f64 - 57.0) / 12.0), Dim::FREQ),
        Lit::Bool(b) => Value::Bool(*b),
        Lit::Text(s) => Value::Text(s.as_str().into()),
    }
}

fn event_field(e: &Event, k: FieldKey) -> Option<Value> {
    use BuiltinField as F;
    match k {
        FieldKey::Builtin(F::Wert) => Some(e.value.clone()),
        FieldKey::Builtin(F::Stärke) => Some(e.strength()),
        FieldKey::Builtin(F::Beginn) => Some(Value::Takt(e.start)),
        FieldKey::Builtin(F::Dauer) => Some(Value::Takt(e.dur)),
        FieldKey::Builtin(F::Ende) => Some(Value::Takt(e.start + e.dur)),
        k => e.field(k).cloned(),
    }
}

/// Wert zur Zeit `t`: Signale lesen, Ereignisse halten, feste Werte gelten überall.
pub fn sample(v: &Value, t: Time) -> Option<Value> {
    match v {
        Value::Sig(s) => s.at(t),
        Value::Events(p) => p.held_at(t).map(|e| e.value),
        v => Some(v.clone()),
    }
}

fn to_pat(v: &Value) -> R<Pat> {
    match v {
        Value::Events(p) => Ok(p.clone()),
        v => Ok(Pat::atom(v.clone())),
    }
}

/// Eine Funktion auf den Wert in jeder Form anwenden: fest, Signal oder Ereignisse.
fn lift1(v: &Value, f: Rc<dyn Fn(&Value) -> R>) -> R {
    match v {
        Value::Events(p) => Ok(Value::Events(p.clone().map_events(move |mut e| {
            e.value = f(&e.value).ok()?;
            Some(e)
        }))),
        Value::Sig(s) => {
            let s = s.clone();
            Ok(Value::Sig(SigV::new(move |t| f(&s.at(t)?).ok())))
        }
        v => f(v),
    }
}

/// Regeln 1 bis 4 für Zweierverknüpfungen.
fn bin(op: Op, a: &Value, b: &Value) -> R {
    match (a, b) {
        (Value::Events(p), _) => {
            let b = b.clone();
            Ok(Value::Events(p.clone().map_events(move |mut e| {
                let y = sample(&b, e.start)?;
                e.value = arith(op, &e.value, &y).ok()?;
                Some(e)
            })))
        }
        (Value::Sig(s), Value::Events(q)) => {
            let (s, q) = (s.clone(), q.clone());
            Ok(Value::Sig(SigV::new(move |t| arith(op, &s.at(t)?, &q.held_at(t)?.value).ok())))
        }
        (x, Value::Events(q)) => {
            let x = x.clone();
            Ok(Value::Events(q.clone().map_events(move |mut e| {
                e.value = arith(op, &x, &e.value).ok()?;
                Some(e)
            })))
        }
        (Value::Sig(s), y) => {
            let (s, y) = (s.clone(), y.clone());
            Ok(Value::Sig(SigV::new(move |t| arith(op, &s.at(t)?, &sample(&y, t)?).ok())))
        }
        (x, Value::Sig(s)) => {
            let (s, x) = (s.clone(), x.clone());
            Ok(Value::Sig(SigV::new(move |t| arith(op, &x, &s.at(t)?).ok())))
        }
        _ => arith(op, a, b),
    }
}

/// Element aus einer Liste; gebrochene Nummern mischen die Nachbarn.
fn choose(l: &ListV, n: &Value) -> R {
    match n {
        Value::Int(i) => l.get(*i).ok_or_else(|| "leere Liste".to_string()),
        Value::Num(x, Dim::NONE) => {
            let (lo, f) = (x.floor(), x.fract());
            let a = l.get(lo as i64).ok_or("leere Liste")?;
            if f == 0.0 {
                return Ok(a);
            }
            let b = l.get(lo as i64 + 1).ok_or("leere Liste")?;
            match (&a, &b) {
                (Value::Num(p, d), Value::Num(q, _)) if *d == Dim::FREQ => Ok(Value::Num(p * (q / p).powf(f), *d)),
                (Value::Num(p, d), Value::Num(q, _)) => Ok(Value::Num(p + (q - p) * f, *d)),
                _ => Ok(a),
            }
        }
        v => Err(format!("wählen: Nummer erwartet, gefunden {}", v.kind())),
    }
}
