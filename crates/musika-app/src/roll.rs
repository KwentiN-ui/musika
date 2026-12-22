//! Notenblatt: Fach-Editor für `notes({ start: 0 bar, duration: 1/4 bar, value: 5 }, ...)`.
//! Der Text bleibt die Wahrheit; Hinzufügen und Entfernen schreiben ihn um.
use std::ops::Range;

/// Zeit in Takten als Bruch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frac(pub i64, pub i64);

impl Frac {
    pub fn f(self) -> f64 {
        self.0 as f64 / self.1 as f64
    }
    pub fn reduced(self) -> Frac {
        fn gcd(a: i64, b: i64) -> i64 {
            if b == 0 {
                a.abs().max(1)
            } else {
                gcd(b, a % b)
            }
        }
        let g = gcd(self.0, self.1);
        Frac(self.0 / g, self.1 / g)
    }
    pub fn text(self) -> String {
        let r = self.reduced();
        if r.1 == 1 {
            format!("{} bar", r.0)
        } else {
            format!("{}/{} bar", r.0, r.1)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Byte-Bereich des ganzen Bündels `{ ... }`
    pub range: Range<usize>,
    pub start: Frac,
    pub dur: Frac,
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    pub notes: Vec<Note>,
    /// Byte-Index der schließenden Klammer von `notes(`
    pub close: usize,
}

fn parse_time(s: &str) -> Option<Frac> {
    let s = s.trim();
    let s = s.strip_suffix("bar").unwrap_or(s).trim();
    match s.split_once('/') {
        Some((a, b)) => {
            let (a, b): (i64, i64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
            (b != 0).then_some(Frac(a, b))
        }
        None => Some(Frac(s.parse().ok()?, 1)),
    }
}

fn parse_note(text: &str, range: Range<usize>) -> Option<Note> {
    let inner = &text[range.start + 1..range.end - 1];
    let (mut start, mut dur, mut value) = (None, None, None);
    for part in inner.split(',') {
        let (k, v) = part.split_once(':')?;
        match k.trim() {
            "start" => start = parse_time(v),
            "duration" => dur = parse_time(v),
            "value" => value = v.trim().parse::<i64>().ok(),
            _ => return None,
        }
    }
    Some(Note { range, start: start?, dur: dur?, value: value? })
}

/// Das erste `notes(...)` der Zelle (außerhalb von Kommentaren); nur wenn alle Noten einfache Zahlen sind.
pub fn find(text: &str) -> Option<Roll> {
    let mut pos = 0;
    let call = loop {
        let i = text[pos..].find("notes(")? + pos;
        let line_start = text[..i].rfind('\n').map_or(0, |n| n + 1);
        if text[line_start..i].contains('#')
            || (i > 0 && text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_'))
        {
            pos = i + 1;
            continue;
        }
        break i + "notes(".len();
    };
    let (mut depth, mut open, mut notes, mut close) = (0i32, None, vec![], None);
    let mut skip_to = 0;
    for (i, c) in text[call..].char_indices() {
        let i = i + call;
        if i < skip_to {
            continue;
        }
        match c {
            // Zeilenkommentar zwischen den Bündeln: überspringen
            '#' if depth == 0 => skip_to = text[i..].find('\n').map_or(text.len(), |n| i + n),
            '{' => {
                if depth == 0 {
                    open = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    notes.push(parse_note(text, open.take()?..i + 1)?);
                }
            }
            ')' if depth == 0 => {
                close = Some(i);
                break;
            }
            '(' | '[' | '"' if depth == 0 => return None,
            _ => {}
        }
    }
    Some(Roll { notes, close: close? })
}

fn note_text(start: Frac, dur: Frac, value: i64) -> String {
    format!("{{ start: {}, duration: {}, value: {} }}", start.text(), dur.text(), value)
}

impl Roll {
    /// Alle Noten neu schreiben (Zeit, Dauer, Wert); der Text davor und dahinter bleibt.
    pub fn write(&self, text: &str, notes: &[(Frac, Frac, i64)]) -> String {
        let new: Vec<String> = notes.iter().map(|&(s, d, v)| note_text(s, d, v)).collect();
        if new.len() == self.notes.len() && !new.is_empty() {
            // gleiche Anzahl: nur die Bündel ersetzen, Kommentare und Umbrüche dazwischen bleiben
            let mut out = text.to_string();
            for (n, t) in self.notes.iter().zip(&new).rev() {
                out.replace_range(n.range.clone(), t);
            }
            return out;
        }
        let start = self.notes.first().map_or(self.close, |n| n.range.start);
        let end = self.notes.last().map_or(self.close, |n| n.range.end);
        format!("{}{}{}", &text[..start], new.join(", "), &text[end..])
    }

    pub fn add(&self, text: &str, start: Frac, dur: Frac, value: i64) -> String {
        let new = note_text(start, dur, value);
        let (head, tail) = text.split_at(self.close);
        let trimmed = head.trim_end();
        let sep = if self.notes.is_empty() {
            ""
        } else if trimmed.ends_with(',') {
            " "
        } else {
            ", "
        };
        format!("{trimmed}{sep}{new}{tail}")
    }

    pub fn remove(&self, text: &str, i: usize) -> Option<String> {
        let n = self.notes.get(i)?;
        let (mut a, mut b) = (n.range.start, n.range.end);
        let bytes = text.as_bytes();
        // folgendes Komma samt Leerraum mitnehmen, sonst das vorangehende
        let mut j = b;
        while j < text.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j < text.len() && bytes[j] == b',' {
            b = j + 1;
            while b < text.len() && bytes[b] == b' ' {
                b += 1;
            }
        } else {
            let mut k = a;
            while k > 0 && bytes[k - 1].is_ascii_whitespace() {
                k -= 1;
            }
            if k > 0 && bytes[k - 1] == b',' {
                a = k - 1;
            }
        }
        Some(format!("{}{}", &text[..a], &text[b..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "v = notes({ start: 0 bar, duration: 1/4 bar, value: 5 }, { start: 3 bar, duration: 1/2 bar, value: 6 }) | pick(x)";

    #[test]
    fn comments_between_notes_are_kept() {
        let src = "v = notes(   # eight bars\n    { start: 0 bar, duration: 1 bar, value: 1 },  # first\n    { start: 1 bar, duration: 1 bar, value: 2 },\n)";
        let r = find(src).unwrap();
        assert_eq!(r.notes.len(), 2);
        let t = r.write(src, &[(Frac(0, 1), Frac(1, 1), 1), (Frac(1, 2), Frac(1, 1), 3)]);
        assert!(
            t.contains("# eight bars")
                && t.contains("# first")
                && t.contains("start: 1/2 bar, duration: 1 bar, value: 3"),
            "{t}"
        );
        assert!(t.trim_end().ends_with(",\n)"), "{t}");
        let t = r.write(src, &[(Frac(0, 1), Frac(1, 1), 1)]);
        assert!(t.contains("# eight bars") && t.ends_with(",\n)"), "{t}");
    }

    #[test]
    fn reads_notes() {
        let r = find(SRC).unwrap();
        assert_eq!(r.notes.len(), 2);
        assert_eq!((r.notes[1].start, r.notes[1].dur, r.notes[1].value), (Frac(3, 1), Frac(1, 2), 6));
        assert!(find("v = notes({ start: 0 bar, duration: 1 bar, value: c4 })").is_none());
        assert!(find("v = \"1 2\"").is_none());
        assert!(find("# notes({ start: 0, duration: 1, value: 1 })\nv = 1").is_none());
    }

    #[test]
    fn adds_and_removes_in_the_text() {
        let r = find(SRC).unwrap();
        let t = r.add(SRC, Frac(2, 1), Frac(2, 8), 7);
        assert!(t.contains("value: 6 }, { start: 2 bar, duration: 1/4 bar, value: 7 }) | pick"), "{t}");
        assert_eq!(find(&t).unwrap().notes.len(), 3);
        let t = r.remove(SRC, 0).unwrap();
        assert!(t.starts_with("v = notes({ start: 3 bar"), "{t}");
        let t = r.remove(SRC, 1).unwrap();
        assert!(t.contains("value: 5 }) | pick"), "{t}");
        let one = find(&t).unwrap();
        assert_eq!(one.remove(&t, 0).unwrap(), "v = notes() | pick(x)");
        assert_eq!(
            find("v = notes()").unwrap().add("v = notes()", Frac(0, 1), Frac(1, 4), 3),
            "v = notes({ start: 0 bar, duration: 1/4 bar, value: 3 })"
        );
    }
}
