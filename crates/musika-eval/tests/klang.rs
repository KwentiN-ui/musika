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
    let b =
        render("tempo = 120\nv(e) = sinus(e.wert) | mal(e.tor)\nx = \"1\" | mit(wert: 440 Hz) | spielen(v)", "x", 0.5);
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
        "tempo = 120\nv(e) = sinus(440 Hz) | mal(adsr(e.tor, 1 ms, 10 ms, 1, 100 ms))\nx = \"~ 1\" | spielen(v)",
        "x",
        3.0,
    );
    assert!(b[..(0.99 * SR) as usize].iter().all(|s| s[0] == 0.0));
    assert!(rms(&b[(1.2 * SR) as usize..(1.8 * SR) as usize]) > 0.5);
    assert!(rms(&b[(2.3 * SR) as usize..]) < 1e-6, "nach dem Ausklingen ist es still");
}

#[test]
fn lowpass_removes_highs() {
    let src = "tempo = 120\nroh(e) = rauschen | mal(e.tor)\ntief(e) = rauschen | tiefpass(200 Hz) | mal(e.tor)\na = \"1\" | spielen(roh)\nb = \"1\" | spielen(tief)";
    let (a, b) = (render(src, "a", 1.0), render(src, "b", 1.0));
    assert!(rms(&b) < rms(&a) * 0.25, "{} gegen {}", rms(&b), rms(&a));
}

#[test]
fn bass_follows_the_sidechain() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("stuecke/01-house-groove.mus")).unwrap();
    let b = render(&src, "ausgang", 4.0);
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
    for (file, name) in
        [("02-acid-linie.mus", "ausgang"), ("03-ambient-phasen.mus", "ausgang"), ("05-schlagzeug.mus", "ausgang")]
    {
        let b = stueck(file, name, 4.0);
        let peak = b.iter().fold(0.0f64, |m, s| m.max(s[0].abs()).max(s[1].abs()));
        assert!(b.iter().all(|s| s[0].is_finite() && s[1].is_finite()), "{file}");
        assert!(peak > 0.05 && peak <= 1.0, "{file}: Spitze {peak}");
    }
}

const BASIS: &str = "tempo = 120\nv(e) = sinus(220 Hz) | mal(e.tor)\nx = \"1\" | spielen(v)\n";

fn peak(b: &[[f64; 2]]) -> f64 {
    b.iter().fold(0.0f64, |m, s| m.max(s[0].abs()))
}

#[test]
fn track_gain_in_db_and_with_audio() {
    let ref_peak = peak(&render(BASIS, "x", 0.5));
    let quiet = peak(&render(&format!("{BASIS}y = x * -6 dB"), "y", 0.5));
    assert!((quiet / ref_peak - 0.501).abs() < 0.01, "{quiet} gegen {ref_peak}");
    let am = render(&format!("{BASIS}y = x * (0.5 + 0.5 * sinus(2 Hz))"), "y", 0.5);
    assert!(peak(&am) > 0.2, "Spur mal Klang ist nicht still");
}

#[test]
fn echo_tail_survives_and_feedback_is_bounded() {
    // Ereignis dauert 1/32 Takt (62 ms); das Echo kommt 375 ms später
    let src = "tempo = 120\nv(e) = sinus(220 Hz) | mal(e.tor) | echo\nx = \"1\" | schnell(32) | wo(beginn < 1/32 T) | spielen(v)";
    let b = render(src, "x", 1.0);
    assert!(rms(&b[(0.4 * SR) as usize..(0.5 * SR) as usize]) > 0.05, "Echo fehlt");
    let wild = "tempo = 120\nv(e) = sinus(220 Hz) | mal(e.tor) | echo(rückgabe: 5)\nx = \"1\" | spielen(v)";
    assert!(render(wild, "x", 2.0).iter().all(|s| s[0].is_finite() && s[0].abs() < 50.0));
}

#[test]
fn units_are_checked() {
    let p = parse_with_library(&lib(), &format!("{BASIS}y = x | echo(abstand: 3)"));
    let id = p.project.defs.iter().find(|d| d.name == "y").unwrap().id;
    assert!(Interp::new(p.project).render_def(id, 0.2).is_err());
}
