//! Ausdrücke auswerten. Verweise laufen nur über IDs.
use crate::arith::{arith, neg, op_of, plain, to_ratio, Op, R};
use crate::audio::{
    add_into, Au, AuV, Buf, ChorusArgs, CompArgs, EqKind, FiltKind, Form, PhaserArgs, Proc, RecCell, ShapeKind, Track,
    SR,
};
use crate::pat::{floor_t, hash01, one, Pat};
use crate::value::{Event, FlowV, FuncV, ListV, ScaleKind, Sect, SigV, Value};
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
    /// Länge des Behälters (Abschnitts), in dem gerade Felder gerechnet werden: `ramp` läuft darüber.
    ambient_len: RefCell<Option<Time>>,
    /// Knotennummer der zuletzt aufgerufenen Eingebauten (Stelle im Text für Zufallsströme)
    sites: HashMap<Id<Node>, u64>,
    /// Nummer des Abschnitts unter gleichen Quelldefinitionen im Ablauf (ab 1), solange er ausgewertet wird
    ambient_instance: RefCell<Option<i64>>,
    /// Verweise auf Definitionen im Kreis (Rückkopplung), solange sie noch gerechnet werden
    recs: RefCell<HashMap<Id<musika_core::Def>, Rc<RecCell>>>,
}

type Args = Vec<(ParamKey, Src)>;

impl Interp {
    pub fn new(project: Project) -> Rc<Interp> {
        let sites = noise_sites(&project);
        Rc::new(Interp {
            project,
            sites,
            cache: RefCell::new(HashMap::new()),
            active: RefCell::new(vec![]),
            ambient_len: RefCell::new(None),
            ambient_instance: RefCell::new(None),
            recs: RefCell::new(HashMap::new()),
        })
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn def_value(self: &Rc<Self>, id: Id<musika_core::Def>) -> R {
        if let Some(v) = self.cache.borrow().get(&id) {
            return Ok(v.clone());
        }
        if self.active.borrow().contains(&id) {
            // Rückbezug: ein vorläufiger Verweis; er wird fertig, wenn die Definition fertig ist
            let cell = self.recs.borrow_mut().entry(id).or_default().clone();
            return Ok(Value::Audio(AuV { node: Rc::new(Au::Rec(cell)), dim: Dim::NONE }));
        }
        let d = self.project.def(id).ok_or("Definition missing")?.clone();
        self.active.borrow_mut().push(id);
        let v = self.eval(&d.body, &Env::default());
        self.active.borrow_mut().pop();
        let v = v?;
        if let Some(cell) = self.recs.borrow_mut().remove(&id) {
            *cell.0.borrow_mut() = au_of(&v).map(|a| a.node);
        }
        self.cache.borrow_mut().insert(id, v.clone());
        Ok(v)
    }

    /// Liest der Ausdruck (auch über Definitionen, auf die er verweist) `instance`?
    fn reads_instance(&self, n: &Node, seen: &mut Vec<Id<musika_core::Def>>) -> bool {
        if matches!(n.expr, Expr::Builtin(musika_core::BuiltinId::Instanz)) {
            return true;
        }
        if let Expr::Def(id) = &n.expr {
            if !seen.contains(id) {
                seen.push(*id);
                if let Some(d) = self.project.def(*id) {
                    if self.reads_instance(&d.body, seen) {
                        return true;
                    }
                }
            }
        }
        n.children().into_iter().any(|c| self.reads_instance(c, seen))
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
                // `length` zuerst: Verläufe (`ramp`) laufen über die Länge des Behälters
                let len_key = FieldKey::Builtin(BuiltinField::Länge);
                let mut out = vec![];
                let mut len = None;
                if let Some((k, v)) = fs.iter().find(|(k, _)| *k == len_key) {
                    let lv = self.eval(v, env)?;
                    len = section_len(&lv);
                    out.push((*k, lv));
                }
                let saved = self.ambient_len.replace(len);
                let res: R<()> = (|| {
                    for (k, v) in fs.iter().filter(|(k, _)| *k != len_key) {
                        out.push((*k, self.eval(v, env)?));
                    }
                    Ok(())
                })();
                *self.ambient_len.borrow_mut() = saved;
                res?;
                // Reihenfolge wie geschrieben
                out.sort_by_key(|(k, _)| fs.iter().position(|(x, _)| x == k));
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
                .ok_or_else(|| "Name not bound".to_string()),
            Expr::Lambda { .. } => Ok(Value::Func(Rc::new(FuncV::Closure(n.clone(), env.clone())))),
            Expr::Block { lets, result } => {
                // Vorläufige Verweise auf alle Namen des Blocks: Rückbezüge (Rückkopplung) lesen sie, bis der
                // Wert fertig ist; danach gilt der echte Wert.
                let cells: Vec<Rc<RecCell>> = lets.iter().map(|_| Rc::default()).collect();
                let mut e = env.clone();
                for (l, c) in lets.iter().zip(&cells) {
                    e = e.with(l.id, Value::Audio(AuV { node: Rc::new(Au::Rec(c.clone())), dim: Dim::NONE }));
                }
                for (l, c) in lets.iter().zip(&cells) {
                    let v = self.eval(&l.value, &e)?;
                    *c.0.borrow_mut() = au_of(&v).map(|a| a.node);
                    e = e.with(l.id, v);
                }
                self.eval(result, &e)
            }
            Expr::Field { of, field } => match self.eval(of, env)? {
                Value::Bundle(b) => {
                    b.iter().find(|(k, _)| k == field).map(|(_, v)| v.clone()).ok_or_else(|| FIELD_MISSING.to_string())
                }
                Value::Flow(fl) => flow_field(&fl, *field),
                v => Err(format!("Field of {}", v.kind())),
            },
            Expr::EventField(k) => {
                let e = env.ev.as_ref().ok_or("Kein Ereignis im Blick")?;
                event_field(e, *k).ok_or_else(|| FIELD_MISSING.to_string())
            }
            Expr::FieldName(_) => Err("Field name as value".into()),
            Expr::Invalid(m) => Err(m.clone()),
            Expr::Call { func, args } => {
                let a: Args = args.iter().map(|a| (a.key, Src::Node(a.value.clone(), env.clone()))).collect();
                match &func.expr {
                    Expr::Builtin(b) => {
                        let site = self.sites.get(&n.id).copied().unwrap_or(0);
                        self.builtin(*b, a, env, site)
                    }
                    _ => {
                        let f = self.eval(func, env)?;
                        self.apply(&f, a, env)
                    }
                }
            }
        }
    }

