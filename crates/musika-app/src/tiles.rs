//! Kacheln: Fach-Editor für ein flaches Musterliteral (`"1 ~ 3 ~"`). Der Text bleibt die Wahrheit;
//! jede Änderung schreibt das Literal neu in den Zellentext.
use std::ops::Range;

/// Ein flaches Musterliteral in einer Zelle: Byte-Bereich des Inhalts (ohne Anführungszeichen) und Kacheln.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiles {
    pub range: Range<usize>,
    pub tokens: Vec<String>,
}

fn flat_token(t: &str) -> bool {
    t == "~" || (!t.is_empty() && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
}

/// Das erste Zeichenkettenliteral der Zelle (außerhalb von Kommentaren), wenn es nur aus
/// einfachen Kacheln besteht: Zahlen, Namen, Notennamen und `~`. Alles Weitere (Gruppen,
/// `*`, `/`, `<>`) bleibt Text.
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
                let tokens: Vec<String> = inner.split_whitespace().map(str::to_string).collect();
                if tokens.is_empty() || !tokens.iter().all(|t| flat_token(t)) || inner.contains('\n') {
                    return None;
                }
                return Some(Tiles { range: start..end, tokens });
            }
            _ => {}
        }
    }
    None
}

fn write(text: &str, t: &Tiles, tokens: &[String]) -> String {
    format!("{}{}{}", &text[..t.range.start], tokens.join(" "), &text[t.range.end..])
}

/// Kachel `i` ein- oder ausschalten: eine Pause wird zum letzten Wert der Zeile (sonst `1`),
/// alles andere wird zur Pause.
pub fn toggle(text: &str, i: usize) -> Option<String> {
    let t = find(text)?;
    let mut tokens = t.tokens.clone();
    let cur = tokens.get(i)?.clone();
    tokens[i] = if cur == "~" {
        tokens.iter().rev().find(|x| *x != "~").cloned().unwrap_or_else(|| "1".into())
    } else {
        "~".into()
    };
    Some(write(text, &t, &tokens))
}

/// Ganzzahlige Kachel um `delta` ändern (Pausen und Namen bleiben).
pub fn bump(text: &str, i: usize, delta: i64) -> Option<String> {
    let t = find(text)?;
    let mut tokens = t.tokens.clone();
    let n: i64 = tokens.get(i)?.parse().ok()?;
    tokens[i] = (n + delta).max(0).to_string();
    Some(write(text, &t, &tokens))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_flat_literals() {
        assert_eq!(find("k = \"1 ~ 3\"").unwrap().tokens, ["1", "~", "3"]);
        assert!(find("k = \"1*2 3\"").is_none());
        assert!(find("k = \"[1 2] 3\"").is_none());
        assert_eq!(find("# \"x y\"\nk = \"a b\"").unwrap().tokens, ["a", "b"]);
        assert!(find("k = 5").is_none());
    }

    #[test]
    fn toggles_and_bumps_in_the_text() {
        let src = "kick = \"1 ~ 1 ~\" | pick(kit)";
        assert_eq!(toggle(src, 1).unwrap(), "kick = \"1 1 1 ~\" | pick(kit)");
        assert_eq!(toggle(src, 0).unwrap(), "kick = \"~ ~ 1 ~\" | pick(kit)");
        assert_eq!(bump(src, 2, 2).unwrap(), "kick = \"1 ~ 3 ~\" | pick(kit)");
        assert!(bump(src, 1, 1).is_none());
        assert_eq!(toggle("a = \"~ ~\"", 0).unwrap(), "a = \"1 ~\"");
    }
}
