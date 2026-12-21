//! Zerlegt Text in Wörter. Zeilenenden zählen nur außerhalb von Klammern und vor Zeilen, die nicht
//! mit `|` beginnen.
use crate::error::ParseError;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Num(f64),
    /// `3/16` ohne Leerzeichen
    Frac(i64, i64),
    Str(String),
    Percent,
    Ellipsis,
    Sym(&'static str),
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

const SYMS: [&str; 22] =
    ["->", "==", "!=", "<=", ">=", "(", ")", "[", "]", "{", "}", ",", ":", ".", "|", "+", "-", "*", "/", "=", "<", ">"];

pub fn lex(src: &str) -> (Vec<Token>, Vec<ParseError>) {
    let mut toks: Vec<Token> = vec![];
    let mut errs = vec![];
    let mut depth = 0usize;
    for (ln, line) in src.lines().enumerate() {
        let line_no = ln + 1;
        let cs: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut first = true;
        while i < cs.len() {
            let c = cs[i];
            let col = i + 1;
            if c == ' ' || c == '\t' {
                i += 1;
                continue;
            }
            if c == '#' {
                break;
            }
            if first {
                first = false;
                // Eine neue Definition beginnt in Spalte 1: unvollständige Klammern gelten nicht weiter.
                if depth > 0 && col == 1 && !matches!(c, ')' | ']' | '}') {
                    depth = 0;
                    push_nl(&mut toks, line_no, 1);
                }
            }
            let start = i;
            let push = |tok: Tok, len: usize, toks: &mut Vec<Token>| toks.push(Token { tok, line: line_no, col, len });
            if c.is_alphabetic() || c == '_' {
                while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                    i += 1;
                }
                // `name~2`: zweite gleichnamige Definition
                if i + 1 < cs.len() && cs[i] == '~' && cs[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < cs.len() && cs[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let s: String = cs[start..i].iter().collect();
                push(Tok::Ident(s), i - start, &mut toks);
                continue;
            }
            if c.is_ascii_digit() {
                while i < cs.len() && cs[i].is_ascii_digit() {
                    i += 1;
                }
                let int_end = i;
                let mut is_float = false;
                if i + 1 < cs.len() && cs[i] == '.' && cs[i + 1].is_ascii_digit() {
                    is_float = true;
                    i += 1;
                    while i < cs.len() && cs[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text: String = cs[start..i].iter().collect();
                if !is_float && i + 1 < cs.len() && cs[i] == '/' && cs[i + 1].is_ascii_digit() {
                    let ds = i + 1;
                    let mut j = ds;
                    while j < cs.len() && cs[j].is_ascii_digit() {
                        j += 1;
                    }
                    let a: String = cs[start..int_end].iter().collect();
                    let b: String = cs[ds..j].iter().collect();
                    match (a.parse::<i64>(), b.parse::<i64>()) {
                        (Ok(a), Ok(b)) if b != 0 => push(Tok::Frac(a, b), j - start, &mut toks),
                        _ => errs.push(ParseError::at(line_no, col, j - start, "Bruch nicht lesbar")),
                    }
                    i = j;
                    continue;
                }
                if is_float {
                    push(Tok::Num(text.parse().unwrap_or(0.0)), i - start, &mut toks);
                } else {
                    match text.parse::<i64>() {
                        Ok(n) => push(Tok::Int(n), i - start, &mut toks),
                        Err(_) => errs.push(ParseError::at(line_no, col, i - start, "Zahl zu groß")),
                    }
                }
                continue;
            }
            if c == '"' {
                let mut j = i + 1;
                while j < cs.len() && cs[j] != '"' {
                    j += 1;
                }
                if j >= cs.len() {
                    errs.push(ParseError::at(line_no, col, cs.len() - i, "Text nicht geschlossen"));
                    i = cs.len();
                    continue;
                }
                let s: String = cs[i + 1..j].iter().collect();
                push(Tok::Str(s), j + 1 - i, &mut toks);
                i = j + 1;
                continue;
            }
            if c == '%' {
                push(Tok::Percent, 1, &mut toks);
                i += 1;
                continue;
            }
            if c == '.' && cs.get(i + 1) == Some(&'.') && cs.get(i + 2) == Some(&'.') {
                push(Tok::Ellipsis, 3, &mut toks);
                i += 3;
                continue;
            }
            let rest: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            if let Some(sym) = SYMS.iter().find(|s| rest.starts_with(**s)) {
                match *sym {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth = depth.saturating_sub(1),
                    _ => {}
                }
                push(Tok::Sym(sym), sym.len(), &mut toks);
                i += sym.len();
                continue;
            }
            errs.push(ParseError::at(line_no, col, 1, format!("Unbekanntes Zeichen `{c}`")));
            i += 1;
        }
        if depth == 0 {
            push_nl(&mut toks, line_no, cs.len() + 1);
        }
    }
    // Das Ende zeigt hinter das letzte Wort (nicht in eine leere Folgezeile).
    let last = toks.iter().rev().find(|t| t.tok != Tok::Newline).map_or((1, 1), |t| (t.line, t.col + t.len));
    toks.push(Token { tok: Tok::Eof, line: last.0, col: last.1, len: 0 });
    // Zeilenende vor einer Zeile, die mit `|` beginnt, gilt nicht.
    let mut out: Vec<Token> = Vec::with_capacity(toks.len());
    for (k, t) in toks.iter().enumerate() {
        if t.tok == Tok::Newline && matches!(toks.get(k + 1).map(|n| &n.tok), Some(Tok::Sym("|"))) {
            continue;
        }
        out.push(t.clone());
    }
    (out, errs)
}

fn push_nl(toks: &mut Vec<Token>, line: usize, col: usize) {
    if toks.last().is_some_and(|t| t.tok != Tok::Newline) {
        toks.push(Token { tok: Tok::Newline, line, col, len: 0 });
    }
}
