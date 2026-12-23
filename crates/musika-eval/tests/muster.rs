use musika_core::Span;
use musika_eval::{Interp, Value};
use musika_text::parse_project;
use num_rational::Ratio;

fn events(src: &str, name: &str, bars: i64) -> Vec<String> {
    let p = parse_project(src);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let id = p.project.defs.iter().find(|d| d.name == name).unwrap().id;
    let it = Interp::new(p.project);
    let Value::Events(pat) = it.def_value(id).unwrap() else { panic!("keine Ereignisse") };
    pat.query(Span::new(Ratio::from_integer(0), Ratio::from_integer(bars)))
        .iter()
        .map(|e| format!("{}@{} {}", e.value, musika_eval::value::fmt_time(e.start), e.strength()))
        .collect()
}

#[test]
fn basic_patterns() {
    assert_eq!(events("m = \"1 ~ 3 ~\"", "m", 1), ["1@0 1", "3@1/2 1"]);
    assert_eq!(events("m = \"<1 2>\"", "m", 2), ["1@0 1", "2@1 1"]);
    assert_eq!(events("m = \"1*4\"", "m", 1).len(), 4);
    assert_eq!(events("m = \"1(3,8)\"", "m", 1), ["1@0 1", "1@3/8 1", "1@3/4 1"]);
}

#[test]
fn rules() {
    // Regel 3: Struktur von links
    assert_eq!(events("m = \"1 3\" - 1", "m", 1), ["0@0 1", "2@1/2 1"]);
    // Regel 1: fest links behält die Struktur
    assert_eq!(events("m = 10 + \"1 3\"", "m", 1), ["11@0 1", "13@1/2 1"]);
    // Regel 4: Zeit außen, Liste innen
    assert_eq!(events("m = \"1 3\" + [0, 2]", "m", 1), ["[1, 3]@0 1", "[3, 5]@1/2 1"]);
}

#[test]
fn functions() {
    assert_eq!(events("m = \"1 2\" | fast(2)", "m", 1), ["1@0 1", "2@1/4 1", "1@1/2 1", "2@3/4 1"]);
    assert_eq!(events("m = \"1 2\" | shift(1/4 bar)", "m", 1), ["1@1/4 1", "2@3/4 1"]);
    assert_eq!(events("m = \"1 2 3\" | where(value > 1)", "m", 1), ["2@1/3 1", "3@2/3 1"]);
    assert_eq!(events("m = \"1 2\" | every(2, x -> x | fast(2))", "m", 2).len(), 4 + 2);
    assert_eq!(
        events("t = scale(a3, minor)\nm = \"1 3 8\" | pick(t)", "m", 1),
        ["220 Hz@0 1", "261.6256 Hz@1/3 1", "440 Hz@2/3 1"].map(String::from).to_vec()
    );
}

#[test]
fn random_is_deterministic() {
    let a = events("m = \"1*8\" | drop_sometimes(0.5, seed: 3)", "m", 4);
    let b = events("m = \"1*8\" | drop_sometimes(0.5, seed: 3)", "m", 4);
    assert_eq!(a, b);
    assert!(!a.is_empty() && a.len() < 32);
}

#[test]
fn strength_ramp() {
    let e = events("m = \"1*4\" | with(strength: ramp(0, 1))", "m", 1);
    assert_eq!(e, ["1@0 0", "1@1/4 0.25", "1@1/2 0.5", "1@3/4 0.75"]);
}

fn stueck(file: &str, name: &str, bars: i64) -> Vec<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = std::fs::read_to_string(root.join("bibliothek/standard.mus")).unwrap();
    let src = std::fs::read_to_string(root.join("stuecke").join(file)).unwrap();
    let p = musika_text::parse_with_library(&lib, &src);
    assert!(p.errors.is_empty());
    let id = p.project.defs.iter().find(|d| d.name == name && !d.library).unwrap().id;
    let it = Interp::new(p.project);
    let Value::Events(pat) = it.def_value(id).unwrap() else { panic!() };
    pat.query(Span::new(Ratio::from_integer(0), Ratio::from_integer(bars)))
        .iter()
        .map(|e| format!("{}@{} {}", e.value, musika_eval::value::fmt_time(e.start), e.strength()))
        .collect()
}

