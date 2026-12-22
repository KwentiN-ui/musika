//! Autoformatierung einer Zelle: der Drucker setzt den Text neu, Kommentare bleiben bei ihrer Anweisung.
use crate::parse_with_library;
use crate::print::print_def;

/// Eine Anweisung im Text: Zeilen `first..=last` (Anweisungen beginnen in Klammertiefe 0, nicht mit `|`).
#[derive(Default)]
struct Stmt {
    first: usize,
    last: usize,
}

/// Text und Kommentar einer Zeile trennen (`#` in Anführungszeichen zählt nicht).
fn split_comment(line: &str) -> (&str, Option<&str>) {
    let mut in_str = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '#' if !in_str => return (line[..i].trim_end(), Some(line[i..].trim_end())),
            _ => {}
        }
    }
    (line.trim_end(), None)
}

fn depth_change(code: &str) -> i32 {
    let mut in_str = false;
    let mut d = 0;
    for c in code.chars() {
        match c {
            '"' => in_str = !in_str,
            '(' | '[' | '{' if !in_str => d += 1,
            ')' | ']' | '}' if !in_str => d -= 1,
            _ => {}
        }
    }
    d
}

/// Anweisungen eines Textes (Kommentare und Leerzeilen zählen nicht).
fn statements(lines: &[&str]) -> Vec<Stmt> {
    let mut out: Vec<Stmt> = vec![];
    let mut depth = 0i32;
    for (i, l) in lines.iter().enumerate() {
        let code = split_comment(l).0;
        if code.trim().is_empty() {
            continue;
        }
        if depth <= 0 && !code.trim_start().starts_with('|') || out.is_empty() {
            out.push(Stmt { first: i, last: i });
        } else if let Some(s) = out.last_mut() {
            s.last = i;
        }
        depth = (depth + depth_change(code)).max(0);
    }
    out
}

/// Kommentare der Quelle, geordnet nach Anweisung.
#[derive(Default, Clone)]
struct Notes {
    above: Vec<String>,
    /// Kommentar am Ende der ersten Zeile der Anweisung
    trailing: Option<String>,
}

/// `Err`, wenn ein Kommentar in einer Folgezeile einer Anweisung steht: sein Bezug zum Element ginge verloren.
fn collect_notes(lines: &[&str], stmts: &[Stmt]) -> Result<(Vec<Notes>, Vec<String>), String> {
    let mut notes = vec![Notes::default(); stmts.len()];
    let mut pending: Vec<String> = vec![];
    let mut cur = 0usize;
    for (i, l) in lines.iter().enumerate() {
        let (code, comment) = split_comment(l);
        if code.trim().is_empty() {
            if let Some(c) = comment {
                pending.push(c.to_string());
            }
            continue;
        }
        let k = stmts.iter().position(|s| s.first <= i && i <= s.last).unwrap_or(cur);
        // Kommentare mitten in einer Anweisung (Folgezeilen) gehören zu einem Element: nicht formatieren.
        if stmts[k].first != i && (comment.is_some() || !pending.is_empty()) {
            return Err("comment inside a multi-line statement, formatting would lose its place".into());
        }
        notes[k].above.append(&mut pending);
        if let Some(c) = comment {
            notes[k].trailing = Some(c.to_string());
        }
        cur = k;
    }
    Ok((notes, pending))
}

fn indent_of(l: &str) -> String {
    l.chars().take_while(|c| *c == ' ').collect()
}

/// Beginn einer Definition: Spalte 1, kein Kommentar, keine Fortsetzung.
pub fn starts_def(line: &str) -> bool {
    line.chars().next().is_some_and(|c| !c.is_whitespace() && !matches!(c, '#' | '|' | ')' | ']' | '}'))
}

