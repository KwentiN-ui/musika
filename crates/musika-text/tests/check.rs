//! Prüfer: Typen, Dimensionen, Regeln 1 bis 4 und die Fehlerfälle aus `fehler.md`.
use musika_text::{parse_project, render_diagnostic};

fn typed(src: &str) -> (musika_text::Parsed, musika_core::Checked, Vec<musika_core::Diagnostic>) {
    let p = parse_project(src);
    assert!(p.errors.is_empty(), "{src}\n{:?}", p.errors);
    let (c, d) = p.check();
    (p, c, d)
}

fn ty(src: &str, name: &str) -> String {
    let (p, c, d) = typed(src);
    assert!(d.is_empty(), "{src}\n{}", d.iter().map(|x| render_diagnostic(&p.project, x)).collect::<String>());
    let def = p.project.defs.iter().find(|x| x.name == name).unwrap();
    c.def_types[&def.id].to_string()
}

fn report(src: &str) -> String {
    let (p, _c, d) = typed(src);
    assert!(!d.is_empty(), "error expected: {src}");
    render_diagnostic(&p.project, &d[0])
}

#[test]
fn dimensions() {
    assert_eq!(ty("a = 1 / 440 Hz", "a"), "time");
    assert_eq!(ty("a = 1 / 50 ms", "a"), "frequency");
    assert_eq!(ty("a = 300 Hz + 4 oct", "a"), "frequency");
    assert_eq!(ty("a = a4 + 7 ht", "a"), "frequency");
    assert_eq!(ty("a = -6 dB + -3 dB", "a"), "level");
    assert_eq!(ty("a = 1 bar + 1/2 bar", "a"), "musical time");
    assert_eq!(ty("a = 440 Hz * 2", "a"), "frequency");
    assert_eq!(ty("a = 2 s * 440 Hz", "a"), "number without unit");
    assert_eq!(ty("a = 1 + 2", "a"), "integer");
    assert_eq!(ty("a = 1 + 2.5", "a"), "number without unit");
    assert_eq!(ty("a = 3 > 2", "a"), "truth value");
    assert_eq!(ty("a = 7 / 2", "a"), "number without unit");
}

#[test]
fn patterns_and_rules() {
    assert_eq!(ty("m = \"1 3 5\"", "m"), "events (integer)");
    assert_eq!(ty("m = \"1 3.5\"", "m"), "events (number without unit)");
    assert_eq!(ty("m = \"c4 e4 g4\"", "m"), "events (frequency)");
    // Struktur von links, Wert wird abgelesen (Regel 3)
    assert_eq!(ty("m = \"1 3\" - 14", "m"), "events (integer)");
    assert_eq!(ty("m = \"1 3\" + \"0 2\"", "m"), "events (integer)");
    // Zeit außen, Liste innen (Regel 4)
    assert_eq!(ty("m = \"1 3\" + [0, 2, 4]", "m"), "events (list of integers)");
    // Regel 1: ein fester Wert zerstört die Struktur nicht
    assert_eq!(ty("m = 1 + \"1 3\"", "m"), "events (integer)");
    assert_eq!(ty("m = 1 Hz * \"1 2\"", "m"), "events (frequency)");
    assert_eq!(ty("m = \"1 3\" | fallback(0)", "m"), "events (integer)");
    // Halten (Regel 2): Signal links von Ereignissen ergibt ein Signal
    assert_eq!(ty("s = random(seed: 1)\nm = s + \"1 3\"", "m"), "signal (number without unit)");
    assert_eq!(ty("m = \"1 3\" | with(value: 440 Hz)", "m"), "events (frequency)");
    assert_eq!(ty("w = random(seed: 7) * 9 + 1 | round\nm = \"1*8\" | with(value: w)", "m"), "events (integer)");
    assert_eq!(ty("m = \"1 3 5\" | where(strength > 0.5)", "m"), "events (integer)");
    assert_eq!(ty("m = stack(\"1 2\", \"3\") | choke(value >= 3)", "m"), "events (integer)");
    assert_eq!(ty("m = \"1 3\" | every(4, x -> x | fast(2) | with(strength: ramp(0.4, 1)))", "m"), "events (integer)");
    assert_eq!(ty("t = scale(a3, minor)\nm = \"1 3\" | pick(t)", "m"), "events (frequency)");
    assert_eq!(ty("f = sequence([\"1 2\", \"3 4\"])", "f"), "events (integer)");
}