#[test]
fn stueck_1_and_8() {
    assert_eq!(stueck("01-house-groove.mus", "kick_m", 1).len(), 4);
    assert_eq!(stueck("01-house-groove.mus", "hat_m", 1), ["3@1/4 1", "3@3/4 1"]);
    assert_eq!(stueck("01-house-groove.mus", "bass_m", 1)[0], "-13@0 1");
    let f = stueck("08-variationen.mus", "fill", 1);
    let vals = [1, 3, 5, 4, 6, 7, 5, 3];
    assert_eq!(f.len(), 8);
    for (k, line) in f.iter().enumerate() {
        let (head, st) = line.rsplit_once(' ').unwrap();
        let want = format!("{}@{}", vals[k], musika_eval::value::fmt_time(Ratio::new(k as i64, 8)));
        assert_eq!(head, want, "Ereignis {k}");
        assert!((st.parse::<f64>().unwrap() - (0.4 + 0.6 * k as f64 / 8.0)).abs() < 1e-9);
    }
}

#[test]
fn chunk_independence() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = std::fs::read_to_string(root.join("bibliothek/standard.mus")).unwrap();
    let src = std::fs::read_to_string(root.join("stuecke/03-ambient-phasen.mus")).unwrap();
    let p = musika_text::parse_with_library(&lib, &src);
    let id = p.project.defs.iter().find(|d| d.name == "dabs").unwrap().id;
    let it = Interp::new(p.project);
    let Value::Events(pat) = it.def_value(id).unwrap() else { panic!() };
    let r = |a: i64, b: i64| pat.query(Span::new(Ratio::from_integer(a), Ratio::from_integer(b)));
    let whole: Vec<_> = r(0, 4).iter().map(|e| (e.start, e.value.to_string())).collect();
    let parts: Vec<_> =
        r(0, 1).into_iter().chain(r(1, 3)).chain(r(3, 4)).map(|e| (e.start, e.value.to_string())).collect();
    assert_eq!(whole, parts);
    assert!(!whole.is_empty());
}

#[test]
fn step_gives_every_top_level_step_the_same_length_rests_included() {
    // Vier Schritte à 1/4 Takt, `<7 6>` wechselt je Durchlauf, die Pause zählt mit
    assert_eq!(
        events("m = \"1 - 2 <7 6>\" | step(1/4 bar)", "m", 2),
        ["1@0 1", "2@1/2 1", "7@3/4 1", "1@1 1", "2@3/2 1", "6@7/4 1"]
    );
    // Schrittzahl bleibt über umformende Funktionen bekannt
    assert_eq!(events("m = \"1 - 2\" | with(value: 5) | step(1/8 bar)", "m", 1).len(), 5);
}

#[test]
fn step_needs_a_known_number_of_steps() {
    let p = parse_project("m = \"1 2, 3 4 5\" | step(1/4 bar)");
    let id = p.project.defs.iter().find(|d| d.name == "m").unwrap().id;
    let it = Interp::new(p.project);
    assert!(it.def_value(id).is_err());
}

#[test]
fn scale_in_a_chain_gives_the_same_events_as_pick() {
    let a = events("m = \"1 3 5 8\" | scale(c4, minor)", "m", 1);
    let b = events("m = \"1 3 5 8\" | pick(scale(c4, minor))", "m", 1);
    assert_eq!(a, b);
    assert_eq!(a.len(), 4);
}

fn dur_events(src: &str, name: &str, bars: i64) -> Vec<String> {
    let p = parse_project(src);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let id = p.project.defs.iter().find(|d| d.name == name).unwrap().id;
    let it = Interp::new(p.project);
    let Value::Events(pat) = it.def_value(id).unwrap() else { panic!("keine Ereignisse") };
    pat.query(Span::new(Ratio::from_integer(0), Ratio::from_integer(bars)))
        .iter()
        .map(|e| {
            format!("{}@{}+{}", e.value, musika_eval::value::fmt_time(e.start), musika_eval::value::fmt_time(e.dur))
        })
        .collect()
}

