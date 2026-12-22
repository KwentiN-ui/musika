//! Kurzschreibweise für Muster: `"1 3 [5 5] <4 6> ~ 1@3 1*2 1(3,8) 1?"`.
use musika_core::{Step, Tiles, Time};
use num_rational::Ratio;

#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    pub text: String,
    /// Zeichenposition im Mustertext
    pub offset: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PatError {
    pub offset: usize,
    pub message: String,
}

pub fn parse_pattern(src: &str) -> Result<Tiles<Leaf>, PatError> {
    let cs: Vec<char> = src.chars().collect();
    let mut p = P { cs, i: 0 };
    let t = p.bars()?;
    p.ws();
    if p.i < p.cs.len() {
        return Err(p.err(format!("Unexpected character `{}`", p.cs[p.i])));
    }
    Ok(t)
}

struct P {
    cs: Vec<char>,
    i: usize,
}

impl P {
    fn err(&self, m: impl Into<String>) -> PatError {
        PatError { offset: self.i, message: m.into() }
    }
    fn ws(&mut self) {
        while self.i < self.cs.len() && self.cs[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.ws();
        self.cs.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn bars(&mut self) -> Result<Tiles<Leaf>, PatError> {
        let mut parts = vec![self.stack()?];
        while self.eat('|') {
            parts.push(self.stack()?);
        }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { Tiles::Bars(parts) })
    }

    fn stack(&mut self) -> Result<Tiles<Leaf>, PatError> {
        let mut parts = vec![self.seq()?];
        while self.eat(',') {
            parts.push(self.seq()?);
        }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { Tiles::Stack(parts) })
    }

    fn seq(&mut self) -> Result<Tiles<Leaf>, PatError> {
        let mut steps = vec![];
        while let Some(c) = self.peek() {
            if matches!(c, ']' | '>' | ',' | '|') {
                break;
            }
            steps.push(self.step()?);
        }
        if steps.is_empty() {
            return Err(self.err("Leere Folge"));
        }
        Ok(Tiles::Seq(steps))
    }

