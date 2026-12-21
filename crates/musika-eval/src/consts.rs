//! Feste Werte auflösen (Zahlen und Tonarten, ggf. über Namen).
use musika_core::{Expr, InputId, List, Project, Source};

const MAX_DEPTH: u32 = 32;

pub fn const_number(p: &Project, e: &Expr) -> Option<f64> {
    const_number_d(p, e, 0)
}

fn const_number_d(p: &Project, e: &Expr, depth: u32) -> Option<f64> {
    if depth > MAX_DEPTH {
        return None;
    }
    match e {
        Expr::Source { source: Source::Number(v, _), .. } => Some(*v),
        Expr::Ref { target, .. } => const_number_d(p, &p.binding(*target)?.expr, depth + 1),
        _ => None,
    }
}

/// Liste hinter einem Ausdruck (ggf. über Namen). Gibt eine Referenz zurück, legt nichts an.
pub fn const_list<'a>(p: &'a Project, e: &'a Expr) -> Option<&'a List> {
    const_list_d(p, e, 0)
}

fn const_list_d<'a>(p: &'a Project, e: &'a Expr, depth: u32) -> Option<&'a List> {
    if depth > MAX_DEPTH {
        return None;
    }
    match e {
        Expr::Source { source: Source::List(l), .. } => Some(l),
        Expr::Ref { target, .. } => const_list_d(p, &p.binding(*target)?.expr, depth + 1),
        _ => None,
    }
}

/// Eingang als Zahl, sonst die Vorgabe aus der Signatur.
pub fn number_input(p: &Project, call: &Expr, name: InputId) -> f64 {
    let Expr::Call { func, .. } = call else { return 0.0 };
    call.input(name)
        .and_then(|e| const_number(p, e))
        .or_else(|| func.sig().inputs.iter().find(|s| s.id == name).and_then(|s| s.default))
        .unwrap_or(0.0)
}