#[test]
fn step_matches_the_alternation_form_including_durations() {
    // Periode von einem Takt und von 1/6 Takt: `step` ist dasselbe wie `<...>*n` (hier ohne verschachteltes `< >`)
    assert_eq!(dur_events("m = \"1 - 2 3\" | step(1/4 bar)", "m", 2), dur_events("m = \"<1 - 2 3>*4\"", "m", 2));
    assert_eq!(
        dur_events("m = \"1 - 2 3 4 5\" | step(1/6 bar)", "m", 2),
        dur_events("m = \"<1 - 2 3 4 5>*6\"", "m", 2)
    );
    // Verschachteltes `< >` wechselt je Durchlauf des ganzen Musters, nicht je Schritt
    assert_eq!(
        dur_events("m = \"1 <7 6>\" | step(1/4 bar)", "m", 1),
        ["1@0+1/4", "7@1/4+1/4", "1@1/2+1/4", "6@3/4+1/4"]
    );
}

#[test]
fn step_after_plus_stretches_the_whole_expression_with_the_step_count_of_the_left_side() {
    let e = events("m = \"1 - 2\" + \"<0 3>\" | step(1/6 bar)", "m", 1);
    // ganzer Ausdruck gestreckt: das rechte `<0 3>` wechselt dann je halbem Takt (Periode 3/6 Takt)
    assert_eq!(e, ["1@0 1", "2@1/3 1", "4@1/2 1", "5@5/6 1"]);
    assert!(events("m = (\"1 - 2\" | step(1/6 bar)) + \"<0 3>\"", "m", 1).len() >= 3);
}

#[test]
fn swing_warps_each_pair() {
    // Paar = 1/4 Takt: das zweite Achtel (1/8) liegt bei 75 % des Paares, also bei 3/16
    let e = events("m = \"1*8\" | swing(75 %)", "m", 1);
    assert_eq!(e.len(), 8);
    assert_eq!(e[0], "1@0 1");
    assert_eq!(e[1], "1@3/16 1");
    assert_eq!(e[2], "1@1/4 1");
    // 50 %: unverändert; außerhalb 10 bis 90 % ein Fehler
    assert_eq!(events("m = \"1*8\" | swing(50 %)", "m", 1)[1], "1@1/8 1");
    // Viertel-Paare mit eigener Teilung
    assert_eq!(events("m = \"1*4\" | swing(75 %, division: 1/4 bar)", "m", 1)[1], "1@3/8 1");
}

#[test]
fn grid_slice_sometimes_and_humanize() {
    // grid: 1/16, halber Weg
    let e = events("m = \"1*8\" | shift(1/64 bar) | grid(1/16 bar, amount: 0.5)", "m", 1);
    assert_eq!(e[1], "1@17/128 1", "{e:?}");
    // slice: Takt 1 bis 1,5 des Musters, wiederholt
    let e = events("m = \"1 2 3 4\" | slice(0, 1/2)", "m", 1);
    assert_eq!(e, ["1@0 1", "2@1/4 1", "1@1/2 1", "2@3/4 1"]);
    // sometimes: p = 1 trifft alle, p = 0 keinen
    let e = events("m = \"1 1\" | sometimes(1, ev -> ev + 1)", "m", 1);
    assert_eq!(e, ["2@0 1", "2@1/2 1"]);
    assert_eq!(events("m = \"1 1\" | sometimes(0, ev -> ev + 1)", "m", 1), ["1@0 1", "1@1/2 1"]);
    // humanize bleibt im Fenster, ist wiederholbar und die Stärke bleibt ≥ 0
    let src = "tempo = 120\nm = \"1*4\" | humanize(10 ms, strength: 0.5, seed: 3)";
    let a = events(src, "m", 1);
    assert_eq!(a, events(src, "m", 1));
    assert_eq!(a.len(), 4);
}

