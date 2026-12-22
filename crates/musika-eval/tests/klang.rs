use musika_eval::audio::{Buf, SR};
use musika_eval::Interp;
use musika_text::parse_with_library;

fn lib() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bibliothek/standard.mus"))
        .unwrap()
}

fn render(src: &str, name: &str, secs: f64) -> Buf {
    let p = parse_with_library(&lib(), src);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let id = p.project.defs.iter().find(|d| d.name == name && !d.library).unwrap().id;
    Interp::new(p.project).render_def(id, secs).unwrap()
}

fn rms(b: &[[f64; 2]]) -> f64 {
    (b.iter().map(|s| s[0] * s[0]).sum::<f64>() / b.len().max(1) as f64).sqrt()
}

#[test]
fn sine_has_the_right_pitch_and_level() {
    let b = render(
        "tempo = 120\nv(e) = sine(e.value) | times(e.gate)\nx = \"1\" | with(value: 440 Hz) | play(v)",
        "x",
        0.5,
    );
    let cross = b.windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count();
    assert!((cross as i64 - 220).abs() <= 2, "Nulldurchgänge: {cross}");
    let peak = b.iter().map(|s| s[0].abs()).fold(0.0, f64::max);
    assert!((peak - 1.0).abs() < 0.01, "Spitze {peak}");
    assert_eq!(b[0][0], 0.0);
}

#[test]
fn silence_before_the_first_event_and_tail_after_release() {
    // 120 BPM: ein Takt = 2 s; Ereignis in der zweiten Takthälfte (ab 1 s), Dauer 1 s
    let b = render(
        "tempo = 120\nv(e) = sine(440 Hz) | times(adsr(e.gate, 1 ms, 10 ms, 1, 100 ms))\nx = \"~ 1\" | play(v)",
        "x",
        3.0,
    );
    assert!(b[..(0.99 * SR) as usize].iter().all(|s| s[0] == 0.0));
    assert!(rms(&b[(1.2 * SR) as usize..(1.8 * SR) as usize]) > 0.5);
    assert!(rms(&b[(2.3 * SR) as usize..]) < 1e-6, "nach dem Ausklingen ist es still");
}

#[test]
fn lowpass_removes_highs() {
    let src = "tempo = 120\nroh(e) = noise | times(e.gate)\ntief(e) = noise | lowpass(200 Hz) | times(e.gate)\na = \"1\" | play(roh)\nb = \"1\" | play(tief)";
    let (a, b) = (render(src, "a", 1.0), render(src, "b", 1.0));
    assert!(rms(&b) < rms(&a) * 0.25, "{} gegen {}", rms(&b), rms(&a));
}

#[test]
fn bass_follows_the_sidechain() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("stuecke/01-house-groove.mus")).unwrap();
    let b = render(&src, "output", 4.0);
    assert!(b.iter().all(|s| s[0].is_finite() && s[1].is_finite()));
    let peak = b.iter().map(|s| s[0].abs()).fold(0.0, f64::max);
    assert!(peak > 0.2 && peak <= 1.0, "Spitze {peak}");
}

fn stueck(file: &str, name: &str, secs: f64) -> Buf {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    render(&std::fs::read_to_string(root.join("stuecke").join(file)).unwrap(), name, secs)
}

#[test]
fn pieces_2_3_5_sound() {
    for (file, name) in [
        ("02-acid-linie.mus", "output"),
        ("03-ambient-phasen.mus", "output"),
        ("04-song-abschnitte.mus", "output"),
        ("05-schlagzeug.mus", "output"),
    ] {
        let b = stueck(file, name, 4.0);
        let peak = b.iter().fold(0.0f64, |m, s| m.max(s[0].abs()).max(s[1].abs()));
        assert!(b.iter().all(|s| s[0].is_finite() && s[1].is_finite()), "{file}");
        assert!(peak > 0.05 && peak <= 1.0, "{file}: Spitze {peak}");
    }
}

const BASIS: &str = "tempo = 120\nv(e) = sine(220 Hz) | times(e.gate)\nx = \"1\" | play(v)\n";

fn peak(b: &[[f64; 2]]) -> f64 {
    b.iter().fold(0.0f64, |m, s| m.max(s[0].abs()))
}