    fn apply(self: &Rc<Self>, f: &Value, args: Args, env: &Env) -> R {
        let Value::Func(fv) = f else { return Err(format!("{} cannot be called", f.kind())) };
        match &**fv {
            FuncV::Builtin(b) => self.builtin(*b, args, env, 0),
            FuncV::Def(id) => {
                let v = self.def_value(*id)?;
                self.apply(&v, args, env)
            }
            FuncV::Closure(node, cenv) => {
                let Expr::Lambda { params, body } = &node.expr else { return Err("not a lambda".into()) };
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
                            None => return Err(format!("Input `{}` is missing", p.name)),
                        },
                    };
                    e = e.with(p.id, v);
                }
                self.eval(body, &e)
            }
        }
    }

    /// Sekunden je Takt (4/4), aus `tempo` in Schlägen je Minute.
    pub fn bar_secs(self: &Rc<Self>) -> R<f64> {
        let bpm = match self.project.tempo {
            Some(id) => self.def_value(id)?.as_f64().ok_or("tempo must be a number")?,
            None => 120.0,
        };
        Ok(240.0 / bpm)
    }

    /// Wirkung auf Klang oder Spur.
    fn fx(self: &Rc<Self>, input: &Value, f: impl FnOnce(Rc<Au>) -> Au) -> R {
        match input {
            Value::Track(t) => Ok(Value::Track(Rc::new(Track::Fx(t.clone(), Rc::new(f(Rc::new(Au::Input))))))),
            v => {
                let a = au_of(v).ok_or_else(|| format!("{} cannot be read as sound", v.kind()))?;
                Ok(Value::Audio(AuV { node: Rc::new(f(a.node)), dim: a.dim }))
            }
        }
    }

    /// Spielt Ereignisse mit einer Stimme und mischt sie über `n` Abtastwerte.
    pub fn render_play(
        self: &Rc<Self>,
        events: &Pat,
        voice: Option<&Value>,
        n: usize,
        limit: f64,
        bar_s: f64,
        from: f64,
    ) -> Result<Buf, String> {
        use BuiltinField as F;
        let mut mix: Buf = vec![[0.0; 2]; n];
        let total_bars = limit.min(n as f64 / SR) / bar_s;
        let from_i = from.floor() as i64;
        let evs = events
            .query(Span::new(Ratio::from_integer(from_i), Ratio::from_integer(from_i + total_bars.ceil() as i64 + 1)));
        for e in evs {
            let start_s = (e.start.to_f() - from) * bar_s;
            if start_s < 0.0 {
                continue;
            }
            let start_i = (start_s * SR) as usize;
            if start_i >= n || start_s >= limit {
                continue;
            }
            let f = match (voice, &e.value) {
                (Some(v), _) => v.clone(),
                (None, v @ Value::Func(_)) => v.clone(),
                (None, v) => return Err(format!("play without a voice needs functions as values, found {}", v.kind())),
            };
            let mut fields = vec![
                (FieldKey::Builtin(F::Wert), e.value.clone()),
                (FieldKey::Builtin(F::Stärke), e.strength()),
                (FieldKey::Builtin(F::Tor), mk(Au::Gate, Dim::NONE)),
                (FieldKey::Builtin(F::Beginn), Value::Takt(e.start)),
                (FieldKey::Builtin(F::Dauer), Value::Takt(e.dur)),
            ];
            for (k, v) in &e.fields {
                if !fields.iter().any(|(x, _)| x == k) {
                    fields.push((*k, v.clone()));
                }
            }
            let bundle = Value::Bundle(Rc::new(fields));
            let out = self.apply(&f, vec![(ParamKey::Builtin(P::In), Src::Val(bundle))], &Env::default())?;
            let node = match &out {
                Value::List(l) => Rc::new(Au::Sum(l.items.iter().map(rc).collect::<R<Vec<_>>>()?)),
                v => rc(v)?,
            };
            let mut proc = Proc::new(&node, e.start.to_f(), 1.0 / bar_s);
            let gate_n = ((e.dur.to_f() * bar_s * SR) as usize).max(1);
            let room = n - start_i;
            let mut done = 0usize;
            let mut quiet = 0;
            // Echo- und Hallfahnen: erst still, wenn auch die längste Verzögerung vorbei ist
            let need_quiet = 3 + proc.max_delay_samples() / 2048;
            let mut buf: Buf = vec![];
            while done < room {
                let chunk = 2048.min(room - done);
                let part = proc.run_chunk(done, chunk, gate_n, None);
                let peak = part.iter().fold(0.0f64, |m, x| m.max(x[0].abs()).max(x[1].abs()));
                buf.extend(part);
                done += chunk;
                if done > gate_n {
                    quiet = if peak < 1e-5 { quiet + 1 } else { 0 };
                    if quiet >= need_quiet || done > gate_n + (8.0 * SR) as usize {
                        break;
                    }
                }
            }
            add_into(&mut mix, &buf, start_i);
        }
        Ok(mix)
    }

    /// Den Ausgang des Stücks über `secs` Sekunden rendern.
    pub fn render_output(self: &Rc<Self>, secs: f64) -> Result<Buf, String> {
        let id = self.project.output.ok_or("The piece has no `output`")?;
        self.render_def(id, secs)
    }

    /// Eine beliebige Definition als Ausgang rendern (Spur oder Liste von Spuren).
    pub fn render_def(self: &Rc<Self>, id: Id<musika_core::Def>, secs: f64) -> Result<Buf, String> {
        self.render_def_limited(id, secs, secs, 0.0)
    }

    /// Wie `render_def`, aber Ereignisse ab `limit` Sekunden beginnen nicht mehr (Ausklang läuft bis `secs`).
    pub fn render_def_limited(
        self: &Rc<Self>,
        id: Id<musika_core::Def>,
        secs: f64,
        limit: f64,
        from: f64,
    ) -> Result<Buf, String> {
        let bar = self.bar_secs()?;
        let n = (secs * SR) as usize;
        let one = |v: &Value| -> R<Buf> {
            match v {
                Value::Track(t) => t.render(secs, limit, bar, from),
                // ein bloßes Klangsignal (z. B. ein abgehörter Teilausdruck) klingt ab dem Beginn der Strecke
                Value::Audio(a) => Ok(Proc::new(&a.node, from, 1.0 / bar).run(n, n, None)),
                v => Err(format!("`output` holds {}, a track was expected", v.kind())),
            }
        };
        match self.def_value(id)? {
            Value::List(l) if l.items.len() == 2 => {
                let (a, b) = (one(&l.items[0])?, one(&l.items[1])?);
                Ok((0..n).map(|i| [(a[i][0] + a[i][1]) * 0.5, (b[i][0] + b[i][1]) * 0.5]).collect())
            }
            Value::List(l) => {
                let mut acc: Buf = vec![[0.0; 2]; n];
                for v in &l.items {
                    add_into(&mut acc, &one(v)?, 0);
                }
                Ok(acc)
            }
            v => one(&v),
        }
    }

    /// Mono-Klang von Takt `from_bar` an für `secs` Sekunden (Spur, Klangsignal oder Liste davon). Die Sonden
    /// rechnen damit einmal je Takt und schneiden ihre Fenster daraus.
    pub fn sound_buffer(self: &Rc<Self>, v: &Value, from_bar: f64, secs: f64) -> Result<Vec<f64>, String> {
        let bar = self.bar_secs()?;
        let from = from_bar.floor().max(0.0);
        let n = (secs * SR) as usize;
        let one = |v: &Value| -> R<Buf> {
            match v {
                Value::Track(t) => t.render(secs, secs, bar, from),
                Value::Audio(a) => {
                    let mut p = Proc::new(&a.node, from, 1.0 / bar);
                    Ok(p.run(n, n, None))
                }
                v => Err(format!("{} has no sound", v.kind())),
            }
        };
        let buf = match v {
            Value::List(l) => {
                let mut acc: Buf = vec![[0.0; 2]; n];
                for item in &l.items {
                    add_into(&mut acc, &one(item)?, 0);
                }
                acc
            }
            v => one(v)?,
        };
        Ok((0..n).map(|i| buf.get(i).map_or(0.0, |s| 0.5 * (s[0] + s[1]))).collect())
    }

    /// Fenster von `len` Abtastwerten, `pre` Sekunden vor der Marke `at_bars` (Takte), aus `sound_buffer`.
    pub fn sound_window(self: &Rc<Self>, v: &Value, at_bars: f64, pre: f64, len: usize) -> Result<Vec<f64>, String> {
        let bar = self.bar_secs()?;
        let from = at_bars.floor().max(0.0);
        let off = (((at_bars - from) * bar - pre).max(0.0) * SR) as usize;
        let buf = self.sound_buffer(v, from, (off + len) as f64 / SR + 0.001)?;
        Ok(buf[off..off + len].to_vec())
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
        self.arg(args, p)?.ok_or_else(|| format!("Input `{}` is missing", p.label()))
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

    fn builtin(self: &Rc<Self>, b: BuiltinId, args: Args, env: &Env, site: u64) -> R {
        let _ = env;
        use BuiltinId as B;
        if let Some(op) = op_of(b) {
            let x = self.need(&args, P::In)?;
            let y = self.need(&args, P::B)?;
            return bin(op, &x, &y);
        }
        if matches!(
            b,
            B::Tiefpass
                | B::Hochpass
                | B::Bandpass
                | B::Kerbe
                | B::Allpass
                | B::Equalizer
                | B::Tiefregal
                | B::Hochregal
                | B::Glätten
                | B::Hall
                | B::Echo
                | B::Verzögerung
                | B::Chor
                | B::Phaser
                | B::Begrenzen
                | B::Pan
                | B::Sättigen
                | B::Verzerren
                | B::Falten
                | B::Stufen
                | B::Abtastrate
        ) {
            if let Some(Value::List(l)) = self.arg(&args, P::In)? {
                let mut out = vec![];
                for item in &l.items {
                    let a2: Args = args
                        .iter()
                        .map(|(k, s)| {
                            if *k == ParamKey::Builtin(P::In) {
                                (*k, Src::Val(item.clone()))
                            } else {
                                (*k, s.clone())
                            }
                        })
                        .collect();
                    out.push(self.builtin(b, a2, env, site)?);
                }
                return Ok(Value::list(out));
            }
        }
        match b {
            B::Sinus | B::Säge | B::Dreieck => {
                let f = rc(&self.need(&args, P::Frequenz)?)?;
                let form = match b {
                    B::Sinus => Form::Sin,
                    B::Säge => Form::Saw,
                    _ => Form::Tri,
                };
                Ok(mk(Au::Osc(form, f), Dim::NONE))
            }
            B::Rechteck => {
                let w = match self.arg(&args, P::Breite)? {
                    Some(v) => plain_num(&v, "breite")?,
                    None => 0.5,
                };
                match self.arg(&args, P::Frequenz)? {
                    Some(f) => Ok(mk(Au::Osc(Form::Rect(w), rc(&f)?), Dim::NONE)),
                    None => Ok(Value::Form(Form::Rect(w))),
                }
            }
            B::Oszillator => {
                let f = rc(&self.need(&args, P::Frequenz)?)?;
                let form = match self.need(&args, P::Form)? {
                    Value::Form(f) => f,
                    Value::Func(fv) => match &*fv {
                        FuncV::Builtin(B::Sinus) => Form::Sin,
                        FuncV::Builtin(B::Säge) => Form::Saw,
                        FuncV::Builtin(B::Dreieck) => Form::Tri,
                        FuncV::Builtin(B::Rechteck) => Form::Rect(0.5),
                        _ => return Err("oszillator: unbekannte Form".into()),
                    },
                    v => return Err(format!("oscillator: shape expected, found {}", v.kind())),
                };
                Ok(mk(Au::Osc(form, f), Dim::NONE))
            }
            B::Rauschen | B::Wandern => {
                // ohne `seed` hat jede Stelle im Text ihren eigenen festen Strom (aus der Knotennummer)
                let (seed, fixed) = match self.arg(&args, P::Saat)? {
                    Some(v) => (v.as_f64().ok_or("seed must be a number")?.to_bits(), true),
                    None => (site, false),
                };
                if b == B::Rauschen {
                    return Ok(mk(Au::Noise(seed, fixed), Dim::NONE));
                }
                let rate = match self.arg(&args, P::Rate)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(1.0)),
                };
                Ok(mk(Au::Wander(rate, seed, fixed), Dim::NONE))
            }
            B::Abfall => {
                let t = rc(&self.need(&args, P::Zeit)?)?;
                let g = match self.arg(&args, P::Tor)? {
                    Some(g) => rc(&g)?,
                    None => Rc::new(Au::Gate),
                };
                Ok(mk(Au::Abfall(t, g), Dim::NONE))
            }
            B::Adsr => {
                let g = |p: P| -> R<Rc<Au>> { rc(&self.need(&args, p)?) };
                Ok(mk(
                    Au::Adsr { gate: g(P::Tor)?, a: g(P::An)?, d: g(P::Ab)?, s: g(P::Halten)?, r: g(P::Release)? },
                    Dim::NONE,
                ))
            }
            B::Glätten => {
                let t = rc(&self.need(&args, P::Zeit)?)?;
                // ohne `start` beginnt die Glättung beim ersten Eingangswert (richtig für Steuerwerte)
                let s0 = match self.arg(&args, P::Start)? {
                    None => None,
                    Some(Value::Int(i)) => Some(i as f64),
                    Some(Value::Num(x, _)) => Some(x),
                    Some(v) => return Err(format!("smooth: `start` expects a number, found {}", v.kind())),
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Smooth(x, t, s0))
            }
            B::Tiefpass | B::Hochpass | B::Bandpass | B::Kerbe => {
                let c = rc(&self.need(&args, P::Grenze)?)?;
                let q = match self.arg(&args, P::Güte)? {
                    Some(q) => rc(&q)?,
                    None => Rc::new(Au::Const(0.707)),
                };
                let kind = match b {
                    B::Tiefpass => FiltKind::Lp,
                    B::Hochpass => FiltKind::Hp,
                    B::Bandpass => FiltKind::Bp,
                    _ => FiltKind::Notch,
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Filt(kind, x, c, q))
            }
            B::Allpass | B::Equalizer | B::Tiefregal | B::Hochregal => {
                let c = rc(&self.need(&args, P::Grenze)?)?;
                let default_q = if b == B::Allpass { 0.7 } else { 1.0 };
                let q = match self.arg(&args, P::Güte)? {
                    Some(q) => rc(&q)?,
                    None => Rc::new(Au::Const(default_q)),
                };
                let g = match self.arg(&args, P::Gewinn)? {
                    Some(g) => rc(&g)?,
                    None => Rc::new(Au::Const(0.0)),
                };
                let kind = match b {
                    B::Allpass => EqKind::Allpass,
                    B::Equalizer => EqKind::Peak,
                    B::Tiefregal => EqKind::Low,
                    _ => EqKind::High,
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Eq(kind, x, c, q, g))
            }
            B::PegelFn => {
                let t = |p: P, d: f64| -> R<Rc<Au>> {
                    Ok(match self.arg(&args, p)? {
                        Some(v) => rc(&v)?,
                        None => Rc::new(Au::Const(d)),
                    })
                };
                let (a, d) = (t(P::An, 0.005)?, t(P::Ab, 0.1)?);
                self.fx(&self.need(&args, P::In)?, |x| Au::Level(x, a, d))
            }
            B::Kompressor => {
                let t = |p: P, d: f64| -> R<Rc<Au>> {
                    Ok(match self.arg(&args, p)? {
                        Some(v) => rc(&v)?,
                        None => Rc::new(Au::Const(d)),
                    })
                };
                let side = self.arg(&args, P::Seite)?;
                let input = self.need(&args, P::In)?;
                // Sidechain mit einer Spur: beide Spuren werden gerendert, die zweite speist `Au::Input2`
                let side_track = match (&side, &input) {
                    (Some(Value::Track(s)), Value::Track(_)) => Some(s.clone()),
                    (Some(Value::Track(_)), _) => {
                        return Err("compressor: a track as `side` needs a track as `in`".into());
                    }
                    _ => None,
                };
                let side = match &side {
                    Some(Value::Track(_)) => Some(Rc::new(Au::Input2)),
                    Some(s) => Some(rc(s)?),
                    None => None,
                };
                let (threshold, ratio, attack, release, knee, makeup) = (
                    t(P::Schwelle, -18.0)?,
                    t(P::Verhältnis, 4.0)?,
                    t(P::An, 0.005)?,
                    t(P::Release, 0.1)?,
                    t(P::Knie, 6.0)?,
                    t(P::Nachpegel, 0.0)?,
                );
                let build = |x: Rc<Au>| {
                    Au::Comp(Box::new(CompArgs {
                        side: side.unwrap_or_else(|| x.clone()),
                        x,
                        threshold,
                        ratio,
                        attack,
                        release,
                        knee,
                        makeup,
                    }))
                };
                match (&input, side_track) {
                    (Value::Track(t), Some(st)) => {
                        Ok(Value::Track(Rc::new(Track::Fx2(t.clone(), st, Rc::new(build(Rc::new(Au::Input)))))))
                    }
                    _ => self.fx(&input, build),
                }
            }
            B::Breite => {
                let a = match self.arg(&args, P::Anteil)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(1.0)),
                };
                let input = self.need(&args, P::In)?;
                // ein Paar aus `pan`: Mitte/Seite über Rechenknoten; sonst auf dem Stereobild des Graphen
                if let Value::List(l) = &input {
                    if let [lv, rv] = l.items.as_slice() {
                        let (l, r) = (rc(lv)?, rc(rv)?);
                        let n = Dim::NONE;
                        let bin = |op, x: &Rc<Au>, y: &Rc<Au>| Rc::new(Au::Bin(op, x.clone(), n, y.clone(), n));
                        let half = Rc::new(Au::Const(0.5));
                        let mid = bin(Op::Mul, &bin(Op::Add, &l, &r), &half);
                        let side = bin(Op::Mul, &bin(Op::Mul, &bin(Op::Sub, &l, &r), &half), &a);
                        return Ok(Value::list(vec![
                            mk(Au::Bin(Op::Add, mid.clone(), n, side.clone(), n), n),
                            mk(Au::Bin(Op::Sub, mid, n, side, n), n),
                        ]));
                    }
                }
                self.fx(&input, |x| Au::Width(x, a))
            }
            B::Sättigen | B::Verzerren | B::Falten => {
                let (kind, default_drive) = match b {
                    B::Sättigen => (ShapeKind::Tanh, 0.0),
                    B::Verzerren => (ShapeKind::Hard, 12.0),
                    _ => (ShapeKind::Fold, 6.0),
                };
                if self.arg(&args, P::Form)?.is_some() {
                    return Err("saturate: custom shapes are not built yet; leave out `shape`".into());
                }
                let d = match self.arg(&args, P::Antrieb)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(default_drive)),
                };
                // `distort` gleicht den Pegel im Abtastwert um die halbe Vorverstärkung aus (im Knoten)
                self.fx(&self.need(&args, P::In)?, |x| Au::Shape(kind, x, d))
            }
            B::Stufen => {
                let n = match self.arg(&args, P::Anzahl)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(16.0)),
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Crush(x, n))
            }
            B::Abtastrate => {
                let f = match self.arg(&args, P::Frequenz)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(8000.0)),
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Resample(x, f))
            }
            B::Pan => {
                let l = rc(&self.need(&args, P::Lage)?)?;
                self.fx(&self.need(&args, P::In)?, |x| Au::Pan(x, l))
            }
            B::Hall => {
                let size = match self.arg(&args, P::Größe)? {
                    Some(v) => plain_num(&v, "size")?,
                    None => 0.7,
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Hall(x, size))
            }
            B::Echo => {
                let bar = self.bar_secs()?;
                let secs = match self.arg(&args, P::Abstand)? {
                    Some(v) => lim(to_secs(&v, bar)?, 0.001, 10.0, "echo-gap", "An echo gap", "s"),
                    None => bar * 0.1875,
                };
                // Rückgabe ab 1 würde ohne Grenze aufschaukeln.
                let fb: Rc<Au> = match self.arg(&args, P::Rückgabe)? {
                    Some(Value::Sig(g)) => Rc::new(Au::Ctl(g)),
                    Some(v) => {
                        Rc::new(Au::Const(lim(to_gain(&v)?, -0.99, 0.99, "echo-feedback", "An echo feedback", "")))
                    }
                    None => Rc::new(Au::Const(0.4)),
                };
                self.fx(&self.need(&args, P::In)?, |x| Au::Echo { x, secs, fb: fb.clone() })
            }
            B::Gain => {
                let input = self.need(&args, P::In)?;
                let level = self.need(&args, P::Pegel)?;
                let factor = match &level {
                    Value::Sig(g) => {
                        let g = g.clone();
                        Value::Sig(SigV::new(move |t| to_gain(&g.at(t)?).ok().map(plain)))
                    }
                    v => plain(to_gain(v)?),
                };
                bin(Op::Mul, &input, &factor)
            }
            B::ZuDb => {
                let db = |v: &Value| -> R {
                    let x = v.as_f64().ok_or("to_db needs a number")?;
                    if x <= 0.0 {
                        return Err("to_db needs a factor above zero".into());
                    }
                    Ok(Value::Num(20.0 * x.log10(), Dim::Level))
                };
                match self.need(&args, P::In)? {
                    Value::Sig(g) => Ok(Value::Sig(SigV::new(move |t| db(&g.at(t)?).ok()))),
                    v => db(&v),
                }
            }
            B::Integral => {
                let input = self.need(&args, P::In)?;
                let a = au_of(&input).ok_or_else(|| format!("integral needs a signal, found {}", input.kind()))?;
                let start = match self.arg(&args, P::Start)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(0.0)),
                };
                let dim = match Dim::times(a.dim, Dim::TIME) {
                    Some(d) => d,
                    None if a.node.has_rec() => Dim::NONE,
                    None => return Err("integral: the unit of the input cannot be integrated".into()),
                };
                Ok(mk(Au::Integral(a.node, start), dim))
            }
            B::Verzögerung => {
                let bar = self.bar_secs()?;
                let tv = self.need(&args, P::Zeit)?;
                // feste Zeit: Puffer genau so lang; ein Verlauf darf bis 0.5 s reichen
                let max = match &tv {
                    Value::Num(..) | Value::Takt(_) => {
                        lim(to_secs(&tv, bar)?, 0.0, 10.0, "delay-time", "A delay time", "s")
                    }
                    _ => 0.5,
                };
                let t = match &tv {
                    Value::Takt(_) => Rc::new(Au::Const(to_secs(&tv, bar)?)),
                    _ => rc(&tv)?,
                };
                self.fx(&self.need(&args, P::In)?, |x| {
                    if x.has_rec() {
                        Au::DelayLoop(x, t, max)
                    } else {
                        Au::Delay(x, t, max)
                    }
                })
            }
            B::Chor => {
                let bar = self.bar_secs()?;
                let secs = |v: Option<Value>, d: f64| -> R<f64> {
                    Ok(match v {
                        Some(v) => lim(to_secs(&v, bar)?, 0.0, 0.5, "chorus-time", "A chorus time", "s"),
                        None => d,
                    })
                };
                let depth = secs(self.arg(&args, P::Tiefe)?, 0.004)?;
                let delay = secs(self.arg(&args, P::Vorlauf)?, 0.015)?;
                let voices = match self.arg(&args, P::Stimmen)? {
                    Some(Value::Int(n)) if (1..=16).contains(&n) => n as usize,
                    Some(_) => return Err("chorus: voices must be a whole number from 1 to 16".into()),
                    None => 3,
                };
                let rate = match self.arg(&args, P::Rate)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(0.8)),
                };
                let mix = match self.arg(&args, P::Mix)? {
                    Some(v) => rc(&v)?,
                    None => Rc::new(Au::Const(0.5)),
                };
                self.fx(&self.need(&args, P::In)?, |x| {
                    Au::Chorus(Box::new(ChorusArgs { x, rate, mix, depth, delay, voices }))
                })
            }
            B::Phaser => {
                let au = |v: Option<Value>, d: f64| -> R<Rc<Au>> {
                    Ok(match v {
                        Some(v) => rc(&v)?,
                        None => Rc::new(Au::Const(d)),
                    })
                };
                let rate = au(self.arg(&args, P::Rate)?, 0.4)?;
                let center = au(self.arg(&args, P::Mitte)?, 800.0)?;
                let fb = au(self.arg(&args, P::Rückgabe)?, 0.5)?;
                let mix = au(self.arg(&args, P::Mix)?, 0.5)?;
                let depth = match self.arg(&args, P::Tiefe)? {
                    Some(Value::Num(x, Dim::Interval)) => x,
                    Some(_) => return Err("phaser: depth must be an interval like `2 oct`".into()),
                    None => 24.0,
                };
                let stages = match self.arg(&args, P::Stufenzahl)? {
                    Some(Value::Int(n)) if (1..=24).contains(&n) => n as usize,
                    Some(_) => return Err("phaser: stages must be a whole number from 1 to 24".into()),
                    None => 4,
                };
                self.fx(&self.need(&args, P::In)?, |x| {
                    Au::Phaser(Box::new(PhaserArgs { x, rate, center, fb, mix, depth, stages }))
                })
            }
            B::Begrenzen => self.fx(&self.need(&args, P::In)?, Au::Limit),
            B::Summe => match self.need(&args, P::In)? {
                Value::List(l) => {
                    if l.items.iter().all(|v| matches!(v, Value::Track(_))) && !l.items.is_empty() {
                        let ts = l
                            .items
                            .iter()
                            .map(|v| if let Value::Track(t) = v { t.clone() } else { unreachable!() })
                            .collect();
                        Ok(Value::Track(Rc::new(Track::Sum(ts))))
                    } else if l.items.iter().all(|v| rc(v).is_ok() && !matches!(v, Value::Int(_) | Value::Num(..)))
                        && !l.items.is_empty()
                    {
                        let nodes: R<Vec<Rc<Au>>> = l.items.iter().map(rc).collect();
                        Ok(mk(Au::Sum(nodes?), Dim::NONE))
                    } else {
                        let mut acc = plain(0.0);
                        for v in &l.items {
                            acc = bin(Op::Add, &acc, v)?;
                        }
                        Ok(acc)
                    }
                }
                v => Err(format!("sum needs a list, found {}", v.kind())),
            },
            B::Auslösen => {
                let Value::Events(p) = self.need(&args, P::In)? else {
                    return Err("trigger needs events".into());
                };
                let Value::Audio(k) = self.need(&args, P::Kurve)? else {
                    return Err("trigger needs a curve made of sound".into());
                };
                let bar = self.bar_secs()?;
                let mut proc = Proc::new(&k.node, 0.0, 1.0 / bar);
                let table: Vec<f64> =
                    proc.run((4.0 * SR) as usize, (4.0 * SR) as usize, None).iter().step_by(44).map(|x| x[0]).collect();
                Ok(Value::Sig(SigV::new(move |t| {
                    let Some(e) = p.held_at(t) else { return Some(plain(0.0)) };
                    let tau = (t - e.start).to_f() * bar;
                    Some(plain(table.get((tau * 1000.0) as usize).or(table.last()).copied().unwrap_or(0.0)))
                })))
            }
            B::Spielen => {
                let Value::Events(p) = self.need(&args, P::In)? else {
                    return Err("spielen braucht Ereignisse".into());
                };
                let voice = self.arg(&args, P::Stimme)?;
                // ein Akkord (Liste) spielt jedes Element als eigene Stimme
                let p = Pat::new(move |span, out| {
                    for e in p.query(span) {
                        match &e.value {
                            Value::List(l) => out.extend(l.items.iter().map(|x| {
                                let mut e2 = e.clone();
                                e2.value = x.clone();
                                e2
                            })),
                            _ => out.push(e),
                        }
                    }
                });
                Ok(Value::Track(Rc::new(Track::Play { events: p, voice, interp: self.clone() })))
            }
            B::Neg => lift1(&self.need(&args, P::In)?, Rc::new(neg)),
            B::Dorisch => Ok(Value::Scale(ScaleKind::Dorisch)),
            B::Mixolydisch => Ok(Value::Scale(ScaleKind::Mixolydisch)),
            B::Phrygisch => Ok(Value::Scale(ScaleKind::Phrygisch)),
            B::Lydisch => Ok(Value::Scale(ScaleKind::Lydisch)),
            B::Dur => Ok(Value::Scale(ScaleKind::Dur)),
            B::Moll => Ok(Value::Scale(ScaleKind::Moll)),
            B::PentatonikDur => Ok(Value::Scale(ScaleKind::PentatonikDur)),
            B::PentatonikMoll => Ok(Value::Scale(ScaleKind::PentatonikMoll)),
            B::Pi => Ok(plain(std::f64::consts::PI)),
            B::Regler => self.need(&args, P::Vorgabe),
            B::Skala => {
                let g = self.need(&args, P::Grundton)?;
                let Value::Scale(k) = self.need(&args, P::Art)? else { return Err("Scale kind expected".into()) };
                let Value::Num(f, Dim::FREQ) = g else { return Err("Grundton muss a frequency sein".into()) };
                let items = k.intervals().iter().map(|s| Value::Num(f * 2f64.powf(s / 12.0), Dim::FREQ)).collect();
                Ok(Value::List(Rc::new(ListV { items, step_semitones: Some(12.0) })))
            }
            B::Zufall => {
                let seed = self.need(&args, P::Saat)?.as_f64().ok_or("seed must be a number")? as u64;
                Ok(Value::Sig(SigV::new(move |t| Some(plain(hash01(seed, t, 0))))))
            }
            B::BehälterLänge => {
                let len = (*self.ambient_len.borrow()).unwrap_or_else(one);
                Ok(Value::Sig(SigV::new(move |_| Some(Value::Takt(len)))))
            }
            B::Instanz => {
                let k = *self.ambient_instance.borrow();
                Ok(Value::Sig(SigV::new(move |t| Some(Value::Int(k.unwrap_or(floor_t(t) + 1))))))
            }
            B::Länge => match self.need(&args, P::In)? {
                Value::List(l) => Ok(Value::Int(l.items.len() as i64)),
                v => Err(format!("count needs a list, found {}", v.kind())),
            },
            B::Fortschritt => {
                let len = *self.ambient_len.borrow();
                Ok(Value::Sig(SigV::new(move |t| Some(plain(progress_at(len, t))))))
            }
            B::Rampe => {
                let (v, w) = (self.need(&args, P::Von)?, self.need(&args, P::Bis)?);
                let (v, w) = (v.as_f64().ok_or("ramp needs numbers")?, w.as_f64().ok_or("ramp needs numbers")?);
                let len = *self.ambient_len.borrow();
                // `ramp(a, b)` ist `a + (b - a) * progress`
                Ok(Value::Sig(SigV::new(move |t| Some(plain(v + (w - v) * progress_at(len, t))))))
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
                // Fehlt dem Ereignis das Feld (`e.accent | fallback(0.5)`), gilt die Vorgabe
                let x = match self.need(&args, P::In) {
                    Err(m) if m == FIELD_MISSING => return self.need(&args, P::Vorgabe),
                    x => x?,
                };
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
                    v => Err(format!("if needs a truth value, found: {}", v.kind())),
                }
            }
            B::Tonhöhe => {
                // `pick` über die Tonart, danach der Versatz des Vorzeichens in Halbtönen
                let remap: Args = args
                    .iter()
                    .map(|(k, s)| {
                        let k = match k {
                            ParamKey::Builtin(P::In) => ParamKey::Builtin(P::Nummer),
                            ParamKey::Builtin(P::Tonart) => ParamKey::Builtin(P::Aus),
                            k => *k,
                        };
                        (k, s.clone())
                    })
                    .collect();
                let v = self.builtin(B::Wählen, remap, env, 0)?;
                let key = FieldKey::Builtin(BuiltinField::Versatz);
                match v {
                    Value::Events(p) => Ok(Value::Events(p.map_events(move |mut e| {
                        let k = e.field(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
                        if k != 0.0 {
                            let f = 2f64.powf(k / 12.0);
                            let up = |v: &Value| match v {
                                Value::Num(x, d) => Value::Num(x * f, *d),
                                v => v.clone(),
                            };
                            e.value = match &e.value {
                                Value::List(l) => Value::List(Rc::new(ListV {
                                    items: l.items.iter().map(up).collect(),
                                    step_semitones: l.step_semitones,
                                })),
                                v => up(v),
                            };
                        }
                        Some(e)
                    }))),
                    v => Ok(v),
                }
            }
            B::Wählen => {
                let n = self.need(&args, P::Nummer)?;
                match self.need(&args, P::Aus)? {
                    Value::List(l) => lift1(&n, Rc::new(move |v| choose_any(&l, v))),
                    // zeitveränderliche Liste (Tonart im Ablauf): gelesen wird zur Zeit der Nummer
                    held @ (Value::Sig(_) | Value::Events(_)) => lift_t(
                        &n,
                        Rc::new(move |v, t| {
                            let Some(Value::List(l)) = sample(&held, t) else {
                                return Err("no list at this time".into());
                            };
                            choose_any(&l, v)
                        }),
                    ),
                    _ => Err("pick needs a list".into()),
                }
            }
            B::Folge => {
                let Value::List(l) = self.need(&args, P::Liste)? else { return Err("sequence needs a list".into()) };
                if l.items.first().is_some_and(|v| matches!(v, Value::Bundle(_))) {
                    let labels: Vec<Option<FieldKey>> = match Self::raw(&args, P::Liste) {
                        Some(Src::Node(n, _)) => match musika_core::check::flow_source(n) {
                            Some((items, _)) => items
                                .iter()
                                .map(|i| {
                                    i.label.or_else(|| musika_core::check::implicit_label(&self.project, &i.value))
                                })
                                .collect(),
                            None => vec![],
                        },
                        _ => vec![],
                    };
                    // `instance`: Abschnitte, die es lesen, werden je Vorkommen einer Quelldefinition neu ausgewertet
                    let mut items = l.items.clone();
                    if let Some(Src::Node(n, _)) = Self::raw(&args, P::Liste) {
                        if let Some((src, _)) = musika_core::check::flow_source(n) {
                            let mut seen: std::collections::HashMap<Id<musika_core::Def>, i64> = Default::default();
                            for (i, it) in src.iter().enumerate().take(items.len()) {
                                let Expr::Def(id) = &it.value.expr else { continue };
                                let k = seen.entry(*id).or_insert(0);
                                *k += 1;
                                let Some(def) = self.project.def(*id).cloned() else { continue };
                                if self.reads_instance(&def.body, &mut vec![*id]) {
                                    let saved = self.ambient_instance.replace(Some(*k));
                                    let v = self.eval(&def.body, &Env::default());
                                    *self.ambient_instance.borrow_mut() = saved;
                                    items[i] = v?;
                                }
                            }
                        }
                    }
                    return build_flow(&items, &labels);
                }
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
                let f = self.need(&args, P::Faktor)?.as_f64().ok_or("factor must be a number")?;
                if f <= 0.0 {
                    return Err("factor must be greater than zero".into());
                }
                let f = if b == B::Schnell { to_ratio(f) } else { to_ratio(f).recip() };
                match x {
                    Value::Events(p) => Ok(Value::Events(p.fast(f))),
                    Value::Sig(s) => Ok(Value::Sig(SigV::new(move |t| s.at(t * f)))),
                    v => Ok(v),
                }
            }
            B::Schwung | B::Vermenschlichen | B::Raster => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("needs events".into()) };
                let bar = self.bar_secs()?;
                let steps = p.steps();
                let out = match b {
                    B::Schwung => {
                        let amount = match self.arg(&args, P::Anteil)? {
                            Some(v) => plain_num(&v, "amount")?,
                            None => 0.5,
                        };
                        if !(0.1..=0.9).contains(&amount) {
                            return Err("swing: amount must be between 10 % and 90 %".into());
                        }
                        let div = match self.arg(&args, P::Teilung)? {
                            Some(v) => time_of(&v)?,
                            None => Ratio::new(1, 8),
                        };
                        if div <= Ratio::from_integer(0) {
                            return Err("swing: division must be greater than zero".into());
                        }
                        let a = Ratio::new((amount * 10000.0).round() as i64, 10000);
                        let pair = div * Ratio::from_integer(2);
                        // Zeitverzerrung je Paar: 0..0,5 wird auf 0..a gestreckt, 0,5..1 auf a..1 (auch für das Ende)
                        let warp = move |t: Time| {
                            let c = (t / pair).floor();
                            let p = t / pair - c;
                            let half = Ratio::new(1, 2);
                            let q = if p < half {
                                p * (a / half)
                            } else {
                                a + (p - half) * ((Ratio::from_integer(1) - a) / half)
                            };
                            (c + q) * pair
                        };
                        retime(p, pair, move |e| {
                            let (s, z) = (warp(e.start), warp(e.start + e.dur));
                            (s, z - s)
                        })
                    }
                    B::Vermenschlichen => {
                        let secs = match self.arg(&args, P::Zeit)? {
                            Some(v) => to_secs(&v, bar)?,
                            None => 0.01,
                        };
                        let strength = match self.arg(&args, P::Stärke)? {
                            Some(v) => plain_num(&v, "strength")?,
                            None => 0.1,
                        };
                        let seed = self.arg(&args, P::Saat)?.and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
                        let max = to_ratio(secs / bar);
                        let key = FieldKey::Builtin(BuiltinField::Stärke);
                        // Dreiecksverteilung: Mittel zweier gleichverteilter Würfe; die Würfel hängen an Seed, Beginn
                        // und der Nummer unter gleichzeitigen Ereignissen
                        let tri = move |t: Time, n: u64, salt: u64| {
                            (hash01(seed, t, salt + 2 * n) + hash01(seed, t, salt + 2 * n + 1)) - 1.0
                        };
                        let shifted = Pat::new(move |span, out| {
                            let mut tmp = vec![];
                            (p.0)(Span::new(span.start - max, span.end + max), &mut tmp);
                            for (mut e, n) in number_by_start(tmp) {
                                let d = to_ratio(tri(e.start, n, 10) * secs / bar);
                                let r = 1.0 + tri(e.start, n, 100) * strength;
                                let old = e.field(key).and_then(|v| v.as_f64()).unwrap_or(1.0);
                                e.set(key, plain((old * r).max(0.0)));
                                e.start += d;
                                if span.contains(e.start) {
                                    out.push(e);
                                }
                            }
                        });
                        shifted
                    }
                    _ => {
                        let div = match self.arg(&args, P::Teilung)? {
                            Some(v) => time_of(&v)?,
                            None => Ratio::new(1, 16),
                        };
                        if div <= Ratio::from_integer(0) {
                            return Err("grid: division must be greater than zero".into());
                        }
                        let amount = match self.arg(&args, P::Anteil)? {
                            Some(v) => lim(plain_num(&v, "amount")?, 0.0, 1.0, "grid-amount", "A grid amount", ""),
                            None => 1.0,
                        };
                        let am = Ratio::new((amount * 10000.0).round() as i64, 10000);
                        retime(p, div, move |e| {
                            let to = (e.start / div + Ratio::new(1, 2)).floor() * div;
                            (e.start + (to - e.start) * am, e.dur)
                        })
                    }
                };
                Ok(Value::Events(out.with_steps(steps)))
            }
            B::Manchmal => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("sometimes needs events".into()) };
                let pr = self.need(&args, P::P)?;
                let seed = self.arg(&args, P::Saat)?.and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
                let f = self.need(&args, P::F)?;
                // die Würfel hängen an Seed, Beginn und der Nummer unter gleichzeitigen Ereignissen
                let pick = |p: Pat, pr: Value, want: bool| {
                    Pat::new(move |span, out| {
                        let mut tmp = vec![];
                        (p.0)(span, &mut tmp);
                        for (e, n) in number_by_start(tmp) {
                            let q = sample(&pr, e.start).and_then(|v| v.as_f64()).unwrap_or(0.0);
                            if (hash01(seed, e.start, 5 + 2 * n) < q) == want {
                                out.push(e);
                            }
                        }
                    })
                };
                let chosen = pick(p.clone(), pr.clone(), true);
                let rest = pick(p, pr, false);
                let Value::Events(g) = self.call1(&f, Value::Events(chosen))? else {
                    return Err("sometimes: f must yield events".into());
                };
                Ok(Value::Events(Pat::stack(vec![rest, g])))
            }
            B::Ausschnitt => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("slice needs events".into()) };
                let (from, to) = (time_of(&self.need(&args, P::Von)?)?, time_of(&self.need(&args, P::Bis)?)?);
                if to <= from {
                    return Err("slice: `to` must be after `from`".into());
                }
                let len = to - from;
                Ok(Value::Events(Pat::new(move |span, out| {
                    let mut inner = vec![];
                    (p.0)(Span::new(from, to), &mut inner);
                    let first = (span.start / len).floor().to_integer();
                    let last = (span.end / len).ceil().to_integer();
                    for c in first..last {
                        let off = Ratio::from_integer(c) * len;
                        for e in inner.iter().filter(|e| e.start >= from && e.start < to) {
                            let start = e.start - from + off;
                            let end = (e.start + e.dur).min(to) - from + off;
                            if span.contains(start) {
                                out.push(Event { start, dur: end - start, ..e.clone() });
                            }
                        }
                    }
                })))
            }
            B::Fenster => {
                let x = self.need(&args, P::Verlauf)?;
                lift1(
                    &x,
                    Rc::new(|v| {
                        let p = v.as_f64().ok_or("window needs a number")?;
                        // Hann-Fenster über 0 bis 1, außerhalb 0
                        Ok(plain(if (0.0..=1.0).contains(&p) {
                            0.5 * (1.0 - (std::f64::consts::TAU * p).cos())
                        } else {
                            0.0
                        }))
                    }),
                )
            }
            B::Lfo => {
                let f = self.need(&args, P::Frequenz)?;
                let bar = self.bar_secs()?;
                let shape = match self.arg(&args, P::Form)? {
                    Some(Value::Func(f)) => match &*f {
                        FuncV::Builtin(b) => *b,
                        _ => return Err("lfo: shape must be sine, triangle, saw or square".into()),
                    },
                    Some(_) => return Err("lfo: shape must be sine, triangle, saw or square".into()),
                    None => B::Sinus,
                };
                // feste Frequenz (der Prüfer lässt nichts anderes zu): Phase = Zeit in Sekunden mal Frequenz
                let hz =
                    sample(&f, Ratio::from_integer(0)).and_then(|v| v.as_f64()).ok_or("lfo: frequency not readable")?;
                Ok(Value::Sig(SigV::new(move |t| {
                    let ph = (t.to_f() * bar * hz).rem_euclid(1.0);
                    let v = match shape {
                        B::Säge => ph,
                        B::Dreieck => 1.0 - (2.0 * ph - 1.0).abs(),
                        B::Rechteck => f64::from(ph < 0.5),
                        _ => 0.5 - 0.5 * (std::f64::consts::TAU * ph).cos(),
                    };
                    Some(plain(v))
                })))
            }
            B::Akkordlage => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("voice_lead needs events".into()) };
                let around = match self.arg(&args, P::Umgebung)? {
                    Some(v) => Some(v.as_f64().ok_or("around must be a frequency")?),
                    None => None,
                };
                Ok(Value::Events(Pat::new(move |span, out| {
                    // gerechnet ab Beginn: jeder Akkord hängt am Ergebnis des vorigen
                    let mut all = vec![];
                    (p.0)(Span::new(Ratio::from_integer(0), span.end), &mut all);
                    all.sort_by_key(|e| e.start);
                    let mut prev: Option<Vec<f64>> = None;
                    for e in all {
                        let Value::List(l) = &e.value else { continue };
                        let tones: Vec<f64> = l.items.iter().filter_map(|v| v.as_f64()).collect();
                        let center = match (&prev, around) {
                            (Some(pv), _) => Some(pv.iter().map(|f| f.ln()).sum::<f64>() / pv.len() as f64),
                            (None, Some(a)) => Some(a.ln()),
                            (None, None) => None,
                        };
                        let mut tones = match center {
                            Some(c) => tones
                                .iter()
                                .map(|f| {
                                    // oktavweise in ±6 Halbtöne um die Mitte, bei Gleichstand nach unten
                                    let d = 12.0 * (f.ln() - c) / std::f64::consts::LN_2;
                                    let k = (d / 12.0).round();
                                    let mut folded = d - 12.0 * k;
                                    if (folded - 6.0).abs() < 1e-9 {
                                        folded = -6.0;
                                    }
                                    (c + folded * std::f64::consts::LN_2 / 12.0).exp()
                                })
                                .collect(),
                            None => tones,
                        };
                        tones.sort_by(|a, b| a.total_cmp(b));
                        if span.contains(e.start) {
                            let items = tones.iter().map(|f| Value::Num(*f, Dim::FREQ)).collect();
                            let step = l.step_semitones;
                            out.push(Event {
                                value: Value::List(Rc::new(ListV { items, step_semitones: step })),
                                ..e.clone()
                            });
                        }
                        prev = Some(tones);
                    }
                })))
            }
            B::Drehen => {
                let Value::List(l) = self.need(&args, P::In)? else { return Err("rotate needs a list".into()) };
                let n = self.need(&args, P::N)?.as_f64().ok_or("n must be a number")? as i64;
                let len = l.items.len() as i64;
                let mut items = l.items.clone();
                if len > 0 {
                    items.rotate_left(n.rem_euclid(len) as usize);
                }
                Ok(Value::List(Rc::new(ListV { items, step_semitones: l.step_semitones })))
            }
            B::Mittel => {
                let Value::List(l) = self.need(&args, P::In)? else { return Err("mean needs a list".into()) };
                let Some(first) = l.items.first() else { return Err("mean of an empty list".into()) };
                // Frequenzen im Logarithmus (geometrisches Mittel), alles andere arithmetisch
                if l.items.iter().all(|v| matches!(v, Value::Num(_, Dim::FREQ))) {
                    let sum: f64 = l.items.iter().filter_map(|v| v.as_f64()).map(f64::ln).sum();
                    return Ok(Value::Num((sum / l.items.len() as f64).exp(), Dim::FREQ));
                }
                let mut acc = first.clone();
                for v in &l.items[1..] {
                    acc = bin(Op::Add, &acc, v)?;
                }
                bin(Op::Div, &acc, &plain(l.items.len() as f64))
            }
            B::Bereich => {
                let x = self.need(&args, P::In)?;
                let (from, to) = (self.need(&args, P::Von)?, self.need(&args, P::Bis)?);
                let span = bin(Op::Sub, &to, &from)?;
                let f = Rc::new(move |v: &Value| bin(Op::Add, &from, &bin(Op::Mul, v, &span)?));
                lift1(&x, f)
            }
            B::Versetzen => {
                let x = self.need(&args, P::In)?;
                let u = self.need(&args, P::Um)?;
                let u = match u {
                    Value::Takt(t) => t,
                    v => to_ratio(v.as_f64().ok_or("shift needs a number or musical time")?),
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
                let cond = Self::raw(&args, P::Bedingung).ok_or("Condition missing")?.clone();
                let me = self.clone();
                Ok(Value::Events(p.map_events(move |e| match me.at_event(&cond, &e) {
                    Ok(Value::Bool(true)) => Some(e),
                    _ => None,
                })))
            }
            B::Jede => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("jede braucht Ereignisse".into()) };
                let n = self.need(&args, P::N)?.as_f64().ok_or("n must be a number")? as i64;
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
                let pr = self.need(&args, P::P)?;
                let seed = self.arg(&args, P::Saat)?.and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
                // die Wahrscheinlichkeit darf ein Verlauf sein: gelesen wird am Beginn des Ereignisses
                Ok(Value::Events(p.map_events(move |e| {
                    let pr = sample(&pr, e.start)?.as_f64()?;
                    (hash01(seed, e.start, 7) >= pr).then_some(e)
                })))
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
            B::Ändern => {
                let Value::Bundle(b) = self.need(&args, P::In)? else { return Err("change needs a bundle".into()) };
                let mut out: Vec<(FieldKey, Value)> = (*b).clone();
                for (k, s) in &args {
                    if let ParamKey::Field(f) = k {
                        let v = self.src(s)?;
                        match out.iter_mut().find(|(x, _)| x == f) {
                            Some(slot) => slot.1 = v,
                            None => out.push((*f, v)),
                        }
                    }
                }
                Ok(Value::Bundle(Rc::new(out)))
            }
            B::Ersetzen => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("replace needs events".into()) };
                let from = time_of(&self.need(&args, P::Von)?)?;
                let to = self.arg(&args, P::Bis)?.map(|v| time_of(&v)).transpose()?;
                let Value::Events(rep) = self.need(&args, P::Durch)? else {
                    return Err("replace needs events as replacement".into());
                };
                // die Ersetzung beginnt bei `from` mit ihrem ersten Takt
                let rep = rep.shift(from);
                Ok(Value::Events(Pat::new(move |span, out| {
                    let mut tmp = vec![];
                    (p.0)(span, &mut tmp);
                    out.extend(tmp.into_iter().filter(|e| !(e.start >= from && to.is_none_or(|t| e.start < t))));
                    let end = to.map_or(span.end, |t| t.min(span.end));
                    let start = span.start.max(from);
                    if start < end {
                        (rep.0)(Span::new(start, end), out);
                    }
                })))
            }
            B::Überlagern => {
                let (Value::Events(p), Value::Events(q)) = (self.need(&args, P::In)?, self.need(&args, P::B)?) else {
                    return Err("overlay needs events".into());
                };
                Ok(Value::Events(Pat::stack(vec![p, q])))
            }
            B::Kurve => {
                let Value::List(l) = self.need(&args, P::Punkte)? else { return Err("curve needs a list".into()) };
                let mut pts: Vec<(Time, f64)> = vec![];
                let mut dim = None;
                for item in &l.items {
                    let Value::Bundle(b) = item else { return Err("curve needs `at(time, number)` points".into()) };
                    let get = |k| b.iter().find(|(x, _)| *x == FieldKey::Builtin(k)).map(|(_, v)| v.clone());
                    let (Some(Value::Takt(t)), Some(v)) = (get(BuiltinField::Beginn), get(BuiltinField::Wert)) else {
                        return Err("curve needs `at(time, number)` points".into());
                    };
                    if let Value::Num(_, d) = &v {
                        dim = Some(*d);
                    }
                    pts.push((t, v.as_f64().ok_or("curve values must be numbers")?));
                }
                if pts.is_empty() {
                    return Err("curve needs at least one point".into());
                }
                pts.sort_by_key(|p| p.0);
                Ok(Value::Sig(SigV::new(move |t| {
                    let i = pts.partition_point(|p| p.0 <= t);
                    let v = if i == 0 {
                        pts[0].1
                    } else if i == pts.len() {
                        pts[i - 1].1
                    } else {
                        let ((t0, v0), (t1, v1)) = (pts[i - 1], pts[i]);
                        v0 + (v1 - v0) * ((t - t0).to_f() / (t1 - t0).to_f())
                    };
                    Some(match dim {
                        Some(d) => Value::Num(v, d),
                        None => plain(v),
                    })
                })))
            }
            B::Zwischen => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("between needs events".into()) };
                let (a, z) = (time_of(&self.need(&args, P::Von)?)?, time_of(&self.need(&args, P::Bis)?)?);
                Ok(Value::Events(windowed(p, a, z)))
            }
            B::Noten => {
                let mut notes: Vec<Event> = vec![];
                for (k, s) in &args {
                    if *k != ParamKey::Builtin(P::Elemente) {
                        continue;
                    }
                    let Value::Bundle(b) = self.src(s)? else { return Err("notes needs bundles".into()) };
                    let get = |f| b.iter().find(|(x, _)| *x == FieldKey::Builtin(f)).map(|(_, v)| v.clone());
                    let (Some(st), Some(du), Some(v)) =
                        (get(BuiltinField::Beginn), get(BuiltinField::Dauer), get(BuiltinField::Wert))
                    else {
                        return Err("A note needs `start`, `duration` and `value`".into());
                    };
                    notes.push(Event { start: time_of(&st)?, dur: time_of(&du)?, value: v, fields: vec![] });
                }
                // linear: kein Wiederholen, jede Note genau einmal
                Ok(Value::Events(Pat::new(move |span, out| {
                    out.extend(notes.iter().filter(|e| span.contains(e.start)).cloned());
                })))
            }
            B::Euklid => {
                let (k, n) = (self.need(&args, P::K)?, self.need(&args, P::N)?);
                // k darf ein Verlauf sein: je Takt am Taktbeginn gelesen
                Ok(Value::Events(Pat::new(move |span, out| {
                    for c in floor_t(span.start)..=floor_t(span.end) {
                        let a = Ratio::from_integer(c);
                        let (Some(kv), Some(nv)) = (sample(&k, a), sample(&n, a)) else { continue };
                        let (Some(kk), Some(nn)) = (kv.as_f64(), nv.as_f64()) else { continue };
                        let nn = (nn.round() as i64).clamp(1, 64) as usize;
                        let kk = (kk.round().max(0.0) as usize).min(nn);
                        for (i, hit) in crate::pat::euclid(kk, nn).into_iter().enumerate() {
                            let st = a + Ratio::new(i as i64, nn as i64);
                            if hit && span.contains(st) {
                                out.push(Event {
                                    start: st,
                                    dur: Ratio::new(1, nn as i64),
                                    value: Value::Int(1),
                                    fields: vec![],
                                });
                            }
                        }
                    }
                })))
            }
            B::Schrittweite => {
                let Value::Events(p) = self.need(&args, P::In)? else { return Err("step needs events".into()) };
                let d = time_of(&self.need(&args, P::Dauer)?)?;
                if d <= Ratio::from_integer(0) {
                    return Err("step: duration must be greater than zero".into());
                }
                // Jeder Schritt der obersten Ebene des Musterliterals dauert `d`; Pausen zählen mit, `<a b>` wechselt je
                // Durchlauf. Die Schrittzahl kennt nur das Literal (und was es Ereignis für Ereignis umformt).
                let Some(steps) = p.steps() else {
                    return Err(
                        "step: the number of steps is unknown here; put `step` directly after the pattern".into()
                    );
                };
                Ok(Value::Events(p.slow(d * Ratio::from_integer(steps))))
            }
            B::Überblenden => {
                let (Value::Events(x), Value::Events(y)) = (self.need(&args, P::A)?, self.need(&args, P::B)?) else {
                    return Err("crossfade needs events".into());
                };
                let am = self.need(&args, P::Anteil)?;
                let seed = self.arg(&args, P::Saat)?.and_then(|v| v.as_f64()).unwrap_or(0.0) as u64;
                // jedes Ereignis gehört mit der Wahrscheinlichkeit des Anteils zu `b`, sonst zu `a`
                let am2 = am.clone();
                let xa = x.map_events(move |e| {
                    let q = sample(&am, e.start)?.as_f64()?;
                    (hash01(seed, e.start, 11) >= q).then_some(e)
                });
                let yb = y.map_events(move |e| {
                    let q = sample(&am2, e.start)?.as_f64()?;
                    (hash01(seed, e.start, 11) < q).then_some(e)
                });
                Ok(Value::Events(Pat::stack(vec![xa, yb])))
            }
            B::Bei => {
                let t = time_of(&self.need(&args, P::Zeit)?)?;
                let v = self.need(&args, P::Wert)?;
                Ok(Value::Bundle(Rc::new(vec![
                    (FieldKey::Builtin(BuiltinField::Beginn), Value::Takt(t)),
                    (FieldKey::Builtin(BuiltinField::Wert), v),
                ])))
            }
            B::Anordnung => {
                let Value::List(l) = self.need(&args, P::Liste)? else { return Err("arrangement needs a list".into()) };
                let mut parts = vec![];
                for item in &l.items {
                    let Value::Bundle(b) = item else { return Err("arrangement needs `at(...)` entries".into()) };
                    let get = |k| b.iter().find(|(x, _)| *x == FieldKey::Builtin(k)).map(|(_, v)| v.clone());
                    let (Some(Value::Takt(t)), Some(Value::Events(p))) =
                        (get(BuiltinField::Beginn), get(BuiltinField::Wert))
                    else {
                        return Err("arrangement needs `at(time, pattern)` entries".into());
                    };
                    // einmaliger Einwurf: ein Takt ab dem Zeitpunkt
                    parts.push(windowed(p.shift(t), t, t + one()));
                }
                Ok(Value::Events(Pat::stack(parts)))
            }
            B::AmEnde | B::AmAnfang => {
                let Value::Bundle(bun) = self.need(&args, P::In)? else {
                    return Err("at_end/at_start need a bundle".into());
                };
                let d = time_of(&self.need(&args, P::Dauer)?)?;
                let len_key = FieldKey::Builtin(BuiltinField::Länge);
                let len = bun
                    .iter()
                    .find(|(k, _)| *k == len_key)
                    .and_then(|(_, v)| section_len(v))
                    .ok_or("at_end/at_start need a bundle with a `length`")?;
                let (w0, w1) = if b == B::AmEnde {
                    ((len - d).max(Ratio::from_integer(0)), len)
                } else {
                    (Ratio::from_integer(0), d.min(len))
                };
                let mut out: Vec<(FieldKey, Value)> = (*bun).clone();
                for (k, s) in &args {
                    let ParamKey::Field(f) = k else { continue };
                    let new = self.src(s)?;
                    let old = out.iter().find(|(x, _)| x == f).map(|(_, v)| v.clone());
                    let merged = match (old, new) {
                        (Some(Value::Events(o)), Value::Events(n)) => {
                            Value::Events(Pat::stack(vec![o, windowed(n.shift(w0), w0, w1)]))
                        }
                        (None, Value::Events(n)) => Value::Events(windowed(n.shift(w0), w0, w1)),
                        (old, new) => Value::Sig(SigV::new(move |t| {
                            if t >= w0 && t < w1 {
                                match &new {
                                    Value::Sig(g) => g.at(t - w0),
                                    v => Some(v.clone()),
                                }
                            } else {
                                match &old {
                                    Some(Value::Sig(g)) => g.at(t),
                                    Some(v) => Some(v.clone()),
                                    None => None,
                                }
                            }
                        })),
                    };
                    match out.iter_mut().find(|(x, _)| x == f) {
                        Some(slot) => slot.1 = merged,
                        None => out.push((*f, merged)),
                    }
                }
                Ok(Value::Bundle(Rc::new(out)))
            }
            B::Jeder => {
                let Value::List(l) = self.need(&args, P::In)? else { return Err("each needs a list".into()) };
                let f = self.need(&args, P::F)?;
                let items = l.items.iter().map(|x| self.call1(&f, x.clone())).collect::<R<Vec<_>>>()?;
                Ok(Value::list(items))
            }
            B::Nur | B::Ohne => {
                let Value::Bundle(bun) = self.need(&args, P::In)? else {
                    return Err("only/without need a bundle".into());
                };
                let mut named = vec![];
                for (k, s) in &args {
                    if *k == ParamKey::Builtin(P::Felder) {
                        match s {
                            Src::Node(n, _) => match &n.expr {
                                Expr::FieldName(f) => named.push(*f),
                                _ => return Err("only/without expect field names".into()),
                            },
                            Src::Val(_) => return Err("only/without expect field names".into()),
                        }
                    }
                }
                let keep = bun.iter().filter(|(k, _)| named.contains(k) == (b == B::Nur)).cloned().collect();
                Ok(Value::Bundle(Rc::new(keep)))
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
            _ => Err(format!("`{}` is not built in yet in this version", b.name())),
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
        Lit::Signed(n, k) => Value::Bundle(Rc::new(vec![
            (FieldKey::Builtin(BuiltinField::Wert), Value::Int(*n)),
            (FieldKey::Builtin(BuiltinField::Versatz), Value::Int(*k)),
        ])),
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
/// Meldung für ein fehlendes Ereignisfeld; `fallback` erkennt sie daran.
const FIELD_MISSING: &str = "Field missing";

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
    if matches!(a, Value::Audio(_) | Value::Track(_)) || matches!(b, Value::Audio(_) | Value::Track(_)) {
        return audio_bin(op, a, b);
    }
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
fn choose_any(l: &ListV, n: &Value) -> R {
    match n {
        Value::List(ns) => Ok(Value::list(ns.items.iter().map(|x| choose(l, x)).collect::<R<Vec<_>>>()?)),
        n => choose(l, n),
    }
}

/// Wie `lift1`, aber die Funktion kennt die Zeit (Beginn des Ereignisses oder Zeitpunkt des Signals).
type TimedFn = dyn Fn(&Value, Time) -> R;

fn lift_t(v: &Value, f: Rc<TimedFn>) -> R {
    match v {
        Value::Events(p) => Ok(Value::Events(p.clone().map_events(move |mut e| {
            e.value = f(&e.value, e.start).ok()?;
            Some(e)
        }))),
        Value::Sig(s) => {
            let s = s.clone();
            Ok(Value::Sig(SigV::new(move |t| f(&s.at(t)?, t).ok())))
        }
        // fester Index, zeitveränderliche Liste: das Ergebnis ist ein Signal
        v => {
            let v = v.clone();
            Ok(Value::Sig(SigV::new(move |t| f(&v, t).ok())))
        }
    }
}

fn choose(l: &ListV, n: &Value) -> R {
    match n {
        Value::Int(i) => l.get(*i).ok_or_else(|| "empty list".to_string()),
        Value::Num(x, Dim::NONE) => {
            let (lo, f) = (x.floor(), x.fract());
            let a = l.get(lo as i64).ok_or("empty list")?;
            if f == 0.0 {
                return Ok(a);
            }
            let b = l.get(lo as i64 + 1).ok_or("empty list")?;
            match (&a, &b) {
                (Value::Num(p, d), Value::Num(q, _)) if *d == Dim::FREQ => Ok(Value::Num(p * (q / p).powf(f), *d)),
                (Value::Num(p, d), Value::Num(q, _)) => Ok(Value::Num(p + (q - p) * f, *d)),
                _ => Ok(a),
            }
        }
        v => Err(format!("pick: index expected, found {}", v.kind())),
    }
}

/// Stelle jedes `noise`/`wander` ohne Startwert: aus Name der Definition, Nummer unter gleichnamigen und
/// laufender Nummer der Stelle in ihr. Neue Zeilen davor ändern den Strom nicht.
fn noise_sites(p: &Project) -> HashMap<Id<Node>, u64> {
    fn go(n: &Node, base: u64, k: &mut u64, out: &mut HashMap<Id<Node>, u64>) {
        if let Expr::Call { func, .. } = &n.expr {
            if matches!(&func.expr, Expr::Builtin(BuiltinId::Rauschen | BuiltinId::Wandern)) {
                *k += 1;
                out.insert(n.id, base.wrapping_add(*k).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            }
        }
        for c in n.children() {
            go(c, base, k, out);
        }
    }
    let mut out = HashMap::new();
    let mut seen: HashMap<&str, u64> = HashMap::new();
    for d in &p.defs {
        let nth = seen.entry(&d.name).or_insert(0);
        *nth += 1;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ *nth;
        for b in d.name.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        go(&d.body, h << 8, &mut 0, &mut out);
    }
    out
}

/// Wert begrenzen und es einmal melden (keine stillen Grenzen).
fn lim(v: f64, lo: f64, hi: f64, key: &str, what: &str, unit: &str) -> f64 {
    crate::audio::limit(v, lo, hi, key, what, unit)
}

fn mk(node: Au, dim: Dim) -> Value {
    Value::Audio(AuV { node: Rc::new(node), dim })
}

fn au_of(v: &Value) -> Option<AuV> {
    match v {
        Value::Audio(a) => Some(a.clone()),
        Value::Int(i) => Some(AuV { node: Rc::new(Au::Const(*i as f64)), dim: Dim::NONE }),
        Value::Num(x, d) => Some(AuV { node: Rc::new(Au::Const(*x)), dim: *d }),
        Value::Sig(s) => Some(AuV { node: Rc::new(Au::Ctl(s.clone())), dim: sig_dim(s) }),
        _ => None,
    }
}

/// Einheit eines Steuersignals: aus einem Probewert (der Prüfer hat sie geprüft; sie hängt nicht von der Zeit ab).
fn sig_dim(s: &SigV) -> Dim {
    [(0, 1), (1, 2), (1, 1), (2, 1), (4, 1)]
        .iter()
        .find_map(|&(n, d)| match s.at(Ratio::new(n, d))? {
            Value::Num(_, d) => Some(d),
            Value::Int(_) => Some(Dim::NONE),
            _ => None,
        })
        .unwrap_or(Dim::NONE)
}

fn rc(v: &Value) -> R<Rc<Au>> {
    au_of(v).map(|a| a.node).ok_or_else(|| format!("{} cannot be read as sound", v.kind()))
}

/// Verknüpfung, an der Klang beteiligt ist.
fn audio_bin(op: Op, a: &Value, b: &Value) -> R {
    // Spuren: Verstrengthn mit Zahl oder Signal, Mischen durch Summe
    match (a, b) {
        (Value::Track(x), Value::Track(y)) if op == Op::Add => {
            return Ok(Value::Track(Rc::new(Track::Sum(vec![x.clone(), y.clone()]))))
        }
        (Value::Track(x), Value::Audio(k)) | (Value::Audio(k), Value::Track(x)) if op == Op::Mul => {
            let g = Au::Bin(Op::Mul, Rc::new(Au::Input), Dim::NONE, k.node.clone(), k.dim);
            return Ok(Value::Track(Rc::new(Track::Fx(x.clone(), Rc::new(g)))));
        }
        (Value::Track(x), g @ (Value::Int(_) | Value::Num(..) | Value::Sig(_)))
        | (g @ (Value::Int(_) | Value::Num(..) | Value::Sig(_)), Value::Track(x))
            if op == Op::Mul =>
        {
            if matches!(g, Value::Num(_, Dim::Level)) {
                return Err("A level scales a level; amplify with `gain(...)`".into());
            }
            return Ok(Value::Track(Rc::new(Track::Gain(x.clone(), g.clone()))));
        }
        (Value::Track(_), _) | (_, Value::Track(_)) => {
            return Err("Tracks can only be amplified with `*` and mixed with `+`".into())
        }
        (Value::List(l), y) => {
            let items: R<Vec<Value>> = l.items.iter().map(|x| bin(op, x, y)).collect();
            return Ok(Value::list(items?));
        }
        (x, Value::List(m)) => {
            let items: R<Vec<Value>> = m.items.iter().map(|y| bin(op, x, y)).collect();
            return Ok(Value::list(items?));
        }
        _ => {}
    }
    let (x, y) = (
        au_of(a).ok_or("Sound combined with something that is not sound")?,
        au_of(b).ok_or("Sound combined with something that is not sound")?,
    );
    let dim = match op {
        Op::Add | Op::Sub => Dim::add(x.dim, y.dim, op == Op::Add),
        Op::Mul => Dim::times(x.dim, y.dim),
        Op::Div => Dim::over(x.dim, y.dim),
        _ => Some(Dim::NONE),
    }
    .or_else(|| {
        // Rückbezüge in einer Rückkopplung kennen ihre Einheit erst später (der Prüfer hat sie geprüft)
        (x.node.has_rec() || y.node.has_rec()).then_some(if x.node.has_rec() { y.dim } else { x.dim })
    })
    .ok_or_else(|| format!("{} and {} do not fit together", x.dim.name(), y.dim.name()))?;
    Ok(mk(Au::Bin(op, x.node, x.dim, y.node, y.dim), dim))
}

/// Verstärkung als Faktor: number without unit gilt linear, Pegel in dB wird umgerechnet.
pub fn to_gain(v: &Value) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Num(x, Dim::NONE) => Ok(*x),
        Value::Num(x, Dim::Level) => Ok(10f64.powf(x / 20.0)),
        v => Err(format!("Gain expects a number or a level, found {}", v.kind())),
    }
}

