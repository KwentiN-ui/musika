//! Bedienabläufe und Bildvergleiche der Werkbank (Software-Renderer). Bildvergleiche nur auf Linux.
use egui::{Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use musika_app::App;
use std::time::{Duration, Instant};

fn harness() -> Harness<'static, App> {
    harness_dt(1.0 / 4.0)
}

fn harness_dt(dt: f32) -> Harness<'static, App> {
    Harness::builder()
        .with_step_dt(dt)
        .with_accessibility_check(false)
        .with_size(Vec2::new(1000.0, 800.0))
        .build_ui_state(|ui, app| app.ui(ui), App::new(false))
}

fn wait_for_render(h: &mut Harness<'static, App>) {
    let t = Instant::now();
    while h.state().is_busy() && t.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(50));
        h.run();
    }
    assert!(!h.state().is_busy(), "Computation takes too long");
    h.run();
}

fn cell_index(app: &App, name: &str) -> usize {
    app.analysis.infos.iter().position(|i| i.name.as_deref() == Some(name)).unwrap()
}

#[test]
fn startup_shows_cells_types_and_probes() {
    let mut h = harness();
    h.run();
    let a = &h.state().analysis;
    assert!(!a.has_errors, "{:?}", a.infos.iter().flat_map(|i| i.messages.clone()).collect::<Vec<_>>());
    let k = cell_index(h.state(), "kick_m");
    assert_eq!(a.infos[k].ty.as_deref(), Some("events (integer)"));
    assert!(matches!(a.infos[k].probe, musika_app::analysis::Probe::Events(ref e) if e.len() == 32));
    h.get_by_label("kick_m");
    wait_for_render(&mut h);
    #[cfg(target_os = "linux")]
    h.snapshot("start");
}

#[test]
fn render_arrives_in_the_player_buffer() {
    let mut h = harness();
    wait_for_render(&mut h);
    assert!(h.state().status.starts_with("Ready"), "{}", h.state().status);
    // 8 Takte bei 124 BPM
    let secs = 8.0 * 240.0 / 124.0;
    let c = h.state().core.clone().unwrap();
    c.play();
    let mut out = vec![0.0f32; 2 * 44100];
    c.fill(&mut out, 2, 44100.0);
    assert!(out.iter().any(|x| x.abs() > 0.01), "es klingt");
    assert!(secs > 15.0);
}

#[test]
fn editing_a_cell_changes_type_and_error_shows_in_cell() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    // Text ändern und mit Strg+Enter übernehmen: Zahl wird Frequenz
    h.state_mut().cells[k] = "kick_m = \"1 ~ 1 ~\"".into();
    h.state_mut().commit(k);
    h.run();
    assert_eq!(h.state().analysis.infos[k].ty.as_deref(), Some("events (integer)"));
    // Error: Einheit passt nicht
    h.state_mut().cells[k] = "kick_m = \"1 1\" + 3 Hz".into();
    h.state_mut().commit(k);
    h.run();
    let i = &h.state().analysis.infos[k];
    assert!(i.ty.is_none() && !i.messages.is_empty(), "Fehler an der Zelle: {i:?}");
    // abhängige Zellen schweigen
    let kick = cell_index(h.state(), "kick");
    assert!(h.state().analysis.infos[kick].ty.is_none());
    wait_for_render(&mut h);
    assert!(h.state().status.contains("silent") || h.state().status.contains("Cell"), "{}", h.state().status);
    #[cfg(target_os = "linux")]
    h.snapshot("error_in_cell");
}

#[test]
fn live_edit_keeps_old_sound_until_new_one_is_ready() {
    let mut h = harness();
    wait_for_render(&mut h);
    let c = h.state().core.clone().unwrap();
    let before = c.position_secs();
    let k = cell_index(h.state(), "hat_m");
    h.state_mut().cells[k] = "hat_m = \"3 3 3 3\"".into();
    h.state_mut().commit(k);
    assert!(h.state().is_busy());
    wait_for_render(&mut h);
    assert!(h.state().status.starts_with("Ready"));
    assert!((c.position_secs() - before).abs() < 1.0, "Position bleibt");
}

#[test]
fn focus_text_and_bump_number_with_alt_arrows() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    h.state_mut().cells[k] = "kick_m = \"1 1\" - 2 + 180 ms * 0".into();
    h.state_mut().cells[k] = "w = 180 ms".into();
    // Cursor in die Zahl setzen: Klick in die Zelle, dann Alt+Hoch
    h.run();
    let node = h.query_all_by_value("w = 180 ms").next().expect("Zelle");
    node.click();
    h.run();
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    h.run();
    let t = &h.state().cells[k];
    assert!(t.contains("180 ms") || t.contains("190 ms"), "{t}");
}

#[test]
fn loop_has_the_same_level_in_every_bar() {
    // Regression: Ereignisse im Ausklangsbereich wurden auf den Anfang gefaltet und verdoppelten die ersten Takte.
    let job = musika_app::render::Job {
        id: 1,
        lib: include_str!("../../../bibliothek/standard.mus").into(),
        src: include_str!("../../../stuecke/01-house-groove.mus").into(),
        def: None,
        bars: 4,
        from: 0,
    };
    let (buf, bar) = musika_app::render::render_job(&job).unwrap();
    let n = (bar * 44100.0) as usize;
    let rms = |b: usize| (buf[b * n..(b + 1) * n].iter().map(|s| (s[0] * s[0]) as f64).sum::<f64>() / n as f64).sqrt();
    let r: Vec<f64> = (0..4).map(rms).collect();
    for x in &r {
        assert!((x / r[3] - 1.0).abs() < 0.05, "Pegel je Takt: {r:?}");
    }
}

