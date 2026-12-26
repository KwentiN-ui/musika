//! Wörter -> Oberflächenbaum. Eine Definition beginnt in Spalte 1; Fehler brechen nur diese Definition ab.
use crate::ast::*;
use crate::error::ParseError;
use crate::lexer::{Tok, Token};
use musika_core::{Time, Unit};
use num_rational::Ratio;

pub struct Parser {
    toks: Vec<Token>,
    i: usize,
    /// Zahl der Definitionen ohne Namen bisher (sie heißen `_1`, `_2`, ...)
    unnamed: usize,
}

type R<T> = Result<T, ParseError>;

/// Notenname wie `a4`, `fis3`, `es5`: Halbtöne über `c0`.
pub fn note_value(s: &str) -> Option<i32> {
    let cs: Vec<char> = s.chars().collect();
    if cs.len() < 2 || !cs.last()?.is_ascii_digit() {
        return None;
    }
    let oct = cs.last()?.to_digit(10)? as i32;
    let body: String = cs[..cs.len() - 1].iter().collect();
    let base = match body.chars().next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    // English spelling: `s` sharp, `b` flat (`fs3`, `bb2`, `eb4`)
    let acc = match &body[1..] {
        "" => 0,
        "s" => 1,
        "b" => -1,
        _ => return None,
    };
    Some(12 * oct + base + acc)
}

