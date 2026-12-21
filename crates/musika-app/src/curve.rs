//! Kurveneditor für `curve([at(0 bar, 0), at(4 bar, 1)])`: Klick setzt einen Punkt, Klick auf einen
//! Punkt entfernt ihn. Der Text bleibt die Wahrheit.
use crate::roll::Frac;
use std::ops::Range;

/// Zeit eines Punkts: fest (Bruch von Takten) oder ein Ausdruck, der unverändert im Text bleibt.
#[derive(Clone, Debug, PartialEq)]
pub enum At {
    Fixed(Frac),
    Expr(String),
}

impl At {
    fn text(&self) -> String {
        match self {
            At::Fixed(t) => t.text(),
            At::Expr(e) => e.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Byte-Bereich von `at(...)`
    pub range: Range<usize>,
    /// Byte-Bereich des Zeitausdrucks
    pub t_range: Range<usize>,
    pub t: At,
    pub v: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub points: Vec<Point>,
    /// Byte-Index der schließenden `]` der Liste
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

/// Leerraum und Zeilenkommentare ab `rest` überspringen.
fn skip_blank(text: &str, mut rest: usize) -> usize {
    loop {
        let tail = &text[rest..];
        rest += tail.len() - tail.trim_start().len();
        if text[rest..].starts_with('#') {
            rest = text[rest..].find('\n').map_or(text.len(), |n| rest + n);
        } else {
            return rest;
        }
    }
}

/// Die erste `curve([...])` der Zelle (außerhalb von Kommentaren); nur wenn alle Punkte `at(zeit, zahl)` mit einer
/// einfachen Zahl als Wert sind. Die Zeit darf ein Ausdruck sein (`flow.r1.start`).
pub fn find(text: &str) -> Option<Curve> {
    let mut pos = 0;
    let head = "curve([";
    let call = loop {
        let i = text[pos..].find(head)? + pos;
        let line_start = text[..i].rfind('\n').map_or(0, |n| n + 1);
        if text[line_start..i].contains('#')
            || text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            pos = i + 1;
            continue;
        }
        break i + head.len();
    };
    let mut points = vec![];
    let mut rest = call;
    loop {
        rest = skip_blank(text, rest);
        let tail = &text[rest..];
        if tail.starts_with(']') {
            return Some(Curve { points, close: rest });
        }
        if !tail.starts_with("at(") {
            return None;
        }
        // schließende Klammer von at( mit Verschachtelung
        let (mut depth, mut end, mut comma) = (0i32, None, None);
        for (i, c) in tail.char_indices().skip(2) {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                ',' if depth == 1 => comma = Some(i),
                '"' | '#' => return None,
                _ => {}
            }
        }
        let (end, comma) = (end?, comma?);
        let t_text = &tail[3..comma];
        let t = match parse_time(t_text) {
            Some(f) => At::Fixed(f),
            None if !t_text.trim().is_empty() => At::Expr(t_text.trim().to_string()),
            None => return None,
        };
        let lead = t_text.len() - t_text.trim_start().len();
        let t_range = rest + 3 + lead..rest + 3 + lead + t_text.trim().len();
        points.push(Point { range: rest..rest + end + 1, t_range, t, v: tail[comma + 1..end].trim().parse().ok()? });
        rest += end + 1;
        rest = skip_blank(text, rest);
        if text[rest..].starts_with(',') {
            rest += 1;
        }
    }
}

fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Curve {
    /// Alle Punkte neu schreiben (in der gegebenen Reihenfolge); der Text davor und dahinter bleibt.
    pub fn write(&self, text: &str, pts: &[(At, f64)]) -> String {
        let new: Vec<String> = pts.iter().map(|(t, v)| format!("at({}, {})", t.text(), num(*v))).collect();
        if new.len() == self.points.len() && !new.is_empty() {
            // gleiche Anzahl: nur die Punkte ersetzen, Kommentare und Umbrüche dazwischen bleiben
            let mut out = text.to_string();
            for (p, t) in self.points.iter().zip(&new).rev() {
                out.replace_range(p.range.clone(), t);
            }
            return out;
        }
        let start = self.points.first().map_or(self.close, |p| p.range.start);
        let end = self.points.last().map_or(self.close, |p| p.range.end);
        format!("{}{}{}", &text[..start], new.join(", "), &text[end..])
    }

    pub fn add(&self, text: &str, t: Frac, v: f64) -> String {
        let new = format!("at({}, {})", t.text(), num(v));
        let (head, tail) = text.split_at(self.close);
        let trimmed = head.trim_end();
        let sep = if self.points.is_empty() {
            ""
        } else if trimmed.ends_with(',') {
            " "
        } else {
            ", "
        };
        format!("{trimmed}{sep}{new}{tail}")
    }

    pub fn remove(&self, text: &str, i: usize) -> Option<String> {
        let p = self.points.get(i)?;
        let (mut a, mut b) = (p.range.start, p.range.end);
        let bytes = text.as_bytes();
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

    const SRC: &str = "t = curve([at(0 bar, 0), at(4 bar, 1), at(8 bar, 0.5)]) | smooth(1 bar)";

    #[test]
    fn reads_and_edits() {
        let c = find(SRC).unwrap();
        assert_eq!(c.points.len(), 3);
        assert_eq!((c.points[2].t.clone(), c.points[2].v), (At::Fixed(Frac(8, 1)), 0.5));
        let t = c.add(SRC, Frac(6, 1), 0.25);
        assert!(t.contains("at(8 bar, 0.5), at(6 bar, 0.25)]) | smooth"), "{t}");
        let t = c.remove(SRC, 1).unwrap();
        assert!(t.contains("curve([at(0 bar, 0), at(8 bar, 0.5)])"), "{t}");
        assert!(find("t = curve([at(0 bar, marks.x)])").is_none());
        let src =
            "t = curve([  # song\n  at(0 bar, 0.3),\n  at(flow.r1.start, 0.6),  # verse\n  at(f(2, 3) + 1 bar, 1),\n])";
        let c = find(src).unwrap();
        assert_eq!(c.points.len(), 3);
        assert_eq!(c.points[1].t, At::Expr("flow.r1.start".into()));
        assert_eq!(c.points[2].t, At::Expr("f(2, 3) + 1 bar".into()));
        let pts: Vec<_> = c.points.iter().map(|p| (p.t.clone(), p.v)).collect();
        assert_eq!(c.write(src, &pts), src);
        let mut moved = pts.clone();
        moved[1].1 = 0.2;
        let t = c.write(src, &moved);
        assert!(t.contains("at(flow.r1.start, 0.2),  # verse") && t.contains("# song"), "{t}");
        assert!(find("# curve([at(0 bar, 1)])\nt = 1").is_none());
        assert_eq!(find("t = curve([])").unwrap().add("t = curve([])", Frac(0, 1), 1.0), "t = curve([at(0 bar, 1)])");
    }
}
