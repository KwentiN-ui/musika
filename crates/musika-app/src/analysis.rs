//! Prüfen und Sonden: je Zelle Typ, Meldungen und eine Vorschau des Werts.
use crate::doc::{cell_name, join_cells};
use musika_core::Time;
use musika_eval::{Interp, Value};
use num_rational::Ratio;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Ev {
    pub start: f64,
    pub dur: f64,
    /// Höhe (Halbtöne gegen a4 für Frequenzen, sonst der Zahlenwert)
    pub y: f64,
    pub label: String,
    pub strength: f64,
}

/// Ansicht eines Ablaufs: Abschnitte hintereinander, darunter je Feld eine Spur.
#[derive(Clone, Debug)]
pub struct FlowView {
    pub total: f64,
    pub sections: Vec<SectionView>,
    pub lanes: Vec<Lane>,
}

#[derive(Clone, Debug)]
pub struct SectionView {
    pub name: String,
    pub start: f64,
    pub len: f64,
}

#[derive(Clone, Debug)]
pub struct Lane {
    pub name: String,
    /// (Beginn, Länge, Dichte 0..1) je Abschnitt, in dem das Feld vorkommt
    pub spans: Vec<(f64, f64, f32)>,
}

#[derive(Clone, Debug)]
pub enum Probe {
    Flow(FlowView),
    None,
    Text(String),
    Events(Vec<Ev>),
    Curve(Vec<f64>),
    /// Klang: die Oberfläche rechnet je nach Tab eine Wellenform oder ein Frequenzbild um die Abspielmarke
    Sound(SoundRef),
    /// Wellenform (scope), Abtastwerte -1..1
    Scope(Vec<f32>),
    /// Frequenzbild (spectrum) in dB, 20 Hz bis 20 kHz logarithmisch
    Spectrum(Vec<f32>),
}

/// Ein Klangwert (Spur oder Klangsignal) für die Sonden.
#[derive(Clone)]
pub struct SoundRef(pub Value);

impl std::fmt::Debug for SoundRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SoundRef({})", self.0.kind())
    }
}

#[derive(Clone, Debug)]
pub struct CellInfo {
    pub name: Option<String>,
    pub ty: Option<String>,
    pub messages: Vec<String>,
    /// Reparaturen zu den Meldungen dieser Zelle (Tasten)
    pub fixes: Vec<Fix>,
    pub probe: Probe,
    /// Ergibt Klang (Spur): kann gehört werden
    pub sound: bool,
    /// Zellen (Index), die diese Definition verwenden
    pub used_by: Vec<usize>,
}

/// Eine Reparatur, die eine Meldung anbietet: In Zelle `cell` wird der Bereich `start..end` (Zeichen) durch `with` ersetzt.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub cell: usize,
    pub start: usize,
    pub end: usize,
    pub with: String,
    pub label: String,
}

/// Beschriftung der Zeilen eines Musterblatts aus seiner Verwendung (Regel 7 in `fach-editoren.md`): Notennamen, wenn das
/// Muster in `pick(Tonleiter)` geht, Klangnamen bei `pick(kit)`.
#[derive(Clone, Debug, Default)]
pub struct RowLabels {
    names: std::collections::BTreeMap<i64, String>,
    /// Länge der Tonleiter: Zeilen `1`, `1 + n`, ... sind Grundtöne
    pub period: Option<i64>,
    /// Verschiebung der Zeilennummern gegenüber der Tonleiter (Versatz des Musters), für die Grundtöne
    pub root_shift: i64,
    /// Bei Klangnamen: so viele Zeilen hat das Raster (`1..=n`)
    pub drum_rows: Option<i64>,
}

impl RowLabels {
    pub fn label(&self, v: i64) -> Option<&str> {
        self.names.get(&v).map(|s| s.as_str())
    }
}