#[test]
fn error_1_wrong_unit() {
    let r = report("s = 1 | lowpass(cutoff: 50 ms)");
    assert!(r.contains("`lowpass` expects a frequency for `cutoff`, found: time"), "{r}");
    assert!(r.contains("1 / 50 ms") && r.contains("20 Hz"), "{r}");
}

#[test]
fn error_2_pattern_without_tonart() {
    let src = "glass(e) = sine(e.value) | times(decay(3 s))\nlinks = \"1 3 5\" | play(glass)";
    let r = report(src);
    assert!(r.contains("`sine` expects a frequency for `freq`, found: integer"), "{r}");
    assert!(r.contains("Missing `pick(key)` or a scale"), "{r}");
    assert!(r.contains("in `glass`") && r.contains("called from:") && r.contains("play(glass)"), "{r}");
    // Mit Tonart klingt es
    let ok = format!("key = scale(a3, minor)\n{}", src.replace("\"1 3 5\" |", "\"1 3 5\" | pick(key) |"));
    assert_eq!(ty(&ok, "links"), "signal (number without unit)");
}

#[test]
fn error_3_missing_field_names_both_ways() {
    let r = report("s(e) = e.value * e.accent\nm = \"1 2\" | play(s)");
    assert!(r.contains("Field `accent` is missing"), "{r}");
    assert!(r.contains("with(accent: 0)") && r.contains("fallback(0)"), "{r}");
}

#[test]
fn error_4_cycle() {
    let r = report("a = b + 1\nb = a * 2");
    assert!(r.contains("Cycle without memory"), "{r}");
}

#[test]
fn error_6_factor_needs_plain_number() {
    let r = report("a = \"1 2\" | fast(2 s)");
    assert!(r.contains("`fast` expects a number without unit for `factor`, found: time"), "{r}");
}

#[test]
fn error_7_frequency_plus_number() {
    let r = report("a = a4 + 3");
    assert!(r.contains("frequency plus number without unit is not defined"), "{r}");
    assert!(r.contains("`3 ht`") && r.contains("`3 Hz`") && r.contains("`* 3`"), "{r}");
}

#[test]
fn error_8_fractional_choice_needs_mixable() {
    let r = report("k1(e) = e.value\nk2(e) = e.value\nkit = [k1, k2]\nx = pick(1.5, of: kit)");
    assert!(r.contains("cannot be mixed") && r.contains("round"), "{r}");
    // Zahlen und Formen dagegen sind mischbar
    assert_eq!(ty("x = pick(1.5, of: [1.0, 2.0])", "x"), "number without unit");
    assert_eq!(ty("x = pick(1.5, of: [sine, saw])", "x"), "function");
}

#[test]
fn error_12_condition_needs_bool() {
    let r = report("density = 0.3\na = if(density, 1, 2)");
    assert!(r.contains("expects a truth value for `condition`, found: number without unit"), "{r}");
    assert!(r.contains("density > 0.5"), "{r}");
    assert_eq!(ty("density = 0.3\na = if(density > 0.5, 1, 2)", "a"), "integer");
}

#[test]
fn faulty_definition_is_silent_and_others_go_on() {
    let (p, c, d) = typed("a = 1 + a4\nb = a + 1\nc = 2 + 2");
    assert_eq!(d.len(), 1, "nur die Ursache wird gemeldet");
    let id = |n: &str| p.project.defs.iter().find(|x| x.name == n).unwrap().id;
    assert!(c.silent.contains(&id("a")) && c.silent.contains(&id("b")));
    assert!(c.def_types.contains_key(&id("c")));
}

#[test]
fn unused_unimplemented_is_reported() {
    let r = report("a = 1 | detect_pitch");
    assert!(r.contains("not built in yet"), "{r}");
}

#[test]
fn rename_does_not_change_checking() {
    // Namen sind Beschriftung: dieselbe Prüfung nach Umbenennen
    let src = "m = \"1 3\"\nn = m | fast(2)";
    let (mut p, c1, _) = typed(src);
    let id = p.project.defs[0].id;
    let mut d = (*p.project.defs[0]).clone();
    d.name = "grundmuster".into();
    p.project.defs[0] = std::sync::Arc::new(d);
    let c2 = musika_core::check(&p.project);
    assert_eq!(c1.def_types[&id], c2.def_types[&id]);
    assert_eq!(c1.def_types.len(), c2.def_types.len());
}

