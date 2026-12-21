//! Kontextsensitive Vorschläge im Zelleneditor. Reine Textfunktion, ohne Oberfläche testbar.
use musika_core::builtins::{self, BuiltinField, BuiltinId};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Anzeige
    pub label: String,
    /// Text, der das getippte Wort ersetzt
    pub insert: String,
    /// Typ oder Signatur
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    /// Zeichenindex des Wortbeginns; das Wort reicht bis zum Cursor.
    pub start: usize,
    pub items: Vec<Item>,
}

/// Namen, die im Blatt sichtbar sind: (Name, Typ als Text).
#[derive(Clone, Debug, Default)]
pub struct Scope {
    pub names: Vec<(String, String)>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn signature(b: BuiltinId) -> String {
    let i = builtins::info(b);
    let ps: Vec<String> = i
        .params
        .iter()
        .map(|p| {
            format!(
                "{}{}",
                p.id.label(),
                if p.variadic {
                    "..."
                } else if p.optional {
                    "?"
                } else {
                    ""
                }
            )
        })
        .collect();
    format!("{}({})", i.name, ps.join(", "))
}

fn rank(word: &str, label: &str) -> Option<u8> {
    let (w, l) = (word.to_lowercase(), label.to_lowercase());
    if w.is_empty() {
        Some(1)
    } else if l.starts_with(&w) {
        Some(0)
    } else if l.contains(&w) {
        Some(2)
    } else {
        None
    }
}

fn pick(word: &str, mut items: Vec<Item>) -> Vec<Item> {
    let mut ranked: Vec<(u8, Item)> = items.drain(..).filter_map(|i| rank(word, &i.label).map(|r| (r, i))).collect();
    // eigene Namen und Eingänge vor Eingebautem (Signaturen enthalten `(`)
    let own = |i: &Item| !i.detail.contains('(');
    ranked
        .sort_by(|a, b| a.0.cmp(&b.0).then_with(|| own(&b.1).cmp(&own(&a.1))).then_with(|| a.1.label.cmp(&b.1.label)));
    ranked.into_iter().map(|(_, i)| i).take(8).collect()
}

fn function_items(scope: &Scope) -> Vec<Item> {
    let mut v: Vec<Item> = BuiltinId::ALL
        .iter()
        .filter(|b| !builtins::info(**b).params.is_empty() && builtins::all_names().any(|n| n == b.name()))
        .map(|b| Item { label: b.name().into(), insert: b.name().into(), detail: signature(*b) })
        .collect();
    v.extend(scope.names.iter().filter(|(_, t)| t == "function").map(|(n, t)| Item {
        label: n.clone(),
        insert: n.clone(),
        detail: t.clone(),
    }));
    v
}

fn value_items(scope: &Scope) -> Vec<Item> {
    let mut v: Vec<Item> =
        scope.names.iter().map(|(n, t)| Item { label: n.clone(), insert: n.clone(), detail: t.clone() }).collect();
    v.extend(BuiltinId::ALL.iter().filter(|b| builtins::all_names().any(|n| n == b.name())).map(|b| Item {
        label: b.name().into(),
        insert: b.name().into(),
        detail: signature(*b),
    }));
    v
}

/// Vorschläge für das Wort vor dem Cursor (`cursor` als Zeichenindex).
pub fn complete(text: &str, cursor: usize, scope: &Scope) -> Option<Completion> {
    let cs: Vec<char> = text.chars().collect();
    let cursor = cursor.min(cs.len());
    let mut start = cursor;
    while start > 0 && is_word(cs[start - 1]) {
        start -= 1;
    }
    let word: String = cs[start..cursor].iter().collect();
    // in Zeichenketten und Kommentaren nichts vorschlagen
    let line_start = cs[..start].iter().rposition(|c| *c == '\n').map_or(0, |p| p + 1);
    let before = &cs[line_start..start];
    if before.iter().filter(|c| **c == '"').count() % 2 == 1 || before.contains(&'#') {
        return None;
    }
    // letztes Zeichen vor dem Wort, Leerzeichen übersprungen
    let mut p = start;
    while p > 0 && (cs[p - 1] == ' ' || cs[p - 1] == '\t') {
        p -= 1;
    }
    let prev = if p > 0 { Some(cs[p - 1]) } else { None };
    if cs.get(start).is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let items = match prev {
        Some('.')
            if start > 0 && cs[start - 1] == '.' && !cs[..start - 1].last().is_some_and(|c| c.is_ascii_digit()) =>
        {
            pick(
                &word,
                BuiltinField::ALL
                    .iter()
                    .map(|f| Item { label: f.label().into(), insert: f.label().into(), detail: "field".into() })
                    .collect(),
            )
        }
        Some('|') => pick(&word, function_items(scope)),
        _ if word.is_empty() => return None,
        _ => {
            let mut items = vec![];
            if matches!(prev, Some('(') | Some(',')) {
                items.extend(param_items(&cs, p));
            }
            items.extend(value_items(scope));
            pick(&word, items)
        }
    };
    if items.is_empty() || (items.len() == 1 && items[0].insert == word) {
        return None;
    }
    Some(Completion { start, items })
}

/// Eingänge der umgebenden Funktion, die noch nicht belegt sind.
fn param_items(cs: &[char], upto: usize) -> Vec<Item> {
    let mut depth = 0i32;
    let mut i = upto;
    while i > 0 {
        i -= 1;
        match cs[i] {
            ')' | ']' => depth += 1,
            '(' | '[' if depth > 0 => depth -= 1,
            '(' => {
                let end = i;
                let mut s = end;
                while s > 0 && is_word(cs[s - 1]) {
                    s -= 1;
                }
                let name: String = cs[s..end].iter().collect();
                let Some(b) = builtins::lookup(&name) else { return vec![] };
                let used: String = cs[end..upto].iter().collect();
                return builtins::info(b)
                    .params
                    .iter()
                    .filter(|p| !used.contains(&format!("{}:", p.id.label())))
                    .map(|p| Item {
                        label: format!("{}:", p.id.label()),
                        insert: format!("{}: ", p.id.label()),
                        detail: format!("input of {name}{}", if p.optional { " (optional)" } else { "" }),
                    })
                    .collect();
            }
            _ => {}
        }
    }
    vec![]
}

/// Setzt den gewählten Vorschlag ein: neuer Text und neue Cursorposition (Zeichenindex).
pub fn apply(text: &str, cursor: usize, c: &Completion, item: &Item) -> (String, usize) {
    let cs: Vec<char> = text.chars().collect();
    let cursor = cursor.min(cs.len());
    let mut out: String = cs[..c.start].iter().collect();
    out.push_str(&item.insert);
    let at = out.chars().count();
    out.extend(cs[cursor..].iter());
    (out, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> Scope {
        Scope {
            names: vec![
                ("key".into(), "list of frequencies".into()),
                ("glass".into(), "function".into()),
                ("kick_m".into(), "events (integer)".into()),
            ],
        }
    }

    fn labels(c: &Option<Completion>) -> Vec<String> {
        c.as_ref().map(|c| c.items.iter().map(|i| i.label.clone()).collect()).unwrap_or_default()
    }

    #[test]
    fn after_pipe_only_functions() {
        let t = "x = kick_m | low";
        let c = complete(t, t.chars().count(), &scope());
        assert_eq!(labels(&c).first().map(String::as_str), Some("lowpass"));
        assert!(!labels(&c).contains(&"key".to_string()));
        let t = "x = kick_m | ";
        let c = complete(t, t.chars().count(), &scope());
        assert!(labels(&c).contains(&"glass".to_string()), "user functions are offered");
        assert!(!labels(&c).contains(&"kick_m".to_string()), "values are not");
    }

    #[test]
    fn names_with_types_and_inputs() {
        let t = "x = ke";
        let c = complete(t, 6, &scope()).unwrap();
        assert_eq!(c.items[0].label, "key");
        assert_eq!(c.items[0].detail, "list of frequencies");
        let t = "y = lowpass(1, cu";
        let c = complete(t, t.chars().count(), &scope());
        assert_eq!(labels(&c).first().map(String::as_str), Some("cutoff:"));
        // belegte Eingänge werden nicht noch einmal angeboten
        let t = "y = lowpass(1, cutoff: 800 Hz, cu";
        assert!(!labels(&complete(t, t.chars().count(), &scope())).contains(&"cutoff:".to_string()));
    }

    #[test]
    fn fields_after_dot_and_nothing_in_strings_or_comments() {
        let t = "f(e) = e.val";
        assert_eq!(labels(&complete(t, t.chars().count(), &scope())).first().map(String::as_str), Some("value"));
        let t = "m = \"1 ke";
        assert!(complete(t, t.chars().count(), &scope()).is_none());
        let t = "# ke";
        assert!(complete(t, 4, &scope()).is_none());
        let t = "x = 1.5";
        assert!(complete(t, 7, &scope()).is_none());
    }

    #[test]
    fn apply_replaces_the_word() {
        let t = "x = kick_m | low | q(1)";
        let c = complete(t, 16, &scope()).unwrap();
        let (new, at) = apply(t, 16, &c, &c.items[0]);
        assert_eq!(new, "x = kick_m | lowpass | q(1)");
        assert_eq!(at, 20);
    }
}