/// Name einer Frequenz als Note (`a3`, `c#4`), Mitte: a4 = 440 Hz.
fn note_name(freq: f64) -> String {
    const NAMES: [&str; 12] = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"];
    let midi = (69.0 + 12.0 * (freq / 440.0).log2()).round() as i64;
    format!("{}{}", NAMES[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

/// Sucht in `n` alle `pick(Nummer, Aus)`: Ausdruck der Nummern und der Auswahl. Auch der Aufruf einer Funktion, deren
/// Rumpf ihren ersten Parameter in `pick(..)` gibt (`in | drums`), zählt, eine Ebene tief.
fn picks<'a>(
    project: &'a musika_core::Project,
    n: &'a musika_core::Node,
    out: &mut Vec<(&'a musika_core::Node, &'a musika_core::Node)>,
    depth: u8,
) {
    use musika_core::{BuiltinId as B, BuiltinParam as P, Expr, ParamKey};
    if let Expr::Call { func, args } = &n.expr {
        if matches!(func.expr, Expr::Builtin(B::Wählen)) {
            let get = |k: P| args.iter().find(|a| a.key == ParamKey::Builtin(k)).map(|a| a.value.as_ref());
            if let (Some(num), Some(of)) = (get(P::Nummer), get(P::Aus)) {
                out.push((num, of));
            }
        } else if matches!(func.expr, Expr::Builtin(B::Tonhöhe)) {
            let get = |k: P| args.iter().find(|a| a.key == ParamKey::Builtin(k)).map(|a| a.value.as_ref());
            if let (Some(num), Some(of)) = (get(P::In), get(P::Tonart)) {
                out.push((num, of));
            }
        } else if let (Expr::Def(fid), 0) = (&func.expr, depth) {
            // `in | drums`: im Rumpf nach `pick(<erster Parameter>, Aus)` suchen, das Argument ist die Nummer
            if let (Some(def), Some(first)) = (project.def(*fid), args.first()) {
                if let Expr::Lambda { params, body } = &def.body.expr {
                    let mut inner = vec![];
                    picks(project, body, &mut inner, 1);
                    for (num, of) in inner {
                        if matches!((&num.expr, params.first()), (Expr::Local(l), Some(p)) if *l == p.id) {
                            out.push((first.value.as_ref(), of));
                        }
                    }
                }
            }
        }
    }
    for c in n.children() {
        picks(project, c, out, depth);
    }
}

/// Muster mit festem Versatz: `"1 3"` (0), `m + 2` oder `m - 14`. Liefert den Quellausdruck (Literal oder Verweis) und den
/// Versatz. Alles andere (wechselnder Versatz `+ "<0 3>"`, Rechnung mit Signalen) ergibt keine Namen.
fn with_offset(n: &musika_core::Node) -> Option<(&musika_core::Node, i64)> {
    use musika_core::{BuiltinId as B, BuiltinParam as P, Expr, Lit, ParamKey};
    if let Expr::Call { func, args } = &n.expr {
        let sign = match func.expr {
            Expr::Builtin(B::Add) => 1,
            Expr::Builtin(B::Sub) => -1,
            _ => return None,
        };
        let get = |k: P| args.iter().find(|a| a.key == ParamKey::Builtin(k)).map(|a| a.value.as_ref());
        if let (Some(x), Some(k)) = (get(P::In), get(P::B)) {
            if let Expr::Lit(Lit::Int(k)) = k.expr {
                return Some((x, sign * k));
            }
        }
        return None;
    }
    Some((n, 0))
}

/// Die Auswahl, in die Nummern gehen: Klangnamen (`kit`) oder Tonleiter.
enum Pool {
    Sounds(Vec<String>),
    Scale(std::rc::Rc<musika_eval::ListV>),
}

impl Pool {
    /// Zeilennamen für Nummern, die um `k` versetzt gewählt werden.
    fn labels(&self, k: i64) -> RowLabels {
        let mut l = RowLabels::default();
        match self {
            Pool::Sounds(names) => {
                if k == 0 {
                    l.drum_rows = Some(names.len() as i64);
                }
                for v in -14..=30 {
                    if let Some(n) = usize::try_from(v + k - 1).ok().and_then(|i| names.get(i)) {
                        l.names.insert(v, n.clone());
                    }
                }
            }
            Pool::Scale(list) => {
                l.period = Some(list.items.len() as i64);
                l.root_shift = k;
                for v in -14..=30 {
                    if let Some(Value::Num(f, _)) = list.get(v + k) {
                        l.names.insert(v, note_name(f));
                    }
                }
            }
        }
        l
    }
}

/// Beschriftungen je Zelle: Muster, die in `pick(...)` gehen, bekommen die Namen der gewählten Elemente.
fn row_labels(
    it: &std::rc::Rc<Interp>,
    ids: &[(String, musika_core::Id<musika_core::Def>)],
    by_name: &HashMap<String, usize>,
    cells: usize,
) -> Vec<Option<RowLabels>> {
    use musika_core::Expr;
    let mut out: Vec<Option<RowLabels>> = vec![None; cells];
    let project = it.project();
    for (user_name, user_id) in ids {
        let (Some(def), Some(&user_cell)) = (project.def(*user_id), by_name.get(user_name)) else { continue };
        let mut found = vec![];
        picks(project, &def.body, &mut found, 0);
        for (num, of) in found {
            // Klangnamen: `pick(kit)` mit einer Liste von Definitionen
            let sounds = |node: &musika_core::Node| -> Option<Vec<String>> {
                let Expr::Def(id) = &node.expr else { return None };
                let Expr::List(items) = &project.def(*id)?.body.expr else { return None };
                items
                    .iter()
                    .map(|i| match &i.value.expr {
                        Expr::Def(d) => project.def(*d).map(|d| d.name.clone()),
                        _ => None,
                    })
                    .collect()
            };
            let pool = if let Some(names) = sounds(of) {
                Pool::Sounds(names)
            } else if let Ok(Value::List(l)) = it.eval(&std::sync::Arc::new(of.clone()), &musika_eval::Env::default()) {
                if !l.items.iter().all(|v| matches!(v, Value::Num(_, d) if *d == musika_core::Dim::FREQ)) {
                    continue;
                }
                Pool::Scale(l)
            } else {
                continue;
            };
            // Quelle der Nummern: ein Muster in dieser Zelle oder in einer anderen (`m`), je mit festem Versatz
            let Some((src, k)) = with_offset(num) else { continue };
            let target = match &src.expr {
                Expr::Pattern(_) => Some((user_cell, k)),
                Expr::Def(id) => project.def(*id).and_then(|d| {
                    let cell = *by_name.get(&d.name)?;
                    // die Quelle selbst darf `m - 14` sein
                    let (inner, k2) = with_offset(&d.body)?;
                    matches!(inner.expr, Expr::Pattern(_)).then_some((cell, k + k2))
                }),
                _ => None,
            };
            if let Some((cell, k)) = target {
                if out[cell].is_none() {
                    out[cell] = Some(pool.labels(k));
                }
            }
        }
    }
    out
}

pub struct Analysis {
    pub infos: Vec<CellInfo>,
    /// Zeilenbeschriftung je Zelle (aus der Verwendung des Musters)
    pub labels: Vec<Option<RowLabels>>,
    pub has_output: bool,
    pub probe_bars: i64,
    /// erster angezeigter Takt (0-basiert), Beginn des Schleifenfensters
    pub probe_from: i64,
    pub has_errors: bool,
    /// Ausdrücke des Stücks mit Textbereich (Pfad-Leiste)
    pub nodes: Vec<musika_text::resolve::NodeSpan>,
    /// Zeile, in der jede Zelle im zusammengesetzten Text beginnt (1-basiert)
    pub first_line: Vec<usize>,
    pub interp: Option<std::rc::Rc<Interp>>,
}

impl Analysis {
    /// Ausdrücke, die die Stelle `char_idx` (Zeichenindex im Zellentext) der Zelle `k` umschließen, groß nach klein.
    /// Je Eintrag: Zeichenbereich im Zellentext, Knoten und Beschriftung.
    pub fn path_in_cell(&self, k: usize, cell: &str, char_idx: usize) -> Vec<NodeAt> {
        let Some(&first) = self.first_line.get(k) else { return vec![] };
        let (mut line, mut col) = (first, 1);
        for c in cell.chars().take(char_idx) {
            if c == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }
        let to_idx = |(l, c): (usize, usize)| -> usize {
            let mut idx = 0;
            for (i, text_line) in cell.split('\n').enumerate() {
                if first + i == l {
                    return idx + (c - 1).min(text_line.chars().count());
                }
                idx += text_line.chars().count() + 1;
            }
            idx
        };
        let end_line = first + cell.split('\n').count();
        let mut v = vec![];
        for n in self.nodes.iter().filter(|n| n.file == 0 && n.start <= (line, col) && (line, col) <= n.end) {
            if n.start.0 < first || n.start.0 >= end_line {
                continue;
            }
            v.push((n, to_idx(n.start), to_idx(n.end)));
        }
        v.sort_by(|a, b| a.1.cmp(&b.1).then(b.2.cmp(&a.2)));
        v.dedup_by(|a, b| a.1 == b.1 && a.2 == b.2);
        v.into_iter()
            .map(|(n, s, e)| NodeAt { start: s, end: e, node: n.node.clone(), label: n.label.clone() })
            .collect()
    }

    /// Wert eines Zeitausdrucks (Takte) im Byte-Bereich `range` der Zelle `k` (Text wie analysiert).
    pub fn time_of(&self, k: usize, cell: &str, range: std::ops::Range<usize>) -> Option<f64> {
        let (cs, ce) = (cell[..range.start].chars().count(), cell[..range.end].chars().count());
        let n = self.path_in_cell(k, cell, cs).into_iter().find(|n| n.start == cs && n.end == ce)?;
        let it = self.interp.as_ref()?;
        match it.eval(&n.node, &musika_eval::Env::default()).ok()? {
            Value::Takt(t) => Some(ratio_f(t)),
            Value::Int(i) => Some(i as f64),
            Value::Num(x, _) => Some(x),
            _ => None,
        }
    }

    /// Sonde auf einem Teilausdruck (ohne Zusammenhang von Funktionsparametern und Blockvariablen).
    pub fn probe_node(&self, node: &std::sync::Arc<musika_core::Node>) -> Probe {
        let Some(it) = &self.interp else { return Probe::None };
        match it.eval(node, &musika_eval::Env::default()) {
            Ok(v) => probe_of(it.project(), &v, self.probe_bars, self.probe_from),
            Err(m) => Probe::Text(format!("not available here: {m}")),
        }
    }
}

/// Ein Ausdruck unter der Marke.
#[derive(Clone, Debug)]
pub struct NodeAt {
    pub start: usize,
    pub end: usize,
    pub node: std::sync::Arc<musika_core::Node>,
    pub label: String,
}

fn number_of(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Num(x, musika_core::Dim::FREQ) => 12.0 * (x / 440.0).log2(),
        Value::Num(x, _) => *x,
        Value::List(l) => l.items.first().map_or(0.0, number_of),
        _ => 0.0,
    }
}

fn field_label(p: &musika_core::Project, k: musika_core::FieldKey) -> String {
    match k {
        musika_core::FieldKey::Builtin(b) => b.label().to_string(),
        musika_core::FieldKey::User(id) => p.field(id).map_or_else(|| "?".into(), |f| f.name.clone()),
    }
}

fn flow_view(p: &musika_core::Project, fl: &musika_eval::value::FlowV) -> FlowView {
    let mut sections = vec![];
    let mut lanes: Vec<Lane> = vec![];
    for (i, s) in fl.sections.iter().enumerate() {
        let (start, len) = (ratio_f(s.start), ratio_f(s.len));
        let name = s.label.map_or_else(|| format!("#{}", i + 1), |l| field_label(p, l));
        sections.push(SectionView { name, start, len });
        for (k, v) in &s.fields {
            let density = match v {
                Value::Events(pat) => {
                    let n = pat.query(musika_core::Span::new(Ratio::from_integer(0), s.len)).len() as f64;
                    (0.3 + n / len.max(1.0) / 8.0).min(1.0) as f32
                }
                _ => 0.5,
            };
            let name = field_label(p, *k);
            match lanes.iter_mut().find(|l| l.name == name) {
                Some(l) => l.spans.push((start, len, density)),
                None => lanes.push(Lane { name, spans: vec![(start, len, density)] }),
            }
        }
    }
    FlowView { total: ratio_f(fl.total()), sections, lanes }
}

fn probe_of(p: &musika_core::Project, v: &Value, bars: i64, from: i64) -> Probe {
    match v {
        Value::Flow(fl) => Probe::Flow(flow_view(p, fl)),
        Value::Events(p) => {
            let evs = p.query(musika_core::Span::new(Ratio::from_integer(from), Ratio::from_integer(from + bars)));
            Probe::Events(
                evs.iter()
                    .take(600)
                    .map(|e| Ev {
                        start: ratio_f(e.start) - from as f64,
                        dur: ratio_f(e.dur),
                        y: number_of(&e.value),
                        label: e.value.to_string(),
                        strength: e.strength().as_f64().unwrap_or(1.0),
                    })
                    .collect(),
            )
        }
        Value::Sig(s) => {
            let n = 240usize;
            Probe::Curve(
                (0..n)
                    .map(|i| {
                        let t: Time = Ratio::new(from * 1024 + i as i64 * bars * 1024 / n as i64, 1024);
                        s.at(t).map_or(f64::NAN, |v| number_of(&v))
                    })
                    .collect(),
            )
        }
        Value::Track(_) | Value::Audio(_) => Probe::Sound(SoundRef(v.clone())),
        Value::List(l)
            if !l.items.is_empty() && l.items.iter().all(|i| matches!(i, Value::Track(_) | Value::Audio(_))) =>
        {
            Probe::Sound(SoundRef(v.clone()))
        }
        Value::Func(_) => Probe::Text("function".into()),
        v => Probe::Text(v.to_string()),
    }
}

fn ratio_f(t: Time) -> f64 {
    *t.numer() as f64 / *t.denom() as f64
}

/// Name der Definition jeder Zelle: die k-te Zelle mit einer Definitionszeile gehört zur k-ten eigenen Definition
/// (so bekommen auch Zellen ohne Namen ihren Namen `_1`, `_2`, ...). Stimmen die Zahlen nicht, gilt der Text der Zelle.
fn cell_names(cells: &[String], parsed: &musika_text::Parsed) -> Vec<Option<String>> {
    let has_def = |c: &String| c.lines().any(musika_text::format::starts_def);
    // Ein von selbst gebildeter Ausgang steht am Ende und gehört zu keiner Zelle.
    let own: Vec<&str> = parsed
        .project
        .defs
        .iter()
        .filter(|d| !d.library && Some(d.id) != parsed.auto_output)
        .map(|d| d.name.as_str())
        .collect();
    let n_cells = cells.iter().filter(|c| has_def(c)).count();
    if own.len() != n_cells {
        return cells.iter().map(|c| cell_name(c)).collect();
    }
    let mut it = own.iter();
    cells.iter().map(|c| if has_def(c) { it.next().map(|n| n.to_string()) } else { None }).collect()
}

/// Was der Auflöser über einen Textbereich einer Zelle weiß (für die Umbau-Tasten).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RepairFacts {
    /// Im Bereich steht ein lokaler Name (Parameter, Lambda, Block): er bliebe beim Herausziehen ungebunden.
    pub has_local: bool,
    /// Der Bereich ist genau ein Name, der an die Definition in dieser Zelle gebunden ist.
    pub def_cell: Option<usize>,
}