#[test]
fn bundles_are_strict_outside_flows() {
    // Felder, die nicht in beiden Zweigen stehen, sind nicht sicher da
    let r = report("x = if(true, { a: 1 }, { b: 2 })\ny = x.a");
    assert!(r.contains("Field `a` is missing"), "{r}");
    assert_eq!(ty("x = if(true, { a: 1, c: 2 }, { a: 2 })\ny = x.a", "y"), "integer");
}

#[test]
fn flow_checks_its_sections() {
    let r = report("a = { length: 1 bar, m: 1 }\nflow = sequence([m: a])");
    assert!(r.contains("already taken"), "{r}");
    let r = report("a = { length: 1 bar }\nflow = sequence([s: a, s: a])");
    assert!(r.contains("already taken"), "{r}");
    let r = report("a = { x: 1 }\nflow = sequence([a])");
    assert!(r.contains("needs a `length`"), "{r}");
    let r = report("a = { length: 2 s }\nflow = sequence([a])");
    assert!(r.contains("musical time"), "{r}");
    let r = report("a = { length: 1 bar, x: \"1 2\" }\nb = { length: 1 bar, x: 3 }\nflow = sequence([a, b])");
    assert!(r.contains("in one section and"), "{r}");
    let r = report("a = { length: 1 bar, v: sine }\nflow = sequence([a])");
    assert!(r.contains("cannot carry"), "{r}");
    let r = report("a = { length: 1 bar }\nl = [a]\nflow = sequence(l)");
    assert!(r.contains("written out as a list"), "{r}");
    // gute Fälle: Felder dürfen fehlen
    let src = "a = { length: 1 bar, x: 1 }\nb = { length: 1 bar, y: \"1 2\" }\nflow = sequence([s1: a, b])\nq = flow.y\nr = flow.x\nw = flow.s1.start";
    assert_eq!(ty(src, "q"), "events (integer)");
    assert_eq!(ty(src, "r"), "signal (integer)");
}

#[test]
fn pick_from_a_changing_list_is_a_signal() {
    let src = "k = scale(a3, minor)\na = { length: 2 bar, key: k }\nflow = sequence([a])\nx = pick(1, of: flow.key)\nz = flow.key | fallback(scale(d3, minor))";
    assert_eq!(ty(src, "x"), "signal (frequency)");
    assert_eq!(ty(src, "z"), "signal (list of frequencies)");
}

#[test]
fn bundle_functions_check_their_arguments() {
    let p = musika_text::parse_project("a = { x: 1 }\nb = a | only(3)");
    assert!(p.errors[0].message.contains("field name"), "{:?}", p.errors);
    let r = report("a = { x: 1 }\nb = a | only(y)");
    assert!(r.contains("no field `y`"), "{r}");
    let r = report("a = { length: 1 bar }\nb = a | change(length: 2 s)");
    assert!(r.contains("`length` is a musical time"), "{r}");
}

#[test]
fn long_form_helpers_have_types() {
    assert_eq!(ty("m = \"1 2\" | replace(from: 1 bar, replacement: \"3\")", "m"), "events (integer)");
    assert_eq!(ty("m = \"1 2\" | overlay(\"3\")", "m"), "events (integer)");
    assert_eq!(ty("a = arrangement([at(2 bar, \"5\")])", "a"), "events (integer)");
    let src = "s = { length: 4 bar, m: \"1\" } | at_end(1 bar, m: \"7\")\nflow = sequence([s])\nq = flow.m";
    assert_eq!(ty(src, "q"), "events (integer)");
    assert_eq!(ty("x = [1, 2] | each(a -> a * 2)", "x"), "list of integers");
    let r = report("m = \"1\" | replace(from: 2 s, replacement: \"3\")");
    assert!(r.contains("expects a musical time"), "{r}");
    let r = report("m = \"1\" | overlay(3)");
    assert!(r.contains("expects events"), "{r}");
}

#[test]
fn an_instrument_without_a_scale_says_where_to_put_one() {
    let lib =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliothek/standard.mus"))
            .unwrap();
    let p = musika_text::parse_with_library(&lib, "x = \"1 3 5\" | piano\n");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let (_c, d) = p.check();
    let r = d.iter().map(|x| render_diagnostic(&p.project, x)).collect::<String>();
    assert!(r.contains("expects a frequency") && r.contains("`| scale(c4, minor)` before the instrument"), "{r}");
    assert!(r.contains("called from: `\"1 3 5\" | piano`"), "{r}");
    let ok = musika_text::parse_with_library(&lib, "x = \"1 3 5\" | scale(c4, minor) | piano\n");
    assert!(ok.check().1.is_empty());
}