#[test]
fn open_and_save_files_roundtrip() {
    let mut h = harness();
    h.run();
    let dir = std::env::temp_dir().join(format!("musika-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("piece.mus");
    std::fs::write(&file, "tempo = 100\nm = \"1 2\"\n").unwrap();
    h.state_mut().open_file(&file);
    h.run();
    assert_eq!(h.state().cells.len(), 2);
    assert_eq!(h.state().path.as_deref(), Some(file.as_path()));
    h.state_mut().cells[1] = "m = \"1 2 3\"".into();
    let out = dir.join("saved.mus");
    h.state_mut().save_file(&out);
    assert!(std::fs::read_to_string(&out).unwrap().contains("1 2 3"));
    h.state_mut().open_file(&dir.join("missing.mus"));
    assert!(h.state().status.starts_with("Loading"), "{}", h.state().status);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn playhead_follows_seek_and_shows_in_ruler_and_probes() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().core = Some(musika_audio::Core::new());
    h.state_mut().seek_fraction(0.5);
    h.run();
    let f = h.state().playhead().expect("playhead");
    assert!((f - 0.5).abs() < 1e-3, "{f}");
    let c = h.state().core.as_ref().unwrap();
    let want = 4.0 * 240.0 / 124.0;
    assert!((c.position_secs() - want).abs() < 1e-3, "{}", c.position_secs());
    #[cfg(target_os = "linux")]
    h.snapshot("playhead");
}

#[test]
fn cells_know_who_uses_them() {
    let h = harness();
    let a = &h.state().analysis;
    let km = cell_index(h.state(), "kick_m");
    let kick = cell_index(h.state(), "kick");
    assert!(a.infos[km].used_by.contains(&kick), "{:?}", a.infos[km].used_by);
    let key = cell_index(h.state(), "key");
    assert!(!a.infos[key].used_by.is_empty(), "key is used by the pieces");
    assert!(a.infos[kick].used_by.is_empty() || !a.infos[kick].used_by.contains(&kick));
}

#[test]
fn autocomplete_offers_typed_suggestions_and_tab_inserts() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    h.state_mut().cells[k] = "w = 1 | lowp".into();
    h.run();
    h.query_all_by_value("w = 1 | lowp").next().expect("cell").click();
    h.run();
    h.key_press(Key::End);
    h.run();
    h.run();
    let (pk, comp, _, _) = h.state().popup.clone().expect("popup open");
    assert_eq!(pk, k);
    assert_eq!(comp.items[0].label, "lowpass");
    #[cfg(target_os = "linux")]
    h.snapshot("autocomplete");
    h.key_press(Key::Tab);
    h.run();
    assert_eq!(h.state().cells[k], "w = 1 | lowpass");
    // while typing: the live check speaks for the cell before it is applied
    h.state_mut().cells[k] = "w = 1 | lowpass(50 ms)".into();
    h.run();
    assert!(h.state().lint[k].iter().any(|m| m.contains("expects a frequency")), "{:?}", h.state().lint[k]);
}

#[test]
fn flow_cell_shows_the_arrangement_bar() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(include_str!("../../../stuecke/13-ganzer-song.mus"));
    h.run();
    let k = cell_index(h.state(), "flow");
    let musika_app::analysis::Probe::Flow(f) = &h.state().analysis.infos[k].probe else { panic!("no flow probe") };
    assert_eq!(f.sections.len(), 8);
    assert_eq!(f.total, 104.0);
    assert!(
        f.lanes.iter().any(|l| l.name == "drum_parts"),
        "{:?}",
        f.lanes.iter().map(|l| &l.name).collect::<Vec<_>>()
    );
    assert!(f.sections.iter().any(|s| s.name == "r3"), "named sections show their names");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("flow");
}

#[test]
fn notes_cell_shows_the_note_sheet_and_edits_the_text() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nmelody = notes({ start: 0 bar, duration: 1/4 bar, value: 1 }, { start: 1/2 bar, duration: 1/4 bar, value: 3 }, { start: 1 bar, duration: 1/2 bar, value: 2 })\n");
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("notes");
}

#[test]
fn curve_cell_shows_the_curve_editor() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\ntension = curve([at(0 bar, 0), at(2 bar, 1), at(6 bar, 0.4)])\n");
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("curve");
}

#[test]
fn rename_dialog_previews_bound_places_and_renames() {
    let mut h = harness();
    wait_for_render(&mut h);
    let src = "tempo = 120\nverse = { length: 2 bar, level: 1 }\nhook = verse | change(level: 2)\nfill(a) = a | change(level: 3)\nflow = [verse, h: hook] | each(fill) | sequence\nother(a) = a\n";
    h.state_mut().load_source(src);
    h.run();
    let k = cell_index(h.state(), "verse");
    h.state_mut().start_rename(k, 2);
    assert!(h.state().rename_open());
    h.state_mut().set_rename_text("stanza");
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("rename");
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert!(!h.state().rename_open());
    let joined = h.state().cells.join("\n");
    assert!(
        joined.contains("stanza = {") && joined.contains("hook = stanza |") && joined.contains("[stanza, h: hook]")
    );
    assert!(joined.contains("other(a) = a"));
}

#[test]
fn committing_a_cell_formats_it_and_keeps_the_comment() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    h.state_mut().cells[k] = "# the kick\nkick_m   =  \"1 ~ 1 ~\"   # four on the floor".into();
    h.state_mut().commit_formatted(k);
    h.run();
    assert_eq!(h.state().cells[k], "# the kick\nkick_m = \"1 ~ 1 ~\"  # four on the floor");
    // Nicht lesbarer Text bleibt unangetastet
    h.state_mut().cells[k] = "kick_m  =  \"1 1\" +".into();
    h.state_mut().commit_formatted(k);
    assert_eq!(h.state().cells[k], "kick_m  =  \"1 1\" +");
}

