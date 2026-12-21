//! Textform der Sprache: Lexer, Parser, Namensauflösung, Drucker.
//! Beim Einlesen werden Namen zu IDs aufgelöst; beim Drucken wieder eingesetzt (Regel 8).

pub mod ast;
pub mod error;
pub mod format;
pub mod lexer;
pub mod parser;
pub mod pattern;
pub mod print;
pub mod rename;
pub mod render;
pub mod resolve;

pub use error::ParseError;
use musika_core::Project;

/// Ergebnis des Einlesens einer Datei: gelesene Definitionen (auch fehlerhafte als `Invalid`) und Fehler.
pub struct Parsed {
    pub project: Project,
    pub errors: Vec<ParseError>,
    /// Zeilen der Form `#! stage1: a b c`: (Schlüssel, Werte)
    pub headers: Vec<(String, Vec<String>)>,
    /// Alle Namensstellen mit Bindung (für Umbenennen)
    pub occurrences: Vec<resolve::Occ>,
    /// Alle Ausdrücke des Stücks mit Textbereich (für die Pfad-Leiste)
    pub nodes: Vec<resolve::NodeSpan>,
}

pub fn parse_project(src: &str) -> Parsed {
    parse_with_library("", src)
}

/// Liest zuerst die Bibliothek (Datei 1), dann das Stück (Datei 0). Fehler tragen ihre Datei.
pub fn parse_with_library(lib: &str, src: &str) -> Parsed {
    let mut errors = vec![];
    let mut defs = vec![];
    for (file, text) in [(1u8, lib), (0u8, src)] {
        let (toks, errs) = lexer::lex(text);
        errors.extend(errs.into_iter().map(|mut e| {
            e.file = file;
            e
        }));
        for mut d in parser::Parser::new(toks).parse_file() {
            d.file = file;
            defs.push(d);
        }
    }
    let (project, resolve_errs, occurrences, nodes) = resolve::resolve_file(defs);
    errors.extend(resolve_errs);
    errors.sort_by_key(|e| (e.file, e.line, e.col));
    Parsed { project, errors, headers: headers(src), occurrences, nodes }
}

fn headers(src: &str) -> Vec<(String, Vec<String>)> {
    src.lines()
        .filter_map(|l| l.strip_prefix("#!"))
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k.trim().to_string(), v.split_whitespace().map(String::from).collect()))
        })
        .collect()
}

impl Parsed {
    /// Ausdrücke des Stücks, die die Stelle (Zeile, Spalte; 1-basiert, Spalte in Zeichen) umschließen,
    /// vom größten zum kleinsten.
    pub fn path_at(&self, line: usize, col: usize) -> Vec<&resolve::NodeSpan> {
        let p = (line, col);
        let mut v: Vec<&resolve::NodeSpan> =
            self.nodes.iter().filter(|n| n.file == 0 && n.start <= p && p <= n.end).collect();
        // größer = früherer Anfang oder späteres Ende; gleiche Bereiche behalten ihre Entstehungsfolge (innen zuerst)
        v.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
        v.dedup_by(|a, b| a.start == b.start && a.end == b.end);
        v
    }

    /// Prüft die Kopfzeilen `#! stage1: a b c`: Jede genannte Definition muss da sein und fehlerfrei lesbar.
    pub fn check_headers(&self) -> Vec<String> {
        let mut problems = vec![];
        for (key, names) in &self.headers {
            if !key.starts_with("stage") {
                continue;
            }
            for n in names {
                let found: Vec<_> = self.project.defs.iter().filter(|d| !d.library && &d.name == n).collect();
                match found.as_slice() {
                    [] => problems.push(format!("{key}: definition `{n}` is missing")),
                    [d] => {
                        if let musika_core::Expr::Invalid(m) = &d.body.expr {
                            problems.push(format!("{key}: `{n}` has errors: {m}"));
                        }
                    }
                    _ => problems.push(format!("{key}: `{n}` is ambiguous")),
                }
            }
        }
        problems
    }

    /// Prüft Typen. Fehler in Bibliotheksdefinitionen gehören nicht zum Stück und werden ausgelassen.
    pub fn check(&self) -> (musika_core::Checked, Vec<musika_core::Diagnostic>) {
        let c = musika_core::check(&self.project);
        let own: Vec<_> =
            c.diagnostics.iter().filter(|d| self.project.def(d.def).is_some_and(|x| !x.library)).cloned().collect();
        (c, own)
    }

    /// Wie `check_headers`, verlangt aber zusätzlich, dass die genannten Definitionen typgeprüft sind.
    pub fn check_headers_typed(&self) -> Vec<String> {
        let mut problems = self.check_headers();
        let (c, diags) = self.check();
        for (key, names) in &self.headers {
            if !key.starts_with("stage") {
                continue;
            }
            for n in names {
                for d in self.project.defs.iter().filter(|d| !d.library && &d.name == n) {
                    if c.silent.contains(&d.id) {
                        let why: Vec<_> = diags.iter().filter(|x| x.def == d.id).map(|x| x.message.clone()).collect();
                        problems.push(format!("{key}: `{n}` fails the type check: {}", why.join("; ")));
                    }
                }
            }
        }
        problems
    }

    /// Namen der eigenen Definitionen, die ohne Fehler gelesen wurden.
    pub fn valid_defs(&self) -> Vec<&str> {
        self.project
            .defs
            .iter()
            .filter(|d| !d.library && !matches!(d.body.expr, musika_core::Expr::Invalid(_)))
            .map(|d| d.name.as_str())
            .collect()
    }
}

pub use print::{print_def, print_def_marked, print_node, print_project};
pub use render::render_diagnostic;
