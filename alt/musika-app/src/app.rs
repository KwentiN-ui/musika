use crate::chain::{self, Cmds};
use crate::tile_editor::{self, BoxKind};
use crate::timeline::{self, EntryModel};
use egui::{Key, Ui};
use musika_audio::Engine;
use musika_core::command::Container;
use musika_core::{
    check, Binding, CheckedProject, Command, Entry, Expr, History, Id, Key as MKey, Project, Scale, Source, Span, Tile,
    TileKind, Tiles, Time,
};
use num_rational::Ratio;
use std::sync::Arc;

pub struct App {
    pub history: History,
    pub checked: CheckedProject,
    pub entry: Option<Id<Entry>>,
    pub tile: Option<Id<Tile>>,
    pub engine: Option<Engine>,
    pub engine_error: Option<String>,
    pub playing: bool,
    /// Per Rechtsklick markierte Einträge: der Loop läuft über deren Bereich (leer = ganzer Song).
    pub loop_sel: Vec<Id<Entry>>,
    last_loop: Option<Option<(Time, Time)>>,
    dirty_plan: bool,
}

/// Findet Eintrag und dessen Kacheln (nur direkte Kachel-Inhalte).
pub fn find_entry(p: &Project, id: Id<Entry>) -> Option<(Entry, Option<Tiles>)> {
    fn go(e: &Expr, id: Id<Entry>) -> Option<(Entry, Option<Tiles>)> {
        match e {
            Expr::Source { source: Source::Arrangement(a), .. } => a.entries.iter().find(|x| x.id == id).map(|x| {
                let t = match &*x.content {
                    Expr::Source { source: Source::Tiles(t), .. } => Some(t.clone()),
                    _ => None,
                };
                (x.clone(), t)
            }),
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| go(x, id)),
            _ => None,
        }
    }
    p.bindings.iter().find_map(|b| go(&b.expr, id))
}

