use musika_core::{Def, Expr, Lit, Unit};
use musika_text::{parse_project, print_project};
use std::sync::Arc;

fn ok(src: &str) -> musika_text::Parsed {
    let p = parse_project(src);
    assert!(p.errors.is_empty(), "{src}\n{:?}", p.errors);
    p
}

fn roundtrip(src: &str) -> String {
    let p1 = ok(src);
    let text = print_project(&p1.project);
    let p2 = ok(&text);
    assert_eq!(text, print_project(&p2.project), "Printer not stable for\n{src}");
    text
}

fn err(src: &str) -> musika_text::ParseError {
    let p = parse_project(src);
    assert!(!p.errors.is_empty(), "error expected: {src}");
    p.errors[0].clone()
}

#[test]
fn literals_and_units() {
    let p = ok("a = 50 ms\nb = 3/16 bar\nc = 1.5 bar\nd = 30 %\ne = -6 dB\nf = 2 oct\ng = a4\nh = true");
    let lit = |i: usize| match &p.project.defs[i].body.expr {
        Expr::Lit(l) => l.clone(),
        e => panic!("{e:?}"),
    };
    assert_eq!(lit(0), Lit::Num(50.0, Unit::Ms));
    assert_eq!(lit(1), Lit::Takt(musika_core::t(3, 16)));
    assert_eq!(lit(2), Lit::Takt(musika_core::t(3, 2)));
    assert_eq!(lit(3), Lit::Num(30.0, Unit::Percent));
    assert_eq!(lit(4), Lit::Num(-6.0, Unit::Db));
    assert_eq!(lit(5), Lit::Num(2.0, Unit::Okt));
    assert_eq!(lit(6), Lit::Note(57), "a4 = 4 * 12 + 9");
    assert_eq!(lit(7), Lit::Bool(true));
}

#[test]
fn note_names() {
    let p = ok("a = [c4, cs4, db4, eb4, fs3, ab3, bb3, b3]");
    let Expr::List(items) = &p.project.defs[0].body.expr else { panic!() };
    let v: Vec<i32> = items
        .iter()
        .map(|i| match &i.value.expr {
            Expr::Lit(Lit::Note(n)) => *n,
            e => panic!("{e:?}"),
        })
        .collect();
    assert_eq!(v, [48, 49, 49, 51, 42, 44, 46, 47]);
    roundtrip("a = [c4, cs4, db4, eb4, fs3, ab3, bb3, b3]");
}

#[test]
fn precedence_and_chain() {
    // Kette bindet am schwächsten
    let t =
        roundtrip("x = 1 + 2 * 3\ny = x | fast(2) | slow(4)\nz = (1 + 2) * 3\nw = 1 - (2 - 3)\nv = (x | fast(2)) + 1");
    assert!(t.contains("x = 1 + 2 * 3"), "{t}");
    assert!(t.contains("y = x | fast(2) | slow(4)"), "{t}");
    assert!(t.contains("z = (1 + 2) * 3"), "{t}");
    assert!(t.contains("w = 1 - (2 - 3)"), "{t}");
    assert!(t.contains("v = (x | fast(2)) + 1"), "{t}");
}

#[test]
fn operators_as_chain_forms() {
    let t = roundtrip("a = 3\nb = a | plus(2) | times(4)");
    assert!(t.contains("b = (a + 2) * 4"), "{t}");
}

#[test]
fn blocks_lambdas_and_defaults() {
    let src = "f(x, time: 50 ms) =\n    a = x * 2\n    g(y) = y + a\n    g(a) + time\n\nh = m -> m | fast(2)\nk = (m, n) -> m + n\nj = f(1)";
    let t = roundtrip(src);
    assert!(t.contains("f(x, time: 50 ms) ="), "{t}");
    assert!(t.contains("    g(y) = y + a"), "{t}");
    assert!(t.contains("h(m) = m | fast(2)"), "{t}");
}

#[test]
fn continuation_lines_and_brackets() {
    let src = "a = \"1 2\"\n  | fast(2)\n  | slow(3)\nb = {\n    x: 1,\n    y: 2,\n}\nc = [1,\n     2]";
    let p = ok(src);
    assert_eq!(p.project.defs.len(), 3);
}

#[test]
fn pattern_forms_roundtrip() {
    let t = roundtrip(
        "m = \"1 3 [5 5] <4 6> ~ 1@3 1*2 1/2 1(3,8) 1? 2?0.3 [1, 2 3] 1*1.5\"\nn = \"1 2 | 3 4 | 5\"\no = \"1, 2 3\"",
    );
    assert!(t.contains("1@3"), "{t}");
    assert!(t.contains("1(3,8)"), "{t}");
    assert!(t.contains("2?0.3"), "{t}");
    assert!(t.contains("1*1.5"), "{t}");
}

