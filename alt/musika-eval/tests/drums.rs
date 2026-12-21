//! Eigenschaftstests der berechneten Schlagzeugklänge (Offline-Render, keine bitgenauen Vergleiche).
use musika_core::command::SoundParam;
use musika_core::time::t;
use musika_core::*;
use musika_eval::render_offline;
use std::sync::Arc;

const SR: u32 = 48000;

fn tile_ids(p: &Project) -> Vec<Id<Tile>> {
    fn first(e: &Expr) -> Option<Tiles> {
        match e {
            Expr::Source { source: Source::Tiles(t), .. } => Some(t.clone()),
            Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find_map(|x| first(&x.content)),
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| first(x)),
            _ => None,
        }
    }
    let e = &p.binding(p.tracks[0]).unwrap().expr;
    let TileKind::Seq(k) = first(e).unwrap().root.kind else { panic!() };
    k.iter().map(|t| t.id).collect()
}

/// Schlagzeugspur, in der nur der erste Schlag (Takt 0, erstes Viertel) den Klang `kit_index` (1-basiert) spielt.
fn single_hit(kit_index: i32) -> Project {
    let mut p = Project::startup();
    p.add_track(TrackTemplate::Drums);
    p.tracks.remove(0); // nur die Schlagzeugspur
    let ids = tile_ids(&p);
    let mut p = apply(&p, &Command::SetTileValue { tile: ids[0], index: Some(kit_index) }).unwrap();
    for id in &ids[1..] {
        p = apply(&p, &Command::SetTileValue { tile: *id, index: None }).unwrap();
    }
    p
}

fn render(p: &Project, sr: u32) -> Vec<f32> {
    render_offline(&Arc::new(p.clone()), Span::new(t(0, 1), t(1, 1)), sr).iter().map(|s| s[0]).collect()
}

/// Energie in [lo, hi) Hz über das Fenster [0, secs) per direkter DFT (Raster 25 Hz).
fn band_energy(buf: &[f32], sr: u32, secs: f64, lo: f64, hi: f64) -> f64 {
    let n = (secs * sr as f64) as usize;
    let mut e = 0.0;
    let mut f = lo;
    while f < hi {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let w = 2.0 * std::f64::consts::PI * f / sr as f64;
        for (i, x) in buf[..n].iter().enumerate() {
            re += *x as f64 * (w * i as f64).cos();
            im += *x as f64 * (w * i as f64).sin();
        }
        e += re * re + im * im;
        f += 25.0;
    }
    e
}

fn peak(buf: &[f32], a: f64, b: f64, sr: u32) -> f32 {
    buf[(a * sr as f64) as usize..(b * sr as f64) as usize].iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn every_sound_is_audible_ends_and_does_not_clip() {
    for (i, kind) in SoundKind::ALL.iter().enumerate() {
        let buf = render(&single_hit(i as i32 + 1), SR);
        let pk = peak(&buf, 0.0, 0.5, SR);
        assert!(pk > 0.05 && pk < 1.0, "{kind:?} Spitze {pk}");
        assert!(peak(&buf, 1.9, 2.0, SR) < 1e-3, "{kind:?} klingt am Ende noch");
    }
}

#[test]
fn kick_is_low_and_hat_is_high() {
    for sr in [44100, 96000] {
        let kick = render(&single_hit(1), sr);
        let low = band_energy(&kick, sr, 0.4, 20.0, 150.0);
        let high = band_energy(&kick, sr, 0.4, 150.0, 8000.0);
        assert!(low > 3.0 * high, "Kick sr {sr}: tief {low} hoch {high}");
        let hat = render(&single_hit(3), sr);
        let low = band_energy(&hat, sr, 0.3, 100.0, 5000.0);
        let high = band_energy(&hat, sr, 0.3, 5000.0, 20000.0);
        assert!(high > 3.0 * low, "Hat sr {sr}: tief {low} hoch {high}");
    }
}

#[test]
fn open_hat_rings_longer_than_closed() {
    let closed = render(&single_hit(3), SR);
    let open = render(&single_hit(4), SR);
    assert!(peak(&open, 0.3, 0.5, SR) > 4.0 * peak(&closed, 0.3, 0.5, SR));
}

#[test]
fn render_is_deterministic_and_level_is_similar_across_rates() {
    let p = single_hit(2); // Snare (Rauschen)
    assert_eq!(render(&p, SR), render(&p, SR));
    let rms = |b: &[f32], sr: u32| {
        let n = (0.2 * sr as f64) as usize;
        (b[..n].iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / n as f64).sqrt()
    };
    let (a, b) = (rms(&render(&p, 44100), 44100), rms(&render(&p, 96000), 96000));
    assert!((a / b - 1.0).abs() < 0.25, "{a} vs {b}");
}

#[test]
fn tune_and_decay_parameters_act() {
    let p = single_hit(1);
    let ks = match &*p.binding(p.kit).unwrap().expr {
        Expr::Source { id, .. } => *id,
        _ => panic!(),
    };
    let base = render(&p, SR);
    let tuned = render(
        &apply(&p, &Command::SetSoundParam { source: ks, at: 0, param: SoundParam::Tune, value: 12.0 }).unwrap(),
        SR,
    );
    let crossings = |b: &[f32]| (SR as usize / 10..SR as usize / 5).filter(|&i| b[i - 1] < 0.0 && b[i] >= 0.0).count();
    assert!(crossings(&tuned) as f64 > 1.7 * crossings(&base) as f64, "{} vs {}", crossings(&tuned), crossings(&base));
    let long = render(
        &apply(&p, &Command::SetSoundParam { source: ks, at: 0, param: SoundParam::Decay, value: 3.0 }).unwrap(),
        SR,
    );
    assert!(peak(&long, 0.5, 0.7, SR) > 3.0 * peak(&base, 0.5, 0.7, SR));
}