#[test]
fn fallback_covers_a_missing_event_field_and_the_report_carries_a_fix() {
    let base = "tempo = 120\nm = \"1 3\" | scale(c4, minor)\nout = m | play(v)\n";
    let bad = format!("{base}v = e -> sine(e.value) * (1 + e.accent)\n");
    let (_, _, d) = typed(&bad);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].fix.as_deref(), Some("fallback(0)"));
    let good = format!("{base}v = e -> sine(e.value) * (1 + (e.accent | fallback(0)))\n");
    assert!(typed(&good).2.is_empty());
}

#[test]
fn pattern_transformations_type_check() {
    let src = "tempo = 120\nm = \"1 3 5 1\" | swing(60 %) | humanize(8 ms, strength: 0.2, seed: 1) | grid(16)\nl = [1, 2, 3] | rotate(1)\nq = l | mean\nr = 0.5 | range(100 Hz, 200 Hz)\n";
    assert_eq!(ty(src, "r"), "frequency");
    assert_eq!(ty(src, "m"), "events (integer)");
}

#[test]
fn signs_pitch_sometimes_and_slice_type_check() {
    let src = "tempo = 120\nm = \"1 3# 5b\" | scale(c4, major)\ns = \"1 2 3 4\" | slice(0, 1/2) | sometimes(0.3, f -> f | fast(2), seed: 1)\nc = m | with(value: [c4, e4]) | voice_lead\nw = 0.5 | window\n";
    assert!(typed(src).2.is_empty());
    assert_eq!(ty(src, "s"), "events (integer)");
    assert_eq!(ty(src, "w"), "number without unit");
}

#[test]
fn feedback_through_delay_or_integral_is_allowed_but_a_loop_inside_is_not() {
    // Kreis über delay: erlaubt
    let ok = "tempo = 120\na = delay(b, 10 ms)\nb = a * 0.5 + noise\n";
    assert!(typed(ok).2.is_empty(), "{:?}", typed(ok).2);
    // der Kreis b <-> c hat kein Gedächtnis, auch wenn er im Eingang eines delay beginnt
    let bad = "tempo = 120\na = delay(b, 10 ms)\nb = c + 1\nc = b * 2\n";
    let d = typed(bad).2;
    assert!(d.iter().any(|m| m.message.contains("Cycle without memory")), "{d:?}");
    // Stück 7 in klein: v und x über integral, Einheiten gehen auf
    let drum = "tempo = 120\nw = 2 * pi * 100 Hz\nv = integral(-w * w * x, start: w)\nx = integral(v)\n";
    assert!(typed(drum).2.is_empty(), "{:?}", typed(drum).2);
    // falsche start-Einheit wird gemeldet
    let wrong = "tempo = 120\nv = integral(-1 * x, start: 3)\nx = integral(v)\n";
    assert!(!typed(wrong).2.is_empty());
}

#[test]
fn levels_scale_like_intervals_and_gain_amplifies() {
    assert_eq!(ty("a = 0.5 * 24 dB", "a"), "level");
    assert_eq!(ty("a = 24 dB * ramp(0, 1)", "a"), "signal (level)");
    assert_eq!(ty("a = 12 dB / 6 dB", "a"), "number without unit");
    assert!(report("a = 6 dB * 6 dB").contains("not defined"));
    assert_eq!(ty("a = sine(440 Hz) | gain(-6 dB)", "a"), "signal (number without unit)");
    assert_eq!(ty("a = gain(1, -6 dB)", "a"), "number without unit");
    assert_eq!(ty("a = to_db(0.5)", "a"), "level");
    // ein Pegel ist kein Faktor
    let r = report("a = sine(440 Hz) | echo(feedback: -6 dB)");
    assert!(r.contains("gain("), "{r}");
}

#[test]
fn a_level_is_not_sound_where_sound_is_expected() {
    let r = report("tempo = 120\noutput = sine(220 Hz) * -6 dB\n");
    assert!(r.contains("gain("), "{r}");
    assert!(typed("tempo = 120\noutput = sine(220 Hz) | gain(-6 dB)\n").2.is_empty());
}