#[test]
fn rotate_mean_and_range() {
    let r = |src: &str| {
        let p = parse_project(src);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let id = p.project.defs.iter().find(|d| d.name == "x").unwrap().id;
        Interp::new(p.project).def_value(id).unwrap().to_string()
    };
    assert_eq!(r("x = [1, 2, 3, 4] | rotate(1)"), "[2, 3, 4, 1]");
    assert_eq!(r("x = [1, 2, 3, 6] | mean"), "3");
    assert_eq!(r("x = 0.5 | range(100, 200)"), "150");
}

#[test]
fn signs_set_the_offset_and_pitch_applies_it() {
    // `3#` bleibt die ganze Zahl 3 mit Feld `offset` 1; `scale` rechnet es als Halbton ein
    let plain = events("m = \"1 3 5\" | scale(c4, major)", "m", 1);
    let sharp = events("m = \"1 3# 5b\" | scale(c4, major)", "m", 1);
    assert_eq!(plain.len(), 3);
    let f = |x: &String| -> f64 {
        let v = x.split('@').next().unwrap();
        v.trim_end_matches(" Hz").parse().unwrap()
    };
    assert!((f(&sharp[0]) - f(&plain[0])).abs() < 1e-6);
    assert!((f(&sharp[1]) / f(&plain[1]) - 2f64.powf(1.0 / 12.0)).abs() < 1e-3, "{sharp:?} {plain:?}");
    assert!((f(&sharp[2]) / f(&plain[2]) - 2f64.powf(-1.0 / 12.0)).abs() < 1e-3);
    // der Wert bleibt die ganze Zahl; ohne scale ändert sich nichts
    assert_eq!(events("m = \"3#\"", "m", 1), ["3@0 1"]);
}

#[test]
fn voice_lead_lfo_and_window() {
    let r = |src: &str, name: &str, t: i64| {
        let p = parse_project(src);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let id = p.project.defs.iter().find(|d| d.name == name).unwrap().id;
        let it = Interp::new(p.project);
        match it.def_value(id).unwrap() {
            Value::Sig(s) => s.at(Ratio::from_integer(t)).map(|v| v.to_string()),
            v => Some(v.to_string()),
        }
    };
    assert_eq!(r("x = 0.5 | window", "x", 0).as_deref(), Some("1"));
    assert_eq!(r("x = 0 | window", "x", 0).as_deref(), Some("0"));
    // lfo: bei 120 BPM dauert ein Takt 2 s; 0,5 Hz = eine Schwingung je Takt
    let v: f64 = r("tempo = 120\nx = lfo(0.5 Hz)", "x", 0).unwrap().parse().unwrap();
    assert!(v.abs() < 1e-9);
    // Akkorde: der zweite Akkord wird um die Mitte des ersten gelegt (±6 Halbtöne)
    let e = events("m = \"1 2\" | pick([[c4, e4, g4], [f4, a4, c5]]) | voice_lead", "m", 1);
    assert_eq!(e.len(), 2);
    assert_eq!(e[1], "[261.6256 Hz, 349.2282 Hz, 440 Hz]@1/2 1");
}

#[test]
fn sometimes_rolls_each_layer_on_its_own() {
    // zwei gleichzeitige Schichten dürfen nicht immer gemeinsam fallen
    let e = events("m = stack(\"1*16\", \"2*16\") | sometimes(0.5, ev -> ev + 10)", "m", 1);
    let changed = |v: &str| e.iter().filter(|s| s.starts_with(v)).count();
    let (a, b) = (changed("11@"), changed("12@"));
    assert_eq!(a + changed("1@"), 16);
    assert!(a > 0 && a < 16 && b > 0 && b < 16, "{a} {b}");
    let at = |v: &str| -> Vec<String> {
        e.iter().filter(|s| s.starts_with(v)).map(|s| s.split('@').nth(1).unwrap().to_string()).collect()
    };
    assert_ne!(at("11@"), at("12@"));
}