/// Zeit in Sekunden: Zeit mit Einheit oder Musikzeit; eine bloße Zahl ist mehrdeutig.
fn to_secs(v: &Value, bar: f64) -> R<f64> {
    match v {
        Value::Num(x, Dim::TIME) => Ok(*x),
        Value::Takt(t) => Ok((*t.numer() as f64 / *t.denom() as f64) * bar),
        v => Err(format!("A time with unit (`200 ms`) or musical time (`1/8 bar`) expected, found {}", v.kind())),
    }
}

fn plain_num(v: &Value, what: &str) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Num(x, Dim::NONE) => Ok(*x),
        v => Err(format!("`{what}` expects a number without unit, found {}", v.kind())),
    }
}

fn section_len(v: &Value) -> Option<Time> {
    match v {
        Value::Takt(t) => Some(*t),
        Value::Int(i) => Some(Ratio::from_integer(*i)),
        _ => None,
    }
}

fn build_flow(items: &[Value], labels: &[Option<FieldKey>]) -> R {
    let mut sections = vec![];
    let mut at = Ratio::from_integer(0);
    let len_key = FieldKey::Builtin(BuiltinField::Länge);
    for (i, v) in items.iter().enumerate() {
        let Value::Bundle(b) = v else { return Err("sequence mixes bundles and other values".into()) };
        let len = b
            .iter()
            .find(|(k, _)| *k == len_key)
            .and_then(|(_, v)| section_len(v))
            .ok_or("A section needs a `length`, e.g. `length: 8 bar`")?;
        let fields = b.iter().filter(|(k, _)| *k != len_key).cloned().collect();
        sections.push(Sect { label: labels.get(i).copied().flatten(), start: at, len, fields });
        at += len;
    }
    Ok(Value::Flow(Rc::new(FlowV { sections })))
}

