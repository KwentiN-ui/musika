//! Kacheln: Fach-Editor für ein flaches Musterliteral (`"1 ~ 3 ~"`). Der Text bleibt die Wahrheit;
//! jede Änderung schreibt das Literal neu in den Zellentext.
use std::ops::Range;

/// Ein flaches Musterliteral in einer Zelle: Byte-Bereich des Inhalts (ohne Anführungszeichen) und Kacheln.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiles {
    pub range: Range<usize>,
    pub tokens: Vec<String>,
    /// Aufgeklappte äußere Form (`<…>*6`): ihr Text und die Schritte je Durchlauf. Der Rahmen bleibt außerhalb von `range`.
    pub wrap: Option<Wrap>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wrap {
    pub text: String,
    /// Schritte je Zyklus (`*6` bei `<…>`: 6, ohne Faktor 1), `None` wenn unbekannt
    pub per_cycle: Option<usize>,
    /// Innerhalb von `<…>` gibt es keine Gewichte (`@`)
    pub weights: bool,
}

/// Ist das ganze Muster eine äußere Form `<…>`, `<…>*n`, `[…]`: Bereich des Inhalts darin, Beschreibung des Rahmens.
fn outer_form(inner: &str) -> Option<(Range<usize>, Wrap)> {
    let open = inner.chars().next()?;
    let close = match open {
        '<' => '>',
        '[' => ']',
        _ => return None,
    };
    let mut depth = 0i32;
    let mut end = None;
    for (i, c) in inner.char_indices() {
        match c {
            '<' | '[' | '(' | '{' => depth += 1,
            '>' | ']' | ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
            c if c.is_whitespace() && depth == 0 => return None,
            _ => {}
        }
    }
    let end = end.filter(|&e| inner[e..].starts_with(close))?;
    let suffix = &inner[end + 1..];
    let per_cycle = match suffix.strip_prefix('*') {
        None if suffix.is_empty() => Some(1),
        Some(n) if open == '<' => Some(n.parse::<usize>().ok().filter(|&n| n > 0)?),
        _ => return None,
    };
    let per_cycle = if open == '<' { per_cycle } else { None };
    Some((1..end, Wrap { text: format!("{open}…{close}{suffix}"), per_cycle, weights: open != '<' }))
}

fn plain_token(t: &str) -> bool {
    t == "~" || (!t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '#')))
}

/// Eine Note im Musterblatt: Spalte, Länge in Spalten und Wert (oder Name).
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub start: usize,
    pub len: usize,
    pub tok: String,
}

/// Trennt ein Gewicht `@n` am Ende ab (`1@3`, `[1 2]@2`); ein `@` mitten in einer Klammer gehört nicht dazu.
fn split_weight(t: &str) -> (&str, usize) {
    match t.rsplit_once('@') {
        Some((b, w)) if !w.is_empty() && w.chars().all(|c| c.is_ascii_digit()) && w != "0" => {
            (b, w.parse().unwrap_or(1))
        }
        _ => (t, 1),
    }
}

/// Ein Schritt, den das Blatt nicht zerlegt (Gruppe, `<a b>`, `*n`, `?`, ...): bleibt als gesperrter Block stehen.
pub fn is_opaque(tok: &str) -> bool {
    !plain_token(tok)
}

/// Mit welchem Zeichen das Muster seine Pausen schreibt: `-`, wenn es nur dieses benutzt, sonst `~`.
pub fn rest_glyph(tokens: &[String]) -> &'static str {
    let has = |g: &str| tokens.iter().any(|t| split_weight(t).0 == g);
    if has("-") && !has("~") {
        "-"
    } else {
        "~"
    }
}

/// Zerlegt die Schritte in Noten und Spaltenzahl (Gewichte zählen als mehrere Spalten, Pausen sind Lücken).
pub fn notes_of(tokens: &[String]) -> (Vec<Note>, usize) {
    let (mut notes, mut col) = (vec![], 0);
    for t in tokens {
        let (base, w) = split_weight(t);
        if base != "~" && base != "-" {
            notes.push(Note { start: col, len: w, tok: base.to_string() });
        }
        col += w;
    }
    (notes, col)
}

/// Schreibt Noten wieder als Schritte: Lücken sind einzelne Pausen, lange Noten tragen ihr Gewicht.
pub fn steps_of(notes: &[Note], cols: usize, rest: &str) -> Vec<String> {
    let mut out = vec![];
    let mut c = 0;
    while c < cols {
        match notes.iter().find(|n| n.start == c) {
            Some(n) => {
                out.push(if n.len > 1 { format!("{}@{}", n.tok, n.len) } else { n.tok.clone() });
                c += n.len.max(1);
            }
            None => {
                out.push(rest.into());
                c += 1;
            }
        }
    }
    out
}

/// Passt eine Note `start..start+len` in `0..cols`, ohne eine andere (außer `skip`) zu berühren?
pub fn fits(notes: &[Note], skip: Option<usize>, start: usize, len: usize, cols: usize) -> bool {
    start + len <= cols
        && len >= 1
        && notes.iter().enumerate().all(|(i, n)| Some(i) == skip || n.start + n.len <= start || start + len <= n.start)
}