    fn step(&mut self) -> Result<Step<Leaf>, PatError> {
        let mut tile = self.atom()?;
        let mut weight = Ratio::from_integer(1);
        loop {
            // Zeichen direkt hinter dem Element (ohne Leerzeichen)
            match self.cs.get(self.i).copied() {
                Some('*') => {
                    self.i += 1;
                    let n = self.number()?;
                    tile = Tiles::Fast(Box::new(tile), n);
                }
                Some('/') => {
                    self.i += 1;
                    let n = self.number()?;
                    tile = Tiles::Slow(Box::new(tile), n);
                }
                Some('@') => {
                    self.i += 1;
                    weight = self.number()?;
                }
                Some('?') => {
                    self.i += 1;
                    let p = if self.cs.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
                        self.number()?
                    } else {
                        Ratio::new(1, 2)
                    };
                    tile = Tiles::Maybe(Box::new(tile), p);
                }
                Some('(') => {
                    self.i += 1;
                    let k = self.int()?;
                    if !self.eat(',') {
                        return Err(self.err("`,` expected"));
                    }
                    let n = self.int()?;
                    if !self.eat(')') {
                        return Err(self.err("`)` expected"));
                    }
                    if n <= 0 || k < 0 || k > n {
                        return Err(self.err("Euklidisch: 0 <= k <= n und n > 0 verlangt"));
                    }
                    tile = Tiles::Euclid { tile: Box::new(tile), k, n };
                }
                _ => break,
            }
        }
        Ok(Step { weight, tile })
    }

    fn atom(&mut self) -> Result<Tiles<Leaf>, PatError> {
        let Some(c) = self.peek() else { return Err(self.err("Element expected")) };
        match c {
            '~' => {
                self.i += 1;
                Ok(Tiles::Rest(false))
            }
            '[' => {
                self.i += 1;
                let t = self.stack()?;
                if !self.eat(']') {
                    return Err(self.err("`]` expected"));
                }
                // `[a b]` ist eine eigene Folge, `[a, b]` ein Stapel
                Ok(t)
            }
            '<' => {
                self.i += 1;
                let mut items = vec![];
                while let Some(c) = self.peek() {
                    if c == '>' {
                        break;
                    }
                    let st = self.step()?;
                    if st.weight != Ratio::from_integer(1) {
                        return Err(self.err("Weight `@` does not apply inside `< >`"));
                    }
                    items.push(st.tile);
                }
                if !self.eat('>') || items.is_empty() {
                    return Err(self.err("`< >` braucht Elemente und `>`"));
                }
                Ok(Tiles::Alt(items))
            }
            c if c.is_alphanumeric() || c == '_' || c == '-' || c == '.' => {
                let start = self.i;
                self.i += 1;
                while let Some(&d) = self.cs.get(self.i) {
                    // Dezimalpunkt nur zwischen Ziffern
                    let dot = d == '.' && self.cs.get(self.i + 1).is_some_and(|n| n.is_ascii_digit());
                    if d.is_alphanumeric() || d == '_' || d == '#' || dot {
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                let text: String = self.cs[start..self.i].iter().collect();
                // ein allein stehendes `-` ist eine Pause wie `~` (`-2` bleibt eine negative Zahl)
                if text == "-" {
                    return Ok(Tiles::Rest(true));
                }
                Ok(Tiles::Atom(Leaf { text, offset: start }))
            }
            c => Err(self.err(format!("Unexpected character `{c}`"))),
        }
    }

    fn int(&mut self) -> Result<i64, PatError> {
        self.ws();
        let s = self.i;
        while self.cs.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let t: String = self.cs[s..self.i].iter().collect();
        t.parse().map_err(|_| self.err("Integer expected"))
    }

    /// Zahl ohne Vorzeichen, Dezimalbruch wird exakt.
    fn number(&mut self) -> Result<Time, PatError> {
        let s = self.i;
        while self.cs.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        let mut den = 1i64;
        let mut num: i64 = {
            let t: String = self.cs[s..self.i].iter().collect();
            t.parse().map_err(|_| self.err("Number expected"))?
        };
        if self.cs.get(self.i) == Some(&'.') && self.cs.get(self.i + 1).is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
            while let Some(d) = self.cs.get(self.i).and_then(|c| c.to_digit(10)) {
                num = num
                    .checked_mul(10)
                    .and_then(|n| n.checked_add(d as i64))
                    .ok_or_else(|| self.err("Number too large"))?;
                den = den.checked_mul(10).ok_or_else(|| self.err("Number too precise"))?;
                self.i += 1;
            }
        }
        Ok(Ratio::new(num, den))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaves(t: &Tiles<Leaf>, out: &mut Vec<String>) {
        let _ = t.clone().try_map::<(), ()>(&mut |l| {
            out.push(l.text);
            Ok(())
        });
    }

    #[test]
    fn parses_all_operators() {
        let t = parse_pattern("1 3 [5 5] <4 6> ~ 1@3 1*2 1(3,8) 1?").unwrap();
        let mut v = vec![];
        leaves(&t, &mut v);
        assert_eq!(v, ["1", "3", "5", "5", "4", "6", "1", "1", "1", "1"]);
        let Tiles::Seq(steps) = t else { panic!() };
        assert_eq!(steps.len(), 9);
        assert_eq!(steps[5].weight, Ratio::from_integer(3));
    }

    #[test]
    fn bars_and_stack() {
        assert!(matches!(parse_pattern("1 2 | 3 4").unwrap(), Tiles::Bars(v) if v.len() == 2));
        assert!(matches!(parse_pattern("[1, 2 3]").unwrap(), Tiles::Seq(_)));
        assert!(matches!(parse_pattern("1, 2").unwrap(), Tiles::Stack(_)));
    }

    #[test]
    fn errors() {
        assert!(parse_pattern("[1 2").is_err());
        assert!(parse_pattern("").is_err());
        assert!(parse_pattern("1(9,8)").is_err());
        assert!(parse_pattern("<1@2>").is_err());
    }
}
