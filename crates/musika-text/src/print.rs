//! Kanonischer Drucker: Jeder Baum hat genau eine Textform, die wieder zu demselben Baum führt.
use crate::parser::note_name;
use musika_core::builtins;
use musika_core::{
    Arg, BuiltinId, Def, Expr, FieldKey, Id, Lit, Local, Node, ParamKey, Project, Step, Tiles, Time, Unit,
};
use std::collections::HashMap;

pub fn print_project(p: &Project) -> String {
    let pr = Printer::new(p);
    let mut out = String::new();
    for d in p.defs.iter().filter(|d| !d.library) {
        let s = pr.def(d);
        let multi = s.contains('\n');
        if multi && !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(&s);
        out.push('\n');
        if multi {
            out.push('\n');
        }
    }
    out
}

pub fn print_def(p: &Project, d: &Def) -> String {
    Printer::new(p).def(d)
}

/// Text eines Knotens (für Meldungen).
pub fn print_node(p: &Project, n: &Node) -> String {
    Printer::new(p).expr(n, -1)
}

/// Definition mit einem markierten Knoten: Beginn `\u{1}`, Ende `\u{2}`.
pub fn print_def_marked(p: &Project, d: &Def, mark: Id<Node>) -> String {
    let mut pr = Printer::new(p);
    pr.mark = Some(mark);
    pr.def(d)
}

struct Printer<'a> {
    p: &'a Project,
    mark: Option<Id<Node>>,
    names: HashMap<Id<Local>, String>,
    lambdas: HashMap<Id<Local>, Vec<Id<Local>>>,
}

fn ratio_text(r: Time) -> String {
    if *r.denom() == 1 {
        return r.numer().to_string();
    }
    // exakter Dezimalbruch, wenn möglich
    let (mut d, mut twos, mut fives) = (*r.denom(), 0, 0);
    while d % 2 == 0 {
        d /= 2;
        twos += 1;
    }
    while d % 5 == 0 {
        d /= 5;
        fives += 1;
    }
    if d == 1 {
        let digits = twos.max(fives);
        let scale = 10i64.pow(digits);
        let n = r.numer() * (scale / r.denom());
        let (ip, fp) = (n / scale, (n % scale).abs());
        let sign = if n < 0 && ip == 0 { "-" } else { "" };
        return format!("{sign}{ip}.{fp:0width$}", width = digits as usize);
    }
    format!("{}", *r.numer() as f64 / *r.denom() as f64)
}

fn num_text(v: f64, u: Unit) -> String {
    let mut s = format!("{v}");
    if u == Unit::None && !s.contains('.') {
        s.push_str(".0");
    }
    if u != Unit::None {
        s.push(' ');
        s.push_str(u.label());
    }
    s
}

impl<'a> Printer<'a> {
    fn new(p: &'a Project) -> Self {
        let mut me = Printer { p, mark: None, names: HashMap::new(), lambdas: HashMap::new() };
        for d in &p.defs {
            me.collect(&d.body);
        }
        me
    }

    fn collect(&mut self, n: &Node) {
        match &n.expr {
            Expr::Lambda { params, body } => {
                for p in params {
                    self.names.insert(p.id, p.name.clone());
                    if let Some(d) = &p.default {
                        self.collect(d);
                    }
                }
                self.collect(body);
            }
            Expr::Block { lets, result } => {
                for l in lets {
                    self.names.insert(l.id, l.name.clone());
                    if let Expr::Lambda { params, .. } = &l.value.expr {
                        self.lambdas.insert(l.id, params.iter().map(|p| p.id).collect());
                    }
                    self.collect(&l.value);
                }
                self.collect(result);
            }
            Expr::List(items) => items.iter().for_each(|i| self.collect(&i.value)),
            Expr::Bundle(fs) => fs.iter().for_each(|(_, v)| self.collect(v)),
            Expr::Call { func, args } => {
                self.collect(func);
                args.iter().for_each(|a| self.collect(&a.value));
            }
            Expr::Field { of, .. } => self.collect(of),
            Expr::Pattern(t) => self.collect_tiles(t),
            _ => {}
        }
    }

    fn collect_tiles(&mut self, t: &Tiles) {
        match t {
            Tiles::Atom(n) => self.collect(n),
            Tiles::Seq(s) => s.iter().for_each(|s| self.collect_tiles(&s.tile)),
            Tiles::Stack(v) | Tiles::Alt(v) | Tiles::Bars(v) => v.iter().for_each(|t| self.collect_tiles(t)),
            Tiles::Fast(t, _) | Tiles::Slow(t, _) | Tiles::Maybe(t, _) => self.collect_tiles(t),
            Tiles::Euclid { tile, .. } => self.collect_tiles(tile),
            Tiles::Rest => {}
        }
    }

