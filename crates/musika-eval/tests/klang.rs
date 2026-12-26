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
    let quiet = peak(&render(&format!("{BASIS}y = x | gain(-6 dB)"), "y", 0.5));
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

/// Rendert `v(e) = <expr> | times(e.gate)` eine Sekunde lang.
fn fx(expr: &str, secs: f64) -> Buf {
    let src = format!("tempo = 120\nv(e) = {expr} | times(e.gate)\nx = \"1\" | play(v)");
    render(&src, "x", secs)
}

fn settled(b: &Buf) -> &[[f64; 2]] {
    &b[b.len() / 2..]
}

#[test]
fn level_follows_the_envelope() {
    let b = fx("level(sine(440 Hz) * 0.5, attack: 1 ms, decay: 50 ms)", 1.0);
    let r = rms(settled(&b));
    assert!((0.25..0.5).contains(&r), "{r}");
}

#[test]
fn compressor_lowers_loud_signals_only_and_listens_to_the_sidechain() {
    let loud = rms(settled(&fx("sine(440 Hz) * 0.5", 1.0)));
    let comp = rms(settled(&fx("sine(440 Hz) * 0.5 | compressor(threshold: -18 dB, ratio: 4)", 1.0)));
    assert!(comp < loud * 0.7 && comp > loud * 0.15, "{comp} gegen {loud}");
    // leise bleibt unverändert (unter der Schwelle, auch im Knie nicht)
    let quiet = rms(settled(&fx("sine(440 Hz) * 0.01", 1.0)));
    let qc = rms(settled(&fx("sine(440 Hz) * 0.01 | compressor(threshold: -18 dB, ratio: 4, knee: 0 dB)", 1.0)));
    assert!((qc / quiet - 1.0).abs() < 0.02, "{qc} gegen {quiet}");
    // Sidechain: ein lautes Signal in `side` senkt den leisen Klang, Stille in `side` nicht
    let ducked =
        rms(settled(&fx("sine(440 Hz) * 0.1 | compressor(threshold: -30 dB, ratio: 8, side: sine(100 Hz))", 1.0)));
    let free = rms(settled(&fx("sine(440 Hz) * 0.1 | compressor(threshold: -30 dB, ratio: 8, side: 0)", 1.0)));
    assert!(ducked < free * 0.5, "{ducked} gegen {free}");
}

#[test]
fn width_zero_makes_it_mono() {
    let b = fx("pan(noise, 1) | width(amount: 0)", 0.5);
    assert!(b.iter().all(|s| (s[0] - s[1]).abs() < 1e-9));
    let wide = fx("pan(noise, 1)", 0.5);
    assert!(wide.iter().any(|s| (s[0] - s[1]).abs() > 0.1));
}

#[test]
fn equalizer_shelves_and_allpass_change_levels_as_asked() {
    let plain = rms(settled(&fx("sine(1 kHz)", 1.0)));
    let boosted = rms(settled(&fx("sine(1 kHz) | equalizer(1 kHz, gain: 12 dB)", 1.0)));
    assert!((boosted / plain - 3.98).abs() < 0.25, "{}", boosted / plain);
    let low =
        rms(settled(&fx("sine(100 Hz) | lowshelf(1 kHz, gain: 12 dB)", 1.0))) / rms(settled(&fx("sine(100 Hz)", 1.0)));
    assert!((low - 3.98).abs() < 0.3, "{low}");
    let high_untouched =
        rms(settled(&fx("sine(8 kHz) | lowshelf(1 kHz, gain: 12 dB)", 1.0))) / rms(settled(&fx("sine(8 kHz)", 1.0)));
    assert!((high_untouched - 1.0).abs() < 0.1, "{high_untouched}");
    let hi =
        rms(settled(&fx("sine(8 kHz) | highshelf(1 kHz, gain: 12 dB)", 1.0))) / rms(settled(&fx("sine(8 kHz)", 1.0)));
    assert!((hi - 3.98).abs() < 0.3, "{hi}");
    let ap = rms(settled(&fx("sine(500 Hz) | allpass(500 Hz)", 1.0)));
    assert!((ap / rms(settled(&fx("sine(500 Hz)", 1.0))) - 1.0).abs() < 0.02);
}