/// Bereich `a..b` (Zeichenindizes) der Zelle `k`.
pub fn repair_facts(lib: &str, cells: &[String], k: usize, a: usize, b: usize) -> RepairFacts {
    let src = join_cells(cells);
    let parsed = musika_text::parse_with_library(lib, &src);
    let first = crate::doc::first_line(cells, k);
    let pos = |idx: usize| {
        let before: Vec<char> = cells[k].chars().take(idx).collect();
        let line = first + before.iter().filter(|c| **c == '\n').count();
        let col = before.iter().rev().take_while(|c| **c != '\n').count() + 1;
        (line, col)
    };
    let (la, ca) = pos(a);
    let (lb, cb) = pos(b);
    let inside = |o: &musika_text::resolve::Occ| {
        o.file == 0 && (o.pos.line, o.pos.col) >= (la, ca) && (o.pos.line, o.pos.col + o.pos.len) <= (lb, cb)
    };
    let mut facts = RepairFacts::default();
    let names = cell_names(cells, &parsed);
    for o in parsed.occurrences.iter().filter(|o| inside(o)) {
        match o.bind {
            musika_text::resolve::Bind::Local(_) => facts.has_local = true,
            musika_text::resolve::Bind::Def(id)
                if (o.pos.line, o.pos.col) == (la, ca) && o.pos.line == lb && o.pos.col + o.pos.len == cb =>
            {
                if let Some(d) = parsed.project.def(id).filter(|d| !d.library) {
                    facts.def_cell = names.iter().position(|n| n.as_deref() == Some(d.name.as_str()));
                }
            }
            _ => {}
        }
    }
    facts
}