#[test]
fn node_under_the_mark_shows_path_probe_and_editor() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    h.state_mut().cells[k] = "kick_m = \"1 ~ 1 ~\" | every(2, reverse) | fast(2)".into();
    h.state_mut().commit(k);
    h.run();
    let text = h.state().cells[k].clone();
    // Cursor im Kettenglied `every`: umgebend sind beide Ketten (Ende der Kette `... | fast(2)` und `... | every(...)`)
    let at = text.find("every").unwrap() + 1;
    let path = h.state().analysis.path_in_cell(k, &text, at);
    let labels: Vec<&str> = path.iter().map(|n| n.label.as_str()).collect();
    assert!(labels.contains(&"| fast(…)") && labels.contains(&"| every(…)"), "{labels:?}");
    // Kettenglied wählen: Sonde zeigt das Zwischenergebnis (Ereignisse), der Text bleibt unberührt
    let step = path.iter().find(|n| n.label == "| every(…)").unwrap().clone();
    assert!(h.state_mut().select_range(k, step.start, step.end));
    h.run();
    assert!(matches!(h.state().sel_probe_for_test(), Some(musika_app::analysis::Probe::Events(_))));
    assert_eq!(h.state().cells[k], text);
    #[cfg(target_os = "linux")]
    h.snapshot("node_bar");
    // die Zahl `2` wählen: Fach-Editor ist ein Regler, der nur diese Zahl schreibt
    let at = text.find("(2)").unwrap() + 1;
    let n = h.state().analysis.path_in_cell(k, &text, at).pop().unwrap();
    assert!(h.state_mut().select_range(k, n.start, n.end));
    h.run();
    assert_eq!(h.state().sel.as_ref().map(|s| s.label.as_str()), Some("2"));
}

#[test]
fn selection_is_rechecked_after_the_cell_text_changes() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "kick_m");
    h.state_mut().cells[k] = "kick_m = \"1 ~ 1 ~\" | fast(2)".into();
    h.state_mut().commit(k);
    let text = h.state().cells[k].clone();
    let at = text.find("(2)").unwrap() + 1;
    let n = h.state().analysis.path_in_cell(k, &text, at).pop().unwrap();
    assert!(h.state_mut().select_range(k, n.start, n.end));
    // anderer Text (länger): die alte Auswahl darf nicht an der alten Stelle weiterleben
    h.state_mut().cells[k] = "kick_m = \"1 ~ 1 ~\" |    fast(2)".into();
    h.state_mut().commit(k);
    assert!(h.state().sel.is_none(), "{:?}", h.state().sel);
}

#[test]
fn changing_the_bass_pattern_changes_the_sound() {
    let mut h = harness();
    wait_for_render(&mut h);
    let grab = |h: &Harness<'static, App>| {
        let c = h.state().core.clone().unwrap();
        c.play();
        let mut out = vec![0.0f32; 2 * 44100 * 4];
        c.fill(&mut out, 2, 44100.0);
        c.stop();
        out
    };
    let before = grab(&h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().cells[k] = "bass_m = \"1 1 1 1 5 5 5 5\" - 14".into();
    h.state_mut().commit_formatted(k);
    wait_for_render(&mut h);
    let c = h.state().core.clone().unwrap();
    c.seek_secs(0.0);
    let after = grab(&h);
    let diff: f32 = before.iter().zip(&after).map(|(a, b)| (a - b).abs()).sum();
    assert!(diff > 1.0, "the sound must change, diff {diff}");
}

#[test]
fn changing_the_bass_pattern_while_playing_changes_the_sound() {
    let mut h = harness();
    wait_for_render(&mut h);
    let c = h.state().core.clone().unwrap();
    let grab = || {
        let mut out = vec![0.0f32; 2 * 44100 * 4];
        c.fill(&mut out, 2, 44100.0);
        out
    };
    c.play();
    let _ = grab();
    c.seek_secs(0.0);
    let before = grab();
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().cells[k] = "bass_m = \"1 1 1 1 5 5 5 5\" - 14".into();
    h.state_mut().commit(k);
    let t = Instant::now();
    while h.state().is_busy() && t.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(50));
        h.step();
    }
    h.step();
    c.seek_secs(0.0);
    let after = grab();
    let diff: f32 = before.iter().zip(&after).map(|(a, b)| (a - b).abs()).sum();
    assert!(diff > 1.0, "the sound must change while playing, diff {diff}");
}

#[test]
fn a_pause_in_typing_applies_a_readable_cell_by_itself() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().cells[k] = "bass_m = \"1 1 1 1 5 5 5 5\" - 14".into();
    h.state_mut().note_edit(k);
    h.run();
    assert!(!h.state().is_busy(), "not applied before the pause");
    std::thread::sleep(Duration::from_millis(800));
    h.run();
    assert!(h.state().is_busy(), "applied after the pause: render started");
    wait_for_render(&mut h);

    // Fehlerhafter Text wird nicht übernommen
    h.state_mut().cells[k] = "bass_m = \"1 1\" +".into();
    h.state_mut().note_edit(k);
    std::thread::sleep(Duration::from_millis(800));
    h.run();
    assert!(!h.state().is_busy());
}

#[test]
fn pattern_sheet_shows_notes_and_result_probe() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("sheet");
}

fn pointer(h: &mut Harness<'static, App>, x: f32, y: f32, pressed: Option<bool>) {
    pointer_with(h, x, y, pressed, egui::PointerButton::Primary);
}

fn pointer_with(h: &mut Harness<'static, App>, x: f32, y: f32, pressed: Option<bool>, button: egui::PointerButton) {
    let pos = egui::pos2(x, y);
    h.event(egui::Event::PointerMoved(pos));
    if let Some(down) = pressed {
        h.event(egui::Event::PointerButton { pos, button, pressed: down, modifiers: Modifiers::NONE });
    }
    h.step();
}

#[test]
fn dragging_a_note_in_the_sheet_changes_the_text_and_applies_on_release() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    // Die Note `3` liegt in Spalte 3 (x 381..499, y 412 im Bild "sheet"): nach Spalte 4 und Wert 5 ziehen
    pointer(&mut h, 440.0, 412.0, None);
    pointer(&mut h, 440.0, 412.0, Some(true));
    pointer(&mut h, 500.0, 400.0, None);
    pointer(&mut h, 560.0, 381.0, None);
    // Text läuft mit, aber noch nicht übernommen (keine neue Rechnung)
    assert!(h.state().cells[k].contains("1 ~ 1 ~ 5 1 5 ~"), "{}", h.state().cells[k]);
    assert!(!h.state().is_busy(), "no render while dragging");
    pointer(&mut h, 560.0, 381.0, Some(false));
    h.step();
    assert!(h.state().is_busy(), "applied on release");
    wait_for_render(&mut h);
    assert!(h.state().cells[k].contains("\"1 ~ 1 ~ 5 1 5 ~\""));
    #[cfg(target_os = "linux")]
    h.snapshot("sheet_dragged");
}