#[test]
fn shapers_crush_and_resample() {
    let sat = fx("sine(440 Hz) | saturate(drive: 12 dB)", 0.5);
    assert!(peak(&sat) <= 1.0001 && rms(settled(&sat)) > 0.75, "{}", rms(settled(&sat)));
    let dist = fx("sine(440 Hz) | distort(drive: 12 dB)", 0.5);
    assert!((peak(&dist) - 10f64.powf(-6.0 / 20.0)).abs() < 0.01, "{}", peak(&dist));
    let fold = fx("sine(440 Hz) | fold(drive: 12 dB)", 0.5);
    assert!(peak(&fold) <= 1.0001 && rms(settled(&fold)) > 0.3);
    let crush = fx("sine(440 Hz) | crush(count: 4)", 0.5);
    let mut levels: Vec<i64> = crush.iter().map(|s| (s[0] * 1000.0).round() as i64).collect();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() <= 4, "{levels:?}");
    let held = fx("sine(440 Hz) | resample(freq: 1 kHz)", 0.5);
    let changes = held.windows(2).filter(|w| w[0][0] != w[1][0]).count();
    assert!((changes as f64 - 500.0).abs() < 30.0, "{changes}");
}

#[test]
fn compressor_side_takes_a_track() {
    let src = "tempo = 120\nk(e) = sine(60 Hz) | times(decay(80 ms))\nkick = \"1 ~ ~ ~\" | play(k)\n\
               v(e) = sine(220 Hz) * 0.5 | times(e.gate)\npad = \"1\" | play(v)\n\
               x = pad | compressor(threshold: -30 dB, ratio: 8, side: kick)";
    let b = render(src, "x", 1.5);
    let ducked = rms(&b[(0.02 * SR) as usize..(0.06 * SR) as usize]);
    let free = rms(&b[(1.0 * SR) as usize..(1.4 * SR) as usize]);
    assert!(ducked < free * 0.5, "{ducked} gegen {free}");
}

#[test]
fn distort_balances_a_moving_drive_and_crush_keeps_silence_silent() {
    // Signal als Antrieb: Spitze = 10^(-drive/40)
    let sig = fx("sine(440 Hz) | distort(drive: 24 dB / ramp(1, 1))", 0.3);
    assert!((peak(&sig) - 10f64.powf(-24.0 / 40.0)).abs() < 0.02, "{}", peak(&sig));
    let z = fx("0 | crush(count: 16)", 0.1);
    assert!(z.iter().all(|s| s[0] == 0.0 && s[1] == 0.0));
}

#[test]
fn delay_shifts_a_signal_and_follows_a_moving_time() {
    // Sinus 1 kHz, um 10 ms verzögert: erste 10 ms still, danach volle Stärke
    let b = fx("sine(1 kHz) | delay(10 ms)", 0.5);
    assert!(b[..(0.0095 * SR) as usize].iter().all(|s| s[0].abs() < 1e-9));
    assert!(rms(&b[(0.1 * SR) as usize..]) > 0.6);
    // bewegte Zeit (Vibrato): Tonhöhe schwankt, Pegel bleibt
    let v = fx("sine(1 kHz) | delay(5 ms + 1 ms * sine(5 Hz))", 0.5);
    assert!(rms(&v[(0.1 * SR) as usize..]) > 0.6);
    // Zeit 0 ist der Eingang selbst
    let a = fx("sine(1 kHz)", 0.2);
    let z = fx("sine(1 kHz) | delay(0 ms)", 0.2);
    assert!(a.iter().zip(&z).all(|(x, y)| (x[0] - y[0]).abs() < 1e-9));
}

#[test]
fn chorus_makes_stereo_and_keeps_level() {
    let b = fx("sine(440 Hz) | chorus", 1.0);
    let wide = b.iter().any(|s| (s[0] - s[1]).abs() > 0.05);
    assert!(wide);
    let r = rms(settled(&b));
    assert!((0.3..1.0).contains(&r), "{r}");
    assert!(b.iter().all(|s| s[0].is_finite() && s[1].is_finite()));
    let dry = fx("sine(440 Hz) | chorus(mix: 0)", 0.3);
    let plain = fx("sine(440 Hz)", 0.3);
    assert!(dry.iter().zip(&plain).all(|(x, y)| (x[0] - y[0]).abs() < 1e-9));
}