pub fn note_name(m: i32) -> String {
    let names = ["c", "cs", "d", "eb", "e", "f", "fs", "g", "ab", "a", "bb", "b"];
    format!("{}{}", names[m.rem_euclid(12) as usize], m.div_euclid(12))
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Parser { toks, i: 0, unnamed: 0 }
    }

    fn cur(&self) -> &Token {
        &self.toks[self.i.min(self.toks.len() - 1)]
    }
    fn peek(&self) -> &Tok {
        &self.cur().tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.toks[(self.i + n).min(self.toks.len() - 1)].tok
    }
    fn pos(&self) -> Pos {
        let t = self.cur();
        Pos { line: t.line, col: t.col, len: t.len }
    }
    /// Ende (Zeile, Spalte hinter dem letzten Zeichen) des zuletzt gelesenen Worts.
    fn end(&self) -> (usize, usize) {
        let mut k = self.i;
        while k > 0 {
            k -= 1;
            let t = &self.toks[k];
            if t.tok != Tok::Newline {
                return (t.line, t.col + t.len);
            }
        }
        (1, 1)
    }
    fn bump(&mut self) -> Token {
        let t = self.cur().clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Sym(x) if *x == s)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.bump();
            true
        } else {
            false
        }
    }
    fn err<T>(&self, msg: impl Into<String>) -> R<T> {
        let p = self.pos();
        Err(ParseError::at(p.line, p.col, p.len, msg))
    }
    fn expect_sym(&mut self, s: &str) -> R<()> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            self.err(format!("expected `{s}`, found {}", describe(self.peek())))
        }
    }
    fn skip_newlines(&mut self) {
        while *self.peek() == Tok::Newline {
            self.bump();
        }
    }

    /// Alle Definitionen der Datei. Je Definition ein Ergebnis.
    pub fn parse_file(&mut self) -> Vec<ADef> {
        let mut defs = vec![];
        loop {
            self.skip_newlines();
            if *self.peek() == Tok::Eof {
                break;
            }
            let start = self.i;
            if !self.named_head() {
                let pos = self.pos();
                self.unnamed += 1;
                let name = format!("_{}", self.unnamed);
                match self.headless(name.clone(), pos) {
                    Ok(d) => defs.push(d),
                    Err(e) => {
                        defs.push(ADef { file: 0, name, pos, params: None, body: Err(e) });
                        self.recover();
                    }
                }
                continue;
            }
            let r = self.def();
            match r {
                Ok(d) => defs.push(d),
                Err(e) => {
                    // Kopf lesen, damit Verweise auf die Definition nicht zusätzlich scheitern
                    self.i = start;
                    let head = self.def_head();
                    let (name, pos, params) = head.unwrap_or_else(|_| ("?".into(), self.pos(), None));
                    defs.push(ADef { file: 0, name, pos, params, body: Err(e) });
                    self.recover();
                }
            }
        }
        defs
    }

    fn recover(&mut self) {
        // bis zur nächsten Zeile, die in Spalte 1 beginnt
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Newline
                    if self.peek_at(1) != &Tok::Newline
                        && self.toks[(self.i + 1).min(self.toks.len() - 1)].col == 1 =>
                {
                    return
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Beginnt eine Definition mit `name =` oder `name(parameter) =`? Sonst ist die Zeile eine Definition ohne Namen.
    fn named_head(&self) -> bool {
        if !matches!(self.peek(), Tok::Ident(_)) {
            return false;
        }
        match self.peek_at(1) {
            Tok::Sym("=") => true,
            Tok::Sym("(") => {
                let (mut depth, mut n) = (0i32, 1);
                loop {
                    match self.peek_at(n) {
                        Tok::Sym("(") => depth += 1,
                        Tok::Sym(")") => {
                            depth -= 1;
                            if depth == 0 {
                                return matches!(self.peek_at(n + 1), Tok::Sym("="));
                            }
                        }
                        Tok::Eof | Tok::Newline => return false,
                        _ => {}
                    }
                    n += 1;
                }
            }
            _ => false,
        }
    }

    /// Definition ohne Namen: nur der Ausdruck.
    fn headless(&mut self, name: String, pos: Pos) -> R<ADef> {
        if pos.col != 1 {
            return self.err("Eine Definition beginnt in der ersten Spalte");
        }
        let body = self.expr()?;
        if matches!(body.kind, AK::Lambda(..)) {
            return Err(ParseError::at(pos.line, pos.col, pos.len, "A function needs a name: `name = m -> ...`"));
        }
        match self.peek() {
            Tok::Newline | Tok::Eof => {}
            t => return self.err(format!("End of the definition expected, found {}", describe(t))),
        }
        Ok(ADef { file: 0, name, pos, params: None, body: Ok(body) })
    }

    #[allow(clippy::type_complexity)]
    fn def_head(&mut self) -> R<(String, Pos, Option<Vec<AParam>>)> {
        let pos = self.pos();
        if pos.col != 1 {
            return self.err("Eine Definition beginnt in der ersten Spalte");
        }
        let Tok::Ident(name) = self.bump().tok else {
            return Err(ParseError::at(pos.line, pos.col, pos.len, "Name of the definition expected"));
        };
        if musika_core::is_unnamed(&name) {
            return Err(ParseError::at(
                pos.line,
                pos.col,
                pos.len,
                format!("Names like `{name}` are reserved for lines without a name"),
            ));
        }
        let params = if self.is_sym("(") { Some(self.params()?) } else { None };
        Ok((name, pos, params))
    }

    fn def(&mut self) -> R<ADef> {
        let (name, pos, params) = self.def_head()?;
        self.expect_sym("=")?;
        let body = self.body(1)?;
        match self.peek() {
            Tok::Newline | Tok::Eof => {}
            t => return self.err(format!("End of the definition expected, found {}", describe(t))),
        }
        Ok(ADef { file: 0, name, pos, params, body: Ok(body) })
    }

    fn params(&mut self) -> R<Vec<AParam>> {
        self.expect_sym("(")?;
        let mut ps = vec![];
        while !self.is_sym(")") {
            let pos = self.pos();
            let Tok::Ident(name) = self.bump().tok else {
                return Err(ParseError::at(pos.line, pos.col, pos.len, "Name of the parameter expected"));
            };
            let default = if self.eat_sym(":") { Some(self.expr()?) } else { None };
            ps.push(AParam { name, pos, default });
            if !self.eat_sym(",") {
                break;
            }
        }
        self.expect_sym(")")?;
        Ok(ps)
    }

    /// Nach `=`: Ausdruck oder, wenn die Zeile endet, ein eingerückter Block.
    fn body(&mut self, outer_col: usize) -> R<A> {
        if *self.peek() != Tok::Newline {
            return self.expr();
        }
        self.skip_newlines();
        let col = self.cur().col;
        if col <= outer_col || *self.peek() == Tok::Eof {
            return self.err("Indented block expected");
        }
        let pos = self.pos();
        let mut lets = vec![];
        loop {
            if self.is_let_start() {
                let lpos = self.pos();
                let Tok::Ident(name) = self.bump().tok else { unreachable!() };
                let params = if self.is_sym("(") { Some(self.params()?) } else { None };
                self.expect_sym("=")?;
                let value = self.body(col)?;
                let value = match params {
                    Some(ps) => A { end: self.end(), pos: lpos, kind: AK::Lambda(ps, Box::new(value)) },
                    None => value,
                };
                lets.push(ALet { name, pos: lpos, params: None, value });
                if *self.peek() != Tok::Newline {
                    return self.err("End of line expected");
                }
                self.skip_newlines();
                if self.cur().col != col || *self.peek() == Tok::Eof {
                    return Err(ParseError::at(pos.line, pos.col, pos.len, "Der Block endet ohne Ergebnis")
                        .hint("the last line is the result"));
                }
            } else {
                let result = self.expr()?;
                if !matches!(self.peek(), Tok::Newline | Tok::Eof) {
                    return self.err(format!("End of line expected, found {}", describe(self.peek())));
                }
                self.skip_newlines();
                if self.cur().col >= col && *self.peek() != Tok::Eof && self.cur().col > outer_col {
                    return self
                        .err("Something follows the result in the block")
                        .map_err(|e: ParseError| e.hint("the last line is the result"));
                }
                // Der Newline wurde verbraucht; der Aufrufer erwartet ihn, also zurückstellen.
                if self.i > 0 && self.toks[self.i - 1].tok == Tok::Newline {
                    self.i -= 1;
                }
                return Ok(A { end: self.end(), pos, kind: AK::Block(lets, Box::new(result)) });
            }
        }
    }

    /// `name =` oder `name(...) =`, nicht `name ==`.
    fn is_let_start(&self) -> bool {
        if !matches!(self.peek(), Tok::Ident(_)) {
            return false;
        }
        match self.peek_at(1) {
            Tok::Sym("=") => true,
            Tok::Sym("(") => {
                let mut depth = 0;
                let mut k = 1;
                loop {
                    match self.peek_at(k) {
                        Tok::Sym("(") => depth += 1,
                        Tok::Sym(")") => {
                            depth -= 1;
                            if depth == 0 {
                                return matches!(self.peek_at(k + 1), Tok::Sym("="));
                            }
                        }
                        Tok::Newline | Tok::Eof => return false,
                        _ => {}
                    }
                    k += 1;
                }
            }
            _ => false,
        }
    }

    pub fn expr(&mut self) -> R<A> {
        // Lambda: `x -> ...` oder `(x, y) -> ...`
        let pos = self.pos();
        if matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Sym("->")) {
            let Tok::Ident(name) = self.bump().tok else { unreachable!() };
            self.bump();
            let body = self.expr()?;
            return Ok(A {
                end: self.end(),
                pos,
                kind: AK::Lambda(vec![AParam { name, pos, default: None }], Box::new(body)),
            });
        }
        if self.is_sym("(") && self.lambda_params_ahead() {
            let ps = self.params()?;
            self.expect_sym("->")?;
            let body = self.expr()?;
            return Ok(A { end: self.end(), pos, kind: AK::Lambda(ps, Box::new(body)) });
        }
        self.pipe()
    }

    fn lambda_params_ahead(&self) -> bool {
        let mut k = 1;
        loop {
            match self.peek_at(k) {
                Tok::Ident(_) | Tok::Sym(",") => k += 1,
                Tok::Sym(")") => return matches!(self.peek_at(k + 1), Tok::Sym("->")),
                _ => return false,
            }
        }
    }

    fn pipe(&mut self) -> R<A> {
        let mut lhs = self.cmp()?;
        while self.is_sym("|") {
            self.bump();
            let pos = self.pos();
            let rhs = self.postfix()?;
            match &rhs.kind {
                AK::Name(_) | AK::Call(..) => {}
                _ => {
                    return Err(ParseError::at(pos.line, pos.col, pos.len, "A function must follow `|`")
                        .hint("zum Beispiel `x | schnell(2)`"))
                }
            }
            lhs = A { end: self.end(), pos: lhs.pos, kind: AK::Chain(Box::new(lhs), Box::new(rhs)) };
        }
        Ok(lhs)
    }

    fn cmp(&mut self) -> R<A> {
        let mut lhs = self.add()?;
        loop {
            let op = match self.peek() {
                Tok::Sym("==") => Op::Eq,
                Tok::Sym("!=") => Op::Ne,
                Tok::Sym("<") => Op::Lt,
                Tok::Sym(">") => Op::Gt,
                Tok::Sym("<=") => Op::Le,
                Tok::Sym(">=") => Op::Ge,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.add()?;
            lhs = A { end: self.end(), pos: lhs.pos, kind: AK::Binary(op, Box::new(lhs), Box::new(rhs)) };
        }
    }

    fn add(&mut self) -> R<A> {
        let mut lhs = self.mul()?;
        loop {
            let op = match self.peek() {
                Tok::Sym("+") => Op::Add,
                Tok::Sym("-") => Op::Sub,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.mul()?;
            lhs = A { end: self.end(), pos: lhs.pos, kind: AK::Binary(op, Box::new(lhs), Box::new(rhs)) };
        }
    }

    fn mul(&mut self) -> R<A> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Sym("*") => Op::Mul,
                Tok::Sym("/") => Op::Div,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.unary()?;
            lhs = A { end: self.end(), pos: lhs.pos, kind: AK::Binary(op, Box::new(lhs), Box::new(rhs)) };
        }
    }

    fn unary(&mut self) -> R<A> {
        if self.is_sym("-") {
            let pos = self.pos();
            self.bump();
            let inner = self.unary()?;
            return Ok(match inner.kind {
                AK::Int(n) => A { end: self.end(), pos, kind: AK::Int(-n) },
                AK::Num(v, u) => A { end: self.end(), pos, kind: AK::Num(-v, u) },
                AK::Takt(t) => A { end: self.end(), pos, kind: AK::Takt(-t) },
                _ => A { end: self.end(), pos, kind: AK::Neg(Box::new(inner)) },
            });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> R<A> {
        let mut e = self.primary()?;
        loop {
            if self.is_sym("(") && matches!(e.kind, AK::Name(_) | AK::Call(..) | AK::Field(..)) {
                let args = self.args()?;
                e = A { end: self.end(), pos: e.pos, kind: AK::Call(Box::new(e), args) };
            } else if self.is_sym(".") {
                self.bump();
                let pos = self.pos();
                let Tok::Ident(f) = self.bump().tok else {
                    return Err(ParseError::at(pos.line, pos.col, pos.len, "Field name expected after `.`"));
                };
                e = A { end: self.end(), pos: e.pos, kind: AK::Field(Box::new(e), f, pos) };
            } else {
                return Ok(e);
            }
        }
    }

    fn args(&mut self) -> R<Vec<AArg>> {
        self.expect_sym("(")?;
        let mut args = vec![];
        while !self.is_sym(")") {
            let name = match (self.peek(), self.peek_at(1)) {
                (Tok::Ident(n), Tok::Sym(":")) => {
                    let n = n.clone();
                    let pos = self.pos();
                    self.bump();
                    self.bump();
                    Some((n, pos))
                }
                _ => None,
            };
            let value = self.expr()?;
            args.push(AArg { name, value });
            if !self.eat_sym(",") {
                break;
            }
        }
        self.expect_sym(")")?;
        Ok(args)
    }

    fn unit(&mut self) -> Option<Unit> {
        match self.peek() {
            Tok::Percent => {
                self.bump();
                Some(Unit::Percent)
            }
            Tok::Ident(s) if self.cur().line == self.toks[self.i.saturating_sub(1)].line => {
                let u = Unit::from_label(s)?;
                self.bump();
                Some(u)
            }
            _ => None,
        }
    }

    fn is_takt(&self) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == "bar")
    }

    fn primary(&mut self) -> R<A> {
        let pos = self.pos();
        let t = self.bump();
        let kind = match t.tok {
            Tok::Int(n) => {
                if self.is_takt() {
                    self.bump();
                    AK::Takt(Ratio::from_integer(n))
                } else {
                    match self.unit() {
                        Some(u) => AK::Num(n as f64, u),
                        None => AK::Int(n),
                    }
                }
            }
            Tok::Num(v) => {
                if self.is_takt() {
                    self.bump();
                    AK::Takt(
                        decimal_ratio(&format!("{v}"))
                            .ok_or_else(|| ParseError::at(pos.line, pos.col, pos.len, "Bar position too precise"))?,
                    )
                } else {
                    AK::Num(v, self.unit().unwrap_or(Unit::None))
                }
            }
            Tok::Frac(n, d) => {
                if self.is_takt() {
                    self.bump();
                    AK::Takt(Ratio::new(n, d))
                } else {
                    // `3/16 s` ist `3 / (16 s)`
                    let den = match self.unit() {
                        Some(u) => AK::Num(d as f64, u),
                        None => AK::Int(d),
                    };
                    AK::Binary(
                        Op::Div,
                        Box::new(A { end: self.end(), pos, kind: AK::Int(n) }),
                        Box::new(A { end: self.end(), pos, kind: den }),
                    )
                }
            }
            Tok::Str(s) => AK::Str(s),
            Tok::Ident(s) => {
                if s == "true" || s == "false" {
                    AK::Bool(s == "true")
                } else if let Some(n) = note_value(&s) {
                    AK::Note(n, s)
                } else {
                    AK::Name(s)
                }
            }
            Tok::Ellipsis => {
                return Err(ParseError::at(pos.line, pos.col, pos.len, "Placeholder `...` is not filled in yet"))
            }
            Tok::Sym("(") => {
                let e = self.expr()?;
                self.expect_sym(")")?;
                // Klammern bleiben als Struktur erhalten; die Position zeigt auf die Klammer
                return Ok(A { end: self.end(), pos, kind: e.kind });
            }
            Tok::Sym("[") => {
                let mut items = vec![];
                while !self.is_sym("]") {
                    let label = match (self.peek(), self.peek_at(1)) {
                        (Tok::Ident(n), Tok::Sym(":")) => {
                            let n = n.clone();
                            let lpos = self.pos();
                            self.bump();
                            self.bump();
                            Some((n, lpos))
                        }
                        _ => None,
                    };
                    let e = self.expr()?;
                    items.push((label, e));
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("]")?;
                AK::List(items)
            }
            Tok::Sym("{") => {
                let mut fields = vec![];
                while !self.is_sym("}") {
                    let fpos = self.pos();
                    let Tok::Ident(n) = self.bump().tok else {
                        return Err(ParseError::at(fpos.line, fpos.col, fpos.len, "Field name expected"));
                    };
                    self.expect_sym(":")?;
                    let e = self.expr()?;
                    fields.push((n, fpos, e));
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("}")?;
                AK::Bundle(fields)
            }
            tok => {
                return Err(ParseError::at(
                    pos.line,
                    pos.col,
                    pos.len,
                    format!("Expression expected, found {}", describe(&tok)),
                ))
            }
        };
        Ok(A { end: self.end(), pos, kind })
    }
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(n) => format!("`{n}`"),
        Tok::Num(n) => format!("`{n}`"),
        Tok::Frac(a, b) => format!("`{a}/{b}`"),
        Tok::Str(_) => "einen Text".into(),
        Tok::Percent => "`%`".into(),
        Tok::Ellipsis => "`...`".into(),
        Tok::Sym(s) => format!("`{s}`"),
        Tok::Newline => "the end of the line".into(),
        Tok::Eof => "das Ende".into(),
    }
}

/// Dezimalzahl als exakter Bruch.
pub fn decimal_ratio(s: &str) -> Option<Time> {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (ip, fp) = s.split_once('.').unwrap_or((s, ""));
    let mut num: i64 = ip.parse().ok()?;
    let mut den = 1i64;
    for c in fp.chars() {
        num = num.checked_mul(10)?.checked_add(c.to_digit(10)? as i64)?;
        den = den.checked_mul(10)?;
    }
    Some(Ratio::new(if neg { -num } else { num }, den))
}