/// Kommentare bleiben bei ihrer Anweisung: Zeilen darüber bleiben darüber, ein Kommentar am Ende der ersten Zeile
/// bleibt dort. Steht ein Kommentar in einer Folgezeile einer mehrzeiligen Anweisung (etwa hinter einem
/// Listenelement), wird nicht formatiert, damit seine Stelle nicht verloren geht.
///
/// Formatiert die Zelle `cell` (eine Definition mit Kommentaren). `src` ist der ganze Quelltext, in dem die Zelle
/// ab Zeile `first_line` (1-basiert) steht. Gibt den neuen Zelltext zurück, oder den Grund, warum nicht formatiert wird.
pub fn format_cell(lib: &str, src: &str, first_line: usize, cell: &str) -> Result<String, String> {
    let lines: Vec<&str> = cell.lines().collect();
    let Some(def_at) = lines.iter().position(|l| starts_def(l)) else {
        return Err("no definition in this cell".into());
    };
    let name: String = lines[def_at].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '~').collect();
    let parsed = parse_with_library(lib, src);
    let (a, b) = (first_line, first_line + lines.len());
    if parsed.errors.iter().any(|e| e.file == 0 && e.line >= a && e.line < b) {
        return Err("cell has errors".into());
    }
    // Die Definition dieser Zelle: jede Definitionszeile des Quelltexts ergibt genau eine eigene Definition, in
    // dieser Reihenfolge (so findet man auch Zellen ohne Namen).
    let ordinal = src.lines().take(first_line - 1 + def_at).filter(|l| starts_def(l)).count();
    let Some(def) = parsed.project.defs.iter().filter(|d| !d.library).nth(ordinal) else {
        return Err(format!("`{name}` was not found"));
    };
    if matches!(def.body.expr, musika_core::Expr::Invalid(_)) {
        return Err("cell is not readable".into());
    }
    let printed = print_def(&parsed.project, def);
    let body_lines: Vec<&str> = lines[def_at..].to_vec();
    let src_stmts = statements(&body_lines);
    let out_lines: Vec<&str> = printed.lines().collect();
    let out_stmts = statements(&out_lines);
    if src_stmts.len() != out_stmts.len() {
        return Err("statements changed while printing".into());
    }
    let (notes, tail) = collect_notes(&body_lines, &src_stmts)?;
    // Zusammensetzen: Kopf (Kommentare vor der Definition), dann jede Anweisung mit ihren Kommentaren.
    let mut res: Vec<String> = lines[..def_at].iter().map(|l| l.trim_end().to_string()).collect();
    for (k, st) in out_stmts.iter().enumerate() {
        let ind = indent_of(out_lines[st.first]);
        for c in &notes[k].above {
            res.push(format!("{ind}{c}"));
        }
        for (i, l) in out_lines[st.first..=st.last].iter().enumerate() {
            let mut line = (*l).to_string();
            if let (0, Some(c)) = (i, &notes[k].trailing) {
                line = format!("{line}  {c}");
            }
            res.push(line);
        }
    }
    let ind = out_stmts.last().map(|s| indent_of(out_lines[s.first])).unwrap_or_default();
    for c in tail {
        res.push(format!("{ind}{c}"));
    }
    let new = res.join("\n");
    // Gegenprobe: der neue Text liest sich fehlerfrei und druckt sich genauso.
    let new_src = {
        let all: Vec<&str> = src.lines().collect();
        let mut v: Vec<String> = all[..(a - 1).min(all.len())].iter().map(|s| s.to_string()).collect();
        v.push(new.clone());
        v.extend(all[b.saturating_sub(1).min(all.len())..].iter().map(|s| s.to_string()));
        v.join("\n")
    };
    let again = parse_with_library(lib, &new_src);
    let new_end = a + new.lines().count();
    if again.errors.iter().any(|e| e.file == 0 && e.line >= a && e.line < new_end) {
        return Err("formatted text would not read back".into());
    }
    let ok = again
        .project
        .defs
        .iter()
        .filter(|d| !d.library && d.name == def.name)
        .any(|d| print_def(&again.project, d) == printed);
    if !ok {
        return Err("formatted text would not read back identically".into());
    }
    Ok(new)
}
