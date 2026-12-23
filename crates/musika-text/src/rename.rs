//! Umbenennen nach Bindung: ein Name wird an allen Stellen ersetzt, die an dasselbe gebunden sind
//! (Definition, Funktionseingang samt benannter Argumente, lokaler Name, Feld), und an keiner sonst.
use crate::resolve::Bind;
use crate::{parse_with_library, Parsed};
use musika_core::builtins;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edit {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Def,
    Local,
    Field,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub old: String,
    pub kind: Kind,
    /// Alle Stellen, geordnet nach Zeile und Spalte (1-basiert, Zeichen)
    pub edits: Vec<Edit>,
}

fn text_at(src: &str, e: &Edit) -> Option<String> {
    let line = src.split('\n').nth(e.line.checked_sub(1)?)?;
    let cs: Vec<char> = line.chars().collect();
    let s = e.col.checked_sub(1)?;
    (s + e.len <= cs.len()).then(|| cs[s..s + e.len].iter().collect())
}

/// Der Name unter `(line, col)` und alle Stellen mit derselben Bindung.
pub fn plan(parsed: &Parsed, src: &str, line: usize, col: usize) -> Result<Plan, String> {
    let hit = parsed
        .occurrences
        .iter()
        .find(|o| o.file == 0 && o.pos.line == line && col >= o.pos.col && col <= o.pos.col + o.pos.len)
        .ok_or("There is no name to rename here")?;
    let bind = hit.bind;
    let kind = match bind {
        Bind::Def(id) => {
            if parsed.project.def(id).is_none_or(|d| d.library) {
                return Err("This name is defined in the library and cannot be renamed".into());
            }
            Kind::Def
        }
        Bind::Local(_) => Kind::Local,
        Bind::Field(_) => Kind::Field,
    };
    let mut set = BTreeSet::new();
    for o in parsed.occurrences.iter().filter(|o| o.bind == bind) {
        if o.file != 0 {
            return Err("This name is also used in the library and cannot be renamed".into());
        }
        set.insert(Edit { line: o.pos.line, col: o.pos.col, len: o.pos.len });
    }
    let first = Edit { line: hit.pos.line, col: hit.pos.col, len: hit.pos.len };
    let old = text_at(src, &first).ok_or("Position outside the text")?;
    for e in &set {
        if text_at(src, e).as_deref() != Some(old.as_str()) {
            return Err(format!("Cannot rename safely: the name is not written plainly at line {}", e.line));
        }
    }
    Ok(Plan { old, kind, edits: set.into_iter().collect() })
}

pub fn valid_name(new: &str) -> bool {
    let mut cs = new.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Ersetzt alle Stellen des Plans im Text.
pub fn apply(src: &str, plan: &Plan, new: &str) -> String {
    let mut lines: Vec<Vec<char>> = src.split('\n').map(|l| l.chars().collect()).collect();
    for e in plan.edits.iter().rev() {
        if let Some(l) = lines.get_mut(e.line - 1) {
            let s = e.col - 1;
            l.splice(s..s + e.len, new.chars());
        }
    }
    lines.into_iter().map(|l| l.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// Benennt um und prüft, dass das Stück danach nicht schlechter lesbar ist.
pub fn rename(lib: &str, src: &str, line: usize, col: usize, new: &str) -> Result<(String, Plan), String> {
    let parsed = parse_with_library(lib, src);
    let plan = plan(&parsed, src, line, col)?;
    if !valid_name(new) {
        return Err(format!("`{new}` is not a valid name (letters, digits and `_`, not starting with a digit)"));
    }
    if new == plan.old {
        return Err("The name is unchanged".into());
    }
    if builtins::lookup(new).is_some() || builtins::BuiltinField::from_label(new).is_some() {
        return Err(format!("`{new}` is a built-in name"));
    }
    match plan.kind {
        Kind::Def if parsed.project.defs.iter().any(|d| !d.library && d.name == new) => {
            return Err(format!("A definition named `{new}` already exists"));
        }
        Kind::Field if parsed.project.fields.iter().any(|f| f.name == new) => {
            return Err(format!("A field named `{new}` already exists"));
        }
        _ => {}
    }
    let out = apply(src, &plan, new);
    let before = parsed.errors.iter().filter(|e| e.file == 0).count();
    let after = parse_with_library(lib, &out);
    let errs: Vec<_> = after.errors.iter().filter(|e| e.file == 0).collect();
    if errs.len() > before {
        return Err(format!("`{new}` would break the piece: {}", errs[0].message));
    }
    Ok((out, plan))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "verse = { length: 2 bar, level: 1 }\nhook = verse | change(level: 2)\nfill(a) = a | change(level: 3)\nflow = [verse, h: hook] | each(fill) | sequence\nlv = flow.level\nother(a) = a\n";

    fn at(src: &str, needle: &str, nth: usize) -> (usize, usize) {
        let mut n = 0;
        for (i, l) in src.lines().enumerate() {
            for (j, _) in l.match_indices(needle) {
                if n == nth {
                    return (i + 1, j + 1);
                }
                n += 1;
            }
        }
        panic!("not found")
    }

    #[test]
    fn renames_a_definition_everywhere_it_is_bound() {
        let (l, c) = at(SRC, "verse", 0);
        let (out, plan) = rename("", SRC, l, c, "stanza").unwrap();
        assert_eq!(plan.edits.len(), 3, "definition, `verse |` and the list");
        assert!(out.contains("stanza = {") && out.contains("hook = stanza |") && out.contains("[stanza, h: hook]"));
    }

    #[test]
    fn local_names_only_touch_their_own_scope() {
        // `a` in fill(a) = a | ...: Parameter und ihre Verwendung, nicht das `a` in `other(a)`
        let (l, c) = at(SRC, "fill(a)", 0);
        let (out, plan) = rename("", SRC, l, c + 5, "x").unwrap();
        assert_eq!(plan.edits.len(), 2);
        assert!(out.contains("fill(x) = x | change") && out.contains("other(a) = a"));
    }

    #[test]
    fn fields_are_renamed_in_all_bundles_and_access() {
        let (l, c) = at(SRC, "level", 0);
        let (out, plan) = rename("", SRC, l, c, "volume").unwrap();
        assert_eq!(plan.kind, Kind::Field);
        assert!(out.contains("volume: 1") && out.contains("change(volume: 2)") && out.contains("flow.volume"), "{out}");
        assert!(!out.contains("level"));
    }

    #[test]
    fn refuses_bad_names() {
        let (l, c) = at(SRC, "verse", 0);
        assert!(rename("", SRC, l, c, "hook").is_err(), "exists");
        assert!(rename("", SRC, l, c, "9x").is_err());
        assert!(rename("", SRC, l, c, "sequence").is_err(), "built-in");
        assert!(rename("", SRC, 1, 20, "x").is_err(), "no name at this position");
    }
}
