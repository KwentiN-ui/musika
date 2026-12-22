//! Das Blatt als Text: Zellen aus dem Quelltext schneiden und wieder zusammensetzen,
//! Zahlen unter dem Cursor drehen.

use musika_text::format::starts_def;

/// Zerlegt den Quelltext in Zellen. Kommentare und Leerzeilen vor einer Definition gehören zu ihr.
pub fn split_cells(src: &str) -> Vec<String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut starts: Vec<usize> = vec![];
    for (i, l) in lines.iter().enumerate() {
        if starts_def(l) {
            // Kommentarzeilen direkt darüber gehören dazu
            let mut s = i;
            while s > 0
                && lines[s - 1].starts_with('#')
                && !lines[s - 1].starts_with("#!")
                && !starts.contains(&(s - 1))
            {
                s -= 1;
            }
            starts.push(s);
        }
    }
    if starts.is_empty() {
        return if src.trim().is_empty() { vec![] } else { vec![src.trim_end().to_string()] };
    }
    let mut cells = vec![];
    for (k, &s) in starts.iter().enumerate() {
        let e = starts.get(k + 1).copied().unwrap_or(lines.len());
        let from = if k == 0 { 0 } else { s };
        cells.push(lines[from..e].join("\n").trim_end().trim_start_matches('\n').to_string());
    }
    cells
}

/// Zeile (1-basiert), in der Zelle `k` im zusammengesetzten Quelltext beginnt.
pub fn first_line(cells: &[String], k: usize) -> usize {
    1 + cells.iter().take(k).map(|c| c.trim_end().split('\n').count() + 1).sum::<usize>()
}

pub fn join_cells(cells: &[String]) -> String {
    let mut s = cells.iter().map(|c| c.trim_end()).collect::<Vec<_>>().join("\n\n");
    s.push('\n');
    s
}

/// Name der Definition einer Zelle (erster Bezeichner einer Definitionszeile).
pub fn cell_name(text: &str) -> Option<String> {
    let line = text.lines().find(|l| starts_def(l))?;
    let name: String = line.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '~').collect();
    (!name.is_empty()).then_some(name)
}

/// Marke vor stummgeschalteten Zeilen (bleibt ein Kommentar, ist aber eindeutig zu erkennen).
const MUTE: &str = "#- ";