    fn def_name(&self, id: Id<Def>) -> String {
        let Some(d) = self.p.def(id) else { return format!("missing_{}", id.raw()) };
        let same: Vec<_> = self.p.defs_named(&d.name);
        let own = same.iter().filter(|i| self.p.def(**i).is_some_and(|x| !x.library)).count();
        if same.len() > 1 && !(own == 1 && !d.library) {
            let k = same.iter().position(|x| *x == id).unwrap_or(0) + 1;
            format!("{}~{k}", d.name)
        } else {
            d.name.clone()
        }
    }

    fn field_name(&self, k: FieldKey) -> String {
        match k {
            FieldKey::Builtin(b) => b.label().to_string(),
            FieldKey::User(id) => self.p.field(id).map_or_else(|| format!("feld_{}", id.raw()), |f| f.name.clone()),
        }
    }

    fn local_name(&self, id: Id<Local>) -> String {
        self.names.get(&id).cloned().unwrap_or_else(|| format!("lokal_{}", id.raw()))
    }

    pub fn def(&self, d: &Def) -> String {
        let mut s = d.name.clone();
        match &d.body.expr {
            Expr::Lambda { params, body } => {
                s += &self.params(params);
                s += &self.body(body, 0);
            }
            _ => s += &self.body(&d.body, 0),
        }
        s
    }

    fn params(&self, ps: &[musika_core::Param]) -> String {
        let v: Vec<String> = ps
            .iter()
            .map(|p| match &p.default {
                Some(d) => format!("{}: {}", p.name, self.expr(d, 0)),
                None => p.name.clone(),
            })
            .collect();
        format!("({})", v.join(", "))
    }

    /// ` = ausdruck` oder ` =` und eingerückter Block.
    fn body(&self, n: &Node, indent: usize) -> String {
        match &n.expr {
            Expr::Block { lets, result } => {
                let pad = " ".repeat(indent + 4);
                let mut s = String::from(" =\n");
                for l in lets {
                    s += &format!("{pad}{}", l.name);
                    match &l.value.expr {
                        Expr::Lambda { params, body } => {
                            s += &self.params(params);
                            s += &self.body(body, indent + 4);
                        }
                        _ => s += &self.body(&l.value, indent + 4),
                    }
                    s.push('\n');
                }
                s += &format!("{pad}{}", self.expr(result, -1));
                s
            }
            _ => format!(" = {}", self.expr(n, -1)),
        }
    }

    fn arg_list(&self, items: &[String]) -> String {
        items.join(", ")
    }

    /// `ctx`: Bindungsstrength der Umgebung. -1 = frei, 0 = Kettenglied, 1 Vergleich, 2 Summe, 3 Produkt, 4 Vorzeichen, 5 Nachsatz.
    fn expr(&self, n: &Node, ctx: i8) -> String {
        let s = self.expr_inner(n, ctx);
        if self.mark == Some(n.id) {
            format!("\u{1}{s}\u{2}")
        } else {
            s
        }
    }

    fn expr_inner(&self, n: &Node, ctx: i8) -> String {
        match &n.expr {
            Expr::Lit(l) => match l {
                Lit::Int(i) => i.to_string(),
                Lit::Num(v, u) => num_text(*v, *u),
                Lit::Takt(t) => {
                    if *t.denom() == 1 {
                        format!("{} bar", t.numer())
                    } else {
                        format!("{}/{} bar", t.numer(), t.denom())
                    }
                }
                Lit::Note(m) => note_name(*m),
                Lit::Bool(b) => if *b { "true" } else { "false" }.into(),
                Lit::Text(s) => format!("\"{s}\""),
            },
            Expr::Pattern(t) => format!("\"{}\"", self.tiles_top(t)),
            Expr::List(items) => {
                let v: Vec<String> = items
                    .iter()
                    .map(|i| match i.label {
                        Some(l) => format!("{}: {}", self.field_name(l), self.expr(&i.value, -1)),
                        None => self.expr(&i.value, -1),
                    })
                    .collect();
                format!("[{}]", v.join(", "))
            }
            Expr::Bundle(fs) => {
                if fs.is_empty() {
                    return "{}".into();
                }
                let v: Vec<String> =
                    fs.iter().map(|(k, v)| format!("{}: {}", self.field_name(*k), self.expr(v, -1))).collect();
                format!("{{ {} }}", v.join(", "))
            }
            Expr::Def(id) => self.def_name(*id),
            Expr::Builtin(b) => builtin_name(*b).to_string(),
            Expr::Local(id) => self.local_name(*id),
            Expr::Call { func, args } => self.call(func, args, ctx),
            Expr::Lambda { params, body } => {
                let head = if params.len() == 1 && params[0].default.is_none() {
                    params[0].name.clone()
                } else {
                    self.params(params)
                };
                let s = format!("{head} -> {}", self.expr(body, -1));
                if ctx >= 0 {
                    format!("({s})")
                } else {
                    s
                }
            }
            Expr::Block { .. } => "/* Block */".into(),
            Expr::Field { of, field } => format!("{}.{}", self.expr(of, 5), self.field_name(*field)),
            Expr::EventField(k) | Expr::FieldName(k) => self.field_name(*k),
            Expr::Invalid(m) => format!("/* invalid: {m} */"),
        }
    }