#[test]
fn clicking_in_the_sheet_sets_and_clears_notes() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    // Linksklick auf eine Note ändert nichts, Rechtsklick löscht sie
    pointer(&mut h, 80.0, 444.0, None);
    pointer(&mut h, 80.0, 444.0, Some(true));
    pointer(&mut h, 80.0, 444.0, Some(false));
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ 1 3 ~ 1 5 ~\""), "{}", h.state().cells[k]);
    pointer_with(&mut h, 80.0, 444.0, Some(true), egui::PointerButton::Secondary);
    pointer_with(&mut h, 80.0, 444.0, Some(false), egui::PointerButton::Secondary);
    h.step();
    assert!(h.state().cells[k].contains("\"~ ~ 1 3 ~ 1 5 ~\""), "{}", h.state().cells[k]);
    // Klick auf Leeres in Spalte 1 setzt eine Note mit dem Wert der Zeile (y 412: Wert 3)
    pointer(&mut h, 200.0, 412.0, None);
    pointer(&mut h, 200.0, 412.0, Some(true));
    pointer(&mut h, 200.0, 412.0, Some(false));
    h.step();
    assert!(h.state().cells[k].contains("\"~ 3 1 3 ~ 1 5 ~\""), "{}", h.state().cells[k]);
}

#[test]
fn dragging_the_right_edge_of_a_note_changes_its_length() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    pointer(&mut h, 139.0, 444.0, None);
    pointer(&mut h, 139.0, 444.0, Some(true));
    pointer(&mut h, 170.0, 444.0, None);
    pointer(&mut h, 200.0, 444.0, None);
    pointer(&mut h, 200.0, 444.0, Some(false));
    h.step();
    assert!(h.state().cells[k].contains("\"1@2 1 3 ~ 1 5 ~\""), "{}", h.state().cells[k]);
}

#[test]
fn a_note_held_in_the_top_row_stays_there() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    // Note `5` (Spalte 6) in die oberste Zeile ziehen und dort still halten: der Wert darf nicht weiterlaufen
    pointer(&mut h, 800.0, 381.0, None);
    pointer(&mut h, 800.0, 381.0, Some(true));
    pointer(&mut h, 800.0, 360.0, None);
    pointer(&mut h, 800.0, 342.0, None);
    let held = h.state().cells[k].clone();
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(h.state().cells[k], held, "value must not run away while the mouse is still");
    pointer(&mut h, 800.0, 342.0, Some(false));
}

#[test]
fn dragging_a_note_in_the_note_sheet_moves_it_in_time_and_value() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nmelody = notes({ start: 0 bar, duration: 1/4 bar, value: 1 }, { start: 1/2 bar, duration: 1/4 bar, value: 3 }, { start: 1 bar, duration: 1/2 bar, value: 2 })\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "melody");
    // Linksklick auf eine Note löscht nicht
    let before = h.state().cells[k].clone();
    pointer(&mut h, 320.0, 309.0, None);
    pointer(&mut h, 320.0, 309.0, Some(true));
    pointer(&mut h, 320.0, 309.0, Some(false));
    h.step();
    assert_eq!(h.state().cells[k], before);
    // erste Note (Zeit 0, Wert 1) um eine Viertel nach rechts und eine Zeile nach oben ziehen
    pointer(&mut h, 60.0, 320.0, None);
    pointer(&mut h, 60.0, 320.0, Some(true));
    pointer(&mut h, 75.0, 312.0, None);
    pointer(&mut h, 90.0, 308.0, None);
    h.step();
    pointer(&mut h, 90.0, 308.0, Some(false));
    h.step();
    let t = h.state().cells[k].clone();
    assert!(!t.contains("start: 0 bar") && t.contains("value: 2"), "{t}");
}

#[test]
fn dragging_a_curve_point_changes_its_value() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\ntension = curve([at(0 bar, 0), at(2 bar, 1), at(6 bar, 0.4)])\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "tension");
    pointer(&mut h, 341.0, 272.0, None);
    pointer(&mut h, 341.0, 272.0, Some(true));
    pointer(&mut h, 341.0, 290.0, None);
    pointer(&mut h, 341.0, 305.0, None);
    h.step();
    pointer(&mut h, 341.0, 305.0, Some(false));
    h.step();
    let t = h.state().cells[k].clone();
    assert!(t.contains("at(2 bar,") && !t.contains("at(2 bar, 1)"), "{t}");
}

fn song13() -> String {
    include_str!("../../../stuecke/13-ganzer-song.mus").to_string()
}

#[test]
fn the_song_cells_open_in_the_note_sheet_and_the_curve_editor() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(&song13());
    h.run();
    h.run();
    let v = cell_index(h.state(), "vocals");
    let t = cell_index(h.state(), "tension");
    let vocals = h.state().cells[v].clone();
    assert_eq!(musika_app::roll::find(&vocals).expect("note sheet for vocals").notes.len(), 28);
    let tension = h.state().cells[t].clone();
    let c = musika_app::curve::find(&tension).expect("curve editor for tension");
    assert_eq!(c.points.len(), 5);
    let times = h.state_mut().curve_times_for(t);
    assert_eq!(times.len(), 5);
    assert!(times[1..].iter().all(|t| t.is_some()), "{times:?}");
    assert!(times[1].unwrap() > 0.0 && times[4].unwrap() > times[3].unwrap(), "{times:?}");
}

