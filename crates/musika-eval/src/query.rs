//! Träge Ereignisabfrage mit exakter Zeit. Reine Funktion; `query_into` legt nichts an,
//! solange der Ausgabepuffer genug Platz hat (Echtzeit-tauglich).
use crate::consts::{const_list, number_input};
use musika_core::time::Time;
use musika_core::{Expr, FuncId, Id, Project, Source, Span, Tile, TileKind, Tiles, Value, MAIN_INPUT};
use num_rational::Ratio;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub span: Span,
    pub value: Value,
    pub strength: f32,
    pub source: Id<Tile>,
}

const MAX_DEPTH: u32 = 32;

/// Alle Ereignisse, deren Beginn in `span` liegt, in Songzeit des Ausdrucks.
pub fn query(project: &Project, expr: &Expr, span: Span) -> Vec<Event> {
    let mut out = vec![];
    query_into(project, expr, span, &mut out);
    out
}

/// Hängt die Ereignisse an `out` an.
pub fn query_into(project: &Project, expr: &Expr, span: Span, out: &mut Vec<Event>) {
    q_expr(project, expr, span, out, 0, usize::MAX)
}

/// Wie `query_into`, legt aber nie Speicher an: Ereignisse über `out.capacity()` hinaus
/// werden verworfen. Für den Audio-Thread.
pub fn query_bounded(project: &Project, expr: &Expr, span: Span, out: &mut Vec<Event>) {
    q_expr(project, expr, span, out, 0, out.capacity())
}

fn q_expr(p: &Project, e: &Expr, span: Span, out: &mut Vec<Event>, depth: u32, limit: usize) {
    if span.is_empty() || depth > MAX_DEPTH {
        return;
    }
    match e {
        Expr::Source { source: Source::Tiles(t), .. } => q_tiles(t, span, out, limit),
        Expr::Source { source: Source::Arrangement(a), .. } => {
            for en in &a.entries {
                let end = en.start + en.length;
                let lo = span.start.max(en.start);
                let hi = span.end.min(end);
                if hi <= lo {
                    continue;
                }
                let first = out.len();
                q_expr(p, &en.content, Span::new(lo - en.start, hi - en.start), out, depth + 1, limit);
                for ev in &mut out[first..] {
                    ev.span.start += en.start;
                    ev.span.end = (ev.span.end + en.start).min(end);
                }
            }
        }
        Expr::Ref { target, .. } => {
            if let Some(b) = p.binding(*target) {
                q_expr(p, &b.expr, span, out, depth + 1, limit)
            }
        }
        Expr::Call { func: FuncId::Pick, .. } => {
            let Some(input) = e.input(MAIN_INPUT) else { return };
            let Some(list) = e.input("from").and_then(|f| const_list(p, f)) else { return };
            let shift = number_input(p, e, "shift").round() as i32;
            let step = list.cycle_len() as i32 * shift;
            let first = out.len();
            q_expr(p, input, span, out, depth + 1, limit);
            // Nummern auf Listenelemente abbilden; Ereignisse ohne Ergebnis (leere Liste) fallen weg.
            let mut w = first;
            for r in first..out.len() {
                let ev = out[r];
                let Value::Index(n) = ev.value else { continue };
                if let Some(v) = list.get(n + step) {
                    out[w] = Event { value: v, ..ev };
                    w += 1;
                }
            }
            out.truncate(w);
        }
        _ => {}
    }
}

fn q_tiles(t: &Tiles, span: Span, out: &mut Vec<Event>, limit: usize) {
    let len = t.length;
    let first = (span.start / len).floor().to_integer();
    let mut c = first;
    loop {
        let a = len * c;
        if a >= span.end {
            break;
        }
        lay(&t.root, a, a + len, c, &span, out, limit);
        c += 1;
    }
}

