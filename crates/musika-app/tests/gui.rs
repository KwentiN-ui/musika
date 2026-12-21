//! Bedienabläufe und Bildvergleiche (Software-Renderer). Bildvergleiche nur auf Linux.
use egui::{Key, Vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use musika_app::App;
use musika_core::{Expr, Id, Source, Tile, TileKind, Value};

fn harness() -> Harness<'static, App> {
    Harness::builder()
        .with_accessibility_check(false)
        .with_size(Vec2::new(1100.0, 720.0))
        .build_ui_state(|ui, app| app.ui(ui), App::new(false))
}

fn tile_values(app: &App) -> Vec<Option<i32>> {
    fn first(e: &Expr) -> Option<Tile> {
        match e {
            Expr::Source { source: Source::Tiles(t), .. } => Some(t.root.clone()),
            Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find_map(|x| first(&x.content)),
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| first(x)),
            _ => None,
        }
    }
    fn leaves(t: &Tile, out: &mut Vec<Option<i32>>) {
        match &t.kind {
            TileKind::Rest => out.push(None),
            TileKind::Value { value: Value::Degree(d), .. } => out.push(Some(*d)),
            TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) => k.iter().for_each(|c| leaves(c, out)),
            _ => {}
        }
    }
    let p = app.project();
    let root = first(&p.binding(p.tracks[0]).unwrap().expr).unwrap();
    let mut v = vec![];
    leaves(&root, &mut v);
    v
}

fn tile_ids(app: &App) -> Vec<Id<Tile>> {
    let p = app.project();
    fn first(e: &Expr) -> Option<Tile> {
        match e {
            Expr::Source { source: Source::Tiles(t), .. } => Some(t.root.clone()),
            Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find_map(|x| first(&x.content)),
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| first(x)),
            _ => None,
        }
    }
    let root = first(&p.binding(p.tracks[0]).unwrap().expr).unwrap();
    let TileKind::Seq(k) = root.kind else { panic!() };
    k.iter().map(|t| t.id).collect()
}

#[test]
fn startup_screen() {
    let mut h = harness();
    h.run();
    assert_eq!(tile_values(h.state()), vec![Some(1), Some(3), Some(5), Some(3)]);
    assert!(h.state().checked.diagnostics().is_empty());
    #[cfg(target_os = "linux")]
    h.snapshot("startup");
}

#[test]
fn edit_tile_by_keyboard_and_undo() {
    let mut h = harness();
    h.run();
    let ids = tile_ids(h.state());
    h.state_mut().tile = Some(ids[1]);
    h.run();
    h.key_press(Key::Num6);
    h.run();
    assert_eq!(tile_values(h.state())[1], Some(6));
    h.key_press(Key::S);
    h.run();
    assert_eq!(tile_values(h.state()).len(), 5, "Teilen");
    #[cfg(target_os = "linux")]
    h.snapshot("tile_edited");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    h.run();
    assert_eq!(tile_values(h.state()), vec![Some(1), Some(3), Some(5), Some(3)], "zweimal rückgängig");
}

#[test]
fn number_field_edit_changes_project_and_buttons_work() {
    let mut h = harness();
    h.run();
    h.get_by_label("Rückgängig").click();
    h.run(); // nichts zu tun, darf nicht abstürzen
    assert!(!h.state().history.can_undo());
    let ids = tile_ids(h.state());
    h.state_mut().tile = Some(ids[0]);
    h.run();
    h.get_by_label("Wechsel").click();
    h.run();
    h.get_by_label("Rückgängig").click();
    h.run();
    assert_eq!(tile_values(h.state()).len(), 4);
}

fn click_at(h: &mut Harness<'static, App>, pos: egui::Pos2) {
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run();
    }
}

#[test]
fn timeline_drag_moves_entry_and_tile_click_selects() {
    let mut h = harness();
    h.run();
    // Kachel anklicken (zweite Kachel im Editor, Mitte)
    click_at(&mut h, egui::pos2(420.0, 540.0));
    assert!(h.state().tile.is_some(), "Klick wählt Kachel");
    // Eintrag um einen Takt nach rechts ziehen (~108 px)
    let from = egui::pos2(200.0, 107.0);
    h.hover_at(from);
    h.run();
    h.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    for dx in [40.0, 80.0, 108.0] {
        h.hover_at(egui::pos2(200.0 + dx, 107.0));
        h.run();
    }
    h.event(egui::Event::PointerButton {
        pos: egui::pos2(308.0, 107.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    let start = {
        let p = h.state().project();
        let e = h.state().entry.unwrap();
        musika_app::app::find_entry(p, e).unwrap().0.start
    };
    assert_eq!(start, num_rational::Ratio::from_integer(1), "um einen Takt verschoben");
    // Ziehen ist ein einziger Undo-Schritt
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    h.run();
    let start = {
        let p = h.state().project();
        musika_app::app::find_entry(p, h.state().entry.unwrap()).unwrap().0.start
    };
    assert_eq!(start, num_rational::Ratio::from_integer(0));
    #[cfg(target_os = "linux")]
    h.snapshot("after_undo");
}

fn right_click_at(h: &mut Harness<'static, App>, pos: egui::Pos2, mods: egui::Modifiers) {
    h.hover_at(pos);
    h.run();
    for pressed in [true, false] {
        h.event_modifiers(
            egui::Event::PointerButton { pos, button: egui::PointerButton::Secondary, pressed, modifiers: mods },
            mods,
        );
        // Einzelne Schritte: ein Klick darf nicht länger als `max_click_duration` dauern.
        h.step();
    }
    h.run();
}

#[test]
fn right_click_marks_loop_range() {
    let t = |n| num_rational::Ratio::from_integer(n);
    let mut h = harness();
    h.run();
    // Ohne Markierung: ganzer Song (Takt 0 bis 8)
    assert_eq!(h.state().loop_range(), Some((t(0), t(8))));
    // Zweiter Eintrag liegt bei Takt 5..8 (x ~ 450..870)
    right_click_at(&mut h, egui::pos2(650.0, 107.0), egui::Modifiers::NONE);
    assert_eq!(h.state().loop_range(), Some((t(4), t(8))));
    // Shift + Rechtsklick fügt den ersten hinzu: Bereich über beide
    right_click_at(&mut h, egui::pos2(200.0, 107.0), egui::Modifiers::SHIFT);
    assert_eq!(h.state().loop_sel.len(), 2);
    assert_eq!(h.state().loop_range(), Some((t(0), t(8))));
    // Rechtsklick auf den ersten allein
    right_click_at(&mut h, egui::pos2(200.0, 107.0), egui::Modifiers::NONE);
    assert_eq!(h.state().loop_range(), Some((t(0), t(4))));
    #[cfg(target_os = "linux")]
    h.snapshot("loop_marked");
    // Rechtsklick ins Leere hebt die Markierung auf
    right_click_at(&mut h, egui::pos2(1000.0, 110.0), egui::Modifiers::NONE);
    assert!(h.state().loop_sel.is_empty());
    assert_eq!(h.state().loop_range(), Some((t(0), t(8))));
}