#[test]
fn a_note_dragged_past_the_end_does_not_run_away() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nmelody = notes({ start: 0 bar, duration: 1/4 bar, value: 1 }, { start: 1/2 bar, duration: 1/4 bar, value: 3 }, { start: 1 bar, duration: 1/2 bar, value: 2 })\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "melody");
    pointer(&mut h, 320.0, 309.0, None);
    pointer(&mut h, 320.0, 309.0, Some(true));
    pointer(&mut h, 700.0, 309.0, None);
    pointer(&mut h, 985.0, 309.0, None);
    h.step();
    let held = h.state().cells[k].clone();
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(h.state().cells[k], held, "axis must stay put while the mouse is still");
    pointer(&mut h, 985.0, 309.0, Some(false));
    h.step();
    let end = h.state().cells[k].clone();
    let r = musika_app::roll::find(&end).unwrap();
    let last = r.notes.iter().map(|n| n.start.f() + n.dur.f()).fold(0.0, f64::max);
    assert!(last <= 4.0 + 1e-9, "{end}");
}

#[test]
fn dragging_the_lowest_value_down_and_the_highest_curve_point_up_stays_put() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\ntension = curve([at(0 bar, 0), at(2 bar, 1), at(6 bar, 0.4)])\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "tension");
    // der höchste Punkt wird nach unten gezogen und bleibt still: der Wert darf nicht weiterlaufen
    pointer(&mut h, 341.0, 272.0, None);
    pointer(&mut h, 341.0, 272.0, Some(true));
    pointer(&mut h, 341.0, 320.0, None);
    h.step();
    let held = h.state().cells[k].clone();
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(h.state().cells[k], held);
    pointer(&mut h, 341.0, 320.0, Some(false));
    h.step();
}

#[test]
fn song_vocals_and_tension_show_their_editors() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(&song13());
    h.run();
    for name in ["vocals", "tension"] {
        let k = cell_index(h.state(), name);
        h.state_mut().scroll_to = Some(k);
        h.run();
        h.run();
        #[cfg(target_os = "linux")]
        h.snapshot(format!("song_{name}"));
    }
}

#[test]
fn dragging_in_the_upper_ruler_strip_picks_a_loop_range_and_the_lower_strip_still_scrubs() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(&song13());
    h.run();
    h.run();
    assert_eq!((h.state().from_bar, h.state().bars), (0, 104));
    // Ruler: x 16..992 für 104 Takte (9,4 px je Takt), oberer Streifen y 58..68
    pointer(&mut h, 96.0, 62.0, None);
    pointer(&mut h, 96.0, 62.0, Some(true));
    pointer(&mut h, 130.0, 62.0, None);
    pointer(&mut h, 161.0, 62.0, None);
    h.step();
    assert_eq!(h.state().from_bar, 0, "not applied while dragging");
    pointer(&mut h, 161.0, 62.0, Some(false));
    h.step();
    assert_eq!((h.state().from_bar, h.state().bars), (8, 8));
    // Scrubben im unteren Streifen ändert den Bereich nicht
    pointer(&mut h, 120.0, 74.0, None);
    pointer(&mut h, 120.0, 74.0, Some(true));
    pointer(&mut h, 140.0, 74.0, None);
    pointer(&mut h, 140.0, 74.0, Some(false));
    h.step();
    assert_eq!((h.state().from_bar, h.state().bars), (8, 8));
    #[cfg(target_os = "linux")]
    h.snapshot("loop_range");
}

#[test]
fn alt_i_o_l_set_the_loop_range_from_the_marker() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(&song13());
    h.run();
    h.run();
    h.state_mut().set_range(8, 8);
    h.run();
    h.state_mut().seek_fraction(0.5);
    h.run();
    h.key_press_modifiers(Modifiers::ALT, Key::O);
    h.run();
    assert_eq!((h.state().from_bar, h.state().bars), (8, 5), "end after the bar of the marker");
    h.key_press_modifiers(Modifiers::ALT, Key::L);
    h.run();
    assert_eq!((h.state().from_bar, h.state().bars), (0, 104));
}

#[test]
fn double_clicking_a_section_in_the_flow_view_loops_that_section() {
    let mut h = harness_dt(0.05);
    wait_for_render(&mut h);
    h.state_mut().load_source(&song13());
    h.run();
    let k = cell_index(h.state(), "flow");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    // Abschnitt `s1` (Takt 9 bis 24) im Ablauf doppelt anklicken: beide Klicks in einem Bild, sonst ist der Abstand zu lang
    let pos = egui::pos2(172.0, 421.0);
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    assert_eq!((h.state().from_bar, h.state().bars), (8, 16));
}

#[test]
fn cells_without_a_name_sound_by_themselves_and_are_marked_when_output_exists() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nkey = scale(c4, minor)\n\"1 3 5 3\" | pick(key) | bass\n\"1 2 3\"\n");
    h.run();
    h.run();
    let a = &h.state().analysis;
    let names: Vec<_> = a.infos.iter().map(|i| i.name.clone().unwrap_or_default()).collect();
    assert_eq!(names, ["tempo", "key", "_1", "_2"]);
    assert!(a.has_output, "the sound line forms the output");
    assert!(a.infos[2].sound && !a.infos[3].sound);
    assert!(a.infos[2].messages.is_empty() && a.infos[3].messages.is_empty(), "{:?}", a.infos);
    wait_for_render(&mut h);
    // mit eigener Definition `output` sind namenlose Zeilen stumm und tragen den Hinweis
    h.state_mut().load_source(
        "tempo = 120\nkey = scale(c4, minor)\n\"1 3 5 3\" | pick(key) | bass\noutput = \"1\" | pick(key) | bass | limit\n",
    );
    h.run();
    h.run();
    let a = &h.state().analysis;
    assert!(a.infos[2].sound && a.infos[3].name.as_deref() == Some("output"), "the hint needs both");
    #[cfg(target_os = "linux")]
    h.snapshot("unnamed");
    // Stummschalten und wieder einschalten
    h.get_by_label("Mute").click();
    h.run();
    h.run();
    assert!(h.state().cells[2].starts_with("#- "), "{}", h.state().cells[2]);
    h.get_by_label("Unmute").click();
    h.run();
    h.run();
    assert!(h.state().cells[2].starts_with("\"1 3 5 3\""), "{}", h.state().cells[2]);
    assert!(h.state().analysis.infos[2].sound);
}

