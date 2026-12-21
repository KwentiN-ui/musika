//! Einfärbung des Quelltexts nach Bedeutung: Namen tragen die Farbe der Zeitform ihres Typs
//! (fest, Ereignisse, Signal, Funktion, Bündel), Einheiten sind gedämpft, Kommentare grau.
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Stroke};
use musika_core::{builtins, Unit};
use std::collections::HashMap;

/// Art eines Tokens; bestimmt die Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Comment,
    Pattern,
    Number,
    Unit,
    Op,
    Pipe,
    Builtin,
    /// Eingangs- oder Feldname vor `:`
    Named,
    /// `.feld`
    Field,
    Fixed,
    Events,
    Signal,
    Func,
    Bundle,
    /// Definition ohne Typ (Fehler oder stumm)
    Broken,
}

/// Zeitform eines Typs aus dem Typtext der Analyse (`events (integer)`, `signal (frequency)`, ...).
pub fn form_of(ty: &str) -> Kind {
    if ty == "silent" {
        Kind::Broken
    } else if ty.starts_with("events") {
        Kind::Events
    } else if ty.starts_with("signal") {
        Kind::Signal
    } else if ty.starts_with("function") {
        Kind::Func
    } else if ty.starts_with("bundle") || ty.starts_with("flow") {
        Kind::Bundle
    } else {
        Kind::Fixed
    }
}

/// Farbe je Art; dieselben Farben zeichnen die Sonden.
pub fn color(kind: Kind, dark: bool) -> Color32 {
    let (d, l) = match kind {
        Kind::Plain => return Color32::PLACEHOLDER,
        Kind::Comment => ((120, 125, 135), (130, 130, 140)),
        Kind::Pattern => ((230, 190, 120), (150, 95, 20)),
        Kind::Number => ((150, 200, 230), (20, 90, 150)),
        Kind::Unit => ((110, 140, 160), (110, 130, 150)),
        Kind::Op => ((150, 150, 160), (120, 120, 130)),
        Kind::Pipe => ((240, 240, 250), (30, 30, 40)),
        Kind::Builtin => ((200, 170, 235), (110, 60, 160)),
        Kind::Named => ((170, 190, 150), (80, 110, 60)),
        Kind::Field => ((130, 210, 200), (20, 120, 110)),
        Kind::Fixed => ((140, 190, 255), (30, 80, 190)),
        Kind::Events => ((255, 170, 90), (190, 90, 10)),
        Kind::Signal => ((120, 220, 130), (20, 130, 40)),
        Kind::Func => ((220, 150, 240), (140, 40, 170)),
        Kind::Bundle => ((90, 210, 210), (10, 130, 130)),
        Kind::Broken => ((235, 110, 110), (200, 40, 40)),
    };
    let (r, g, b) = if dark { d } else { l };
    Color32::from_rgb(r, g, b)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Teilt den Text in Stücke (Byte-Bereich, Art). `names`: Name der Definition → Typtext.
pub fn classify(text: &str, names: &HashMap<String, String>) -> Vec<(std::ops::Range<usize>, Kind)> {
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let end_of = |i: usize| cs.get(i).map_or(text.len(), |c| c.0);
    let mut out = vec![];
    let mut i = 0;
    let mut depth = 0i32;
    let mut after_dot = false;
    let mut prev_num_end: Option<usize> = None;
    while i < cs.len() {
        let c = cs[i].1;
        let start = i;
        let kind = if c == '#' {
            while i < cs.len() && cs[i].1 != '\n' {
                i += 1;
            }
            Kind::Comment
        } else if c == '"' {
            i += 1;
            while i < cs.len() && cs[i].1 != '"' && cs[i].1 != '\n' {
                i += 1;
            }
            i = (i + 1).min(cs.len());
            Kind::Pattern
        } else if c.is_ascii_digit() {
            while i < cs.len()
                && (cs[i].1.is_ascii_digit() || cs[i].1 == '.' && cs.get(i + 1).is_some_and(|n| n.1.is_ascii_digit()))
            {
                i += 1;
            }
            // Bruch `3/16`
            if cs.get(i).is_some_and(|n| n.1 == '/') && cs.get(i + 1).is_some_and(|n| n.1.is_ascii_digit()) {
                i += 1;
                while i < cs.len() && cs[i].1.is_ascii_digit() {
                    i += 1;
                }
            }
            prev_num_end = Some(i);
            Kind::Number
        } else if is_word(c) {
            while i < cs.len()
                && (is_word(cs[i].1) || cs[i].1 == '~' && cs.get(i + 1).is_some_and(|n| n.1.is_ascii_digit()))
            {
                i += 1;
            }
            let word = &text[cs[start].0..end_of(i)];
            let mut j = i;
            while cs.get(j).is_some_and(|n| n.1 == ' ') {
                j += 1;
            }
            let before_colon = cs.get(j).is_some_and(|n| n.1 == ':') && depth > 0;
            let unit_here = prev_num_end.is_some_and(|e| {
                let gap = &text[end_of(e)..cs[start].0];
                gap.chars().all(|c| c == ' ') && (word == "bar" || Unit::from_label(word).is_some())
            });
            if unit_here {
                Kind::Unit
            } else if after_dot {
                Kind::Field
            } else if before_colon {
                Kind::Named
            } else if let Some(t) = names.get(word.split('~').next().unwrap_or(word)) {
                form_of(t)
            } else if builtins::lookup(word).is_some() {
                Kind::Builtin
            } else if word == "true" || word == "false" {
                Kind::Number
            } else {
                Kind::Plain
            }
        } else if c == '%' {
            i += 1;
            if prev_num_end.is_some_and(|e| text[end_of(e)..cs[start].0].chars().all(|c| c == ' ')) {
                Kind::Unit
            } else {
                Kind::Op
            }
        } else if c.is_whitespace() {
            while i < cs.len() && cs[i].1.is_whitespace() {
                i += 1;
            }
            // Leerraum ändert weder Punkt- noch Zahlenbezug
            out.push((cs[start].0..end_of(i), Kind::Plain));
            continue;
        } else {
            i += 1;
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = (depth - 1).max(0),
                _ => {}
            }
            if c == '|' {
                Kind::Pipe
            } else {
                Kind::Op
            }
        };
        after_dot = c == '.' && kind == Kind::Op;
        if kind != Kind::Number && kind != Kind::Unit {
            prev_num_end = None;
        }
        if kind == Kind::Unit {
            prev_num_end = None;
        }
        out.push((cs[start].0..end_of(i), kind));
    }
    out
}

