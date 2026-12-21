//! Kurveneditor für `curve([at(0 bar, 0), at(4 bar, 1)])`: Klick setzt einen Punkt, Klick auf einen
//! Punkt entfernt ihn. Der Text bleibt die Wahrheit.
use crate::roll::Frac;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Byte-Bereich von `at(...)`
    pub range: Range<usize>,
    pub t: Frac,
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

/// Die erste `curve([...])` der Zelle (außerhalb von Kommentaren); nur wenn alle Punkte
/// `at(zeit, zahl)` mit einfachen Zahlen sind.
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
        let tail = &text[rest..];
        let skip = tail.len() - tail.trim_start().len();
        rest += skip;
        let tail = &text[rest..];
        if tail.starts_with(']') {
            return Some(Curve { points, close: rest });
        }
        if !tail.starts_with("at(") {
            return None;
        }
        let end = tail.find(')')?;
        let inner = &tail[3..end];
        let (t, v) = inner.split_once(',')?;
        points.push(Point { range: rest..rest + end + 1, t: parse_time(t)?, v: v.trim().parse().ok()? });
        rest += end + 1;
        let tail = &text[rest..];
        let skip = tail.len() - tail.trim_start().len();
        rest += skip;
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
    pub fn write(&self, text: &str, pts: &[(Frac, f64)]) -> String {
        let start = self.points.first().map_or(self.close, |p| p.range.start);
        let body: Vec<String> = pts.iter().map(|&(t, v)| format!("at({}, {})", t.text(), num(v))).collect();
        format!("{}{}{}", &text[..start], body.join(", "), &text[self.close..])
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
        assert_eq!((c.points[2].t, c.points[2].v), (Frac(8, 1), 0.5));
        let t = c.add(SRC, Frac(6, 1), 0.25);
        assert!(t.contains("at(8 bar, 0.5), at(6 bar, 0.25)]) | smooth"), "{t}");
        let t = c.remove(SRC, 1).unwrap();
        assert!(t.contains("curve([at(0 bar, 0), at(8 bar, 0.5)])"), "{t}");
        assert!(find("t = curve([at(0 bar, marks.x)])").is_none());
        assert!(find("# curve([at(0 bar, 1)])\nt = 1").is_none());
        assert_eq!(find("t = curve([])").unwrap().add("t = curve([])", Frac(0, 1), 1.0), "t = curve([at(0 bar, 1)])");
    }
}