/// `flow.field`: Ereignisfelder werden zu einem Muster über die Songzeit, alles andere zu einem Signal
/// (in jedem Abschnitt in dessen lokaler Zeit; wo das Feld fehlt, ist es nicht definiert).
fn flow_field(fl: &Rc<FlowV>, k: FieldKey) -> R {
    let fk = |f| FieldKey::Builtin(f);
    let takt = |t: Time| Value::Takt(t);
    if k == fk(BuiltinField::Beginn) {
        return Ok(takt(Ratio::from_integer(0)));
    }
    if k == fk(BuiltinField::Ende) || k == fk(BuiltinField::Länge) {
        return Ok(takt(fl.total()));
    }
    if let Some(s) = fl.sections.iter().find(|s| s.label == Some(k)) {
        let mut b = vec![
            (fk(BuiltinField::Beginn), takt(s.start)),
            (fk(BuiltinField::Ende), takt(s.start + s.len)),
            (fk(BuiltinField::Länge), takt(s.len)),
        ];
        b.extend(s.fields.iter().cloned());
        return Ok(Value::Bundle(Rc::new(b)));
    }
    let has = |s: &Sect| s.fields.iter().any(|(x, _)| *x == k);
    if !fl.sections.iter().any(has) {
        return Err("No section has this field".into());
    }
    let any_events = fl.sections.iter().any(|s| s.fields.iter().any(|(x, v)| *x == k && matches!(v, Value::Events(_))));
    let fl = fl.clone();
    if any_events {
        return Ok(Value::Events(Pat::new(move |span, out| {
            for s in &fl.sections {
                let Some((_, Value::Events(p))) = s.fields.iter().find(|(x, _)| *x == k) else { continue };
                let (a, z) = (span.start.max(s.start), span.end.min(s.start + s.len));
                if a >= z {
                    continue;
                }
                let mut tmp = vec![];
                (p.clone().shift(s.start).0)(Span::new(a, z), &mut tmp);
                out.extend(tmp);
            }
        })));
    }
    // Abschnittsgrenzen und Feldwerte einmal vorbereiten; der zuletzt getroffene Abschnitt wird zuerst geprüft
    // (aufeinanderfolgende Abtastwerte liegen fast immer im selben Abschnitt).
    let secs: Vec<(Time, Time, Option<Value>)> = fl
        .sections
        .iter()
        .map(|s| (s.start, s.start + s.len, s.fields.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone())))
        .collect();
    let last = std::cell::Cell::new(0usize);
    Ok(Value::Sig(SigV::new(move |t| {
        let i = last.get();
        let i = if i < secs.len() && t >= secs[i].0 && t < secs[i].1 {
            i
        } else {
            let j = secs.partition_point(|s| s.1 <= t);
            if j >= secs.len() || t < secs[j].0 {
                return None;
            }
            last.set(j);
            j
        };
        match secs[i].2.as_ref()? {
            Value::Sig(g) => g.at(t - secs[i].0),
            v => Some(v.clone()),
        }
    })))
}