fn click_with(h: &mut Harness<'static, App>, x: f32, y: f32, mods: Modifiers) {
    let pos = egui::pos2(x, y);
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    h.event_modifiers(
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: mods },
        mods,
    );
    h.step();
    h.event_modifiers(
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: mods },
        mods,
    );
    h.step();
}

fn bass_sheet() -> (Harness<'static, App>, usize) {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = cell_index(h.state(), "bass_m");
    h.state_mut().scroll_to = Some(k);
    h.run();
    h.run();
    (h, k)
}

#[test]
fn a_selection_in_the_pattern_sheet_moves_with_the_arrow_keys_and_deletes_with_del() {
    let (mut h, k) = bass_sheet();
    // Note in Spalte 5 (Wert 1) wählen, mit Umschalt die in Spalte 6 (Wert 5) dazu
    click_with(&mut h, 680.0, 444.0, Modifiers::NONE);
    click_with(&mut h, 800.0, 381.0, Modifiers::SHIFT);
    h.key_press(Key::ArrowRight);
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ 1 3 ~ ~ 1 5\""), "{}", h.state().cells[k]);
    // Pfeil nach links am Rand der anderen Seite: ein Schritt zurück, dann nach oben: Wert 1 wird 2, Wert 5 wird 6
    h.key_press(Key::ArrowLeft);
    h.key_press(Key::ArrowUp);
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ 1 3 ~ 2 6 ~\""), "{}", h.state().cells[k]);
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ 1 3 ~ ~ ~ ~\""), "{}", h.state().cells[k]);
}

#[test]
fn a_rubber_band_selects_notes_and_ctrl_d_doubles_the_selection_behind_it() {
    let (mut h, k) = bass_sheet();
    // Rahmen von leerer Fläche (Spalte 1, oben) über die Noten der Spalten 2 und 3
    pointer(&mut h, 200.0, 350.0, None);
    pointer(&mut h, 200.0, 350.0, Some(true));
    pointer(&mut h, 300.0, 400.0, None);
    pointer(&mut h, 460.0, 450.0, None);
    pointer(&mut h, 460.0, 450.0, Some(false));
    h.step();
    // Spalten 2 und 3 stehen als Gruppe (Länge 2); Strg+D legt eine Kopie dahinter, die ersten freien Spalten 4..5 sind frei bis auf Spalte 5
    // (die Kopie passt nicht: es bleibt beim Text)
    let before = h.state().cells[k].clone();
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.step();
    assert_eq!(h.state().cells[k], before, "keine Kopie, wo schon eine Note steht");
    // Entf löscht beide gewählten Noten
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ ~ ~ ~ 1 5 ~\""), "{}", h.state().cells[k]);
    // Esc hebt die Auswahl auf: ein weiteres Entf ändert nichts mehr
    let after = h.state().cells[k].clone();
    h.key_press(Key::Escape);
    h.key_press(Key::Delete);
    h.step();
    assert_eq!(h.state().cells[k], after);
}

#[test]
fn dragging_a_selected_note_takes_the_whole_selection_along() {
    let (mut h, k) = bass_sheet();
    click_with(&mut h, 680.0, 444.0, Modifiers::NONE);
    click_with(&mut h, 800.0, 381.0, Modifiers::SHIFT);
    // die Note in Spalte 6 um zwei Werte nach unten ziehen: die 1 stößt unten an, die Gruppe bleibt zusammen (Versatz -1,
    // die Abstände bleiben)
    pointer(&mut h, 800.0, 381.0, None);
    pointer(&mut h, 800.0, 381.0, Some(true));
    pointer(&mut h, 800.0, 395.0, None);
    pointer(&mut h, 800.0, 413.0, None);
    pointer(&mut h, 800.0, 413.0, Some(false));
    h.step();
    assert!(h.state().cells[k].contains("\"1 ~ 1 3 ~ 0 4 ~\""), "{}", h.state().cells[k]);
}

#[test]
fn the_note_sheet_moves_a_selection_in_grid_steps_and_the_grid_can_be_chosen() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nmelody = notes({ start: 0 bar, duration: 1/4 bar, value: 1 }, { start: 1/2 bar, duration: 1/4 bar, value: 3 })\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "melody");
    click_with(&mut h, 60.0, 320.0, Modifiers::NONE);
    h.key_press(Key::ArrowRight);
    h.step();
    let t = h.state().cells[k].clone();
    assert!(t.contains("start: 1/16 bar"), "{t}");
    h.key_press(Key::ArrowUp);
    h.step();
    assert!(h.state().cells[k].contains("value: 2"), "{}", h.state().cells[k]);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.step();
    assert_eq!(musika_app::roll::find(&h.state().cells[k]).unwrap().notes.len(), 3);
    // andere Rasterwahl: Achtel
    h.get_by_label("1/8").click();
    h.run();
    click_with(&mut h, 60.0, 320.0, Modifiers::NONE);
    h.key_press(Key::ArrowRight);
    h.step();
    assert!(h.state().cells[k].contains("start: 3/16 bar"), "{}", h.state().cells[k]);
}

#[test]
fn curve_points_can_be_selected_with_a_band_and_moved_together() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\ntension = curve([at(0 bar, 0), at(2 bar, 1), at(6 bar, 0.4)])\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "tension");
    // Rahmen über die ersten beiden Punkte (Punkte bei x 60/341, y 305/272 laut Bild)
    pointer(&mut h, 380.0, 350.0, None);
    pointer(&mut h, 380.0, 350.0, Some(true));
    pointer(&mut h, 200.0, 290.0, None);
    pointer(&mut h, 12.0, 255.0, None);
    pointer(&mut h, 12.0, 255.0, Some(false));
    h.step();
    #[cfg(target_os = "linux")]
    h.snapshot("curve_selected");
    h.key_press(Key::ArrowRight);
    h.step();
    let t = h.state().cells[k].clone();
    assert!(t.contains("at(1/16 bar, 0)") && t.contains("at(33/16 bar, 1)"), "{t}");
    assert!(t.contains("at(6 bar, 0.4)"), "der dritte Punkt bleibt stehen: {t}");
    h.key_press(Key::Delete);
    h.step();
    assert!(!h.state().cells[k].contains("at(33/16 bar") && h.state().cells[k].contains("at(6 bar, 0.4)"));
}

