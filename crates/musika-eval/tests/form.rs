//! Lange Form: Bündel, Abschnitte hintereinander (`sequence`), Felder über die Songzeit.
use musika_core::Span;
use musika_eval::{Interp, Value};
use musika_text::{parse_project, parse_with_library};
use num_rational::Ratio;

fn value(src: &str, name: &str) -> Value {
    let lib =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliothek/standard.mus"))
            .unwrap();
    let p = parse_with_library(&lib, src);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let id = p.project.defs.iter().find(|d| d.name == name && !d.library).unwrap().id;
    Interp::new(p.project).def_value(id).unwrap()
}

fn events(src: &str, name: &str, from: i64, to: i64) -> Vec<String> {
    let Value::Events(p) = value(src, name) else { panic!("expected events") };
    p.query(Span::new(Ratio::from_integer(from), Ratio::from_integer(to)))
        .iter()
        .map(|e| format!("{}@{}", e.value, musika_eval::value::fmt_time(e.start)))
        .collect()
}

fn at(src: &str, name: &str, t: Ratio<i64>) -> Option<String> {
    let Value::Sig(s) = value(src, name) else { panic!("expected signal") };
    s.at(t).map(|v| v.to_string())
}

const SONG: &str = "
a = { length: 2 bar, m: \"1 2\", level: 10 }
b = { length: 2 bar, m: \"3 4\", extra: 5 }
flow = sequence([s1: a, s2: b])
";

#[test]
fn bundle_functions() {
    let p =
        parse_project("a = { x: 1, y: 2, z: 3 }\nb = a | change(y: 20, w: 4)\nc = b | only(y, w)\nd = b | without(y)");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let show = |n: &str| {
        let id = p.project.defs.iter().find(|d| d.name == n).unwrap().id;
        let Value::Bundle(b) = Interp::new(p.project.clone()).def_value(id).unwrap() else { panic!() };
        b.iter().map(|(_, v)| v.to_string()).collect::<Vec<_>>().join(",")
    };
    assert_eq!(show("b"), "1,20,3,4");
    assert_eq!(show("c"), "20,4");
    assert_eq!(show("d"), "1,3,4");
}

#[test]
fn flow_puts_pattern_fields_on_the_song_time() {
    let src = format!("{SONG}m = flow.m");
    assert_eq!(events(&src, "m", 0, 4), ["1@0", "2@1/2", "1@1", "2@3/2", "3@2", "4@5/2", "3@3", "4@7/2"]);
    // Sektionen: Beginn, Ende, Länge
    let Value::Takt(t) = value(&format!("{SONG}x = flow.s2.start"), "x") else { panic!() };
    assert_eq!(t, Ratio::from_integer(2));
    let Value::Takt(t) = value(&format!("{SONG}x = flow.length"), "x") else { panic!() };
    assert_eq!(t, Ratio::from_integer(4));
}

#[test]
fn flow_fixed_fields_are_signals_and_missing_is_undefined() {
    let src = format!("{SONG}lv = flow.level\nex = flow.extra | fallback(0)\nraw = flow.extra");
    assert_eq!(at(&src, "lv", Ratio::new(1, 2)).as_deref(), Some("10"));
    assert_eq!(at(&src, "lv", Ratio::from_integer(3)), None, "section b has no level");
    assert_eq!(at(&src, "ex", Ratio::from_integer(1)).as_deref(), Some("0"));
    assert_eq!(at(&src, "ex", Ratio::from_integer(3)).as_deref(), Some("5"));
}

#[test]
fn ramp_runs_over_the_length_of_its_section() {
    let src = "a = { length: 8 bar, speed: ramp(0, 1) }\nb = { length: 4 bar, speed: 1 }\nflow = sequence([a, b])\nsp = flow.speed";
    assert_eq!(at(src, "sp", Ratio::from_integer(0)).as_deref(), Some("0"));
    assert_eq!(at(src, "sp", Ratio::from_integer(4)).as_deref(), Some("0.5"));
    assert_eq!(at(src, "sp", Ratio::from_integer(8)).as_deref(), Some("1"));
}

#[test]
fn progress_is_the_named_input_behind_ramp() {
    let src = "a = { length: 8 bar, speed: 1 + progress * 2 }\nb = { length: 4 bar, speed: 1 }\nflow = sequence([a, b])\nsp = flow.speed";
    assert_eq!(at(src, "sp", Ratio::from_integer(0)).as_deref(), Some("1"));
    assert_eq!(at(src, "sp", Ratio::from_integer(4)).as_deref(), Some("2"));
    assert_eq!(at(src, "sp", Ratio::from_integer(2)).as_deref(), Some("1.5"));
    // der zweite Abschnitt beginnt bei 8 Takten mit seinem eigenen Wert
    assert_eq!(at(src, "sp", Ratio::from_integer(8)).as_deref(), Some("1"));
}

#[test]
fn instance_counts_per_source_definition() {
    // `a` kommt zweimal vor (1, 2), `b` einmal (1); `length` ist die Länge des Abschnitts
    let src = "a = { length: 4 bar, n: instance, len: length }\nb = { length: 4 bar, n: instance, len: length }\nflow = sequence([a, a, b])\nn = flow.n\nl = flow.len";
    for (t, want) in [(0, "1"), (4, "2"), (8, "1")] {
        assert_eq!(at(src, "n", Ratio::from_integer(t)).as_deref(), Some(want), "bar {t}");
    }
    assert_eq!(at(src, "l", Ratio::from_integer(1)).as_deref(), Some("4 bar"));
    // ohne Abschnitt: Taktnummer ab 1, Länge ein Takt
    assert_eq!(at("x = instance", "x", Ratio::from_integer(3)).as_deref(), Some("4"));
    assert_eq!(value("c = [1, 2, 3] | count", "c").to_string(), "3");
}

#[test]
fn song_with_sections_changes_key_and_chords() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../stuecke/04-song-abschnitte.mus");
    let src = std::fs::read_to_string(root).unwrap();
    // die dritte Strophe (Takt 16) hat den Hook-Akkordgang 4 5 6 6
    let ch = events(&format!("{src}\nx = flow.chords"), "x", 16, 20);
    assert_eq!(ch.first().map(String::as_str), Some("4@16"), "{ch:?}");
    // vor dem Schluss gilt die Vorgabe d3 moll, im Schluss e3 moll
    let k = |bar: i64| {
        let Value::Sig(s) = value(&src, "key") else { panic!() };
        s.at(Ratio::from_integer(bar)).map(|v| v.to_string())
    };
    let (before, after) = (k(3).unwrap(), k(41).unwrap());
    assert_ne!(before, after, "key changes in the ending: {before} / {after}");
}

#[test]
fn pick_follows_a_list_that_changes_with_the_song() {
    let src = "a = { length: 2 bar, k: [10, 20] }\nb = { length: 2 bar, k: [30, 40] }\nflow = sequence([a, b])\nx = pick(2, of: flow.k)";
    assert_eq!(at(src, "x", Ratio::new(1, 2)).as_deref(), Some("20"));
    assert_eq!(at(src, "x", Ratio::new(5, 2)).as_deref(), Some("40"));
}

#[test]
fn replace_overlay_and_arrangement() {
    let src = "m = \"1 2\"\nr = m | replace(from: 1 bar, to: 2 bar, replacement: \"9\")\no = m | overlay(\"7\")\nar = arrangement([at(2 bar, \"5\")])";
    assert_eq!(events(src, "r", 0, 3), ["1@0", "2@1/2", "9@1", "1@2", "2@5/2"]);
    assert_eq!(events(src, "o", 0, 1), ["1@0", "7@0", "2@1/2"]);
    assert_eq!(events(src, "ar", 0, 6), ["5@2"]);
}

#[test]
fn at_end_and_at_start_add_to_a_section() {
    let src = "s = { length: 4 bar, m: \"1\" } | at_end(1 bar, m: \"7\") | at_start(1 bar, m: \"8\", level: 3)\nflow = sequence([s])\nm = flow.m\nlv = flow.level";
    assert_eq!(events(src, "m", 0, 4), ["1@0", "8@0", "1@1", "1@2", "1@3", "7@3"]);
    assert_eq!(at(src, "lv", Ratio::new(1, 2)).as_deref(), Some("3"));
    assert_eq!(at(src, "lv", Ratio::from_integer(2)), None);
}

#[test]
fn each_maps_a_list() {
    let Value::List(l) = value("x = [1, 2] | each(a -> a * 2)", "x") else { panic!() };
    assert_eq!(l.items.iter().map(|v| v.to_string()).collect::<Vec<_>>(), ["2", "4"]);
}

#[test]
fn curve_between_and_notes() {
    let src = "c = curve([at(0 bar, 0), at(4 bar, 1), at(8 bar, 0)])\nb = \"1*4\" | between(1 bar, 2 bar)\nn = notes({ start: 0 bar, duration: 1/4 bar, value: 5 }, { start: 3 bar, duration: 1/2 bar, value: 6 })";
    assert_eq!(at(src, "c", Ratio::from_integer(2)).as_deref(), Some("0.5"));
    assert_eq!(at(src, "c", Ratio::from_integer(6)).as_deref(), Some("0.5"));
    assert_eq!(at(src, "c", Ratio::from_integer(20)).as_deref(), Some("0"));
    assert_eq!(events(src, "b", 0, 4), ["1@1", "1@5/4", "1@3/2", "1@7/4"]);
    assert_eq!(events(src, "n", 0, 8), ["5@0", "6@3"], "notes play once, no loop");
}

#[test]
fn euclid_step_and_crossfade() {
    let src = "k = curve([at(0 bar, 0), at(2 bar, 8)])\ne = euclid(k: k | round, n: 8)\ns = \"1 2 3\" | step(1/8 bar)\nx = crossfade(\"1*8\", \"2*8\", amount: 0, seed: 1)\ny = crossfade(\"1*8\", \"2*8\", amount: 1, seed: 1)";
    assert!(events(src, "e", 0, 1).is_empty(), "k=0 at bar 0 has no hits");
    assert_eq!(events(src, "e", 1, 2).len(), 4, "k=4 at bar 1");
    assert_eq!(events(src, "s", 0, 1), ["1@0", "2@1/8", "3@1/4", "1@3/8", "2@1/2", "3@5/8", "1@3/4", "2@7/8"]);
    assert!(events(src, "x", 0, 1).iter().all(|e| e.starts_with('1')));
    assert!(events(src, "y", 0, 1).iter().all(|e| e.starts_with('2')));
}

#[test]
fn more_scales() {
    let src = "d = scale(d3, dorian)";
    let Value::List(l) = value(src, "d") else { panic!() };
    let hz: Vec<i64> = l.items.iter().map(|v| v.as_f64().unwrap().round() as i64).collect();
    assert_eq!(hz, [147, 165, 175, 196, 220, 247, 262]);
}

#[test]
fn curve_keeps_its_unit() {
    let src = "c = curve([at(0 bar, 100 Hz), at(2 bar, 200 Hz)])";
    assert_eq!(at(src, "c", Ratio::from_integer(1)).as_deref(), Some("150 Hz"));
}

#[test]
fn shapes_and_plain_notes_are_checked() {
    let lib =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliothek/standard.mus"))
            .unwrap();
    for (src, what) in [
        ("x = [1, 2] | each(square(0.3))", "shape"),
        ("n = notes({ start: 100 Hz, duration: 1 bar, value: 5 })", "a frequency as a time"),
    ] {
        let p = parse_with_library(&lib, src);
        let bad = !p.errors.is_empty() || {
            let c = musika_core::check::check(&p.project);
            c.diagnostics.iter().any(|d| d.class == musika_core::check::Class::Fehler)
        };
        assert!(bad, "{what} should be rejected");
    }
}

#[test]
fn drop_sometimes_and_echo_accept_signals() {
    let src = "p = curve([at(0 bar, 0), at(2 bar, 1)])\nd = \"1*8\" | drop_sometimes(p)";
    assert!(events(src, "d", 0, 1).len() >= 6, "p is about 0 in bar 0");
}

#[test]
fn each_before_sequence_keeps_section_names() {
    let src = "
a = { length: 2 bar, level: 1 }
b = { length: 2 bar, level: 2 }
boost(x) = x | change(level: 9)
flow = [a, s2: b] | each(boost) | sequence
x = flow.s2.start
y = flow.a.length
z = flow.level
";
    assert_eq!(at(src, "z", Ratio::from_integer(3)).as_deref(), Some("9"));
    let Value::Takt(t) = value(src, "x") else { panic!() };
    assert_eq!(t, Ratio::from_integer(2));
    let Value::Takt(t) = value(src, "y") else { panic!() };
    assert_eq!(t, Ratio::from_integer(2));
}