    fn param_keys(&self, func: &Node) -> Option<Vec<ParamKey>> {
        match &func.expr {
            Expr::Builtin(b) => Some(builtins::info(*b).params.iter().map(|p| ParamKey::Builtin(p.id)).collect()),
            Expr::Def(id) => match &self.p.def(*id)?.body.expr {
                Expr::Lambda { params, .. } => Some(params.iter().map(|p| ParamKey::User(p.id)).collect()),
                _ => None,
            },
            Expr::Local(id) => self.lambdas.get(id).map(|v| v.iter().map(|p| ParamKey::User(*p)).collect()),
            _ => None,
        }
    }

    fn call(&self, func: &Node, args: &[Arg], ctx: i8) -> String {
        // Operatoren
        if let Expr::Builtin(b) = &func.expr {
            let get = |k| args.iter().find(|a| a.key == ParamKey::Builtin(k)).map(|a| &a.value);
            if let (Some((op, prec)), Some(l), Some(r), 2) =
                (b.infix(), get(musika_core::BuiltinParam::In), get(musika_core::BuiltinParam::B), args.len())
            {
                let prec = prec as i8;
                let s = format!("{} {op} {}", self.expr(l, prec), self.expr(r, prec + 1));
                return if prec < ctx { format!("({s})") } else { s };
            }
            if let (BuiltinId::Neg, Some(x), 1) = (b, get(musika_core::BuiltinParam::In), args.len()) {
                let s = format!("-{}", self.expr(x, 4));
                return if 4 < ctx { format!("({s})") } else { s };
            }
        }
        let callee = match &func.expr {
            Expr::Builtin(b) => builtin_name(*b).to_string(),
            _ => self.expr(func, 5),
        };
        let Some(keys) = self.param_keys(func) else {
            // Signatur unbekannt: Eingänge der Reihe nach
            let v: Vec<String> = args.iter().map(|a| self.expr(&a.value, -1)).collect();
            return format!("{callee}({})", v.join(", "));
        };
        let first_variadic =
            matches!(&func.expr, Expr::Builtin(b) if builtins::info(*b).params.first().is_some_and(|p| p.variadic));
        let variadic = |k: &ParamKey| match (&func.expr, k) {
            (Expr::Builtin(b), ParamKey::Builtin(id)) => builtins::info(*b).param(*id).is_some_and(|p| p.variadic),
            _ => false,
        };
        let order = |a: &Arg| keys.iter().position(|k| *k == a.key).unwrap_or(usize::MAX);
        let mut sorted: Vec<&Arg> = args.iter().collect();
        sorted.sort_by_key(|a| order(a)); // stabil: Felder und Variadisches behalten ihre Reihenfolge
        let chain_ok = match &func.expr {
            Expr::Builtin(b) => builtins::info(*b)
                .params
                .first()
                .is_some_and(|p| matches!(p.id, builtins::BuiltinParam::In | builtins::BuiltinParam::Nummer)),
            _ => true,
        };
        let main = if first_variadic || !chain_ok {
            None
        } else {
            keys.first().and_then(|k| sorted.iter().position(|a| a.key == *k)).map(|i| sorted.remove(i))
        };
        let sorted_keys: Vec<usize> = sorted.iter().map(|a| order(a)).collect();
        let mut parts = vec![];
        for a in &sorted {
            let v = self.expr(&a.value, -1);
            let idx = order(a);
            let positional = if main.is_some() {
                idx == 1
            } else if first_variadic {
                idx == 0
            } else {
                !chain_ok && (idx == 0 || idx == 1 && order_has_first(&sorted_keys))
            } && keys.get(idx) == Some(&a.key)
                || (idx == 1 && main.is_some() && variadic(&a.key));
            if positional {
                parts.push(v);
            } else {
                parts.push(format!("{}: {v}", self.key_name(func, &a.key)));
            }
        }
        match main {
            Some(m) => {
                let call = if parts.is_empty() { callee } else { format!("{callee}({})", self.arg_list(&parts)) };
                let s = format!("{} | {call}", self.expr(&m.value, 0));
                if ctx > 0 {
                    format!("({s})")
                } else {
                    s
                }
            }
            None if parts.is_empty() => {
                let bare = match &func.expr {
                    Expr::Builtin(b) => builtins::info(*b).no_required(),
                    Expr::Def(id) => match self.p.def(*id).map(|d| &d.body.expr) {
                        Some(Expr::Lambda { params, .. }) => params.iter().all(|p| p.default.is_some()),
                        _ => false,
                    },
                    _ => false,
                };
                if bare {
                    callee
                } else {
                    format!("{callee}()")
                }
            }
            None => format!("{callee}({})", self.arg_list(&parts)),
        }
    }