fn entries_of(p: &Project, track: Id<Binding>) -> Vec<Entry> {
    chain::chain_of(p, track)
        .into_iter()
        .find_map(|e| match e {
            Expr::Source { source: Source::Arrangement(a), .. } => Some(a.entries.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn number_of(p: &Project, id: Id<Binding>) -> (Option<musika_core::Id<musika_core::SourceNode>>, f64) {
    match p.binding(id).map(|b| &*b.expr) {
        Some(Expr::Source { id, source: Source::Number(v, _) }) => (Some(*id), *v),
        _ => (None, 0.0),
    }
}

fn key_of(p: &Project) -> (Option<musika_core::Id<musika_core::SourceNode>>, MKey) {
    match p.binding(p.key).map(|b| &*b.expr) {
        Some(Expr::Source { id, source: Source::List(musika_core::List::Scale(k)) }) => (Some(*id), *k),
        _ => (None, MKey { root: 0, scale: Scale::Major }),
    }
}

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "H"];

impl App {
    pub fn new(with_audio: bool) -> App {
        let history = History::new(Project::startup());
        let checked = check(history.current());
        let (engine, engine_error) = if with_audio {
            match Engine::start() {
                Ok(e) => (Some(e), None),
                Err(e) => (None, Some(e)),
            }
        } else {
            (None, None)
        };
        let mut app = App {
            history,
            checked,
            entry: None,
            tile: None,
            engine,
            engine_error,
            playing: false,
            loop_sel: vec![],
            last_loop: None,
            dirty_plan: true,
        };
        app.select_first_entry();
        app.sync_plan();
        app
    }

    pub fn project(&self) -> &Arc<Project> {
        self.history.current()
    }

    fn track(&self) -> Option<Id<Binding>> {
        self.project().tracks.first().copied()
    }

    fn select_first_entry(&mut self) {
        let p = self.history.current().clone();
        let valid = self.entry.is_some_and(|e| find_entry(&p, e).is_some());
        if !valid {
            self.entry = self.track().and_then(|t| entries_of(&p, t).first().map(|e| e.id));
            self.tile = None;
        }
    }

    /// Nach jeder Änderung: prüfen, kompilieren, Plan an den Audio-Thread schicken.
    fn sync_plan(&mut self) {
        self.checked = check(self.history.current());
        self.select_first_entry();
        if let Some(e) = &mut self.engine {
            e.control.send_plan(musika_eval::compile(&self.checked));
        }
        self.dirty_plan = false;
    }

    /// Loop-Bereich in Takten: Hülle der markierten Einträge, sonst der ganze Song.
    pub fn loop_range(&self) -> Option<(Time, Time)> {
        let p = self.project();
        let all = self.track().map(|t| entries_of(p, t)).unwrap_or_default();
        let marked: Vec<_> = all.iter().filter(|e| self.loop_sel.contains(&e.id)).collect();
        let used: Vec<_> = if marked.is_empty() { all.iter().collect() } else { marked };
        let start = used.iter().map(|e| e.start).min()?;
        let end = used.iter().map(|e| e.start + e.length).max()?;
        Some((start, end))
    }

    fn sync_loop(&mut self) {
        let range = self.loop_range();
        if self.last_loop != Some(range) {
            if let Some(e) = &mut self.engine {
                e.control.set_loop(range);
            }
            self.last_loop = Some(range);
        }
    }

    pub fn apply(&mut self, cmds: Cmds) {
        let mut changed = false;
        for (c, key) in cmds {
            changed |= self.history.apply(&c, key).is_ok();
        }
        if changed {
            self.sync_plan();
        }
    }

    pub fn undo(&mut self) {
        if self.history.undo() {
            self.sync_plan();
        }
    }

    pub fn redo(&mut self) {
        if self.history.redo() {
            self.sync_plan();
        }
    }

    pub fn toggle_play(&mut self) {
        self.playing = !self.playing;
        if let Some(e) = &mut self.engine {
            if self.playing {
                e.control.play()
            } else {
                e.control.stop()
            }
        }
    }

    fn rewind(&mut self) {
        if let Some(e) = &mut self.engine {
            e.control.seek(0);
        }
    }

    fn playhead_bars(&self) -> Option<f32> {
        let e = self.engine.as_ref()?;
        let t = e.control.position_bars();
        Some(*t.numer() as f32 / *t.denom() as f32)
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let mut cmds: Cmds = vec![];
        let ctx = ui.ctx().clone();
        let project = self.project().clone();

        // Globale Tasten
        let typing = ctx.egui_wants_keyboard_input();
        if !typing && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.toggle_play();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z) && !i.modifiers.shift) {
            self.undo();
        }
        if ctx.input(|i| i.modifiers.command && (i.key_pressed(Key::Y) || (i.key_pressed(Key::Z) && i.modifiers.shift)))
        {
            self.redo();
        }

        egui::Panel::top("transport").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(if self.playing { "Stopp" } else { "Start" }).clicked() {
                    self.toggle_play();
                }
                if ui.button("Zurück").clicked() {
                    self.rewind();
                }
                if let Some(ph) = self.playhead_bars() {
                    ui.label(format!("Takt {:.2}", ph + 1.0));
                }
                ui.separator();
                let (tsrc, mut bpm) = number_of(&project, project.tempo);
                ui.label("Tempo");
                if let Some(src) = tsrc {
                    if ui.add(egui::DragValue::new(&mut bpm).range(20.0..=300.0).speed(0.5).suffix(" BPM")).changed() {
                        cmds.push((Command::SetNumber { source: src, value: bpm }, Some(src.raw())));
                    }
                }
                ui.separator();
                ui.label("Tonart");
                let (ksrc, mut key) = key_of(&project);
                if let Some(src) = ksrc {
                    let before = key;
                    egui::ComboBox::from_id_salt("key-root")
                        .selected_text(NOTE_NAMES[key.root as usize % 12])
                        .width(50.0)
                        .show_ui(ui, |ui| {
                            for (i, n) in NOTE_NAMES.iter().enumerate() {
                                ui.selectable_value(&mut key.root, i as u8, *n);
                            }
                        });
                    egui::ComboBox::from_id_salt("key-scale")
                        .selected_text(if key.scale == Scale::Major { "Dur" } else { "Moll" })
                        .width(60.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut key.scale, Scale::Major, "Dur");
                            ui.selectable_value(&mut key.scale, Scale::Minor, "Moll");
                        });
                    if key != before {
                        cmds.push((Command::SetScale { source: src, key }, None));
                    }
                }
                ui.separator();
                if ui.add_enabled(self.history.can_undo(), egui::Button::new("Rückgängig")).clicked() {
                    self.undo();
                }
                if ui.add_enabled(self.history.can_redo(), egui::Button::new("Wiederholen")).clicked() {
                    self.redo();
                }
                if let Some(err) = &self.engine_error {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Kein Ton: {err}"));
                }
            });
        });

        let track = self.track();
        egui::Panel::bottom("lower").resizable(true).default_size(320.0).show(ui, |ui| {
            let Some(track) = track else { return };
            cmds.extend(chain::show(ui, &project, &self.checked, track, self.entry));
            ui.separator();
            cmds.extend(self.tile_editor_ui(ui, &project));
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Spur 1");
            let Some(track) = track else { return };
            if let Some(d) = self.checked.diagnostics().iter().next() {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("Fehler: {}", d.message));
            }
            let entries = entries_of(&project, track);
            let models: Vec<_> =
                entries.iter().map(|e| EntryModel { id: e.id, start: e.start, length: e.length }).collect();
            let width = ui.available_width();
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(width, timeline::ROW_H + timeline::RULER_H), egui::Sense::hover());
            let geom = timeline::layout(&models, rect);
            let f = |t: Time| *t.numer() as f32 / *t.denom() as f32;
            let marked = !self.loop_sel.is_empty();
            let range = self.loop_range().filter(|_| marked).map(|(a, b)| (f(a), f(b)));
            timeline::paint(ui, &geom, self.entry, &self.loop_sel, range, self.playhead_bars());
            let i = timeline::interact(ui, &geom, &models);
            if let Some(s) = i.select {
                if self.entry != Some(s) {
                    self.entry = Some(s);
                    self.tile = None;
                }
            }
            if let Some((hit, shift)) = i.loop_click {
                match (hit, shift) {
                    (Some(id), true) => match self.loop_sel.iter().position(|x| *x == id) {
                        Some(pos) => {
                            self.loop_sel.remove(pos);
                        }
                        None => self.loop_sel.push(id),
                    },
                    (Some(id), false) => self.loop_sel = vec![id],
                    (None, true) => {}
                    (None, false) => self.loop_sel.clear(),
                }
            }
            if let (Some(t), Some(e)) = (i.seek, &mut self.engine) {
                let s = e.control.samples_at(t);
                e.control.seek(s);
            }
            cmds.extend(i.commands);
        });

        if !ctx.input(|i| i.pointer.any_down()) {
            self.history.break_coalesce();
        }
        self.apply(cmds);
        self.loop_sel.retain(|id| find_entry(self.history.current(), *id).is_some());
        self.sync_loop();
        if self.playing {
            ctx.request_repaint();
        }
    }

    fn tile_editor_ui(&mut self, ui: &mut Ui, project: &Arc<Project>) -> Cmds {
        let mut cmds = Cmds::new();
        let Some((entry, Some(tiles))) = self.entry.and_then(|e| find_entry(project, e)) else {
            ui.label("Kein Kachel-Eintrag gewählt.");
            return cmds;
        };
        ui.horizontal(|ui| {
            ui.strong("Kacheln");
            let sel = self.tile;
            let b = |ui: &mut Ui, label: &str| ui.add_enabled(sel.is_some(), egui::Button::new(label)).clicked();
            if let Some(t) = sel {
                if b(ui, "Teilen") {
                    cmds.push((Command::SplitTile { tile: t, parts: 2 }, None));
                }
                if b(ui, "Anfügen") {
                    cmds.push((Command::AppendTile { tile: t }, None));
                }
                if b(ui, "Löschen") {
                    cmds.push((Command::DeleteTile { tile: t }, None));
                }
                if b(ui, "Wechsel") {
                    cmds.push((Command::WrapTile { tile: t, container: Container::Alt }, None));
                }
                if b(ui, "Gleichzeitig") {
                    cmds.push((Command::WrapTile { tile: t, container: Container::Stack }, None));
                }
                let w = tile_weight(&tiles, t);
                if b(ui, "Länger") {
                    cmds.push((Command::SetTileWeight { tile: t, weight: w + 1 }, None));
                }
                if b(ui, "Kürzer") && w > 1 {
                    cmds.push((Command::SetTileWeight { tile: t, weight: w - 1 }, None));
                }
            } else {
                ui.label("Kachel anklicken. Ziffern setzen die Stufe, 0 = Pause.");
            }
            ui.separator();
            ui.label("Länge");
            let mut l = *tiles.length.numer() as f64 / *tiles.length.denom() as f64;
            if let Some(src) = tiles_source(project, entry.id) {
                if ui.add(egui::DragValue::new(&mut l).speed(0.25).range(0.25..=16.0).suffix(" Takte")).changed() {
                    cmds.push((
                        Command::SetTilesLength { source: src, length: timeline::to_time(l as f32) },
                        Some(src.raw()),
                    ));
                }
            }
        });
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, tile_editor::EDITOR_H), egui::Sense::hover());
        let boxes = tile_editor::layout(&tiles.root, rect);
        tile_editor::paint(ui, &boxes, self.tile);
        if let Some(c) = tile_editor::interact(ui, &boxes) {
            self.tile = Some(c);
        }
        // Tastatur
        if !ui.ctx().egui_wants_keyboard_input() {
            if let Some(t) = self.tile {
                let digit = [
                    (Key::Num0, None),
                    (Key::Num1, Some(1)),
                    (Key::Num2, Some(2)),
                    (Key::Num3, Some(3)),
                    (Key::Num4, Some(4)),
                    (Key::Num5, Some(5)),
                    (Key::Num6, Some(6)),
                    (Key::Num7, Some(7)),
                    (Key::Num8, Some(8)),
                    (Key::Num9, Some(9)),
                ]
                .into_iter()
                .find(|(k, _)| ui.input(|i| i.key_pressed(*k)));
                if let Some((_, d)) = digit {
                    cmds.push((Command::SetTileValue { tile: t, index: d }, None));
                }
                let pressed = |k: Key| ui.input(|i| i.key_pressed(k));
                if pressed(Key::S) {
                    cmds.push((Command::SplitTile { tile: t, parts: 2 }, None));
                }
                if pressed(Key::N) {
                    cmds.push((Command::AppendTile { tile: t }, None));
                }
                if pressed(Key::Delete) || pressed(Key::Backspace) {
                    cmds.push((Command::DeleteTile { tile: t }, None));
                }
                if pressed(Key::ArrowRight) {
                    self.tile = tile_editor::neighbour_leaf(&boxes, t, 1).or(self.tile);
                }
                if pressed(Key::ArrowLeft) {
                    self.tile = tile_editor::neighbour_leaf(&boxes, t, -1).or(self.tile);
                }
                let cur = boxes.iter().find(|b| b.id == t).map(|b| b.kind);
                if let Some(BoxKind::Leaf(d)) = cur {
                    if pressed(Key::ArrowUp) {
                        cmds.push((Command::SetTileValue { tile: t, index: Some(d + 1) }, None));
                    }
                    if pressed(Key::ArrowDown) && d > -14 {
                        cmds.push((Command::SetTileValue { tile: t, index: Some(d - 1) }, None));
                    }
                }
            }
        }
        // Abgerollte Vorschau über 4 Durchläufe
        let cycles = 4u32;
        ui.label(format!("Vorschau: {cycles} Durchläufe"));
        let (prect, _) = ui.allocate_exact_size(egui::vec2(width, tile_editor::PREVIEW_H), egui::Sense::hover());
        let total = tiles.length * Ratio::from_integer(cycles as i64);
        let events = musika_eval::query(project, &entry.content, Span::new(Ratio::from_integer(0), total));
        let notes = tile_editor::preview_layout(&events, prect, *total.numer() as f32 / *total.denom() as f32);
        tile_editor::paint_preview(ui, prect, &notes, cycles);
        cmds
    }
}

fn tile_weight(t: &Tiles, id: Id<Tile>) -> u32 {
    fn go(t: &Tile, id: Id<Tile>) -> Option<u32> {
        if t.id == id {
            return Some(t.weight);
        }
        match &t.kind {
            TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) => k.iter().find_map(|c| go(c, id)),
            _ => None,
        }
    }
    go(&t.root, id).unwrap_or(1)
}

fn tiles_source(p: &Project, entry: Id<Entry>) -> Option<musika_core::Id<musika_core::SourceNode>> {
    fn go(e: &Expr, entry: Id<Entry>) -> Option<musika_core::Id<musika_core::SourceNode>> {
        match e {
            Expr::Source { source: Source::Arrangement(a), .. } => {
                a.entries.iter().find(|x| x.id == entry).and_then(|x| match &*x.content {
                    Expr::Source { id, source: Source::Tiles(_) } => Some(*id),
                    _ => None,
                })
            }
            Expr::Call { inputs, .. } => inputs.iter().find_map(|(_, x)| go(x, entry)),
            _ => None,
        }
    }
    p.bindings.iter().find_map(|b| go(&b.expr, entry))
}
