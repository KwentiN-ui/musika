//! Umbauten am Text: Ausdruck als Definition herausziehen und eine Definition wieder einsetzen. Reine Textfunktionen.

/// Ein Name, der in keiner Zelle als Definition vorkommt: `base`, `base2`, `base3`, ...
pub fn fresh_name(cells: &[String], base: &str) -> String {
    // vergeben: als Definition oder als Wort irgendwo (Parameter, lokale Namen, Felder)
    let word = |c: &str, n: &str| c.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')).any(|w| w == n);
    let taken = |n: &str| cells.iter().any(|c| def_name(c) == Some(n) || word(c, n));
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
/// `None`, wenn der Bereich die ganze rechte Seite ist oder ein Kommentar darin liegt.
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

/// Ist der Ausdruck ein Atom, das ohne Klammern in jeder Umgebung dasselbe bedeutet?
fn is_atom(body: &str) -> bool {
    let ident = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_');
    let wrapped = |t: &str| {
        // äußere Klammern, die einander entsprechen (nicht `(a) + (b)`)
        let mut depth = 0i32;
        for (i, c) in t.char_indices() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 && i + 1 != t.len() {
                        return false;
                    }
                }
                _ => {}
            }
        }
        depth == 0
    };
    if body.starts_with('"') {
        return body.ends_with('"') && body.matches('"').count() == 2;
    }
    if ident(body) || body.parse::<f64>().is_ok() {
        return true;
    }
    if body.starts_with('(') || body.starts_with('[') || body.starts_with('{') {
        return wrapped(body);
    }
    // Aufruf `name(...)`
    body.split_once('(').is_some_and(|(n, _)| ident(n) && body.ends_with(')') && wrapped(&body[n.len()..]))
}

/// Ersetzt den Namen `cell[a..b]` durch den Ausdruck der Definition in `def_cell` (in Klammern, wenn er kein Atom ist).
pub fn inline(cell: &str, a: usize, b: usize, def_cell: &str) -> Option<String> {
    cell.get(a..b)?;
    let body = body_of(def_cell)?;
    let text = if is_atom(body) { body.to_string() } else { format!("({body})") };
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
        let cell = "out = k | f";
        let a = cell.find("k |").unwrap();
        assert_eq!(inline(cell, a, a + 1, "k = \"1 ~ 3\"").unwrap(), "out = \"1 ~ 3\" | f");
        let a = cell.rfind('f').unwrap();
        assert_eq!(inline(cell, a, a + 1, "f = m | lowpass(800 Hz)").unwrap(), "out = k | (m | lowpass(800 Hz))");
        // Rechenausdrücke werden immer geklammert
        assert_eq!(inline("o = k * 2", 4, 5, "k = a+b").unwrap(), "o = (a+b) * 2");
        assert_eq!(inline("o = k * 2", 4, 5, "k = f(1, 2)").unwrap(), "o = f(1, 2) * 2");
        assert_eq!(inline("o = k * 2", 4, 5, "k = (a)+(b)").unwrap(), "o = ((a)+(b)) * 2");
    }
}