#[test]
fn delay_keeps_the_phase_for_whole_and_fractional_times() {
    let w = std::f64::consts::TAU * 440.0;
    // gebrochene Zeit: 10.01 ms sind kein Vielfaches der Abtastperiode
    let b = fx("sine(440 Hz) | delay(10.01 ms)", 0.2);
    let t0 = 0.01001;
    for (i, s) in b.iter().enumerate().skip((0.0105 * SR) as usize) {
        let want = (w * (i as f64 / SR - t0)).sin();
        assert!((s[0] - want).abs() < 0.01, "Abtastwert {i}: {} gegen {want}", s[0]);
    }
    // ganzzahlige Verzögerung (441 Abtastwerte = 10 ms): exakt der verschobene Eingang
    let a = fx("sine(440 Hz)", 0.2);
    let d = fx("sine(440 Hz) | delay(10 ms)", 0.2);
    for i in 442..a.len() {
        assert!((d[i][0] - a[i - 441][0]).abs() < 1e-9, "Abtastwert {i}");
    }
}

#[test]
fn chorus_with_one_voice_and_mix_zero_is_exact_in_both_channels() {
    let dry = fx("sine(440 Hz) | chorus(mix: 0)", 0.2);
    let plain = fx("sine(440 Hz)", 0.2);
    assert!(dry.iter().zip(&plain).all(|(x, y)| (x[0] - y[0]).abs() < 1e-9 && (x[1] - y[1]).abs() < 1e-9));
    let one = fx("sine(440 Hz) | chorus(voices: 1, mix: 1)", 0.5);
    let r = rms(settled(&one));
    assert!((0.5..1.0).contains(&r), "{r}");
}

/// Grundfrequenz aus der Autokorrelation (Suchbereich in Hz).
fn pitch(b: &[[f64; 2]], lo: f64, hi: f64) -> f64 {
    let x: Vec<f64> = b.iter().map(|s| s[0]).collect();
    let (mut best, mut lag_best) = (f64::MIN, 0usize);
    for lag in (SR / hi) as usize..(SR / lo) as usize {
        let c: f64 = x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum();
        if c > best {
            best = c;
            lag_best = lag;
        }
    }
    SR / lag_best as f64
}

#[test]
fn plucked_string_rings_near_its_pitch_and_decays() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("stuecke/06-glocke-saite.mus")).unwrap();
    // e.value = 196 Hz: die Saite klingt eine Spur tiefer (Filterlaufzeit), nahe am Grundton
    let b = render(&src, "string_notes", 3.0);
    let f = pitch(&b[(0.3 * SR) as usize..(0.8 * SR) as usize], 150.0, 260.0);
    assert!((180.0..=197.0).contains(&f), "{f}");
    let (early, late) =
        (rms(&b[(0.2 * SR) as usize..(0.5 * SR) as usize]), rms(&b[(0.8 * SR) as usize..(1.0 * SR) as usize]));
    assert!(early > late * 1.2 && late > 0.0, "{early} {late}");
    assert!(b.iter().all(|s| s[0].is_finite()));
}

#[test]
fn runaway_feedback_stops_with_a_message_instead_of_crashing() {
    musika_eval::audio::take_notes();
    let src = "tempo = 120\nv(e) =\n    y = noise * decay(4 ms) + delay(y * 1.1, 1 / e.value)\n    y\nx = \"1\" | with(value: 220 Hz) | play(v)";
    let b = render(src, "x", 2.0);
    assert!(b.iter().all(|s| s[0].is_finite() && s[0].abs() < 1000.0));
    let late = rms(&b[(1.5 * SR) as usize..]);
    assert!(late < 1e-6, "{late}");
    let notes = musika_eval::audio::take_notes();
    assert!(notes.iter().any(|n| n.contains("grew without bound")), "{notes:?}");
}

