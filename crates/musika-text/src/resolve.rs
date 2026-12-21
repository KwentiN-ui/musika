//! Oberflächenbaum -> Ausdrucksbaum. Hier werden Namen zu IDs; danach gibt es nur noch IDs.
use crate::ast::*;
use crate::error::ParseError;
use crate::pattern::{parse_pattern, Leaf};
use musika_core::builtins::{self, BuiltinInfo, ParamKind};
use musika_core::{
    Arg, BuiltinId, BuiltinParam, Def, Expr, FieldKey, Id, Let, ListItem, Lit, Local, Node, Param, ParamKey, Project,
    Unit,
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

pub struct Resolver {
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
pub fn resolve_file(defs: Vec<ADef>) -> (Project, Vec<ParseError>) {
    let mut r = Resolver {
        project: Project::default(),
        globals: HashMap::new(),
        def_sigs: HashMap::new(),
        known_fields: HashSet::new(),
        library: HashSet::new(),
        in_library: false,
        scopes: vec![],
        event_depth: 0,
    };
    let mut errors = vec![];
    // Erst alle Köpfe: Namen, IDs, Signaturen
    let mut ids = vec![];
    for d in &defs {
        let id = r.project.fresh::<Def>();
        ids.push(id);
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
        if d.name == "ausgang" && r.project.output.is_none() {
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
    (r.project, errors)
}

impl Resolver {
    fn node(&mut self, expr: Expr) -> Arc<Node> {
        let id = self.project.fresh::<Node>();
        Arc::new(Node { id, expr })
    }

    fn sig_param(&mut self, p: &AParam) -> SigParam {
        SigParam { id: self.project.fresh::<Local>(), name: p.name.clone(), has_default: p.default.is_some() }
    }

    /// Feldnamen vorab einsammeln, damit die Reihenfolge der Definitionen keine Rolle spielt.
    fn prescan(&mut self, a: &A) {
        match &a.kind {
            AK::Bundle(fs) => {
                for (n, v) in fs {
                    self.known_fields.insert(n.clone());
                    self.prescan(v);
                }
            }
            AK::List(items) => {
                for (l, v) in items {
                    if let Some(l) = l {
                        self.known_fields.insert(l.clone());
                    }
                    self.prescan(v);
                }
            }
            AK::Field(e, n) => {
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

    fn lookup(&mut self, name: &str, pos: Pos) -> R<Found> {
        if self.event_depth > 0
            && (self.known_fields.contains(name) || builtins::BuiltinField::from_label(name).is_some())
        {
            return Ok(Found::EventField(self.field(name)));
        }
        for s in self.scopes.iter().rev() {
            if let Some(l) = s.get(name) {
                return Ok(Found::Local(l.clone()));
            }
        }
        let (base, nth) = match name.split_once('~') {
            Some((b, k)) => (b, k.parse::<usize>().ok()),
            None => (name, None),
        };
        if let Some(ids) = self.globals.get(base) {
            // Eigene Definitionen haben Vorrang vor gleichnamigen der Bibliothek.
            // (Bibliotheksdefinitionen sehen zuerst ihre eigene Bibliothek.)
            let want_library = self.in_library;
            let own: Vec<Id<Def>> = ids.iter().copied().filter(|i| self.library.contains(i) == want_library).collect();
            if nth.is_none() && own.len() == 1 {
                return Ok(Found::Def(own[0]));
            }
            return match (ids.len(), nth) {
                (1, None) => Ok(Found::Def(ids[0])),
                (_, Some(k)) if k >= 1 && k <= ids.len() => Ok(Found::Def(ids[k - 1])),
                (n, None) => Err(perr(pos, format!("`{name}` ist mehrdeutig: {n} Definitionen heißen so"))
                    .hint("mit `name~2` die zweite wählen")),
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
        let mut e = perr(pos, format!("Unbekannter Name `{name}`"));
        if let Some((_, c)) = best {
            e = e.hint(format!("Ähnlich: `{c}`. Meintest du das?"));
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
        let e = match &a.kind {
            AK::Int(n) => Expr::Lit(Lit::Int(*n)),
            AK::Num(v, u) => Expr::Lit(Lit::Num(*v, *u)),
            AK::Takt(t) => Expr::Lit(Lit::Takt(*t)),
            AK::Note(n) => Expr::Lit(Lit::Note(*n)),
            AK::Bool(b) => Expr::Lit(Lit::Bool(*b)),
            AK::Str(s) => return self.pattern(s, a.pos),
            AK::Name(n) => return self.name_value(n, a.pos),
            AK::List(items) => {
                let mut out = vec![];
                for (l, v) in items {
                    let label = l.as_ref().map(|l| self.field(l));
                    out.push(ListItem { label, value: self.expr(v)? });
                }
                Expr::List(out)
            }
            AK::Bundle(fs) => {
                let mut out = vec![];
                for (n, v) in fs {
                    let k = self.field(n);
                    if out.iter().any(|(x, _)| *x == k) {
                        return Err(perr(a.pos, format!("Feld `{n}` kommt doppelt vor")));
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
                    _ => Err(perr(r.pos, "Rechts von `|` muss eine Funktion stehen")),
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
            AK::Field(of, name) => {
                let of = self.expr(of)?;
                let field = self.field(name);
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
            if scope.insert(l.name.clone(), LocalInfo { id, sig: sig.clone() }).is_some() {
                return Err(perr(l.pos, format!("`{}` ist im Block doppelt definiert", l.name)));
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
        let (func, sig, fname) = match &callee.kind {
            AK::Name(n) => {
                let f = self.lookup(n, callee.pos)?;
                let sig = self.sig_of(&f);
                (self.found_node(&f), sig, n.clone())
            }
            _ => (self.expr(callee)?, Sig::Unknown, "diese Funktion".to_string()),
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
                return Err(perr(callee.pos, format!("`{fname}` nimmt keinen Eingang aus einer Kette")));
            };
            out.push(Arg { key: first.0, value: m });
            filled[0] = true;
        }
        // Benannte Argumente
        for a in args {
            let Some((name, npos)) = &a.name else { continue };
            if let Some(ix) = params.iter().position(|p| &p.1 == name) {
                if filled[ix] && !params[ix].3 {
                    return Err(perr(*npos, format!("Eingang `{name}` ist schon belegt")));
                }
                filled[ix] = true;
                let v = self.arg_value(params[ix].2, &a.value)?;
                out.push(Arg { key: params[ix].0, value: v });
            } else if open_fields {
                let k = self.field(name);
                let v = self.expr(&a.value)?;
                out.push(Arg { key: ParamKey::Field(k), value: v });
            } else {
                let valid: Vec<&str> = params.iter().map(|p| p.1.as_str()).collect();
                let e = perr(*npos, format!("`{fname}` hat keinen Eingang `{name}`"));
                return Err(if valid.is_empty() {
                    e
                } else {
                    e.hint(format!(
                        "Vorhanden: {}",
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
                    format!("Von `{fname}` ist die Signatur nicht bekannt; Eingänge müssen dann fehlen")
                } else {
                    format!("`{fname}` hat nur {} Eingänge, aber mehr Argumente", params.len())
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
                    Ok(self.node(Expr::FieldName(k)))
                }
                _ => Err(perr(a.pos, "Hier steht ein Feldname")),
            },
            ParamKind::Text => match &a.kind {
                AK::Str(s) => Ok(self.node(Expr::Lit(Lit::Text(s.clone())))),
                _ => Err(perr(a.pos, "Hier steht ein Text in Anführungszeichen")),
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
            if let Ok(v) = text.parse::<f64>() {
                return Ok(self.node(Expr::Lit(Lit::Num(v, Unit::None))));
            }
            return Err(perr(pos, format!("`{text}` ist keine Zahl")));
        }
        if let Some(n) = crate::parser::note_value(text) {
            return Ok(self.node(Expr::Lit(Lit::Note(n))));
        }
        self.name_value(text, pos)
    }
}
