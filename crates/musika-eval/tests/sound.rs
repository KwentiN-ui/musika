//! Eigenschaftstests am Offline-Render (keine bitgenauen Vergleiche).
use musika_core::time::t;
use musika_core::*;
use musika_eval::render_offline;
use std::sync::Arc;

fn find<'a>(e: &'a Expr, f: &dyn Fn(&Expr) -> bool) -> Option<&'a Expr> {
    if f(e) {
        return Some(e);
    }
    match e {
        Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| find(x, f)),
        Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find_map(|en| find(&en.content, f)),
        _ => None,
    }
}

fn tile_ids(p: &Project) -> Vec<Id<Tile>> {
    let e = &p.binding(p.tracks[0]).unwrap().expr;
    let Some(Expr::Source { source: Source::Tiles(tl), .. }) =
        find(e, &|x| matches!(x, Expr::Source { source: Source::Tiles(_), .. }))
    else {
        panic!()
    };
    let TileKind::Seq(k) = &tl.root.kind else { panic!() };
    k.iter().map(|t| t.id).collect()
}

fn set_input(p: &Project, func: FuncId, name: InputId, v: f64) -> Project {
    let e = &p.binding(p.tracks[0]).unwrap().expr;
    let call = find(e, &|x| matches!(x, Expr::Call { func: f, .. } if *f == func)).unwrap();
    let Expr::Call { inputs, .. } = call else { panic!() };
    let src = inputs.iter().find(|(n, _)| *n == name).unwrap().1.clone();
    let Expr::Source { id, .. } = &*src else { panic!() };
    apply(p, &Command::SetNumber { source: *id, value: v }).unwrap()
}

/// Aufwärts-Nulldurchgänge pro Sekunde im Abschnitt [a, b) Sekunden.
fn freq(buf: &[[f32; 2]], sr: u32, a: f64, b: f64) -> f64 {
    let (i0, i1) = ((a * sr as f64) as usize, (b * sr as f64) as usize);
    let n = (i0 + 1..i1).filter(|&i| buf[i - 1][0] < 0.0 && buf[i][0] >= 0.0).count();
    n as f64 / (b - a)
}

fn sine_project() -> Project {
    let p = Project::startup();
    let p = set_input(&p, FuncId::Synth, InputId::Wave, 0.0);
    set_input(&p, FuncId::Synth, InputId::Cutoff, 12000.0)
}

#[test]
fn fundamental_is_c4_at_both_sample_rates() {
    let p = Arc::new(sine_project());
    for sr in [44100u32, 96000] {
        let buf = render_offline(&p, Span::new(t(0, 1), t(1, 1)), sr);
        assert_eq!(buf.len(), 2 * sr as usize, "ein Takt bei 120 BPM sind 2 s");
        let f = freq(&buf, sr, 0.1, 0.45); // erste Viertel (C4)
        assert!((f - 261.63).abs() < 261.63 * 0.01, "sr {sr}: {f}");
        let f = freq(&buf, sr, 0.6, 0.95); // zweite Viertel (E4)
        assert!((f - 329.63).abs() < 329.63 * 0.01, "sr {sr}: {f}");
    }
}

#[test]
fn full_project_does_not_clip_and_has_expected_length() {
    let p = Arc::new(Project::startup());
    let buf = render_offline(&p, Span::new(t(0, 1), t(4, 1)), 48000);
    assert_eq!(buf.len(), 8 * 48000);
    let peak = buf.iter().flat_map(|s| s.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.02 && peak < 1.0, "peak {peak}");
}

#[test]
fn silence_outside_notes() {
    let p = sine_project();
    let ids = tile_ids(&p);
    let mut p = set_input(&p, FuncId::Synth, InputId::Release, 0.05);
    for id in &ids[1..] {
        p = apply(&p, &Command::SetTileValue { tile: *id, index: None }).unwrap();
    }
    let sr = 48000;
    let buf = render_offline(&Arc::new(p), Span::new(t(0, 1), t(1, 1)), sr);
    let loud = |a: f64, b: f64| {
        buf[(a * sr as f64) as usize..(b * sr as f64) as usize].iter().fold(0.0f32, |m, x| m.max(x[0].abs()))
    };
    assert!(loud(0.1, 0.4) > 0.01);
    assert!(loud(0.7, 2.0) < 1e-4, "nach Release Stille: {}", loud(0.7, 2.0));
}

#[test]
fn query_window_independent_of_block_split() {
    // Gleiches Ergebnis, egal wie der Plan in Blöcke geteilt wird.
    let p = Arc::new(sine_project());
    let cp = check(&p);
    let mut a = musika_eval::compile(&cp).prepare(48000);
    let mut b = musika_eval::compile(&cp).prepare(48000);
    let mut x = vec![[0.0f32; 2]; 9600];
    a.process(0, &mut x);
    let mut y = vec![[0.0f32; 2]; 9600];
    let mut pos = 0;
    for chunk in y.chunks_mut(97) {
        b.process(pos, chunk);
        pos += chunk.len() as u64;
    }
    let maxdiff = x.iter().zip(&y).map(|(p, q)| (p[0] - q[0]).abs()).fold(0.0f32, f32::max);
    assert!(maxdiff < 1e-5, "{maxdiff}");
}

#[test]
fn bounded_query_never_grows() {
    let p = Project::startup();
    let e = &p.binding(p.tracks[0]).unwrap().expr;
    let arr = find(e, &|x| matches!(x, Expr::Source { source: Source::Arrangement(_), .. })).unwrap();
    let mut buf = Vec::with_capacity(4);
    let cap = buf.capacity();
    musika_eval::query_bounded(&p, arr, Span::new(t(0, 1), t(4, 1)), &mut buf);
    assert_eq!(buf.len(), cap, "verwirft Überzähliges");
    assert_eq!(buf.capacity(), cap);
}
