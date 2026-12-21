//! Meldungen des Prüfers als Text: Stelle in der kanonisch gedruckten Definition, Eingang, Vorschlag.
use crate::print::{print_def_marked, print_node};
use musika_core::{Class, Diagnostic, Project};

fn subst(template: &str, p: &Project, d: &Diagnostic) -> String {
    let mut s = template.to_string();
    for (i, id) in d.nodes.iter().enumerate() {
        if let Some(n) = p.find_node(*id) {
            s = s.replace(&format!("{{{i}}}"), &print_node(p, &n));
        }
    }
    s
}

pub fn render_diagnostic(p: &Project, d: &Diagnostic) -> String {
    let head = match d.class {
        Class::Fehler => "Fehler",
        Class::Hinweis => "Hinweis",
    };
    let mut out = format!("{head}: {}\n", subst(&d.message, p, d));
    // Die Stelle kann in einer anderen Definition liegen als der Aufruf (Stimme, Bibliothek).
    if let Some(def) = p.def_of_node(d.node).or_else(|| p.def(d.def)) {
        let text = print_def_marked(p, def, d.node);
        out.push_str(&format!("  in `{}`:\n", def.name));
        for line in text.lines() {
            let plain: String = line.chars().filter(|c| *c != '\u{1}' && *c != '\u{2}').collect();
            out.push_str(&format!("    {plain}\n"));
            if let Some(a) = line.find('\u{1}') {
                let before: String = line[..a].chars().filter(|c| *c != '\u{2}').collect();
                let rest = &line[a + 1..];
                let marked: String = match rest.find('\u{2}') {
                    Some(e) => rest[..e].chars().filter(|c| *c != '\u{1}').collect(),
                    None => rest.chars().filter(|c| *c != '\u{1}').collect(),
                };
                let pad = " ".repeat(before.chars().count());
                let carets = "^".repeat(marked.chars().count().max(1));
                match &d.hint {
                    Some(h) => out.push_str(&format!("    {pad}{carets} {}\n", subst(h, p, d))),
                    None => out.push_str(&format!("    {pad}{carets}\n")),
                }
            }
        }
    }
    for v in d.via.iter().rev() {
        if let Some(n) = p.find_node(*v) {
            out.push_str(&format!("  aufgerufen von: `{}`\n", print_node(p, &n)));
        }
    }
    out
}