pub fn analyze(lib: &str, cells: &[String], probe_bars: i64, probe_from: i64) -> Analysis {
    let src = join_cells(cells);
    // Zeilenbeginn je Zelle (1-basiert) für Lesefehler
    let mut first_line = vec![];
    let mut line = 1usize;
    for c in cells {
        first_line.push(line);
        line += c.trim_end().lines().count().max(1) + 1;
    }
    let cell_of_line = |l: usize| first_line.iter().rposition(|&s| s <= l).unwrap_or(0);

    let parsed = musika_text::parse_with_auto_output(lib, &src, &musika_eval::sound_flags);
    let cell_names = cell_names(cells, &parsed);
    let mut infos: Vec<CellInfo> = (0..cells.len())
        .map(|k| CellInfo {
            name: cell_names[k].clone(),
            ty: None,
            messages: vec![],
            fixes: vec![],
            probe: Probe::None,
            sound: false,
            used_by: vec![],
        })
        .collect();
    for e in parsed.errors.iter().filter(|e| e.file == 0) {
        let k = cell_of_line(e.line.max(1));
        infos[k].messages.push(e.render(&src));
    }
    let (checked, diags) = parsed.check();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (k, i) in infos.iter().enumerate() {
        if let Some(n) = &i.name {
            by_name.entry(n.clone()).or_insert(k);
        }
    }
    for d in &diags {
        if let Some(def) = parsed.project.def(d.def) {
            if let Some(&k) = by_name.get(&def.name) {
                infos[k].messages.push(musika_text::render_diagnostic(&parsed.project, d));
            }
        }
    }
    // Reparaturen: der Ausdruck, an dem die Meldung hängt, muss in einer eigenen Zelle stehen
    for d in &diags {
        let Some(fix) = &d.fix else { continue };
        let Some(def) = parsed.project.def(d.def) else { continue };
        let Some(&home) = by_name.get(&def.name) else { continue };
        let Some(span) = parsed.nodes.iter().find(|n| n.file == 0 && n.node.id == d.node) else { continue };
        let kk = cell_of_line(span.start.0);
        let first = first_line[kk];
        let idx = |(l, c): (usize, usize)| -> Option<usize> {
            let mut at = 0;
            for (i, tl) in cells[kk].split('\n').enumerate() {
                if first + i == l {
                    return Some(at + (c - 1).min(tl.chars().count()));
                }
                at += tl.chars().count() + 1;
            }
            None
        };
        let (Some(a), Some(b)) = (idx(span.start), idx(span.end)) else { continue };
        let chars: Vec<char> = cells[kk].chars().collect();
        let text: String = chars[a..b.min(chars.len())].iter().collect();
        // `fallback` gilt für Felder von Ereignissen (`e.accent`), nicht für beliebige Bündel
        if !text.starts_with("e.") {
            continue;
        }
        infos[home].fixes.push(Fix {
            cell: kk,
            start: a,
            end: b,
            label: format!("({text} | {fix})"),
            with: format!("({text} | {fix})"),
        });
    }
    let has_output = parsed.project.output.is_some();
    let has_errors = !parsed.errors.is_empty() || diags.iter().any(|d| d.class == musika_core::Class::Fehler);
    let ids: Vec<_> = parsed.project.defs.iter().filter(|d| !d.library).map(|d| (d.name.clone(), d.id)).collect();
    // Verwendung: welche Zelle verweist auf welche Definition
    let cell_of_def: HashMap<_, _> = ids.iter().filter_map(|(n, id)| by_name.get(n).map(|&k| (*id, k))).collect();
    for d in parsed.project.defs.iter().filter(|d| !d.library) {
        let Some(&user) = cell_of_def.get(&d.id) else { continue };
        let mut refs = vec![];
        d.body.def_refs(&mut refs);
        for r in refs {
            if let Some(&used) = cell_of_def.get(&r) {
                if used != user && !infos[used].used_by.contains(&user) {
                    infos[used].used_by.push(user);
                }
            }
        }
    }
    let nodes = parsed.nodes.clone();
    let it = Interp::new(parsed.project);
    let labels = row_labels(&it, &ids, &by_name, infos.len());
    for (name, id) in ids {
        let Some(&k) = by_name.get(&name) else { continue };
        match checked.def_types.get(&id) {
            Some(t) if !checked.silent.contains(&id) => {
                infos[k].ty = Some(t.to_string());
                match it.def_value(id) {
                    Ok(v) => {
                        infos[k].sound = matches!(v, Value::Track(_));
                        infos[k].probe = probe_of(it.project(), &v, probe_bars, probe_from);
                    }
                    Err(m) => infos[k].messages.push(format!("Runtime: {m}")),
                }
            }
            _ => infos[k].ty = None,
        }
    }
    Analysis { infos, labels, has_output, probe_bars, probe_from, has_errors, nodes, first_line, interp: Some(it) }
}