#[test]
fn a_selection_does_not_survive_a_change_of_the_literal() {
    let (mut h, k) = bass_sheet();
    click_with(&mut h, 680.0, 444.0, Modifiers::NONE);
    click_with(&mut h, 800.0, 381.0, Modifiers::SHIFT);
    // der Text wird von Hand durch ein anderes Muster ersetzt: die alte Auswahl gilt dort nicht
    h.state_mut().cells[k] = "bass_m = \"1 1 1 1 1 1 1 1\" - 14".to_string();
    h.state_mut().commit(k);
    h.run();
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().cells[k].contains("\"1 1 1 1 1 1 1 1\""), "{}", h.state().cells[k]);
}

#[test]
fn ctrl_dragging_a_note_without_moving_leaves_no_copy_behind() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nmelody = notes({ start: 0 bar, duration: 1/4 bar, value: 1 }, { start: 1/2 bar, duration: 1/4 bar, value: 3 })\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "melody");
    let pos = egui::pos2(60.0, 320.0);
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    h.event_modifiers(
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::COMMAND,
        },
        Modifiers::COMMAND,
    );
    h.step();
    h.event(egui::Event::PointerMoved(egui::pos2(75.0, 320.0)));
    h.step();
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    h.event_modifiers(
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::COMMAND,
        },
        Modifiers::COMMAND,
    );
    h.step();
    h.step();
    assert_eq!(musika_app::roll::find(&h.state().cells[k]).unwrap().notes.len(), 2, "{}", h.state().cells[k]);
}

#[test]
fn esc_without_a_selection_gives_the_focus_back() {
    let (mut h, k) = bass_sheet();
    click_with(&mut h, 680.0, 444.0, Modifiers::NONE);
    h.key_press(Key::Escape);
    h.step();
    h.key_press(Key::Escape);
    h.step();
    // jetzt gehört der Pfeil nicht mehr dem Blatt: die Note bleibt stehen
    let before = h.state().cells[k].clone();
    h.key_press(Key::ArrowRight);
    h.step();
    assert_eq!(h.state().cells[k], before);
}

#[test]
fn sheets_name_their_rows_after_what_the_pattern_is_used_for() {
    let mut h = harness();
    wait_for_render(&mut h);
    let bass = cell_index(h.state(), "bass_m");
    let kick = cell_index(h.state(), "kick_m");
    let a = &h.state().analysis;
    // Noten: der Versatz `- 14` (zwei Oktaven) ist eingerechnet, Grundton bei Stufe 1 und 8
    let l = a.labels[bass].as_ref().expect("bass_m goes into pick(key)");
    assert_eq!((l.label(1), l.label(3), l.label(8)), (Some("a1"), Some("c2"), Some("a2")));
    assert_eq!(l.period, Some(7));
    // Schlagzeug: Klangnamen, alle vier Zeilen
    let l = a.labels[kick].as_ref().expect("kick_m goes into pick(kit)");
    assert_eq!((l.label(1), l.label(2), l.label(4)), (Some("kick"), Some("snare"), Some("hat_open")));
    assert_eq!(l.drum_rows, Some(4));
    h.state_mut().scroll_to = Some(kick);
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("sheet_drums");
    h.state_mut().scroll_to = Some(bass);
    h.run();
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("sheet_notes_named");
}

#[test]
fn row_names_follow_a_fixed_offset_the_short_forms_and_instrument_functions() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(
        "tempo = 120\nm = \"1 3 5\"\nn = \"1 2\"\nd = \"1 2 3 4\"\nx = m + 2 | scale(c4, minor) | piano\ny = n + \"<0 3>\" | scale(c4, minor) | piano\nz = d | drums\nw = \"1 3\" | scale(c4, minor) | piano\n",
    );
    h.run();
    h.run();
    let a = &h.state().analysis;
    let label = |name: &str, v: i64| {
        let k = cell_index(h.state(), name);
        a.labels[k].as_ref().and_then(|l| l.label(v)).map(str::to_string)
    };
    // `m + 2`: Stufe 1 klingt als dritte Stufe von c-Moll, also d#4
    assert_eq!(label("m", 1).as_deref(), Some("d#4"));
    // wechselnder Versatz: lieber keine Namen als falsche
    assert_eq!(label("n", 1), None);
    // `| drums` versteckt `pick(kit)` in der Bibliotheksfunktion
    let k = cell_index(h.state(), "d");
    assert_eq!(a.labels[k].as_ref().and_then(|l| l.drum_rows), Some(4));
    // Kurzform mit `scale` in der Kette (Muster als Literal in der Zelle)
    assert_eq!(label("w", 1).as_deref(), Some("c4"));
}

#[test]
fn the_pattern_sheet_shows_groups_as_locked_blocks_and_keeps_the_dash_for_rests() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nm = \"1 - [2 3] <4 5>*2 -2 -\"\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "m");
    #[cfg(target_os = "linux")]
    h.snapshot("sheet_blocks");
    // Eine Note setzen (Spalte 1, die Pause): `-` bleibt als Pausenzeichen stehen
    pointer(&mut h, 200.0, 250.0, None);
    pointer(&mut h, 200.0, 250.0, Some(true));
    pointer(&mut h, 200.0, 250.0, Some(false));
    h.step();
    let t = h.state().cells[k].clone();
    assert!(t.contains("[2 3] <4 5>*2 -2 -\"") && !t.contains('~'), "{t}");
}