fn lay(tile: &Tile, a: Time, b: Time, cycle: i64, q: &Span, out: &mut Vec<Event>, limit: usize) {
    if b <= q.start || a >= q.end || out.len() >= limit {
        return;
    }
    match &tile.kind {
        TileKind::Rest => {}
        TileKind::Value { value, strength } => {
            if q.contains(a) {
                out.push(Event { span: Span::new(a, b), value: *value, strength: *strength, source: tile.id });
            }
        }
        TileKind::Seq(kids) => {
            let total: i64 = kids.iter().map(|k| k.weight as i64).sum();
            let mut acc = 0i64;
            for k in kids {
                let s = a + (b - a) * Ratio::new(acc, total);
                acc += k.weight as i64;
                let e = a + (b - a) * Ratio::new(acc, total);
                lay(k, s, e, cycle, q, out, limit);
            }
        }
        TileKind::Alt(kids) => {
            if !kids.is_empty() {
                let i = cycle.rem_euclid(kids.len() as i64) as usize;
                lay(&kids[i], a, b, cycle, q, out, limit);
            }
        }
        TileKind::Stack(kids) => {
            for k in kids {
                lay(k, a, b, cycle, q, out, limit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musika_core::command::Container;
    use musika_core::time::t;
    use musika_core::{apply, Command};

    fn track_expr(p: &Project) -> std::sync::Arc<Expr> {
        p.binding(p.tracks[0]).unwrap().expr.clone()
    }
    /// Die Eingangskette `pick(...)` der Startspur.
    fn pick_chain(p: &Project) -> std::sync::Arc<Expr> {
        let gain = track_expr(p);
        let synth = gain.input("in").unwrap().clone();
        synth.input("in").unwrap().clone()
    }
    fn arrangement(p: &Project) -> std::sync::Arc<Expr> {
        pick_chain(p).input("in").unwrap().clone()
    }
    fn tiles_root(p: &Project) -> Tile {
        let arr = arrangement(p);
        let Expr::Source { source: Source::Arrangement(a), .. } = &*arr else { panic!() };
        let Expr::Source { source: Source::Tiles(t), .. } = &*a.entries[0].content else { panic!() };
        t.root.clone()
    }
    fn kids(t: &Tile) -> &Vec<Tile> {
        match &t.kind {
            TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) => k,
            _ => panic!(),
        }
    }
    fn onsets(ev: &[Event]) -> Vec<(Time, Value)> {
        let mut v: Vec<_> = ev.iter().map(|e| (e.span.start, e.value)).collect();
        v.sort_by_key(|x| x.0);
        v
    }
    fn deg(d: i32) -> Value {
        Value::Index(d)
    }

    #[test]
    fn startup_tiles_repeat_each_bar() {
        let p = Project::startup();
        let ev = query(&p, &arrangement(&p), Span::new(t(0, 1), t(2, 1)));
        let o = onsets(&ev);
        assert_eq!(o.len(), 8);
        assert_eq!(o[0], (t(0, 1), deg(1)));
        assert_eq!(o[1], (t(1, 4), deg(3)));
        assert_eq!(o[2], (t(1, 2), deg(5)));
        assert_eq!(o[4], (t(1, 1), deg(1)));
        assert_eq!(ev[0].span, Span::new(t(0, 1), t(1, 4)));
    }

    #[test]
    fn subdivision_and_weights() {
        let p = Project::startup();
        let k = kids(&tiles_root(&p)).clone();
        // Erste Kachel in 3 Teile teilen -> Drittel von 1/4 = 1/12
        let p2 = apply(&p, &Command::SplitTile { tile: k[0].id, parts: 3 }).unwrap();
        let p2 = apply(&p2, &Command::SetTileValue { tile: kids(&kids(&tiles_root(&p2))[0])[2].id, index: Some(7) })
            .unwrap();
        let o = onsets(&query(&p2, &arrangement(&p2), Span::new(t(0, 1), t(1, 1))));
        assert_eq!(o[0], (t(0, 1), deg(1)));
        assert_eq!(o[1], (t(1, 6), deg(7)), "zweites Drittel der ersten Viertelnote: Pause, drittes: 7");
        // Gewicht: erste Kachel doppelt so lang
        let p3 = apply(&p, &Command::SetTileWeight { tile: k[0].id, weight: 2 }).unwrap();
        let o = onsets(&query(&p3, &arrangement(&p3), Span::new(t(0, 1), t(1, 1))));
        assert_eq!(o[1].0, t(2, 5));
    }

    #[test]
    fn alt_switches_per_cycle_and_stack_is_simultaneous() {
        let p = Project::startup();
        let k = kids(&tiles_root(&p)).clone();
        let p2 = apply(&p, &Command::WrapTile { tile: k[0].id, container: Container::Alt }).unwrap();
        let p2 = apply(&p2, &Command::SetTileValue { tile: kids(&kids(&tiles_root(&p2))[0])[1].id, index: Some(6) })
            .unwrap();
        let first = |c: i64| {
            let o = onsets(&query(&p2, &arrangement(&p2), Span::new(t(c, 1), t(c + 1, 1))));
            o[0]
        };
        assert_eq!(first(0), (t(0, 1), deg(1)));
        assert_eq!(first(1), (t(1, 1), deg(6)));
        assert_eq!(first(2), (t(2, 1), deg(1)));

        let p3 = apply(&p, &Command::WrapTile { tile: k[1].id, container: Container::Stack }).unwrap();
        let p3 = apply(&p3, &Command::SetTileValue { tile: kids(&kids(&tiles_root(&p3))[1])[1].id, index: Some(8) })
            .unwrap();
        let ev = query(&p3, &arrangement(&p3), Span::new(t(1, 4), t(1, 2)));
        assert_eq!(ev.len(), 2);
        assert!(ev.iter().all(|e| e.span.start == t(1, 4)));
    }

    #[test]
    fn local_time_and_entry_bounds() {
        // Eintrag bei Takt 2, Länge 1.5: Musterbeginn bei 2, nur bis 3.5
        let mut p = Project::startup();
        let arr = arrangement(&p);
        let Expr::Source { id, source: Source::Arrangement(a) } = &*arr else { panic!() };
        let (aid, eid) = (*id, a.entries[0].id);
        p = apply(&p, &Command::MoveEntry { entry: eid, start: t(2, 1) }).unwrap();
        p = apply(&p, &Command::SetEntryLength { entry: eid, length: t(3, 2) }).unwrap();
        let _ = aid;
        let ev = query(&p, &arrangement(&p), Span::new(t(0, 1), t(4, 1)));
        let o = onsets(&ev);
        assert_eq!(o.first().unwrap().0, t(2, 1));
        assert_eq!(o.len(), 4 + 2, "ein voller Takt plus die ersten beiden Viertel");
        assert!(o.last().unwrap().0 < t(7, 2));
        // Abfrage nur eines Ausschnitts liefert dieselben Ereignisse
        let part = query(&p, &arrangement(&p), Span::new(t(5, 2), t(3, 1)));
        assert_eq!(onsets(&part), o.iter().filter(|x| x.0 >= t(5, 2) && x.0 < t(3, 1)).cloned().collect::<Vec<_>>());
    }

    #[test]
    fn pick_maps_indices_to_scale_pitches() {
        let p = Project::startup();
        let o = onsets(&query(&p, &pick_chain(&p), Span::new(t(0, 1), t(1, 1))));
        let pitches: Vec<_> = o.iter().map(|x| x.1).collect();
        assert_eq!(pitches, vec![Value::Pitch(60.0), Value::Pitch(64.0), Value::Pitch(67.0), Value::Pitch(64.0)]);
    }

    use musika_core::{List, SoundKind, TrackTemplate};
    use std::sync::Arc;

    fn drum_pick(p: &Project) -> std::sync::Arc<Expr> {
        let gain = &p.binding(*p.tracks.last().unwrap()).unwrap().expr;
        gain.input("in").unwrap().input("in").unwrap().clone()
    }

    #[test]
    fn pick_from_kit_gives_sounds() {
        let mut p = Project::startup();
        p.add_track(TrackTemplate::Drums);
        let ev = query(&p, &drum_pick(&p), Span::new(t(0, 1), t(1, 1)));
        let kinds: Vec<_> = onsets(&ev)
            .iter()
            .map(|(_, v)| match v {
                Value::Sound(s) => s.kind,
                _ => panic!("{v:?}"),
            })
            .collect();
        assert_eq!(kinds, vec![SoundKind::Kick, SoundKind::Hat, SoundKind::Snare, SoundKind::Hat]);
    }

    #[test]
    fn pick_from_values_list_swaps_and_shift_moves_octave() {
        // `Values [3 1 2]` zwischen Muster und Ergebnis
        let mut p = Project::startup();
        let key = p.key;
        let b = p.bindings.iter_mut().find(|b| b.id == key).unwrap();
        let Expr::Source { id, .. } = &*b.expr else { panic!() };
        let id = *id;
        Arc::make_mut(b).expr = Arc::new(Expr::Source {
            id,
            source: Source::List(List::Values(vec![Value::Index(3), Value::Index(1), Value::Index(2)])),
        });
        let vals: Vec<_> =
            onsets(&query(&p, &pick_chain(&p), Span::new(t(0, 1), t(1, 1)))).into_iter().map(|x| x.1).collect();
        // Muster 1 3 5 3 -> Nummern 1,3,5,3 -> Liste 3,1,2 wiederholt: 3, 2, 1, 2
        assert_eq!(vals, vec![Value::Index(3), Value::Index(2), Value::Index(1), Value::Index(2)]);

        // Umlauf verschieben: shift 1 hebt die Tonart um eine Oktave
        let mut q = Project::startup();
        let call = pick_chain(&q);
        let Expr::Call { id, .. } = &*call else { panic!() };
        let shift_src = match &**call.input("shift").unwrap() {
            Expr::Source { id, .. } => *id,
            _ => panic!(),
        };
        let _ = id;
        q = musika_core::apply(&q, &musika_core::Command::SetNumber { source: shift_src, value: 1.0 }).unwrap();
        let o = onsets(&query(&q, &pick_chain(&q), Span::new(t(0, 1), t(1, 1))));
        assert_eq!(o[0].1, Value::Pitch(72.0));
    }
}