    fn key_name(&self, func: &Node, k: &ParamKey) -> String {
        match k {
            ParamKey::Builtin(b) => b.label().to_string(),
            ParamKey::Field(f) => self.field_name(*f),
            ParamKey::User(id) => {
                let _ = func;
                self.local_name(*id)
            }
        }
    }

    // --- Muster --------------------------------------------------------------------------

    fn tiles_top(&self, t: &Tiles) -> String {
        match t {
            Tiles::Seq(steps) => self.steps(steps),
            Tiles::Stack(v) => v.iter().map(|t| self.tiles_top(t)).collect::<Vec<_>>().join(", "),
            Tiles::Bars(v) => v.iter().map(|t| self.tiles_top(t)).collect::<Vec<_>>().join(" | "),
            other => self.tile(other),
        }
    }

    fn steps(&self, steps: &[Step]) -> String {
        steps
            .iter()
            .map(|s| {
                let mut x = self.tile(&s.tile);
                if s.weight != Time::from_integer(1) {
                    x += &format!("@{}", ratio_text(s.weight));
                }
                x
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn tile(&self, t: &Tiles) -> String {
        match t {
            Tiles::Rest => "~".into(),
            Tiles::Atom(n) => self.leaf(n),
            Tiles::Seq(steps) => format!("[{}]", self.steps(steps)),
            Tiles::Stack(v) => format!("[{}]", v.iter().map(|t| self.tiles_top(t)).collect::<Vec<_>>().join(", ")),
            Tiles::Alt(v) => format!("<{}>", v.iter().map(|t| self.tile(t)).collect::<Vec<_>>().join(" ")),
            Tiles::Fast(t, n) => format!("{}*{}", self.tile(t), ratio_text(*n)),
            Tiles::Slow(t, n) => format!("{}/{}", self.tile(t), ratio_text(*n)),
            Tiles::Euclid { tile, k, n } => format!("{}({k},{n})", self.tile(tile)),
            Tiles::Maybe(t, p) => {
                if *p == Time::new(1, 2) {
                    format!("{}?", self.tile(t))
                } else {
                    format!("{}?{}", self.tile(t), ratio_text(*p))
                }
            }
            Tiles::Bars(_) => format!("[{}]", self.tiles_top(t)),
        }
    }

    fn leaf(&self, n: &Node) -> String {
        match &n.expr {
            Expr::Lit(Lit::Int(i)) => i.to_string(),
            Expr::Lit(Lit::Num(v, Unit::None)) => num_text(*v, Unit::None),
            Expr::Lit(Lit::Note(m)) => note_name(*m),
            // Name oder Aufruf ohne Argumente
            Expr::Call { func, args } if args.is_empty() => self.expr(func, 6),
            _ => self.expr(n, 6),
        }
    }
}

/// Der Haupteingang ist belegt, also darf der nächste unbenannt folgen.
fn order_has_first(ix: &[usize]) -> bool {
    ix.contains(&0)
}

fn builtin_name(b: BuiltinId) -> &'static str {
    match b {
        BuiltinId::Add => "plus",
        BuiltinId::Sub => "minus",
        BuiltinId::Mul => "mal",
        BuiltinId::Div => "durch",
        _ => b.name(),
    }
}