#[test]
fn pattern_leaves_resolve_names() {
    let p = ok("x = 5\nm = \"1 x ~\"");
    let Expr::Pattern(_) = &p.project.defs[1].body.expr else { panic!() };
    let e = err("m = \"1 y\"");
    assert!(e.message.contains("Unknown name `y`"), "{e}");
    // Spalte zeigt auf das Blatt innerhalb des Textes
    assert_eq!((e.line, e.col), (1, 8));
}

#[test]
fn unknown_function_suggests_similar() {
    // Fehlerfall 9
    let e = err("a = 1 | lowpas(800 Hz)");
    assert!(e.message.contains("lowpas"), "{e}");
    assert!(e.hint.as_deref().unwrap_or("").contains("lowpass"), "{e}");
}

#[test]
fn unknown_input_lists_available() {
    // Fehlerfall 10
    let e = err("a = 1 | lowpass(freq: 800 Hz)");
    assert!(e.message.contains("no input `freq`"), "{e}");
    let h = e.hint.unwrap();
    assert!(h.contains("cutoff") && h.contains("q"), "{h}");
}

#[test]
fn positional_fill_and_named() {
    let t =
        roundtrip("a = 1 | lowpass(800 Hz, q: 0.7)\nb = oscillator(440 Hz, sine)\nc = adsr(1, 2 ms, 3 ms, 0.5, 4 ms)");
    assert!(t.contains("a = 1 | lowpass(800 Hz, q: 0.7)"), "{t}");
    assert!(t.contains("b = oscillator(440 Hz, sine)"), "{t}");
    assert!(err("a = 1 | lowpass(800 Hz, 1, 2)").message.contains("inputs"));
}

#[test]
fn duplicate_names_are_allowed_but_ambiguous() {
    let src = "riff = 1\nriff = 2\nx = riff~2 + riff~1";
    let t = roundtrip(src);
    assert!(t.contains("x = riff~2 + riff~1"), "{t}");
    let e = err("riff = 1\nriff = 2\nx = riff");
    assert!(e.message.contains("ambiguous"), "{e}");
}

#[test]
fn own_definition_shadows_library() {
    let lib = "kit = [1, 2]";
    let p = musika_text::parse_with_library(lib, "kit = [3]\nx = kit");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let x = &p.project.defs[2];
    let Expr::Def(id) = &x.body.expr else { panic!("{:?}", x.body.expr) };
    assert!(!p.project.def(*id).unwrap().library);
}

#[test]
fn rename_never_breaks_a_chain() {
    // Regel 8: Verweise sind IDs; umbenannt wird nur die Beschriftung.
    let p = ok("kick_m = \"1 1\"\nkick = kick_m | fast(2)\nausgang = [kick, kick]");
    let mut project = p.project.clone();
    let renamed = Arc::new(Def { name: "grundschlag".into(), ..(*project.defs[0]).clone() });
    project.defs[0] = renamed;
    let text = print_project(&project);
    assert!(text.contains("kick = grundschlag | fast(2)"), "{text}");
    let again = ok(&text);
    assert_eq!(again.project.defs[0].name, "grundschlag");
    // Die Verweise zeigen weiter auf dieselbe Definition
    let target = |pr: &musika_core::Project| match &pr.defs[1].body.expr {
        Expr::Call { args, .. } => match &args[0].value.expr {
            Expr::Def(id) => *id,
            e => panic!("{e:?}"),
        },
        e => panic!("{e:?}"),
    };
    assert_eq!(target(&project), project.defs[0].id);
}

#[test]
fn renaming_a_field_changes_only_the_label() {
    let p = ok("a = { chords: 1 }\nb = a.chords");
    let mut project = p.project.clone();
    project.fields[0].name = "harmonie".into();
    let text = print_project(&project);
    assert!(text.contains("a = { harmonie: 1 }") && text.contains("b = a.harmonie"), "{text}");
}

#[test]
fn event_fields_are_visible_in_event_arguments() {
    let p = ok("m = \"1 2\" | where(strength > 0.5)\nn = \"1 2\" | choke(value >= 3)");
    let Expr::Call { args, .. } = &p.project.defs[0].body.expr else { panic!() };
    let Expr::Call { args: cmp, .. } = &args[1].value.expr else { panic!() };
    assert!(matches!(cmp[0].value.expr, Expr::EventField(_)));
    // außerhalb eines Ereignisausdrucks ist `strength` kein Feld
    let e = err("m = strength > 0.5");
    assert!(e.message.contains("Unknown name"), "{e}");
}

#[test]
fn zero_required_functions_are_called_when_bare() {
    let p = ok("a = noise\nb = sine\nc = pi");
    assert!(matches!(&p.project.defs[0].body.expr, Expr::Call { args, .. } if args.is_empty()));
    assert!(matches!(&p.project.defs[1].body.expr, Expr::Builtin(_)), "sine needs a frequency value");
    assert!(matches!(&p.project.defs[2].body.expr, Expr::Call { .. }));
    roundtrip("a = noise\nb = sine\nc = pi");
}