#[test]
fn comb_resonates_at_its_frequency_and_phaser_keeps_energy() {
    let plain = rms(settled(&fx("sine(440 Hz)", 1.0)));
    let comb = rms(settled(&fx("sine(440 Hz) | comb(440 Hz, feedback: 0.5)", 1.0)));
    assert!((comb / plain - 2.0).abs() < 0.3, "{}", comb / plain);
    let off =
        rms(settled(&fx("sine(660 Hz) | comb(440 Hz, feedback: 0.5)", 1.0))) / rms(settled(&fx("sine(660 Hz)", 1.0)));
    assert!(off < 1.0, "{off}");
    // Phaser mit mix 1 und ohne Rückkopplung ist ein Allpass: gleiche Energie
    let dry = rms(settled(&fx("noise", 1.0)));
    let wet = rms(settled(&fx("noise | phaser(feedback: 0, mix: 1)", 1.0)));
    assert!((wet / dry - 1.0).abs() < 0.15, "{}", wet / dry);
    // gemischt mit dem Trockenen entstehen Kerben: weniger Energie
    let mixed = rms(settled(&fx("noise | phaser(feedback: 0, mix: 0.5)", 1.0)));
    assert!(mixed < dry * 0.9, "{mixed} {dry}");
}

#[test]
fn undamped_oscillator_keeps_its_amplitude_over_ten_seconds() {
    let src = "tempo = 120\nv(e) =\n    w = 2 * pi * 110 Hz\n    v = integral(-w * w * x, start: w)\n    x = integral(v)\n    x\nx = \"1\" | slow(8) | play(v)";
    let b = render(src, "x", 10.0);
    let peak_in = |a: f64, z: f64| peak(&b[(a * SR) as usize..(z * SR) as usize]);
    let (first, last) = (peak_in(0.1, 0.5), peak_in(9.5, 9.99));
    assert!((first - 1.0).abs() < 0.02, "{first}");
    assert!((last - first).abs() / first < 0.01, "{first} {last}");
    // Frequenz stimmt: 110 Hz
    let f = pitch(&b[(2.0 * SR) as usize..(2.5 * SR) as usize], 80.0, 150.0);
    assert!((f - 110.0).abs() < 1.5, "{f}");
}

#[test]
fn drum_skin_swings_and_decays_with_falling_pitch() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("stuecke/07-trommelfell.mus")).unwrap();
    let b = render(&src, "hits", 3.0);
    let early = peak(&b[(0.005 * SR) as usize..(0.05 * SR) as usize]);
    let late = peak(&b[(1.5 * SR) as usize..(1.6 * SR) as usize]);
    assert!((0.7..2.2).contains(&early) && late < early * 0.1 && late > 0.0, "{early} {late}");
    assert!(b.iter().all(|s| s[0].is_finite()));
    // Tonhöhe fällt: Nulldurchgänge je 50 ms vorn gegen hinten
    let zc = |a: f64| {
        b[(a * SR) as usize..((a + 0.05) * SR) as usize].windows(2).filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count()
    };
    assert!(zc(0.0) > zc(0.3), "{} {}", zc(0.0), zc(0.3));
}

#[test]
fn gain_and_to_db_convert_between_levels_and_factors() {
    let g = |expr: &str| -> f64 {
        let p = parse_with_library(&lib(), &format!("a = {expr}\n"));
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let id = p.project.defs.iter().find(|d| d.name == "a" && !d.library).unwrap().id;
        Interp::new(p.project).def_value(id).unwrap().as_f64().unwrap()
    };
    assert!((g("gain(1, -6 dB)") - 0.5012).abs() < 1e-3);
    assert!((g("to_db(0.5)") + 6.0206).abs() < 1e-3);
    assert_eq!(g("0.5 * 24 dB"), 12.0);
    assert_eq!(g("12 dB / 6 dB"), 2.0);
}