/// Schaltet eine Zelle ohne Namen stumm: `#- ` vor jede Zeile ab der Definition. Kommentare darüber bleiben.
pub fn mute_cell(text: &str) -> String {
    let at = text.lines().position(starts_def).unwrap_or(0);
    text.lines()
        .enumerate()
        .map(|(i, l)| if i >= at && !l.trim().is_empty() { format!("{MUTE}{l}") } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Ist die Zelle stummgeschaltet (keine Definition mehr, aber Zeilen mit der Marke)?
pub fn is_muted(text: &str) -> bool {
    !text.lines().any(starts_def) && text.lines().any(|l| l.starts_with(MUTE))
}

/// Nimmt die Marke wieder weg.
pub fn unmute_cell(text: &str) -> String {
    text.lines().map(|l| l.strip_prefix(MUTE).unwrap_or(l)).collect::<Vec<_>>().join("\n")
}

/// Dreht die Zahl am Cursor (Zeichenindex) um einen Schritt nach oben oder unten.
/// Gibt den neuen Text und die neue Cursorposition (Zeichenindex) zurück.
pub fn bump_number(text: &str, cursor: usize, up: bool) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let is_num = |c: char| c.is_ascii_digit() || c == '.';
    let mut c = cursor.min(chars.len());
    // Cursor am Ende der Zahl oder dahinter ein Leerzeichen
    if c > 0 && (c == chars.len() || !is_num(chars[c])) && is_num(chars[c - 1]) {
        c -= 1;
    }
    if c >= chars.len() || !is_num(chars[c]) {
        return None;
    }
    let (mut a, mut b) = (c, c + 1);
    while a > 0 && is_num(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is_num(chars[b]) {
        b += 1;
    }
    // Eine Zahl wie `1.` am Satzende oder `.5` ohne Ziffer davor: nur gültige Zahlen
    let digits: String = chars[a..b].iter().collect();
    let value: f64 = digits.parse().ok()?;
    let neg = a > 0 && chars[a - 1] == '-' && (a < 2 || matches!(chars[a - 2], ' ' | '(' | ',' | '=' | '[' | '\t'));
    let value = if neg { -value } else { value };
    let decimals = digits.split_once('.').map_or(0, |(_, d)| d.len());
    // Einheit dahinter
    let mut u = b;
    while u < chars.len() && chars[u] == ' ' {
        u += 1;
    }
    let unit: String = chars[u..].iter().take_while(|c| c.is_alphabetic() || **c == '%').collect();
    let step = if decimals > 0 {
        10f64.powi(-(decimals as i32))
    } else {
        match unit.as_str() {
            "Hz" if value.abs() >= 1000.0 => 100.0,
            "Hz" if value.abs() >= 100.0 => 10.0,
            "ms" if value.abs() >= 100.0 => 10.0,
            "kHz" => 0.1,
            _ => 1.0,
        }
    };
    let decimals = if decimals == 0 && unit == "kHz" { 1 } else { decimals };
    let nv = value + if up { step } else { -step };
    let nv = (nv / step).round() * step;
    let body = format!("{:.*}", decimals, nv.abs());
    let sign = if nv < 0.0 { "-" } else { "" };
    let start = if neg { a - 1 } else { a };
    let mut out: String = chars[..start].iter().collect();
    out.push_str(sign);
    out.push_str(&body);
    let new_end = out.chars().count();
    out.extend(chars[b..].iter());
    Some((out, new_end.saturating_sub(1).max(start)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_roundtrip_and_names() {
        let src =
            "# Kopf\n#! stage1: a\n\ntempo = 124\n\n# der Bass\nbass = x\n   | y(1)\n\nf(e) =\n    a = 1\n    a\n";
        let cells = split_cells(src);
        assert_eq!(cells.len(), 3, "{cells:?}");
        assert!(cells[0].starts_with("# Kopf") && cells[0].ends_with("tempo = 124"));
        assert!(cells[1].starts_with("# der Bass") && cells[1].contains("| y(1)"));
        assert_eq!(cell_name(&cells[1]).as_deref(), Some("bass"));
        assert_eq!(cell_name(&cells[2]).as_deref(), Some("f"));
        assert_eq!(split_cells(&join_cells(&cells)), cells);
    }

    #[test]
    fn mute_and_unmute_roundtrip() {
        let t = "# Bass\n\"1 2\" | pick(key)\n    | play(saw_bass)";
        let m = mute_cell(t);
        assert_eq!(m, "# Bass\n#- \"1 2\" | pick(key)\n#-     | play(saw_bass)");
        assert!(is_muted(&m) && !is_muted(t));
        assert_eq!(unmute_cell(&m), t);
    }

    #[test]
    fn bump_by_unit() {
        let b = |t: &str, c: usize, up| bump_number(t, c, up).map(|x| x.0);
        assert_eq!(b("a = 180 ms", 6, true).as_deref(), Some("a = 190 ms"));
        assert_eq!(b("a = 180 ms", 7, true).as_deref(), Some("a = 190 ms"), "Cursor am Ende der Zahl");
        assert_eq!(b("x(0.5)", 3, true).as_deref(), Some("x(0.6)"));
        assert_eq!(b("x(-6 dB)", 3, true).as_deref(), Some("x(-5 dB)"));
        assert_eq!(b("x(-6 dB)", 3, false).as_deref(), Some("x(-7 dB)"));
        assert_eq!(b("x(1 - 2)", 7, true).as_deref(), Some("x(1 - 3)"));
        assert_eq!(b("x(7 kHz)", 3, true).as_deref(), Some("x(7.1 kHz)"));
        assert_eq!(b("x(440 Hz)", 3, false).as_deref(), Some("x(430 Hz)"));
        assert_eq!(b("kick", 2, true), None);
    }
}