/// Schnelle Prüfung beim Tippen: nur Lesen und Typprüfung, ohne Auswerten. Meldungen je Zelle.
pub fn lint(lib: &str, cells: &[String]) -> Vec<Vec<String>> {
    let src = join_cells(cells);
    let mut first_line = vec![];
    let mut line = 1usize;
    for c in cells {
        first_line.push(line);
        line += c.trim_end().lines().count().max(1) + 1;
    }
    let mut out: Vec<Vec<String>> = vec![vec![]; cells.len()];
    let parsed = musika_text::parse_with_library(lib, &src);
    let names = cell_names(cells, &parsed);
    for e in parsed.errors.iter().filter(|e| e.file == 0) {
        let k = first_line.iter().rposition(|&s| s <= e.line.max(1)).unwrap_or(0);
        out[k].push(e.render(&src));
    }
    let (_, diags) = parsed.check();
    for d in &diags {
        if let Some(def) = parsed.project.def(d.def) {
            if let Some(k) = names.iter().position(|n| n.as_deref() == Some(def.name.as_str())) {
                out[k].push(musika_text::render_diagnostic(&parsed.project, d));
            }
        }
    }
    out
}

/// Namen und Typen für die Vorschläge.
pub fn scope_of(a: &Analysis) -> crate::complete::Scope {
    crate::complete::Scope {
        names: a
            .infos
            .iter()
            .filter_map(|i| Some((i.name.clone()?, i.ty.clone().unwrap_or_else(|| "silent".into()))))
            .collect(),
    }
}