/// Zerlegt ein Muster an Leerzeichen außerhalb von Klammern. `None` bei offenen Klammern, einem Stapel (`,`) oder
/// Taktstrichen (`|`) auf oberster Ebene: das bleibt Text.
fn split_top(inner: &str) -> Option<Vec<String>> {
    let (mut out, mut cur, mut depth) = (vec![], String::new(), 0i32);
    for c in inner.chars() {
        match c {
            '<' | '[' | '(' | '{' => depth += 1,
            '>' | ']' | ')' | '}' => depth -= 1,
            // Stapel und Taktstriche auf oberster Ebene bleiben Text
            ',' | '|' if depth == 0 => return None,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
        if c.is_whitespace() && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    (depth == 0).then(|| {
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    })
}

/// Das erste Zeichenkettenliteral der Zelle (außerhalb von Kommentaren), außer es enthält einen Stapel (`,`) oder
/// Taktstriche. Besteht es nur aus `<…>`/`[…]` (mit `*n`), werden dessen Schritte aufgeklappt. Einfache Schritte (Zahlen, Namen, Notennamen, `~`, `-`) sind Noten; Gruppen, `<>`, `*`, `/` bleiben als
/// gesperrte Blöcke stehen (Regel 9).
pub fn find(text: &str) -> Option<Tiles> {
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '#' => {
                for (_, d) in chars.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            '"' => {
                let start = i + 1;
                let end = text[start..].find('"')? + start;
                let inner = &text[start..end];
                let tokens = split_top(inner)?;
                if tokens.is_empty() || inner.contains('\n') {
                    return None;
                }
                // Besteht das Muster nur aus einer äußeren Form (`<a b c>*6`), werden ihre Schritte aufgeklappt
                if let [only] = tokens.as_slice() {
                    if let Some((r, wrap)) = outer_form(only) {
                        if let Some(inner_tokens) = split_top(&only[r.clone()]) {
                            // Verschachtelte Formen mit Gewicht lassen sich nicht sauber zurückschreiben
                            if !inner_tokens.is_empty() {
                                let base = start + inner.find(only.as_str()).unwrap_or(0);
                                return Some(Tiles {
                                    range: base + r.start..base + r.end,
                                    tokens: inner_tokens,
                                    wrap: Some(wrap),
                                });
                            }
                        }
                    }
                }
                return Some(Tiles { range: start..end, tokens, wrap: None });
            }
            _ => {}
        }
    }
    None
}

pub fn write(text: &str, t: &Tiles, tokens: &[String]) -> String {
    format!("{}{}{}", &text[..t.range.start], tokens.join(" "), &text[t.range.end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_flat_literals() {
        assert_eq!(find("k = \"1 ~ 3\"").unwrap().tokens, ["1", "~", "3"]);
        assert_eq!(find("k = \"1*2 3\"").unwrap().tokens, ["1*2", "3"]);
        assert_eq!(find("k = \"[1 2] <3 4>*2 5\"").unwrap().tokens, ["[1 2]", "<3 4>*2", "5"]);
        assert!(find("k = \"1, 2\"").is_none() && find("k = \"[1 2\"").is_none());
        assert_eq!(find("# \"x y\"\nk = \"a b\"").unwrap().tokens, ["a", "b"]);
        assert!(find("k = 5").is_none());
    }

    #[test]
    fn opens_the_outer_form() {
        let text = "m = \"<-1 - 2 <8 7> 6>*6\"";
        let t = find(text).unwrap();
        assert_eq!(t.tokens, ["-1", "-", "2", "<8 7>", "6"]);
        assert_eq!(t.wrap.as_ref().unwrap().per_cycle, Some(6));
        let out = write(text, &t, &["-1".into(), "-".into(), "3".into(), "<8 7>".into(), "6".into(), "~".into()]);
        assert_eq!(out, "m = \"<-1 - 3 <8 7> 6 ~>*6\"");
        assert!(find("m = \"[1 2] 3\"").unwrap().wrap.is_none());
        assert!(find("m = \"<1 2>*x\"").unwrap().wrap.is_none());
    }

    #[test]
    fn notes_roundtrip_with_weights_and_rests() {
        let t = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let (notes, cols) = notes_of(&t("1@3 ~ 4 ~@2"));
        assert_eq!(cols, 7);
        assert_eq!(notes, vec![Note { start: 0, len: 3, tok: "1".into() }, Note { start: 4, len: 1, tok: "4".into() }]);
        // Pausen mit Gewicht werden einzelne Pausen
        assert_eq!(steps_of(&notes, cols, "~"), t("1@3 ~ 4 ~ ~"));
        assert_eq!(steps_of(&notes, cols, "-"), t("1@3 - 4 - -"));
        // `-` ist eine Pause, `-2` eine Zahl; ein `@` in einer Klammer ist kein Gewicht
        let (n2, c2) = notes_of(&["-".to_string(), "-2".to_string(), "<1@2 3>@2".to_string()]);
        assert_eq!((c2, n2.len(), n2[0].tok.as_str(), n2[1].tok.as_str(), n2[1].len), (4, 2, "-2", "<1@2 3>", 2));
        assert_eq!(rest_glyph(&t("1 - 2")), "-");
        assert_eq!(rest_glyph(&t("1 ~ - 2")), "~");
        assert!(fits(&notes, Some(1), 3, 2, cols));
        assert!(!fits(&notes, Some(1), 2, 2, cols));
        assert!(!fits(&notes, None, 6, 2, cols));
    }
}