/// Zeit als Musikzeit: `12 bar` oder eine Zahl ohne Einheit (Takte).
fn time_of(v: &Value) -> R<Time> {
    match v {
        Value::Takt(t) => Ok(*t),
        Value::Int(i) => Ok(Ratio::from_integer(*i)),
        Value::Num(x, Dim::NONE) => Ok(to_ratio(*x)),
        v => Err(format!("A musical time (e.g. `8 bar`) is expected, found {}", v.kind())),
    }
}

/// Nur Ereignisse in `[a, z)`.
fn windowed(p: Pat, a: Time, z: Time) -> Pat {
    Pat::new(move |span, out| {
        let (s, e) = (span.start.max(a), span.end.min(z));
        if s < e {
            (p.0)(Span::new(s, e), out);
        }
    })
}

/// Welche der Definitionen ergeben Klang (eine Spur)? Für den Ausgang von selbst (Definitionen ohne Namen).
pub fn sound_flags(project: &musika_core::Project, ids: &[Id<musika_core::Def>]) -> Vec<bool> {
    let it = Interp::new(project.clone());
    ids.iter().map(|&id| matches!(it.def_value(id), Ok(Value::Track(_)))).collect()
}

/// Anteil 0 bis 1 über den umgebenden Behälter: über die Länge des Abschnitts (danach gehalten), sonst je Takt.
fn progress_at(len: Option<Time>, t: Time) -> f64 {
    match len {
        Some(l) if l > Ratio::from_integer(0) => (t.to_f() / l.to_f()).clamp(0.0, 1.0),
        _ => (t - Ratio::from_integer(floor_t(t))).to_f(),
    }
}

/// Verschiebt jedes Ereignis: `shift(e)` liefert neuen Beginn und neue Dauer, höchstens `max` vom alten Beginn entfernt.
fn retime(p: Pat, max: Time, shift: impl Fn(&Event) -> (Time, Time) + 'static) -> Pat {
    Pat::new(move |span, out| {
        let mut tmp = vec![];
        (p.0)(Span::new(span.start - max, span.end + max), &mut tmp);
        for e in tmp {
            let (start, dur) = shift(&e);
            if span.contains(start) {
                out.push(Event { start, dur, ..e });
            }
        }
    })
}

/// Sortiert nach Beginn und nummeriert Ereignisse mit gleichem Beginn (0, 1, ...).
fn number_by_start(mut v: Vec<Event>) -> Vec<(Event, u64)> {
    v.sort_by_key(|e| e.start);
    let mut last: Option<Time> = None;
    let mut n = 0u64;
    v.into_iter()
        .map(|e| {
            n = if last == Some(e.start) { n + 1 } else { 0 };
            last = Some(e.start);
            (e, n)
        })
        .collect()
}
