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
    assert_eq!(ty("a = 300 Hz + 4 okt", "a"), "Frequenz");
    assert_eq!(ty("a = a4 + 7 ht", "a"), "Frequenz");
    assert_eq!(ty("a = -6 dB + -3 dB", "a"), "Pegel");
    assert_eq!(ty("a = 1 T + 1/2 T", "a"), "Musikzeit");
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
    assert_eq!(ty("m = \"1 3\" | sonst(0)", "m"), "Ereignisse (ganze Zahl)");
    // Halten (Regel 2): Signal links von Ereignissen ergibt ein Signal
    assert_eq!(ty("s = zufall(saat: 1)\nm = s + \"1 3\"", "m"), "Signal (Zahl ohne Einheit)");
    assert_eq!(ty("m = \"1 3\" | mit(wert: 440 Hz)", "m"), "Ereignisse (Frequenz)");
    assert_eq!(ty("w = zufall(saat: 7) * 9 + 1 | runden\nm = \"1*8\" | mit(wert: w)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = \"1 3 5\" | wo(stärke > 0.5)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(ty("m = stapeln(\"1 2\", \"3\") | abschneiden(wert >= 3)", "m"), "Ereignisse (ganze Zahl)");
    assert_eq!(
        ty("m = \"1 3\" | jede(4, x -> x | schnell(2) | mit(stärke: rampe(0.4, 1)))", "m"),
        "Ereignisse (ganze Zahl)"
    );
    assert_eq!(ty("t = skala(a3, moll)\nm = \"1 3\" | wählen(t)", "m"), "Ereignisse (Frequenz)");
    assert_eq!(ty("f = folge([\"1 2\", \"3 4\"])", "f"), "Ereignisse (ganze Zahl)");
}

#[test]
fn error_1_wrong_unit() {
    let r = report("s = 1 | tiefpass(grenze: 50 ms)");
    assert!(r.contains("`tiefpass` erwartet für `grenze` eine Frequenz, gefunden: Zeit"), "{r}");
    assert!(r.contains("1 / 50 ms") && r.contains("20 Hz"), "{r}");
}

#[test]
fn error_2_pattern_without_tonart() {
    let src = "glas(e) = sinus(e.wert) | mal(abfall(3 s))\nlinks = \"1 3 5\" | spielen(glas)";
    let r = report(src);
    assert!(r.contains("`sinus` erwartet für `frequenz` eine Frequenz, gefunden: ganze Zahl"), "{r}");
    assert!(r.contains("Fehlt `wählen(tonart)`?"), "{r}");
    assert!(r.contains("in `glas`") && r.contains("aufgerufen von:") && r.contains("spielen(glas)"), "{r}");
    // Mit Tonart klingt es
    let ok = format!("tonart = skala(a3, moll)\n{}", src.replace("\"1 3 5\" |", "\"1 3 5\" | wählen(tonart) |"));
    assert_eq!(ty(&ok, "links"), "Signal (Zahl ohne Einheit)");
}

#[test]
fn error_3_missing_field_names_both_ways() {
    let r = report("s(e) = e.wert * e.akzent\nm = \"1 2\" | spielen(s)");
    assert!(r.contains("Feld `akzent` fehlt"), "{r}");
    assert!(r.contains("mit(akzent: 0)") && r.contains("sonst(0)"), "{r}");
}

#[test]
fn error_4_cycle() {
    let r = report("a = b + 1\nb = a * 2");
    assert!(r.contains("Kreis ohne Gedächtnis"), "{r}");
}

#[test]
fn error_6_factor_needs_plain_number() {
    let r = report("a = \"1 2\" | schnell(2 s)");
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
    let r = report("k1(e) = e.wert\nk2(e) = e.wert\nkit = [k1, k2]\nx = wählen(1.5, aus: kit)");
    assert!(r.contains("nicht mischbar") && r.contains("runden"), "{r}");
    // Zahlen und Formen dagegen sind mischbar
    assert_eq!(ty("x = wählen(1.5, aus: [1.0, 2.0])", "x"), "Zahl ohne Einheit");
    assert_eq!(ty("x = wählen(1.5, aus: [sinus, säge])", "x"), "Funktion");
}

#[test]
fn error_12_condition_needs_bool() {
    let r = report("dichte = 0.3\na = wenn(dichte, 1, 2)");
    assert!(r.contains("erwartet für `bedingung` einen Wahrheitswert, gefunden: Zahl ohne Einheit"), "{r}");
    assert!(r.contains("dichte > 0.5"), "{r}");
    assert_eq!(ty("dichte = 0.3\na = wenn(dichte > 0.5, 1, 2)", "a"), "ganze Zahl");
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
    let r = report("a = 1 | tonhöhe_erkennen");
    assert!(r.contains("noch nicht eingebaut"), "{r}");
}

#[test]
fn rename_does_not_change_checking() {
    // Namen sind Beschriftung: dieselbe Prüfung nach Umbenennen
    let src = "m = \"1 3\"\nn = m | schnell(2)";
    let (mut p, c1, _) = typed(src);
    let id = p.project.defs[0].id;
    let mut d = (*p.project.defs[0]).clone();
    d.name = "grundmuster".into();
    p.project.defs[0] = std::sync::Arc::new(d);
    let c2 = musika_core::check(&p.project);
    assert_eq!(c1.def_types[&id], c2.def_types[&id]);
    assert_eq!(c1.def_types.len(), c2.def_types.len());
}
