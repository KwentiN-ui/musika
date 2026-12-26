//! Oberflächenbaum -> Ausdrucksbaum. Hier werden Namen zu IDs; danach gibt es nur noch IDs.
use crate::ast::*;
use crate::error::ParseError;
use crate::pattern::{parse_pattern, Leaf};
use musika_core::builtins::{self, BuiltinInfo, ParamKind};
use musika_core::{
    Arg, BuiltinId, BuiltinParam, Def, Expr, Field, FieldKey, Id, Let, ListItem, Lit, Local, Node, Param, ParamKey,
    Project, Unit,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type R<T> = Result<T, ParseError>;

#[derive(Clone, Debug)]
struct SigParam {
    id: Id<Local>,
    name: String,
    has_default: bool,
}

#[derive(Clone)]
enum Sig {
    Builtin(&'static BuiltinInfo),
    User(Vec<SigParam>),
    Unknown,
}

#[derive(Clone)]
struct LocalInfo {
    id: Id<Local>,
    sig: Option<Vec<SigParam>>,
}

enum Found {
    Local(LocalInfo),
    Def(Id<Def>),
    Builtin(BuiltinId),
    EventField(FieldKey),
}

/// Woran ein Name gebunden ist (Grundlage für Umbenennen und Suchen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bind {
    Def(Id<Def>),
    Local(Id<Local>),
    Field(Id<Field>),
}

/// Eine Stelle im Text, an der ein Name steht, samt Bindung.
#[derive(Clone, Copy, Debug)]
pub struct Occ {
    pub file: u8,
    pub pos: Pos,
    pub bind: Bind,
}

/// Ein Ausdruck im Text: Bereich, aufgelöster Knoten und Kurzbeschreibung (für die Pfad-Leiste).
#[derive(Clone, Debug)]
pub struct NodeSpan {
    pub file: u8,
    /// (Zeile, Spalte) des ersten Zeichens und hinter dem letzten, 1-basiert, Spalten in Zeichen
    pub start: (usize, usize),
    pub end: (usize, usize),
    pub node: Arc<Node>,
    pub label: String,
}

fn label_of(a: &A) -> String {
    match &a.kind {
        AK::Int(n) => n.to_string(),
        AK::Num(v, u) => {
            if *u == musika_core::Unit::None {
                v.to_string()
            } else {
                format!("{v} {}", u.label())
            }
        }
        AK::Takt(t) => format!("{} bar", t),
        AK::Note(..) => "note".into(),
        AK::Bool(b) => b.to_string(),
        AK::Str(s) => {
            let t: String = s.chars().take(14).collect();
            format!("\"{t}{}\"", if s.chars().count() > 14 { "…" } else { "" })
        }
        AK::Name(n) => n.clone(),
        AK::List(_) => "[…]".into(),
        AK::Bundle(_) => "{…}".into(),
        AK::Call(f, _) => format!("{}(…)", label_of(f)),
        AK::Chain(_, rhs) => format!("| {}", label_of(rhs)),
        AK::Binary(op, ..) => match op {
            crate::ast::Op::Add => "+",
            crate::ast::Op::Sub => "-",
            crate::ast::Op::Mul => "*",
            crate::ast::Op::Div => "/",
            crate::ast::Op::Eq => "==",
            crate::ast::Op::Ne => "!=",
            crate::ast::Op::Lt => "<",
            crate::ast::Op::Gt => ">",
            crate::ast::Op::Le => "<=",
            crate::ast::Op::Ge => ">=",
        }
        .into(),
        AK::Neg(_) => "-".into(),
        AK::Field(_, f, _) => format!(".{f}"),
        AK::Lambda(..) => "->".into(),
        AK::Block(..) => String::new(),
    }
}

pub struct Resolver {
    spans: Vec<NodeSpan>,
    occ: Vec<Occ>,
    cur_file: u8,
    /// Verweise auf `_1`, `_2`, ... erlaubt (nur für den von selbst gebildeten Ausgang)
    allow_reserved: bool,
    pub project: Project,
    globals: HashMap<String, Vec<Id<Def>>>,
    def_sigs: HashMap<Id<Def>, Vec<SigParam>>,
    known_fields: HashSet<String>,
    library: HashSet<Id<Def>>,
    in_library: bool,
    scopes: Vec<HashMap<String, LocalInfo>>,
    event_depth: usize,
}

fn perr(p: Pos, msg: impl Into<String>) -> ParseError {
    ParseError::at(p.line, p.col, p.len, msg)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let c = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Löst alle Definitionen einer Datei auf. Fehlerhafte Definitionen bleiben als `Invalid` erhalten.
pub fn resolve_file(defs: Vec<ADef>, allow_reserved: bool) -> (Project, Vec<ParseError>, Vec<Occ>, Vec<NodeSpan>) {
    let mut r = Resolver {
        project: Project::default(),
        globals: HashMap::new(),
        def_sigs: HashMap::new(),
        known_fields: HashSet::new(),
        library: HashSet::new(),
        in_library: false,
        scopes: vec![],
        event_depth: 0,
        occ: vec![],
        spans: vec![],
        cur_file: 0,
        allow_reserved,
    };
    let mut errors = vec![];
    // Erst alle Köpfe: Namen, IDs, Signaturen
    let mut ids = vec![];
    for d in &defs {
        let id = r.project.fresh::<Def>();
        ids.push(id);
        r.cur_file = d.file;
        r.occ.push(Occ { file: d.file, pos: d.pos, bind: Bind::Def(id) });
        if d.file == 1 {
            r.library.insert(id);
        }
        r.globals.entry(d.name.clone()).or_default().push(id);
        if let Some(ps) = &d.params {
            let sig = ps.iter().map(|p| r.sig_param(p)).collect();
            r.def_sigs.insert(id, sig);
        }
    }
    for d in &defs {
        if let Ok(a) = &d.body {
            r.prescan(a);
        }
        if let Some(ps) = &d.params {
            for p in ps {
                if let Some(a) = &p.default {
                    r.prescan(a);
                }
            }
        }
    }
    for (d, id) in defs.iter().zip(ids) {
        r.in_library = d.file == 1;
        r.cur_file = d.file;
        let node = match r.def_body(d, id) {
            Ok(n) => n,
            Err(mut e) => {
                e.file = d.file;
                let msg = e.message.clone();
                errors.push(e);
                r.node(Expr::Invalid(msg))
            }
        };
        if d.name == "tempo" && r.project.tempo.is_none() {
            r.project.tempo = Some(id);
        }
        if d.name == "output" && r.project.output.is_none() {
            r.project.output = Some(id);
        }
        r.project.defs.push(Arc::new(Def {
            id,
            name: d.name.clone(),
            body: node,
            to_output: false,
            library: d.file == 1,
        }));
    }
    (r.project, errors, r.occ, r.spans)
}

impl Resolver {
    fn node(&mut self, expr: Expr) -> Arc<Node> {
        let id = self.project.fresh::<Node>();
        Arc::new(Node { id, expr })
    }

    fn sig_param(&mut self, p: &AParam) -> SigParam {
        let id = self.project.fresh::<Local>();
        self.mark(p.pos, Bind::Local(id));
        SigParam { id, name: p.name.clone(), has_default: p.default.is_some() }
    }

    fn mark(&mut self, pos: Pos, bind: Bind) {
        self.occ.push(Occ { file: self.cur_file, pos, bind });
    }

    fn mark_field(&mut self, pos: Pos, k: FieldKey) {
        if let FieldKey::User(id) = k {
            self.mark(pos, Bind::Field(id));
        }
    }

    /// Feldnamen vorab einsammeln, damit die Reihenfolge der Definitionen keine Rolle spielt.
    fn prescan(&mut self, a: &A) {
        match &a.kind {
            AK::Bundle(fs) => {
                for (n, _, v) in fs {
                    self.known_fields.insert(n.clone());
                    self.prescan(v);
                }
            }
            AK::List(items) => {
                for (l, v) in items {
                    if let Some((l, _)) = l {
                        self.known_fields.insert(l.clone());
                    }
                    self.prescan(v);
                }
            }
            AK::Field(e, n, _) => {
                self.known_fields.insert(n.clone());
                self.prescan(e);
            }
            AK::Call(f, args) => {
                let open = matches!(&f.kind, AK::Name(n) if builtins::lookup(n).is_some_and(|b| builtins::info(b).open_fields));
                for x in args {
                    if let (Some((n, _)), true) = (&x.name, open) {
                        if builtins::BuiltinParam::from_label(n).is_none() {
                            self.known_fields.insert(n.clone());
                        }
                    }
                    self.prescan(&x.value);
                }
                self.prescan(f);
            }
            AK::Chain(l, r) => {
                self.prescan(l);
                self.prescan(r);
            }
            AK::Binary(_, l, r) => {
                self.prescan(l);
                self.prescan(r);
            }
            AK::Neg(e) => self.prescan(e),
            AK::Lambda(ps, b) => {
                for p in ps {
                    if let Some(d) = &p.default {
                        self.prescan(d);
                    }
                }
                self.prescan(b);
            }
            AK::Block(ls, r) => {
                for l in ls {
                    self.prescan(&l.value);
                }
                self.prescan(r);
            }
            _ => {}
        }
    }

    fn def_body(&mut self, d: &ADef, id: Id<Def>) -> R<Arc<Node>> {
        let body = d.body.clone()?;
        match &d.params {
            Some(ps) => {
                let sig = self.def_sigs[&id].clone();
                self.lambda(ps, Some(&sig), &body)
            }
            None => self.expr(&body),
        }
    }

    fn lambda(&mut self, ps: &[AParam], sig: Option<&[SigParam]>, body: &A) -> R<Arc<Node>> {
        let sig: Vec<SigParam> = match sig {
            Some(s) => s.to_vec(),
            None => ps.iter().map(|p| self.sig_param(p)).collect(),
        };
        let mut params = vec![];
        for (p, s) in ps.iter().zip(&sig) {
            let default = match &p.default {
                Some(d) => Some(self.expr(d)?),
                None => None,
            };
            params.push(Param { id: s.id, name: p.name.clone(), default });
        }
        let mut scope = HashMap::new();
        for (p, s) in ps.iter().zip(&sig) {
            if scope.insert(p.name.clone(), LocalInfo { id: s.id, sig: None }).is_some() {
                return Err(perr(p.pos, format!("Parameter `{}` kommt doppelt vor", p.name)));
            }
        }
        self.scopes.push(scope);
        let body = self.expr(body);
        self.scopes.pop();
        let body = body?;
        Ok(self.node(Expr::Lambda { params, body }))
    }

    fn field(&mut self, name: &str) -> FieldKey {
        self.project.field_named(name)
    }

    /// Hat der Nutzer diesen Namen vergeben (Eingang, lokaler Name, Definition)? Dann verdeckt er einen
    /// gleichlautenden Notennamen wie `f0` oder `a1`.
    fn is_bound(&self, name: &str) -> bool {
        self.scopes.iter().any(|s| s.contains_key(name))
            || self.globals.get(name).is_some_and(|ids| ids.iter().any(|i| self.library.contains(i) == self.in_library))
    }

    fn lookup(&mut self, name: &str, pos: Pos) -> R<Found> {
        if !self.allow_reserved && musika_core::is_unnamed(name) {
            return Err(perr(
                pos,
                format!("`{name}` is a line without a name and cannot be referred to; give that line a name"),
            ));
        }
        if self.event_depth > 0
            && (self.known_fields.contains(name) || builtins::BuiltinField::from_label(name).is_some())
        {
            let k = self.field(name);
            self.mark_field(pos, k);
            return Ok(Found::EventField(k));
        }
        for s in self.scopes.iter().rev() {
            if let Some(l) = s.get(name) {
                let l = l.clone();
                self.mark(pos, Bind::Local(l.id));
                return Ok(Found::Local(l));
            }
        }
        let (base, nth) = match name.split_once('~') {
            Some((b, k)) => (b, k.parse::<usize>().ok()),
            None => (name, None),
        };
        if let Some(ids) = self.globals.get(base).cloned() {
            // Eigene Definitionen haben Vorrang vor gleichnamigen der Bibliothek.
            // (Bibliotheksdefinitionen sehen zuerst ihre eigene Bibliothek.)
            let want_library = self.in_library;
            let own: Vec<Id<Def>> = ids.iter().copied().filter(|i| self.library.contains(i) == want_library).collect();
            // bei `name~2` zählt nur der Namensteil
            let bpos = Pos { len: base.chars().count(), ..pos };
            if nth.is_none() && own.len() == 1 {
                self.mark(bpos, Bind::Def(own[0]));
                return Ok(Found::Def(own[0]));
            }
            let found = match (ids.len(), nth) {
                (1, None) => Some(ids[0]),
                (_, Some(k)) if k >= 1 && k <= ids.len() => Some(ids[k - 1]),
                _ => None,
            };
            if let Some(d) = found {
                self.mark(bpos, Bind::Def(d));
            }
            return match (ids.len(), nth) {
                (1, None) => Ok(Found::Def(ids[0])),
                (_, Some(k)) if k >= 1 && k <= ids.len() => Ok(Found::Def(ids[k - 1])),
                (n, None) => Err(perr(pos, format!("`{name}` is ambiguous: {n} definitions have this name"))
                    .hint("use `name~2` to pick the second")),
                (_, Some(_)) => Err(perr(pos, format!("Keine solche Definition `{name}`"))),
            };
        }
        if let Some(b) = builtins::lookup(name) {
            return Ok(Found::Builtin(b));
        }
        let mut cands: Vec<String> = self.globals.keys().cloned().collect();
        cands.extend(self.scopes.iter().flat_map(|s| s.keys().cloned()));
        cands.extend(builtins::all_names().map(String::from));
        let best = cands
            .iter()
            .map(|c| (levenshtein(name, c), c))
            .filter(|(d, c)| *d <= 2 && *d * 2 <= c.chars().count().max(2))
            .min_by_key(|(d, c)| (*d, (*c).clone()));
        let mut e = perr(pos, format!("Unknown name `{name}`"));
        if let Some((_, c)) = best {
            e = e.hint(format!("Similar: `{c}`. Did you mean that?"));
        }
        Err(e)
    }

    fn sig_of(&self, f: &Found) -> Sig {
        match f {
            Found::Builtin(b) => Sig::Builtin(builtins::info(*b)),
            Found::Def(id) => self.def_sigs.get(id).cloned().map_or(Sig::Unknown, Sig::User),
            Found::Local(l) => l.sig.clone().map_or(Sig::Unknown, Sig::User),
            Found::EventField(_) => Sig::Unknown,
        }
    }

    fn found_node(&mut self, f: &Found) -> Arc<Node> {
        let e = match f {
            Found::Local(l) => Expr::Local(l.id),
            Found::Def(d) => Expr::Def(*d),
            Found::Builtin(b) => Expr::Builtin(*b),
            Found::EventField(k) => Expr::EventField(*k),
        };
        self.node(e)
    }

    /// Bloßer Name als Wert: Funktionen ohne Pflichteingang werden aufgerufen, andere bleiben Werte.
    fn name_value(&mut self, name: &str, pos: Pos) -> R<Arc<Node>> {
        let f = self.lookup(name, pos)?;
        let sig = self.sig_of(&f);
        let call_now = match &sig {
            Sig::Builtin(i) => i.no_required(),
            Sig::User(ps) => ps.iter().all(|p| p.has_default),
            Sig::Unknown => false,
        };
        let n = self.found_node(&f);
        if call_now {
            Ok(self.node(Expr::Call { func: n, args: vec![] }))
        } else {
            Ok(n)
        }
    }

    pub fn expr(&mut self, a: &A) -> R<Arc<Node>> {
        let n = self.expr_inner(a)?;
        if !self.in_library {
            self.spans.push(NodeSpan {
                file: self.cur_file,
                start: (a.pos.line, a.pos.col),
                end: a.end,
                node: n.clone(),
                label: label_of(a),
            });
        }
        Ok(n)
    }

    fn expr_inner(&mut self, a: &A) -> R<Arc<Node>> {
        let e = match &a.kind {
            AK::Int(n) => Expr::Lit(Lit::Int(*n)),
            AK::Num(v, u) => Expr::Lit(Lit::Num(*v, *u)),
            AK::Takt(t) => Expr::Lit(Lit::Takt(*t)),
            AK::Note(_, name) if self.is_bound(name) => return self.name_value(name, a.pos),
            AK::Note(n, _) => Expr::Lit(Lit::Note(*n)),
            AK::Bool(b) => Expr::Lit(Lit::Bool(*b)),
            AK::Str(s) => return self.pattern(s, a.pos),
            AK::Name(n) => return self.name_value(n, a.pos),
            AK::List(items) => {
                let mut out = vec![];
                for (l, v) in items {
                    let label = l.as_ref().map(|(l, lp)| {
                        let k = self.field(l);
                        self.mark_field(*lp, k);
                        k
                    });
                    out.push(ListItem { label, value: self.expr(v)? });
                }
                Expr::List(out)
            }
            AK::Bundle(fs) => {
                let mut out = vec![];
                for (n, npos, v) in fs {
                    let k = self.field(n);
                    self.mark_field(*npos, k);
                    if out.iter().any(|(x, _)| *x == k) {
                        return Err(perr(a.pos, format!("Field `{n}` appears twice")));
                    }
                    out.push((k, self.expr(v)?));
                }
                Expr::Bundle(out)
            }
            AK::Call(f, args) => return self.call(f, None, args),
            AK::Chain(l, r) => {
                let main = self.expr(l)?;
                return match &r.kind {
                    AK::Name(_) => self.call(r, Some(main), &[]),
                    AK::Call(f, args) => self.call(f, Some(main), args),
                    _ => Err(perr(r.pos, "A function must follow `|`")),
                };
            }
            AK::Binary(op, l, r) => {
                let id = match op {
                    Op::Add => BuiltinId::Add,
                    Op::Sub => BuiltinId::Sub,
                    Op::Mul => BuiltinId::Mul,
                    Op::Div => BuiltinId::Div,
                    Op::Eq => BuiltinId::Eq,
                    Op::Ne => BuiltinId::Ne,
                    Op::Lt => BuiltinId::Lt,
                    Op::Gt => BuiltinId::Gt,
                    Op::Le => BuiltinId::Le,
                    Op::Ge => BuiltinId::Ge,
                };
                let (l, r) = (self.expr(l)?, self.expr(r)?);
                let func = self.node(Expr::Builtin(id));
                Expr::Call {
                    func,
                    args: vec![
                        Arg { key: ParamKey::Builtin(BuiltinParam::In), value: l },
                        Arg { key: ParamKey::Builtin(BuiltinParam::B), value: r },
                    ],
                }
            }
            AK::Neg(x) => {
                let v = self.expr(x)?;
                let func = self.node(Expr::Builtin(BuiltinId::Neg));
                Expr::Call { func, args: vec![Arg { key: ParamKey::Builtin(BuiltinParam::In), value: v }] }
            }
            AK::Field(of, name, npos) => {
                let of = self.expr(of)?;
                let field = self.field(name);
                self.mark_field(*npos, field);
                Expr::Field { of, field }
            }
            AK::Lambda(ps, body) => return self.lambda(ps, None, body),
            AK::Block(lets, result) => return self.block(lets, result),
        };
        Ok(self.node(e))
    }

    fn block(&mut self, lets: &[ALet], result: &A) -> R<Arc<Node>> {
        let mut scope = HashMap::new();
        let mut ids = vec![];
        for l in lets {
            let id = self.project.fresh::<Local>();
            let sig = match &l.value.kind {
                AK::Lambda(ps, _) => Some(ps.iter().map(|p| self.sig_param(p)).collect::<Vec<_>>()),
                _ => None,
            };
            self.mark(l.pos, Bind::Local(id));
            if scope.insert(l.name.clone(), LocalInfo { id, sig: sig.clone() }).is_some() {
                return Err(perr(l.pos, format!("`{}` is defined twice in the block", l.name)));
            }
            ids.push((id, sig));
        }
        self.scopes.push(scope);
        let r = (|| {
            let mut out = vec![];
            for (l, (id, sig)) in lets.iter().zip(ids) {
                let value = match (&l.value.kind, sig) {
                    (AK::Lambda(ps, body), Some(sig)) => self.lambda(ps, Some(&sig), body)?,
                    _ => self.expr(&l.value)?,
                };
                out.push(Let { id, name: l.name.clone(), value });
            }
            let result = self.expr(result)?;
            Ok((out, result))
        })();
        self.scopes.pop();
        let (lets, result) = r?;
        Ok(self.node(Expr::Block { lets, result }))
    }

    fn call(&mut self, callee: &A, main: Option<Arc<Node>>, args: &[AArg]) -> R<Arc<Node>> {
        // `m | scale(c4, minor)` wählt aus der Tonleiter: dasselbe wie `m | pick(scale(c4, minor))`
        if let (Some(m), AK::Name(n), true) = (
            &main,
            &callee.kind,
            args.len() == 2 && args.iter().all(|a| a.name.as_ref().is_none_or(|(n, _)| n == "root" || n == "kind")),
        ) {
            if n == "scale" && matches!(self.lookup(n, callee.pos), Ok(Found::Builtin(BuiltinId::Skala))) {
                let inner = self.call(callee, None, args)?;
                let pick = self.node(Expr::Builtin(BuiltinId::Tonhöhe));
                let key = |k| ParamKey::Builtin(k);
                let call_args = vec![
                    Arg { key: key(musika_core::BuiltinParam::In), value: m.clone() },
                    Arg { key: key(musika_core::BuiltinParam::Tonart), value: inner },
                ];
                return Ok(self.node(Expr::Call { func: pick, args: call_args }));
            }
        }
        let (func, sig, fname) = match &callee.kind {
            AK::Name(n) => {
                let f = self.lookup(n, callee.pos)?;
                let sig = self.sig_of(&f);
                (self.found_node(&f), sig, n.clone())
            }
            _ => (self.expr(callee)?, Sig::Unknown, "this function".to_string()),
        };
        let mut out: Vec<Arg> = vec![];
        let params: Vec<(ParamKey, String, ParamKind, bool, bool)> = match &sig {
            Sig::Builtin(i) => i
                .params
                .iter()
                .map(|p| (ParamKey::Builtin(p.id), p.id.label().to_string(), p.kind, p.variadic, p.optional))
                .collect(),
            Sig::User(ps) => ps
                .iter()
                .map(|p| (ParamKey::User(p.id), p.name.clone(), ParamKind::Value, false, p.has_default))
                .collect(),
            Sig::Unknown => vec![],
        };
        let open_fields = matches!(&sig, Sig::Builtin(i) if i.open_fields);
        let mut filled: Vec<bool> = vec![false; params.len()];
        // Haupteingang aus der Kette
        if let Some(m) = main {
            let Some(first) = params.first() else {
                return Err(perr(callee.pos, format!("`{fname}` takes no input from a chain")));
            };
            out.push(Arg { key: first.0, value: m });
            filled[0] = true;
        }
        // Benannte Argumente
        for a in args {
            let Some((name, npos)) = &a.name else { continue };
            if let Some(ix) = params.iter().position(|p| &p.1 == name) {
                if filled[ix] && !params[ix].3 {
                    return Err(perr(*npos, format!("Input `{name}` is already given")));
                }
                filled[ix] = true;
                if let ParamKey::User(pid) = params[ix].0 {
                    self.mark(*npos, Bind::Local(pid));
                }
                let v = self.arg_value(params[ix].2, &a.value)?;
                out.push(Arg { key: params[ix].0, value: v });
            } else if open_fields {
                let k = self.field(name);
                self.mark_field(*npos, k);
                let v = self.expr(&a.value)?;
                out.push(Arg { key: ParamKey::Field(k), value: v });
            } else {
                let valid: Vec<&str> = params.iter().map(|p| p.1.as_str()).collect();
                let e = perr(*npos, format!("`{fname}` has no input `{name}`"));
                return Err(if valid.is_empty() {
                    e
                } else {
                    e.hint(format!(
                        "Available: {}",
                        valid.iter().map(|v| format!("`{v}`")).collect::<Vec<_>>().join(", ")
                    ))
                });
            }
        }
        // Unbenannte der Reihe nach in freie Eingänge
        let mut next = 0;
        for a in args.iter().filter(|a| a.name.is_none()) {
            while next < params.len() && filled[next] && !params[next].3 {
                next += 1;
            }
            if next >= params.len() {
                let msg = if params.is_empty() {
                    format!("The signature of `{fname}` is unknown; inputs must then be omitted")
                } else {
                    format!("`{fname}` has only {} inputs, but more arguments", params.len())
                };
                return Err(perr(a.value.pos, msg));
            }
            filled[next] = true;
            let v = self.arg_value(params[next].2, &a.value)?;
            out.push(Arg { key: params[next].0, value: v });
        }
        // Argumente stehen in der Reihenfolge der Eingänge (stabil: Variadisches und Felder behalten ihre Folge).
        let index = |k: &ParamKey| params.iter().position(|p| p.0 == *k).unwrap_or(usize::MAX);
        out.sort_by_key(|a| index(&a.key));
        Ok(self.node(Expr::Call { func, args: out }))
    }

    fn arg_value(&mut self, kind: ParamKind, a: &A) -> R<Arc<Node>> {
        match kind {
            ParamKind::Value => self.expr(a),
            ParamKind::Event => {
                self.event_depth += 1;
                let r = self.expr(a);
                self.event_depth -= 1;
                r
            }
            ParamKind::FieldName => match &a.kind {
                AK::Name(n) => {
                    let k = self.field(n);
                    self.mark_field(a.pos, k);
                    Ok(self.node(Expr::FieldName(k)))
                }
                _ => Err(perr(a.pos, "A field name is expected here")),
            },
            ParamKind::Text => match &a.kind {
                AK::Str(s) => Ok(self.node(Expr::Lit(Lit::Text(s.clone())))),
                _ => Err(perr(a.pos, "A quoted text stands here")),
            },
        }
    }

    fn pattern(&mut self, src: &str, pos: Pos) -> R<Arc<Node>> {
        let t = parse_pattern(src).map_err(|e| ParseError::at(pos.line, pos.col + 1 + e.offset, 1, e.message))?;
        let mut leaf = |l: Leaf| -> R<Arc<Node>> {
            let lpos = Pos { line: pos.line, col: pos.col + 1 + l.offset, len: l.text.chars().count() };
            self.leaf(&l.text, lpos)
        };
        let tiles = t.try_map(&mut leaf)?;
        Ok(self.node(Expr::Pattern(tiles)))
    }

    fn leaf(&mut self, text: &str, pos: Pos) -> R<Arc<Node>> {
        let first = text.chars().next().unwrap_or(' ');
        if first.is_ascii_digit() || first == '-' || first == '.' {
            if let Ok(n) = text.parse::<i64>() {
                return Ok(self.node(Expr::Lit(Lit::Int(n))));
            }
            // Vorzeichen: `3#`, `7b`, `4##`
            let digits = text.trim_end_matches(['#', 'b']);
            let marks = &text[digits.len()..];
            if let (Ok(n), false, true) = (
                digits.parse::<i64>(),
                marks.is_empty(),
                marks.chars().all(|c| c == marks.chars().next().unwrap_or('#')),
            ) {
                let k = marks.chars().count() as i64;
                return Ok(self.node(Expr::Lit(Lit::Signed(n, if marks.starts_with('#') { k } else { -k }))));
            }
            if let Ok(v) = text.parse::<f64>() {
                return Ok(self.node(Expr::Lit(Lit::Num(v, Unit::None))));
            }
            return Err(perr(pos, format!("`{text}` is not a number")));
        }
        if let Some(n) = crate::parser::note_value(text).filter(|_| !self.is_bound(text)) {
            return Ok(self.node(Expr::Lit(Lit::Note(n))));
        }
        self.name_value(text, pos)
    }
}
