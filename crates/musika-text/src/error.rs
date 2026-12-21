use std::fmt;

/// Fehler beim Einlesen, mit Stelle (Zeile und Spalte ab 1) und möglichst einem Vorschlag.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    /// 0 = das Stück, 1 = die Bibliothek
    pub file: u8,
    pub line: usize,
    pub col: usize,
    pub len: usize,
    pub message: String,
    pub hint: Option<String>,
}

impl ParseError {
    pub fn at(line: usize, col: usize, len: usize, message: impl Into<String>) -> Self {
        ParseError { file: 0, line, col, len: len.max(1), message: message.into(), hint: None }
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }

    /// Meldung im Stil des Rust-Compilers, mit Quellzeile.
    pub fn render(&self, src: &str) -> String {
        let mut s = format!("Fehler: {}\n", self.message);
        if let Some(l) = src.lines().nth(self.line - 1) {
            let pad = " ".repeat(self.col - 1);
            let marks = "^".repeat(self.len.min(l.chars().count().saturating_sub(self.col - 1)).max(1));
            s += &format!("  {l}\n  {pad}{marks}");
            if let Some(h) = &self.hint {
                s += &format!(" {h}");
            }
            s += "\n";
        }
        s
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.message)?;
        if let Some(h) = &self.hint {
            write!(f, " ({h})")?;
        }
        Ok(())
    }
}