/// Gefärbter Text für das Eingabefeld.
pub fn layout_job(text: &str, names: &HashMap<String, String>, font: FontId, dark: bool, plain: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (range, kind) in classify(text, names) {
        let col = if kind == Kind::Plain { plain } else { color(kind, dark) };
        let mut fmt = TextFormat::simple(font.clone(), col);
        if kind == Kind::Broken {
            fmt.underline = Stroke::new(1.0, col);
        }
        job.append(&text[range], 0.0, fmt);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str, names: &[(&str, &str)]) -> Vec<(String, Kind)> {
        let m = names.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        classify(src, &m).into_iter().filter(|(_, k)| *k != Kind::Plain).map(|(r, k)| (src[r].to_string(), k)).collect()
    }

    #[test]
    fn names_take_the_time_form_of_their_type() {
        let k = kinds("x = a | lowpass(300 Hz) # c", &[("a", "events (integer)"), ("x", "signal (number)")]);
        assert!(k.contains(&("x".into(), Kind::Signal)));
        assert!(k.contains(&("a".into(), Kind::Events)));
        assert!(k.contains(&("lowpass".into(), Kind::Builtin)));
        assert!(k.contains(&("300".into(), Kind::Number)));
        assert!(k.contains(&("Hz".into(), Kind::Unit)));
        assert!(k.contains(&("# c".into(), Kind::Comment)));
    }

    #[test]
    fn fields_inputs_and_broken_names() {
        let k = kinds("v = { length: 2 bar } | f.key", &[("v", "silent"), ("f", "flow")]);
        assert!(k.contains(&("v".into(), Kind::Broken)));
        assert!(k.contains(&("length".into(), Kind::Named)));
        assert!(k.contains(&("bar".into(), Kind::Unit)));
        assert!(k.contains(&("f".into(), Kind::Bundle)));
        assert!(k.contains(&("key".into(), Kind::Field)));
    }

    #[test]
    fn covers_the_whole_text_without_gaps() {
        let src = "a = \"1 ~ 2\" # ä\nb(x) = x * 3/4 + 5 %";
        let m = HashMap::new();
        let parts = classify(src, &m);
        let mut at = 0;
        for (r, _) in &parts {
            assert_eq!(r.start, at);
            at = r.end;
        }
        assert_eq!(at, src.len());
    }
}