#[test]
fn oversampling_only_touches_the_loop_and_keeps_live_and_export_alike() {
    // Rauschen neben einem unabhängigen Integral bleibt gleich laut, live (4x) wie Export (16x)
    let plain = rms(settled(&fx("noise * 0.5", 1.0)));
    for os in [4, 16] {
        musika_eval::audio::set_oversampling(os);
        let with = rms(settled(&fx("noise * 0.5 + 0 * integral(1 Hz)", 1.0)));
        assert!((with / plain - 1.0).abs() < 0.1, "os {os}: {with} gegen {plain}");
    }
    // Schwinger: live und Export liegen nahe beieinander
    let src = "tempo = 120\nv(e) =\n    w = 2 * pi * 110 Hz\n    v = integral(-w * w * x, start: w)\n    x = integral(v)\n    x\nx = \"1\" | slow(8) | play(v)";
    musika_eval::audio::set_oversampling(4);
    let live = render(src, "x", 1.0);
    musika_eval::audio::set_oversampling(16);
    let export = render(src, "x", 1.0);
    musika_eval::audio::set_oversampling(4);
    let diff = live.iter().zip(&export).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f64::max);
    assert!(diff < 0.05, "{diff}");
}

#[test]
fn growing_integral_loop_is_stopped_with_a_message() {
    musika_eval::audio::take_notes();
    // negative Dämpfung: der Schwinger schaukelt sich auf
    let src = "tempo = 120\nv(e) =\n    w = 2 * pi * 110 Hz\n    v = integral(-w * w * x + 40 / 1 s * v, start: w)\n    x = integral(v)\n    x\nx = \"1\" | slow(8) | play(v)";
    let b = render(src, "x", 3.0);
    assert!(b.iter().all(|s| s[0].is_finite() && s[0].abs() <= 8.0), "Spitze {}", peak(&b));
    let notes = musika_eval::audio::take_notes();
    assert!(notes.iter().any(|n| n.contains("grew without bound")), "{notes:?}");
}

const STRING: &str =
    "tempo = 120\nv(e) =\n    y = noise * decay(4 ms) + delay(y | lowpass(5 kHz) | times(0.98), 1 / e.value)\n    y\n";

#[test]
fn a_string_next_to_an_unrelated_integral_keeps_its_pitch_and_a_gain_behind_it_is_fine() {
    musika_eval::audio::take_notes();
    musika_eval::audio::set_oversampling(4);
    let plain = render(&format!("{STRING}x = \"1\" | with(value: 220 Hz) | play(v)"), "x", 1.0);
    let with = render(
        &format!("{STRING}w(e) = v(e) + 0 * integral(1 Hz)\nx = \"1\" | with(value: 220 Hz) | play(w)"),
        "x",
        1.0,
    );
    let (fa, fb) = (
        pitch(&plain[(0.1 * SR) as usize..(0.4 * SR) as usize], 150.0, 300.0),
        pitch(&with[(0.1 * SR) as usize..(0.4 * SR) as usize], 150.0, 300.0),
    );
    assert!((fa - fb).abs() < 2.0, "{fa} gegen {fb}");
    // Verstärkung dahinter löst den Wächter nicht aus
    let loud =
        render(&format!("{STRING}g(e) = v(e) | gain(24 dB)\nx = \"1\" | with(value: 220 Hz) | play(g)"), "x", 1.0);
    assert!(peak(&loud) > 1.0, "{}", peak(&loud));
    assert!(musika_eval::audio::take_notes().is_empty());
}

#[test]
fn sound_window_reads_a_track_and_carries_sound_over_the_bar_line() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = std::fs::read_to_string(root.join("stuecke/07-trommelfell.mus")).unwrap();
    let p = parse_with_library(&lib(), &src);
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    let id = p.project.defs.iter().find(|d| d.name == "hits" && !d.library).unwrap().id;
    let it = Interp::new(p.project);
    let v = it.def_value(id).unwrap();
    let pk = |w: Vec<f64>| w.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
    // Anschlag am Taktbeginn: das Fell schwingt im ersten Fenster über ±1 hinaus
    let at0 = pk(it.sound_window(&v, 0.0, 0.0, 4096).unwrap());
    assert!(at0 > 1.0, "Spitze am Anschlag {at0}");
    // später im Takt deutlich leiser, aber nicht stumm
    let later = pk(it.sound_window(&v, 0.5, 0.0, 4096).unwrap());
    assert!(later > 0.0 && later < 0.6 * at0, "{later} gegen {at0}");
    // Puffer ab Vorlauftakt: der Anschlag im Takt davor klingt am Taktbeginn noch nach
    let buf = it.sound_buffer(&v, 0.0, 3.0).unwrap();
    assert!(buf.iter().all(|x| x.is_finite()));
    let bar = it.bar_secs().unwrap();
    let after = pk(buf[(bar * SR) as usize..(bar * SR) as usize + 2048].to_vec());
    assert!(after > 0.0, "nach der Taktgrenze stumm");
}