#[test]
fn track_gain_in_db_and_with_audio() {
    let ref_peak = peak(&render(BASIS, "x", 0.5));
    let quiet = peak(&render(&format!("{BASIS}y = x * -6 dB"), "y", 0.5));
    assert!((quiet / ref_peak - 0.501).abs() < 0.01, "{quiet} gegen {ref_peak}");
    let am = render(&format!("{BASIS}y = x * (0.5 + 0.5 * sine(2 Hz))"), "y", 0.5);
    assert!(peak(&am) > 0.2, "Spur mal Klang ist nicht still");
}

#[test]
fn echo_tail_survives_and_feedback_is_bounded() {
    // Event lasts 1/32 Takt (62 ms); das Echo kommt 375 ms später
    let src = "tempo = 120\nv(e) = sine(220 Hz) | times(e.gate) | echo\nx = \"1\" | fast(32) | where(start < 1/32 bar) | play(v)";
    let b = render(src, "x", 1.0);
    assert!(rms(&b[(0.4 * SR) as usize..(0.5 * SR) as usize]) > 0.05, "Echo fehlt");
    let wild = "tempo = 120\nv(e) = sine(220 Hz) | times(e.gate) | echo(feedback: 5)\nx = \"1\" | play(v)";
    assert!(render(wild, "x", 2.0).iter().all(|s| s[0].is_finite() && s[0].abs() < 50.0));
}

#[test]
fn units_are_checked() {
    let p = parse_with_library(&lib(), &format!("{BASIS}y = x | echo(spacing: 3)"));
    let id = p.project.defs.iter().find(|d| d.name == "y").unwrap().id;
    assert!(Interp::new(p.project).render_def(id, 0.2).is_err());
}

#[test]
fn unnamed_sound_lines_form_the_output_by_themselves() {
    let src = "tempo = 120\nkey = scale(c4, minor)\n\"1 3 5 3\" | pick(key) | bass\n\"1 ~ 5 ~\" | pick(key) | pluck\n\"1 2 3\"\n";
    let p = musika_text::parse_with_auto_output(&lib(), src, &musika_eval::sound_flags);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let out = p.project.output.expect("auto output");
    let it = Interp::new(p.project);
    let b = it.render_def(out, 1.0).unwrap();
    assert!(rms(&b) > 0.01, "the two sound lines are audible");
    // Mit eigener Definition `output` bleiben namenlose Zeilen stumm
    let own = format!("{src}lead = \"1\" | pick(key) | pluck\noutput = [lead] | sum | limit\n");
    let p = musika_text::parse_with_auto_output(&lib(), &own, &musika_eval::sound_flags);
    let named = p.project.defs.iter().find(|d| d.name == "output" && !d.library).unwrap().id;
    assert_eq!(p.project.output, Some(named));
    assert_eq!(p.project.defs.iter().filter(|d| d.name == "output").count(), 1);
}

#[test]
fn every_library_instrument_sounds_from_a_pattern() {
    for name in ["piano", "epiano", "organ", "pluck", "bell", "pad", "strings", "lead", "bass", "acid", "glass"] {
        let src = format!("tempo = 120\nx = \"1 3 5 3\" | scale(c3, minor) | {name}\n");
        let b = render(&src, "x", 2.0);
        let r = rms(&b);
        assert!((0.2..0.5).contains(&r), "{name}: Pegel {r} ist nicht abgeglichen");
        assert!(r.is_finite() && r > 0.003, "{name}: rms {r}");
        assert!(b.iter().all(|s| s[0].is_finite() && s[0].abs() < 8.0), "{name} stays finite");
    }
    let b = render("tempo = 120\nx = \"1 2 3 4\" | drums\ny = [x] | sum\n", "y", 2.0);
    assert!(rms(&b) > 0.003, "drums");
    // mit Klangregler
    let b = render("tempo = 120\nx = \"1 3\" | scale(c3, minor) | piano(bright: 0.9)\n", "x", 1.0);
    assert!(rms(&b) > 0.003);
}

#[test]
fn fallback_replaces_a_missing_event_field_but_not_a_present_one() {
    let voice = "v(e) = sine(e.value) * (e.accent | fallback(1)) * e.gate\n";
    let without = render(&format!("{voice}x = \"1\" | with(value: 440 Hz) | play(v)"), "x", 0.5);
    assert!(rms(&without) > 0.1, "ohne Feld gilt die Vorgabe");
    let zero = render(&format!("{voice}x = \"1\" | with(value: 440 Hz, accent: 0) | play(v)"), "x", 0.5);
    assert!(rms(&zero) < 1e-9, "mit Feld gilt das Feld");
}
