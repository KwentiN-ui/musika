//! Regler für Zellen der Form `name = 124`, `cutoff = 800 Hz`, `gain = -6 dB`: der Text bleibt
//! die Wahrheit, der Regler schreibt die Zahl hinein.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    /// Byte-Bereich der Zahl (mit Vorzeichen) im Zellentext
    pub range: Range<usize>,
    pub value: f64,
    pub decimals: usize,
    /// Einheit samt Leerzeichen davor (`" Hz"`), leer ohne Einheit
    pub unit: String,
}

/// Die erste Zeile, die weder leer noch Kommentar ist, muss `name = zahl [einheit]` sein
/// (ein Kommentar dahinter ist erlaubt).
pub fn find(text: &str) -> Option<Knob> {
    let mut off = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            off += line.len();
            continue;
        }
        let code = line.split('#').next().unwrap_or(line);
        let eq = code.find('=')?;
        let name = code[..eq].trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        let rest = &code[eq + 1..];
        let lead = rest.len() - rest.trim_start().len();
        let body = rest.trim();
        let num_len = body
            .char_indices()
            .take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && *c == '-'))
            .map(|(i, c)| i + c.len_utf8())
            .last()?;
        let (num, unit) = body.split_at(num_len);
        let value: f64 = num.parse().ok()?;
        let unit = unit.trim();
        if !unit.chars().all(|c| c.is_alphabetic() || c == '%') {
            return None;
        }
        let start = off + eq + 1 + lead;
        let decimals = num.split_once('.').map_or(0, |(_, d)| d.len());
        return Some(Knob {
            range: start..start + num.len(),
            value,
            decimals,
            unit: if unit.is_empty() { String::new() } else { format!(" {unit}") },
        });
    }
    None
}

/// Ein Ausdruck, der nur aus einer Zahl mit Einheit besteht (`150 Hz`, `-6 dB`, `0.3`).
pub fn find_bare(text: &str) -> Option<Knob> {
    let mut k = find(&format!("_ = {text}"))?;
    k.range = k.range.start - 4..k.range.end - 4;
    // Zahl und Einheit müssen den ganzen Ausdruck ausfüllen (kein Kommentar, nichts dahinter)
    let unit_len = k.unit.len();
    (k.range.end + unit_len == text.trim_end().len() && k.range.start == text.len() - text.trim_start().len())
        .then_some(k)
}

impl Knob {
    /// Anzeigebereich des Reglers nach Einheit und Wert.
    pub fn bounds(&self) -> (f64, f64) {
        match self.unit.trim() {
            "Hz" => (20.0, 20000.0),
            "kHz" => (0.02, 20.0),
            "ms" => (0.0, 1000.0),
            "s" => (0.0, 10.0),
            "dB" => (-48.0, 12.0),
            "%" => (0.0, 100.0),
            _ if self.value.abs() <= 1.0 => (0.0, 1.0),
            _ => (0.0, (self.value.abs() * 2.0).max(1.0)),
        }
    }

    /// Nachkommastellen beim Schreiben: die des Originals, bei kleinen Zahlen ohne Nachkommastellen zwei.
    pub fn digits(&self) -> usize {
        if self.decimals == 0 && self.value.abs() <= 1.0 && self.unit.is_empty() {
            2
        } else {
            self.decimals
        }
    }

    pub fn set(&self, text: &str, v: f64) -> String {
        format!("{}{:.*}{}", &text[..self.range.start], self.digits(), v, &text[self.range.end..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_plain_number_cell() {
        let k = find("# Tempo\ntempo = 124   # BPM\n").unwrap();
        assert_eq!((k.value, k.decimals, k.unit.as_str()), (124.0, 0, ""));
        assert_eq!(k.set("# Tempo\ntempo = 124   # BPM\n", 130.0), "# Tempo\ntempo = 130   # BPM\n");
        let k = find("cut = 800 Hz").unwrap();
        assert_eq!((k.value, k.unit.as_str()), (800.0, " Hz"));
        assert_eq!(k.set("cut = 800 Hz", 1200.0), "cut = 1200 Hz");
        let k = find("g = -6 dB").unwrap();
        assert_eq!(k.value, -6.0);
        assert_eq!(k.set("g = -6 dB", -3.0), "g = -3 dB");
        let k = find("a = 0.3").unwrap();
        assert_eq!(k.set("a = 0.3", 0.55), "a = 0.6");
    }

    #[test]
    fn finds_a_bare_number() {
        let k = find_bare("150 Hz").unwrap();
        assert_eq!((k.value, k.unit.as_str()), (150.0, " Hz"));
        assert_eq!(k.set("150 Hz", 200.0), "200 Hz");
        assert!(find_bare("a + 1").is_none());
        assert!(find_bare("\"1 2\"").is_none());
    }

    #[test]
    fn leaves_everything_else_alone() {
        assert!(find("k = scale(a3, minor)").is_none());
        assert!(find("k = 3 * 4").is_none());
        assert!(find("k = \"1 2\"").is_none());
        assert!(find("# nur Kommentar").is_none());
    }
}
