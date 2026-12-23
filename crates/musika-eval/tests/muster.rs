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
fn swing_delays_every_second_step() {
    // 60 %: das zweite Achtel eines Paares liegt bei 0,6 des Paares (Paar = 1/4 Takt, also 3/20 statt 1/8)
    let e = events("m = \"1*8\" | swing(60 %)", "m", 1);
    assert_eq!(e.len(), 8);
    assert_eq!(e[1], "1@3/20 1");
    let e = events("m = \"1 1 1 1\" | swing(75 %)", "m", 1);
    assert_eq!(e, ["1@0 1", "1@3/8 1", "1@1/2 1", "1@7/8 1"]);
    // 50 %: unverändert
    assert_eq!(events("m = \"1 1\" | swing(50 %)", "m", 1), ["1@0 1", "1@1/2 1"]);
}

#[test]
fn grid_snaps_and_humanize_stays_near() {
    let src = "tempo = 120\\nm = \"1*4\" | humanize(10 ms, strength: 0.5, seed: 3) | grid(16)";
    let e = events(&src.replace("\\n", "\n"), "m", 1);
    assert_eq!(e.len(), 4);
    // nach dem Einrasten wieder genau auf dem Sechzehntel
    assert!(e.iter().all(|x| ["0", "1/4", "1/2", "3/4"].iter().any(|t| x.contains(&format!("@{t} ")))), "{e:?}");
    // die Stärke fällt höchstens um den Anteil
    assert!(e.iter().all(|x| {
        let s: f64 = x.rsplit(' ').next().unwrap().parse().unwrap();
        (0.5..=1.0).contains(&s)
    }));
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
