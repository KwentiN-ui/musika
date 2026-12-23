//! Umbauten am Text: Ausdruck als Definition herausziehen und eine Definition wieder einsetzen. Reine Textfunktionen.

/// Ein Name, der in keiner Zelle als Definition vorkommt: `base`, `base2`, `base3`, ...
pub fn fresh_name(cells: &[String], base: &str) -> String {
    let taken = |n: &str| cells.iter().any(|c| def_name(c) == Some(n));
    if !taken(base) {
        return base.to_string();
    }
    (2..).map(|i| format!("{base}{i}")).find(|n| !taken(n)).unwrap_or_default()
}

/// Name, den eine Zelle definiert (`name = ...`, `name(x) = ...`).
pub fn def_name(cell: &str) -> Option<&str> {
    let head = cell.lines().find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))?;
    let (lhs, _) = head.split_once('=')?;
    let name: &str = lhs.trim().split('(').next()?.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(name)
}

/// Ist `a..b` (Byte-Bereich) die ganze rechte Seite der Definition? Dann gäbe es nichts herauszuziehen.
fn is_whole_body(cell: &str, a: usize, b: usize) -> bool {
    cell[..a].trim_end().ends_with('=')
        && cell[b..].lines().all(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
}

/// Zieht `cell[a..b]` als neue Definition `name` heraus: (neue Zelle davor, geänderte Zelle).
/// `None`, wenn der Bereich die ganze rechte Seite ist oder ein Zeilenumbruch darin liegt.
pub fn extract(cell: &str, a: usize, b: usize, name: &str) -> Option<(String, String)> {
    if a >= b || b > cell.len() || is_whole_body(cell, a, b) {
        return None;
    }
    let part = cell[a..b].trim();
    if part.is_empty() || part.contains('#') {
        return None;
    }
    Some((format!("{name} = {part}"), format!("{}{}{}", &cell[..a], name, &cell[b..])))
}

/// Der Ausdruck rechts vom `=` einer einzeiligen Definition ohne Parameter.
fn body_of(def_cell: &str) -> Option<&str> {
    let t = def_cell.trim();
    if t.contains('\n') || t.contains('#') {
        return None;
    }
    let (lhs, rhs) = t.split_once('=')?;
    (!lhs.contains('(') && !rhs.trim().is_empty()).then(|| rhs.trim())
}

/// Ersetzt den Namen `cell[a..b]` durch den Ausdruck seiner Definition (in Klammern, wenn er zusammengesetzt ist).
pub fn inline(cell: &str, a: usize, b: usize, cells: &[String]) -> Option<String> {
    let name = cell.get(a..b)?;
    let def = cells.iter().find(|c| def_name(c) == Some(name) && c.as_str() != cell)?;
    let body = body_of(def)?;
    let quoted = body.starts_with('"') && body.ends_with('"') && body.matches('"').count() == 2;
    let simple = quoted || !body.contains(char::is_whitespace);
    let text = if simple { body.to_string() } else { format!("({body})") };
    Some(format!("{}{}{}", &cell[..a], text, &cell[b..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_a_part_as_a_definition() {
        let cell = "lead = m | lowpass(cutoff: 800 Hz) | pan(0.2)";
        let a = cell.find("lowpass").unwrap();
        let b = cell.find(" | pan").unwrap();
        let (def, new) = extract(cell, a, b, "filtered").unwrap();
        assert_eq!(def, "filtered = lowpass(cutoff: 800 Hz)");
        assert_eq!(new, "lead = m | filtered | pan(0.2)");
        // die ganze rechte Seite gibt es nichts herauszuziehen
        let a = cell.find("m |").unwrap();
        assert!(extract(cell, a, cell.len(), "x").is_none());
    }

    #[test]
    fn names_are_fresh() {
        let cells = vec!["part = 1".to_string(), "part2 = 2".to_string(), "# c\nf(x) = x".to_string()];
        assert_eq!(fresh_name(&cells, "part"), "part3");
        assert_eq!(fresh_name(&cells, "f"), "f2");
        assert_eq!(fresh_name(&cells, "other"), "other");
    }

    #[test]
    fn inlines_a_definition() {
        let cells = vec!["k = \"1 ~ 3\"".to_string(), "f = m | lowpass(800 Hz)".to_string(), "out = k | f".to_string()];
        let cell = &cells[2];
        let a = cell.find("k |").unwrap();
        assert_eq!(inline(cell, a, a + 1, &cells).unwrap(), "out = \"1 ~ 3\" | f");
        let a = cell.rfind('f').unwrap();
        assert_eq!(inline(cell, a, a + 1, &cells).unwrap(), "out = k | (m | lowpass(800 Hz))");
        assert!(inline(cell, 0, 3, &cells).is_none());
    }
}
