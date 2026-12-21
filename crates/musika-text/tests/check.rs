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
    assert!(r.contains("Missing `pick(key)`?"), "{r}");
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