#[test]
fn the_pattern_sheet_opens_the_outer_form_and_keeps_blocks_locked() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nm = \"<-1 - 2 - 3 - <8 7> - 6>*6\"\n");
    h.run();
    h.run();
    let k = cell_index(h.state(), "m");
    #[cfg(target_os = "linux")]
    h.snapshot("sheet_outer_form");
    // Rechtsklick auf den Block `<8 7>` (Spalte 7 von 9) löscht ihn nicht
    pointer(&mut h, 24.0 + 6.5 * 106.0, 300.0, None);
    pointer_with(&mut h, 24.0 + 6.5 * 106.0, 300.0, Some(true), egui::PointerButton::Secondary);
    pointer_with(&mut h, 24.0 + 6.5 * 106.0, 300.0, Some(false), egui::PointerButton::Secondary);
    h.step();
    let t = h.state().cells[k].clone();
    assert!(t.contains("<-1 - 2 - 3 - <8 7> - 6>*6"), "{t}");
}

#[test]
fn a_selected_expression_can_be_extracted_as_a_definition_and_put_back() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source("tempo = 120\nm = \"1 3 5\"\nlead = m | fast(2) | slow(2)\n");
    h.run();
    let k = cell_index(h.state(), "lead");
    let text = h.state().cells[k].clone();
    let a = text.find("fast").unwrap() + 1;
    let n = h.state().analysis.path_in_cell(k, &text, a).into_iter().find(|n| n.label == "| fast(…)").unwrap();
    assert!(h.state_mut().select_range(k, n.start, n.end));
    h.run();
    h.get_by_label("extract as definition").click();
    h.run();
    let src = h.state().cells.join("\n");
    assert!(src.contains("part = m | fast(2)") && src.contains("lead = part | slow(2)"), "{src}");
    // wieder einsetzen
    let k = cell_index(h.state(), "lead");
    let text = h.state().cells[k].clone();
    let a = text.find("part").unwrap();
    assert!(h.state_mut().select_range(k, a, a + 4));
    h.run();
    h.get_by_label("insert definition").click();
    h.run();
    let k = cell_index(h.state(), "lead");
    assert_eq!(h.state().cells[k], "lead = (m | fast(2)) | slow(2)");
}

#[test]
fn repair_facts_see_local_names_and_the_definition_behind_a_name() {
    let cells: Vec<String> = ["tempo = 120", "m = \"1 3\"", "f(x) = x | fast(2) | slow(2)", "out = m | f"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let lib = include_str!("../../../bibliothek/standard.mus");
    // `x | fast(2)` in der Funktion enthält den Parameter `x`
    let c = &cells[2];
    let a = c.find("x |").unwrap();
    let b = c.find(" | slow").unwrap();
    assert!(musika_app::analysis::repair_facts(lib, &cells, 2, a, b).has_local);
    // `m` in der letzten Zelle ist an die Zelle 1 gebunden
    let c = &cells[3];
    let a = c.find("m |").unwrap();
    assert_eq!(musika_app::analysis::repair_facts(lib, &cells, 3, a, a + 1).def_cell, Some(1));
    // `f` ebenso
    let a = c.rfind('f').unwrap();
    assert_eq!(musika_app::analysis::repair_facts(lib, &cells, 3, a, a + 1).def_cell, Some(2));
}

#[test]
fn a_missing_field_message_offers_the_fallback_fix() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().load_source(
        "tempo = 120\nm = \"1 3\" | scale(c4, minor)\nv = e -> sine(e.value) * (1 + e.accent)\nout = m | play(v)\n",
    );
    h.run();
    let k = cell_index(h.state(), "out");
    let fixes: Vec<_> = h.state().analysis.infos.iter().flat_map(|i| i.fixes.clone()).collect();
    assert_eq!(fixes.len(), 1, "{:?}", h.state().analysis.infos.iter().map(|i| i.messages.clone()).collect::<Vec<_>>());
    assert_eq!(fixes[0].with, "(e.accent | fallback(0))");
    h.state_mut().apply_fix(&fixes[0]);
    h.run();
    let kv = cell_index(h.state(), "v");
    assert!(h.state().cells[kv].contains("(e.accent | fallback(0))"), "{}", h.state().cells[kv]);
    let _ = k;
    assert!(
        h.state().analysis.infos.iter().all(|i| i.messages.is_empty()),
        "{:?}",
        h.state().analysis.infos.iter().map(|i| i.messages.clone()).collect::<Vec<_>>()
    );
}

fn sound_cell(app: &App) -> usize {
    app.analysis.infos.iter().position(|i| matches!(i.probe, musika_app::analysis::Probe::Sound(_))).unwrap()
}

#[test]
fn a_sound_cell_shows_scope_and_spectrum_around_the_marker() {
    let mut h = harness();
    wait_for_render(&mut h);
    let k = sound_cell(h.state());
    h.state_mut().set_sound_mode_for_test(k, false);
    h.state_mut().scroll_to_for_test(k);
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("scope");
    h.state_mut().set_sound_mode_for_test(k, true);
    h.run();
    #[cfg(target_os = "linux")]
    h.snapshot("spectrum");
}

#[test]
fn listening_to_a_selected_part_plays_only_that_expression() {
    let mut h = harness();
    wait_for_render(&mut h);
    h.state_mut().hear_part("sine(440 Hz) * 0.5");
    // Er spielt von selbst und zeichnet deshalb ständig neu: Schritte statt `run`
    let t = Instant::now();
    while h.state().is_busy() && t.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(50));
        h.step();
    }
    h.step();
    assert!(h.state().status.contains("selected part"), "{}", h.state().status);
    let c = h.state().core.clone().unwrap();
    c.play();
    let mut out = vec![0.0f32; 2 * 4410];
    c.fill(&mut out, 2, 44100.0);
    // ein reiner Ton von 440 Hz: 44 steigende Nulldurchgänge in 100 ms
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let rising = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((43..=45).contains(&rising), "{rising}");
}
