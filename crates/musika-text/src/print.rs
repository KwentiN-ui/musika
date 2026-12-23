//! Kanonischer Drucker: Jeder Baum hat genau eine Textform, die wieder zu demselben Baum führt.
use crate::parser::note_name;
use musika_core::builtins;
use musika_core::{
    Arg, BuiltinId, Def, Expr, FieldKey, Id, Lit, Local, Node, ParamKey, Project, Step, Tiles, Time, Unit,
};
use std::collections::HashMap;

pub fn print_project(p: &Project) -> String {
    let mut pr = Printer::new(p);
    pr.wrap = true;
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
    let mut pr = Printer::new(p);
    pr.wrap = true;
    pr.def(d)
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
    /// Lange Anweisungen umbrechen (Formatierung); sonst eine Zeile je Anweisung.
    wrap: bool,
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
        let mut me = Printer { p, mark: None, wrap: false, names: HashMap::new(), lambdas: HashMap::new() };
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
            Tiles::Rest(_) => {}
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
        if d.is_unnamed() && !matches!(d.body.expr, Expr::Lambda { .. } | Expr::Block { .. }) {
            return self.lay(&d.body, -1, 0, 0);
        }
        let mut s = d.name.clone();
        match &d.body.expr {
            Expr::Lambda { params, body } => {
                s += &self.params(params);
                let col = s.chars().count();
                s += &self.body(body, 0, col);
            }
            _ => {
                let col = s.chars().count();
                s += &self.body(&d.body, 0, col);
            }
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

    /// ` = ausdruck` oder ` =` und eingerückter Block. `indent`: Einzug der Anweisung, `col`: Spalte nach dem Kopf.
    fn body(&self, n: &Node, indent: usize, col: usize) -> String {
        match &n.expr {
            Expr::Block { lets, result } => {
                let pad = " ".repeat(indent + 4);
                let mut s = String::from(" =\n");
                for l in lets {
                    let mut head = format!("{pad}{}", l.name);
                    match &l.value.expr {
                        Expr::Lambda { params, body } => {
                            head += &self.params(params);
                            let c = head.chars().count();
                            head += &self.body(body, indent + 4, c);
                        }
                        _ => {
                            let c = head.chars().count();
                            head += &self.body(&l.value, indent + 4, c);
                        }
                    }
                    s += &head;
                    s.push('\n');
                }
                s += &format!("{pad}{}", self.lay(result, -1, indent + 4, indent + 4));
                s
            }
            _ => format!(" = {}", self.lay(n, -1, indent, col + 3)),
        }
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
                Lit::Signed(n, k) => signed_text(*n, *k),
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
        match self.shape(func, args) {
            Shape::Infix { op, prec, l, r } => {
                let s = format!("{} {op} {}", self.expr(l, prec), self.expr(r, prec + 1));
                if prec < ctx {
                    format!("({s})")
                } else {
                    s
                }
            }
            Shape::Neg(x) => {
                let s = format!("-{}", self.expr(x, 4));
                if 4 < ctx {
                    format!("({s})")
                } else {
                    s
                }
            }
            Shape::Chain { main, callee, parts } => {
                let s = format!("{} | {}", self.expr(main, 0), self.tail(&callee, &parts, true));
                if ctx > 0 {
                    format!("({s})")
                } else {
                    s
                }
            }
            Shape::Plain { callee, parts } => self.tail(&callee, &parts, false),
            Shape::Bare(s) => s,
        }
    }

    /// `name(args)` in einer Zeile; in einer Kette entfallen leere Klammern.
    fn tail(&self, callee: &str, parts: &[Part], chain: bool) -> String {
        if parts.is_empty() {
            return if chain { callee.to_string() } else { format!("{callee}()") };
        }
        let v: Vec<String> = parts.iter().map(|p| p.flat(self)).collect();
        format!("{callee}({})", v.join(", "))
    }

    fn shape<'n>(&self, func: &'n Node, args: &'n [Arg]) -> Shape<'n> {
        // Operatoren
        if let Expr::Builtin(b) = &func.expr {
            let get = |k| args.iter().find(|a| a.key == ParamKey::Builtin(k)).map(|a| &a.value);
            if let (Some((op, prec)), Some(l), Some(r), 2) =
                (b.infix(), get(musika_core::BuiltinParam::In), get(musika_core::BuiltinParam::B), args.len())
            {
                return Shape::Infix { op: op.to_string(), prec: prec as i8, l, r };
            }
            if let (BuiltinId::Neg, Some(x), 1) = (b, get(musika_core::BuiltinParam::In), args.len()) {
                return Shape::Neg(x);
            }
            // `m | pitch(scale(a, b))` heißt kurz `m | scale(a, b)`
            if let (BuiltinId::Tonhöhe, Some(m), Some(of), 2) =
                (b, get(musika_core::BuiltinParam::In), get(musika_core::BuiltinParam::Tonart), args.len())
            {
                if let Expr::Call { func: f2, args: a2 } = &of.expr {
                    if matches!(f2.expr, Expr::Builtin(BuiltinId::Skala)) && a2.len() == 2 {
                        let parts = a2.iter().map(|a| Part { key: None, val: &a.value }).collect();
                        return Shape::Chain { main: m, callee: "scale".to_string(), parts };
                    }
                }
            }
        }
        let callee = match &func.expr {
            Expr::Builtin(b) => builtin_name(*b).to_string(),
            _ => self.expr(func, 5),
        };
        let Some(keys) = self.param_keys(func) else {
            // Signatur unbekannt: Eingänge der Reihe nach
            let parts = args.iter().map(|a| Part { key: None, val: &a.value }).collect();
            return Shape::Plain { callee, parts };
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
            let idx = order(a);
            let positional = if main.is_some() {
                idx == 1
            } else if first_variadic {
                idx == 0
            } else {
                !chain_ok && (idx == 0 || idx == 1 && order_has_first(&sorted_keys))
            } && keys.get(idx) == Some(&a.key)
                || (idx == 1 && main.is_some() && variadic(&a.key));
            let key = if positional { None } else { Some(self.key_name(func, &a.key)) };
            parts.push(Part { key, val: &a.value });
        }
        match main {
            Some(m) => Shape::Chain { main: &m.value, callee, parts },
            None if parts.is_empty() => {
                let bare = match &func.expr {
                    Expr::Builtin(b) => builtins::info(*b).no_required(),
                    Expr::Def(id) => match self.p.def(*id).map(|d| &d.body.expr) {
                        Some(Expr::Lambda { params, .. }) => params.iter().all(|p| p.default.is_some()),
                        _ => false,
                    },
                    _ => false,
                };
                Shape::Bare(if bare { callee } else { format!("{callee}()") })
            }
            None => Shape::Plain { callee, parts },
        }
    }

    // --- Umbruch -------------------------------------------------------------------------

    /// Ausdruck mit Zeilenumbruch, wenn er ab Spalte `col` nicht in die Zeile passt. `ind`: Einzug der Anweisung.
    fn lay(&self, n: &Node, ctx: i8, ind: usize, col: usize) -> String {
        let flat = self.expr(n, ctx);
        if !self.wrap || col + flat.chars().count() <= WIDTH {
            return flat;
        }
        let broken = match &n.expr {
            Expr::Call { func, args } => self.lay_call(func, args, ctx, ind, col),
            Expr::List(items) => {
                let v: Vec<(Option<String>, &Node)> =
                    items.iter().map(|i| (i.label.map(|l| format!("{}: ", self.field_name(l))), &*i.value)).collect();
                Some(self.lay_items("[", "]", &v, ind))
            }
            Expr::Bundle(fs) if !fs.is_empty() => {
                let v: Vec<(Option<String>, &Node)> =
                    fs.iter().map(|(k, v)| (Some(format!("{}: ", self.field_name(*k))), &**v)).collect();
                Some(self.lay_items("{", "}", &v, ind))
            }
            Expr::Lambda { params, body } => {
                let head = if params.len() == 1 && params[0].default.is_none() {
                    params[0].name.clone()
                } else {
                    self.params(params)
                };
                let wrap = ctx >= 0;
                let head = format!("{}{head} -> ", if wrap { "(" } else { "" });
                let b = self.lay(body, -1, ind, col + head.chars().count());
                Some(format!("{head}{b}{}", if wrap { ")" } else { "" }))
            }
            _ => None,
        };
        broken.unwrap_or(flat)
    }

    fn lay_call(&self, func: &Node, args: &[Arg], ctx: i8, ind: usize, col: usize) -> Option<String> {
        match self.shape(func, args) {
            Shape::Infix { op, prec, l, r } => {
                let wrap = prec < ctx;
                let c = col + usize::from(wrap);
                let ls = self.lay(l, prec, ind, c);
                let c = advance(c, &ls) + op.chars().count() + 2;
                let rs = self.lay(r, prec + 1, ind, c);
                let s = format!("{ls} {op} {rs}");
                Some(if wrap { format!("({s})") } else { s })
            }
            Shape::Neg(x) => {
                let wrap = 4 < ctx;
                let c = col + 1 + usize::from(wrap);
                let s = format!("-{}", self.lay(x, 4, ind, c));
                Some(if wrap { format!("({s})") } else { s })
            }
            Shape::Chain { main, callee, parts } => {
                // Kette bis zum Anfang ablaufen: a | f | g
                let mut links = vec![(callee, parts)];
                let mut base = main;
                while let Expr::Call { func, args } = &base.expr {
                    match self.shape(func, args) {
                        Shape::Chain { main, callee, parts } => {
                            links.push((callee, parts));
                            base = main;
                        }
                        _ => break,
                    }
                }
                links.reverse();
                let wrap = ctx > 0;
                let mut s = String::from(if wrap { "(" } else { "" });
                s += &self.lay(base, 0, ind, col + usize::from(wrap));
                for (callee, parts) in &links {
                    s += &format!("\n{}| ", " ".repeat(ind + 4));
                    s += &self.lay_tail(callee, parts, true, ind + 4, ind + 6);
                }
                if wrap {
                    s.push(')');
                }
                Some(s)
            }
            Shape::Plain { callee, parts } => Some(self.lay_tail(&callee, &parts, false, ind, col)),
            Shape::Bare(_) => None,
        }
    }

    /// `name(args)`: in einer Zeile, wenn es passt; sonst ein Eingang je Zeile.
    fn lay_tail(&self, callee: &str, parts: &[Part], chain: bool, ind: usize, col: usize) -> String {
        let flat = self.tail(callee, parts, chain);
        if col + flat.chars().count() <= WIDTH || parts.is_empty() {
            return flat;
        }
        // Ein einzelner Eingang, der eine Liste oder ein Bündel ist, hängt sich direkt an die Klammer.
        if let [Part { key: None, val }] = parts {
            if matches!(val.expr, Expr::List(_) | Expr::Bundle(_)) {
                let head = format!("{callee}(");
                let inner = self.lay(val, -1, ind, col + head.chars().count());
                return format!("{head}{inner})");
            }
        }
        let v: Vec<(Option<String>, &Node)> =
            parts.iter().map(|p| (p.key.as_ref().map(|k| format!("{k}: ")), p.val)).collect();
        self.lay_items(&format!("{callee}("), ")", &v, ind)
    }

    /// Öffner, ein Element je Zeile (Einzug +4, mit Komma), Schließer in der Spalte der Anweisung.
    fn lay_items(&self, open: &str, close: &str, items: &[(Option<String>, &Node)], ind: usize) -> String {
        let pad = " ".repeat(ind + 4);
        let mut s = format!("{open}\n");
        for (key, val) in items {
            let k = key.clone().unwrap_or_default();
            let v = self.lay(val, -1, ind + 4, ind + 4 + k.chars().count());
            s += &format!("{pad}{k}{v},\n");
        }
        s += &" ".repeat(ind);
        s += close;
        s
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
            Tiles::Rest(dash) => if *dash { "-" } else { "~" }.into(),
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
            Expr::Lit(Lit::Signed(n, k)) => signed_text(*n, *k),
            Expr::Lit(Lit::Num(v, Unit::None)) => num_text(*v, Unit::None),
            Expr::Lit(Lit::Note(m)) => note_name(*m),
            // Name oder Aufruf ohne Argumente
            Expr::Call { func, args } if args.is_empty() => self.expr(func, 6),
            _ => self.expr(n, 6),
        }
    }
}

/// Zeilenbreite, ab der umgebrochen wird.
const WIDTH: usize = 100;

enum Shape<'n> {
    Infix { op: String, prec: i8, l: &'n Node, r: &'n Node },
    Neg(&'n Node),
    Chain { main: &'n Node, callee: String, parts: Vec<Part<'n>> },
    Plain { callee: String, parts: Vec<Part<'n>> },
    Bare(String),
}

struct Part<'n> {
    key: Option<String>,
    val: &'n Node,
}

impl Part<'_> {
    fn flat(&self, pr: &Printer) -> String {
        match &self.key {
            Some(k) => format!("{k}: {}", pr.expr(self.val, -1)),
            None => pr.expr(self.val, -1),
        }
    }
}

/// Spalte hinter einem (evtl. mehrzeiligen) Text, der in Spalte `col` beginnt.
fn advance(col: usize, s: &str) -> usize {
    match s.rfind('\n') {
        Some(i) => s[i + 1..].chars().count(),
        None => col + s.chars().count(),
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

fn signed_text(n: i64, k: i64) -> String {
    format!("{n}{}", if k >= 0 { "#".repeat(k as usize) } else { "b".repeat((-k) as usize) })
}