#[test]
fn bundles_lists_fields_labels() {
    let t = roundtrip("s = { length: 8 bar, chords: \"1 6\" }\nr = s | change(length: 4 bar)\nflow = sequence([s1: s, r])\nx = flow.s1.start\ny = s | only(length, chords)");
    assert!(t.contains("[s1: s, r]"), "{t}");
    assert!(t.contains("only(length, chords)"), "{t}");
}

#[test]
fn errors_are_per_definition() {
    let p = parse_project("a = 1\nb = 1 +\nc = a + 2\nd = (1");
    assert_eq!(p.errors.len(), 2);
    assert_eq!(p.errors[0].line, 2);
    assert_eq!(p.errors[1].line, 4);
    let valid = p.valid_defs();
    assert_eq!(valid, ["a", "c"]);
}

#[test]
fn error_rendering_points_at_the_place() {
    let src = "a = 1 | lowpas(800 Hz)";
    let e = err(src);
    let r = e.render(src);
    assert!(r.contains("^^^^^^"), "{r}");
    assert!(r.contains("Similar: `lowpass`"), "{r}");
}

#[test]
fn placeholder_and_unknown_char_report() {
    let any = |src: &str, part: &str| parse_project(src).errors.iter().any(|e| e.message.contains(part));
    assert!(any("a = notes(...)", "Placeholder"));
    assert!(any("a = 1 $ 2", "Unknown character"));
    assert!(any("a = \"1 2", "not closed"));
}

#[test]
fn definitions_without_a_name_are_numbered_and_print_without_one() {
    let src = "x = 1\n[1, 2, 3] | sum\nf(a) = a\nf(2) | mean\n";
    let p = musika_text::parse_project(src);
    let names: Vec<_> = p.project.defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["x", "_1", "f", "_2"], "{:?}", p.errors);
    let printed = musika_text::print_project(&p.project);
    assert!(printed.contains("\n[1, 2, 3] | sum\n") && printed.contains("\n2 | f | mean\n"), "{printed}");
    assert!(!printed.contains("_1"), "{printed}");
    let again = musika_text::parse_project(&printed);
    assert_eq!(musika_text::print_project(&again.project), printed);
}

#[test]
fn an_error_in_a_nameless_line_stays_in_that_line() {
    let p = musika_text::parse_project("x = 1\n1 )\ny = 2\n");
    assert_eq!(p.errors.len(), 1);
    assert_eq!(p.errors[0].line, 2);
    assert!(p.project.defs.iter().any(|d| d.name == "y"));
}

#[test]
fn numbered_names_are_reserved_and_functions_need_a_name() {
    let p = musika_text::parse_project("_1 = 5\n");
    assert!(p.errors.iter().any(|e| e.message.contains("reserved")), "{:?}", p.errors);
    let p = musika_text::parse_project("[1, 2] | sum\nx = _1\n");
    assert!(p.errors.iter().any(|e| e.message.contains("cannot be referred to")), "{:?}", p.errors);
    let p = musika_text::parse_project("m -> m | sum\n");
    assert!(p.errors.iter().any(|e| e.message.contains("needs a name")), "{:?}", p.errors);
}

#[test]
fn a_lone_dash_in_a_pattern_is_a_rest_and_stays_as_written() {
    let a = musika_text::parse_project("x = \"1 - -2 <7 6> -\"\n");
    let b = musika_text::parse_project("x = \"1 ~ -2 <7 6> ~\"\n");
    assert!(a.errors.is_empty(), "{:?}", a.errors);
    assert_eq!(musika_text::print_project(&a.project), "x = \"1 - -2 <7 6> -\"\n");
    assert_eq!(musika_text::print_project(&b.project), "x = \"1 ~ -2 <7 6> ~\"\n");
}

#[test]
fn scale_in_a_chain_picks_and_prints_short() {
    let short = musika_text::parse_project("x = \"1 3 5\" | scale(c4, minor)\n");
    let long = musika_text::parse_project("x = \"1 3 5\" | pitch(scale(c4, minor))\n");
    assert!(short.errors.is_empty(), "{:?}", short.errors);
    let a = musika_text::print_project(&short.project);
    assert_eq!(a, musika_text::print_project(&long.project));
    assert!(a.contains("| scale(c4, minor)") && !a.contains("pick"), "{a}");
    // `pick(scale(..))` bleibt ohne Vorzeichen und wird so gedruckt
    let plain = musika_text::parse_project("x = \"1 3 5\" | pick(scale(c4, minor))\n");
    assert!(musika_text::print_project(&plain.project).contains("pick(scale(c4, minor))"));
    // `scale(c4, minor)` allein bleibt eine Liste von Frequenzen
    assert!(musika_text::parse_project("k = scale(c4, minor)\n").errors.is_empty());
}

#[test]
fn scale_in_a_chain_accepts_named_arguments() {
    let p = musika_text::parse_project("x = \"1 3\" | scale(root: c4, kind: minor)\n");
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    assert!(musika_text::print_project(&p.project).contains("| scale(c4, minor)"));
}
