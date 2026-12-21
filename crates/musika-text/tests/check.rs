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
    assert!(!d.is_empty(), "Fehler erwartet: {src}");
    render_diagnostic(&p.project, &d[0])
}

#[test]
fn dimensions() {
    assert_eq!(ty("a = 1 / 440 Hz", "a"), "Zeit");
    assert_eq!(ty("a = 1 / 50 ms", "a"), "Frequenz");
    assert_eq!(ty("a = 300 Hz + 4 oct", "a"), "Frequenz");
    assert_eq!(ty("a = a4 + 7 ht", "a"), "Frequenz");
    assert_eq!(ty("a = -6 dB + -3 dB", "a"), "Pegel");
    assert_eq!(ty("a = 1 bar + 1/2 bar", "a"), "Musikzeit");
    assert_eq!(ty("a = 440 Hz * 2", "a"), "Frequenz");
    assert_eq!(ty("a = 2 s * 440 Hz", "a"), "Zahl ohne Einheit");
    assert_eq!(ty("a = 1 + 2", "a"), "ganze Zahl");
    assert_eq!(ty("a = 1 + 2.5", "a"), "Zahl ohne Einheit");
    assert_eq!(ty("a = 3 > 2", "a"), "Wahrheitswert");
    assert_eq!(ty("a = 7 / 2", "a"), "Zahl ohne Einheit");
}

#[test]
fn patterns_and_rules() {
    assert_eq!(ty("m = \"1 3 5\"", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = \"1 3.5\"", "m"), "Ereignisse (Zahl ohne Einheit)");
    assert_eq!(ty("m = \"c4 e4 g4\"", "m"), "Ereignisse (Frequenz)");
    // Struktur von links, Wert wird abgelesen (Regel 3)
    assert_eq!(ty("m = \"1 3\" - 14", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = \"1 3\" + \"0 2\"", "m"), "Ereignisse (ganze Zahl)");
    // Zeit außen, Liste innen (Regel 4)
    assert_eq!(ty("m = \"1 3\" + [0, 2, 4]", "m"), "Ereignisse (Liste von ganzen Zahlen)");
    // Regel 1: ein fester Wert zerstört die Struktur nicht
    assert_eq!(ty("m = 1 + \"1 3\"", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = 1 Hz * \"1 2\"", "m"), "Ereignisse (Frequenz)");
    assert_eq!(ty("m = \"1 3\" | fallback(0)", "m"), "Ereignisse (ganze Zahl)");
    // Halten (Regel 2): Signal links von Ereignissen ergibt ein Signal
    assert_eq!(ty("s = random(seed: 1)\nm = s + \"1 3\"", "m"), "Signal (Zahl ohne Einheit)");
    assert_eq!(ty("m = \"1 3\" | with(value: 440 Hz)", "m"), "Ereignisse (Frequenz)");
    assert_eq!(ty("w = random(seed: 7) * 9 + 1 | round\nm = \"1*8\" | with(value: w)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = \"1 3 5\" | where(strength > 0.5)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = stack(\"1 2\", \"3\") | choke(value >= 3)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(
        ty("m = \"1 3\" | every(4, x -> x | fast(2) | with(strength: ramp(0.4, 1)))", "m"),
        "Ereignisse (ganze Zahl)"
    );
    assert_eq!(ty("t = scale(a3, minor)\nm = \"1 3\" | pick(t)", "m"), "Ereignisse (Frequenz)");
    assert_eq!(ty("f = sequence([\"1 2\", \"3 4\"])", "f"), "Ereignisse (ganze Zahl)");
}

#[test]
fn error_1_wrong_unit() {
    let r = report("s = 1 | lowpass(cutoff: 50 ms)");
    assert!(r.contains("`tiefpass` erwartet für `grenze` eine Frequenz, gefunden: Zeit"), "{r}");
    assert!(r.contains("1 / 50 ms") && r.contains("20 Hz"), "{r}");
}

#[test]
fn error_2_pattern_without_tonart() {
    let src = "glass(e) = sine(e.value) | times(decay(3 s))\nlinks = \"1 3 5\" | play(glass)";
    let r = report(src);
    assert!(r.contains("`sinus` erwartet für `frequenz` eine Frequenz, gefunden: ganze Zahl"), "{r}");
    assert!(r.contains("Fehlt `pick(tonart)`?"), "{r}");
    assert!(r.contains("in `glas`") && r.contains("aufgerufen from:") && r.contains("play(glas)"), "{r}");
    // Mit Tonart klingt es
    let ok = format!("key = scale(a3, minor)\n{}", src.replace("\"1 3 5\" |", "\"1 3 5\" | pick(key) |"));
    assert_eq!(ty(&ok, "links"), "Signal (Zahl ohne Einheit)");
}

#[test]
fn error_3_missing_field_names_both_ways() {
    let r = report("s(e) = e.value * e.accent\nm = \"1 2\" | play(s)");
    assert!(r.contains("Feld `akzent` fehlt"), "{r}");
    assert!(r.contains("with(accent: 0)") && r.contains("fallback(0)"), "{r}");
}

#[test]
fn error_4_cycle() {
    let r = report("a = b + 1\nb = a * 2");
    assert!(r.contains("Kreis ohne Gedächtnis"), "{r}");
}

#[test]
fn error_6_factor_needs_plain_number() {
    let r = report("a = \"1 2\" | fast(2 s)");
    assert!(r.contains("`schnell` erwartet für `faktor` eine Zahl ohne Einheit, gefunden: Zeit"), "{r}");
}

#[test]
fn error_7_frequency_plus_number() {
    let r = report("a = a4 + 3");
    assert!(r.contains("Frequenz plus Zahl ohne Einheit ist nicht definiert"), "{r}");
    assert!(r.contains("`3 ht`") && r.contains("`3 Hz`") && r.contains("`* 3`"), "{r}");
}

#[test]
fn error_8_fractional_choice_needs_mixable() {
    let r = report("k1(e) = e.value\nk2(e) = e.value\nkit = [k1, k2]\nx = pick(1.5, of: kit)");
    assert!(r.contains("nicht mischbar") && r.contains("runden"), "{r}");
    // Zahlen und Formen dagegen sind mischbar
    assert_eq!(ty("x = pick(1.5, of: [1.0, 2.0])", "x"), "Zahl ohne Einheit");
    assert_eq!(ty("x = pick(1.5, of: [sine, saw])", "x"), "Funktion");
}

#[test]
fn error_12_condition_needs_bool() {
    let r = report("density = 0.3\na = if(density, 1, 2)");
    assert!(r.contains("erwartet für `bedingung` einen Wahrheitswert, gefunden: Zahl ohne Einheit"), "{r}");
    assert!(r.contains("dichte > 0.5"), "{r}");
    assert_eq!(ty("density = 0.3\na = if(density > 0.5, 1, 2)", "a"), "ganze Zahl");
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
    assert!(r.contains("noch nicht eingebaut"), "{r}");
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