fn crossings(b: &[[f64; 2]]) -> usize {
    (1..b.len()).filter(|&i| b[i - 1][0] < 0.0 && b[i][0] >= 0.0).count()
}

#[test]
fn own_names_hide_note_names() {
    let src = "tempo = 60\ntone(f0) = sine(f0) * 0.3\nx = tone(100 Hz)\nf1 = 200 Hz\ny = sine(f1) * 0.3\n";
    let c = crossings(&render(src, "x", 1.0));
    assert!((98..=101).contains(&c), "{c}");
    let c = crossings(&render(src, "y", 1.0));
    assert!((198..=201).contains(&c), "{c}");
}

#[test]
fn noise_is_a_fixed_stream_per_place_in_the_text_and_wander_stays_in_range() {
    let src =
        "tempo = 60\na = noise\nb = noise - noise\nc = noise(0, 7)\nd = noise(0, 7) - noise(0, 7)\nw = wander(5 Hz)\n";
    assert_eq!(render(src, "a", 0.3), render(src, "a", 0.3), "zwei Läufe bitgleich");
    assert_eq!(render(src, "c", 0.3), render(src, "c", 0.3));
    assert!(peak(&render(src, "b", 0.3)) > 0.5, "zwei Stellen, zwei Ströme");
    assert!(peak(&render(src, "d", 0.3)) < 1e-12, "gleicher Startwert, gleicher Strom");
    let w = render(src, "w", 4.0);
    let (lo, hi) = w.iter().fold((9.0f64, -9.0f64), |(l, h), s| (l.min(s[0]), h.max(s[0])));
    assert!(lo >= -1.0 && hi <= 1.0 && hi - lo > 0.5, "{lo} .. {hi}");
}

#[test]
fn slow_filters_differ_and_limits_are_reported_and_smooth_can_start_at_zero() {
    let src =
        "tempo = 60\nlp1 = noise | lowpass(1 Hz)\nlp10 = noise | lowpass(10 Hz)\nlow = noise | lowpass(0.001 Hz)\n\
               one = sine(100 Hz) * 0 + 1\ns_first = one | smooth(500 ms)\ns_zero = one | smooth(500 ms, start: 0)\n";
    let (a, b) = (rms(&render(src, "lp1", 2.0)), rms(&render(src, "lp10", 2.0)));
    assert!(a < 0.6 * b, "{a} gegen {b}");
    musika_eval::audio::take_notes();
    render(src, "low", 0.2);
    assert!(musika_eval::audio::take_notes().iter().any(|n| n.contains("filter frequency")));
    // je Art nur einmal gemeldet, nicht je Abtastwert (Meldungen sind prozessweit: alles in einem Test)
    musika_eval::audio::take_notes();
    render("tempo = 60\np = sine(100 Hz) | pan(2)\n", "p", 0.5);
    let n = musika_eval::audio::take_notes();
    assert_eq!(n.iter().filter(|m| m.contains("pan position")).count(), 1, "{n:?}");
    assert!(render(src, "s_first", 0.01)[10][0] > 0.9);
    assert!(render(src, "s_zero", 0.01)[10][0] < 0.05);
}

#[test]
fn the_noise_stream_does_not_move_when_lines_are_added_above() {
    let a = "tempo = 60\nn = noise\n";
    let b = "tempo = 60\nextra = 3\nmore = sine(10 Hz)\nn = noise\n";
    assert_eq!(render(a, "n", 0.2), render(b, "n", 0.2));
    // zwei Aufrufe derselben Funktion sind die gleiche Stelle, zwei Definitionen nicht
    let c = "tempo = 60\nn1 = noise\nn2 = noise\nd = n1 - n2\n";
    assert!(peak(&render(c, "d", 0.2)) > 0.5);
}
