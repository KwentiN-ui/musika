use crate::analysis::{analyze, lint, scope_of, Analysis, Probe};
use crate::complete::{self, Completion};
use crate::doc::{bump_number, join_cells, split_cells};
use crate::render::Worker;
use egui::{Color32, Key, Modifiers, RichText, Ui};
use musika_audio::{Core, Output};
use std::sync::Arc;

const LIBRARY: &str = include_str!("../../../bibliothek/standard.mus");
const START: &str = include_str!("../../../stuecke/01-house-groove.mus");

enum Dialog {
    Open(Option<std::path::PathBuf>),
    SaveAs(Option<std::path::PathBuf>),
}

pub struct App {
    pub cells: Vec<String>,
    committed: Vec<String>,
    lib: String,
    pub analysis: Analysis,
    pub core: Option<Arc<Core>>,
    _out: Option<Output>,
    worker: Worker,
    pending: Option<u64>,
    autoplay: bool,
    pub status: String,
    /// Laufzeitmeldungen der letzten Rechnung (z. B. aufgeschaukelte Rückkopplung); bis zur nächsten Rechnung sichtbar
    pub notes: Vec<String>,
    pub bars: i64,
    /// Ruler/probe scrubbing in progress (last position as fraction of the loop)
    scrub: Option<f32>,
    /// Länge des gerade eingesetzten Puffers in Takten (0 = noch keiner)
    buf_bars: i64,
    /// erster Takt des Schleifenfensters (0-basiert)
    pub from_bar: i64,
    /// Cell to scroll into view (jump from "used by")
    pub scroll_to: Option<usize>,
    pub looping: bool,
    /// Zelle, die allein gehört wird; sonst der Ausgang
    pub solo: Option<String>,
    /// Gewählter Ausdruck (Pfad-Leiste, Sonde und Fach-Editor gehören dazu)
    pub sel: Option<Sel>,
    /// Zelle und Zeitpunkt der letzten Eingabe: nach einer Tipppause wird fehlerfrei Lesbares übernommen
    edit_clock: Option<(usize, std::time::Instant)>,
    /// Was der Auflöser zur Auswahl weiß (Schlüssel: Zelle, Bereich, Text)
    repair: Option<((usize, usize, usize, String), crate::analysis::RepairFacts)>,
    /// Zelle, in der gerade im Fach-Editor gezogen wird (Text läuft mit, übernommen wird beim Loslassen)
    drag_cell: Option<usize>,
    /// Zeiten der Ausdrucks-Punkte einer Kurvenzelle: (Zelle, Text bei der Analyse, Zeit je Punkt)
    curve_times: Option<(usize, String, Vec<Option<f64>>)>,
    sel_probe: Option<Probe>,
    /// Teilausdruck, der gerade allein gehört wird
    part: Option<String>,
    /// Klangsonde je Zelle (und Auswahl): gewählter Tab
    sound_mode: std::collections::HashMap<(usize, bool), SoundMode>,
    /// Gerechnete Klangfenster je Zelle, Tab und Zeit (auf 1/32 Takt gerundet); verfällt mit jeder Analyse
    sound_cache: std::collections::HashMap<(usize, bool), (i64, f64, Vec<f64>)>,
    /// Zuletzt geladene oder gespeicherte Datei
    pub path: Option<std::path::PathBuf>,
    dialog: Option<std::sync::mpsc::Receiver<Dialog>>,
    bar_secs: f64,
    /// Offene Vorschlagsliste: (Zelle, Vorschläge, Auswahl, Cursor)
    pub popup: Option<(usize, Completion, usize, usize)>,
    /// Zelltext, bei dem die Liste mit Esc geschlossen wurde
    dismissed: Option<String>,
    /// Meldungen der Schnellprüfung je Zelle für den aktuellen Text
    pub lint: Vec<Vec<String>>,
    lint_src: String,
    /// Offener Umbenennen-Dialog (F2)
    rename: Option<RenameState>,
}

/// Ein gewählter Ausdruck einer Zelle (Zeichenindizes im Zellentext).
#[derive(Clone, Debug)]
pub struct Sel {
    pub cell: usize,
    pub start: usize,
    pub end: usize,
    pub node: std::sync::Arc<musika_core::Node>,
    pub label: String,
    /// Zellentext, auf den sich die Indizes beziehen
    pub text: String,
}

struct RenameState {
    line: usize,
    col: usize,
    old: String,
    new: String,
    first: bool,
}

impl App {
    /// Mit Tonausgabe (`audio = true`) oder ohne (Tests).
    pub fn new(audio: bool) -> App {
        let (core, out, status) = if audio {
            match Output::start() {
                Ok(o) => (Some(o.core.clone()), Some(o), String::new()),
                Err(e) => (None, None, format!("No sound: {e}")),
            }
        } else {
            (Some(Core::new()), None, String::new())
        };
        let cells = split_cells(START);
        let committed = cells.clone();
        let analysis = analyze(LIBRARY, &cells, 8, 0);
        let mut app = App {
            cells,
            committed,
            lib: LIBRARY.to_string(),
            analysis,
            core,
            _out: out,
            worker: Worker::spawn(),
            pending: None,
            autoplay: false,
            status,
            notes: vec![],
            bars: 8,
            scrub: None,
            buf_bars: 0,
            from_bar: 0,
            scroll_to: None,
            popup: None,
            dismissed: None,
            lint: vec![],
            lint_src: String::new(),
            rename: None,
            looping: true,
            solo: None,
            sel: None,
            edit_clock: None,
            repair: None,
            drag_cell: None,
            curve_times: None,
            sel_probe: None,
            part: None,
            sound_mode: Default::default(),
            sound_cache: Default::default(),
            path: None,
            dialog: None,
            bar_secs: 2.0,
        };
        app.request_render();
        app
    }

    pub fn source(&self) -> String {
        join_cells(&self.cells)
    }

    /// Text einer Zelle übernehmen: neu prüfen und neu rechnen.
    pub fn commit(&mut self, k: usize) {
        if self.cells.get(k) == self.committed.get(k) {
            return;
        }
        self.committed[k] = self.cells[k].clone();
        self.reanalyze();
        self.request_render();
    }

    /// Wie `commit`, setzt aber vorher eine fehlerfrei lesbare Zelle neu (Autoformat). Kommentare bleiben.
    pub fn commit_formatted(&mut self, k: usize) {
        // Auch eine schon von selbst übernommene Zelle (Tipppause) wird beim Verlassen noch formatiert.
        if k < self.cells.len() {
            let mut cells = self.committed.clone();
            cells[k] = self.cells[k].clone();
            let first = crate::doc::first_line(&cells, k);
            if let Ok(new) = musika_text::format::format_cell(&self.lib, &join_cells(&cells), first, &cells[k]) {
                if new != self.cells[k] {
                    self.cells[k] = new;
                    self.status = "Formatted".into();
                }
            }
        }
        self.commit(k);
    }

    /// Für Tests: Tab der Klangsonde einer Zelle wählen (`spectrum` oder sonst `scope`).
    pub fn set_sound_mode_for_test(&mut self, cell: usize, spectrum: bool) {
        let m = if spectrum { SoundMode::Spectrum } else { SoundMode::Scope };
        self.sound_mode.insert((cell, false), m);
    }

    /// Für Tests: die Zelle `k` ins Bild holen.
    pub fn scroll_to_for_test(&mut self, k: usize) {
        self.scroll_to = Some(k);
    }

    pub fn sel_probe_for_test(&self) -> Option<&Probe> {
        self.sel_probe.as_ref()
    }

    /// Vermerkt eine Eingabe in Zelle `k` (die Oberfläche tut das bei jeder Änderung des Textfelds).
    pub fn note_edit(&mut self, k: usize) {
        self.edit_clock = Some((k, std::time::Instant::now()));
    }

    /// Nach einer Tipppause übernimmt die Werkbank die Zelle von selbst, wenn sie fehlerfrei prüft.
    /// Das Autoformat bleibt dem Verlassen der Zelle vorbehalten (es würde unter dem Cursor umbrechen).
    fn auto_apply(&mut self, ui: &Ui) {
        const PAUSE: std::time::Duration = std::time::Duration::from_millis(700);
        let Some((k, at)) = self.edit_clock else { return };
        if k >= self.cells.len() || self.cells[k] == self.committed[k] {
            self.edit_clock = None;
            return;
        }
        let left = PAUSE.saturating_sub(at.elapsed());
        if !left.is_zero() {
            ui.ctx().request_repaint_after(left);
            return;
        }
        self.edit_clock = None;
        if self.lint.get(k).is_some_and(|m| m.is_empty()) {
            self.commit(k);
        }
    }

    /// Ausdruck wählen (oder abwählen) und seine Sonde bestimmen.
    pub fn set_sel(&mut self, sel: Option<Sel>) {
        self.sel_probe = sel.as_ref().map(|s| self.analysis.probe_node(&s.node));
        self.sel = sel;
    }

    /// Wählt den Ausdruck `start..end` der Zelle `k` (Zeichenindizes im übernommenen Text), falls es ihn gibt.
    /// Zeiten der Zeitausdrücke einer Kurve in Zelle `k`, gerechnet am zuletzt übernommenen Text.
    pub fn curve_times_for(&mut self, k: usize) -> Vec<Option<f64>> {
        let committed = &self.committed[k];
        if let Some((ck, ct, v)) = &self.curve_times {
            if *ck == k && ct == committed {
                return v.clone();
            }
        }
        let v: Vec<Option<f64>> = match crate::curve::find(committed) {
            Some(c) => c
                .points
                .iter()
                .map(|p| match p.t {
                    crate::curve::At::Expr(_) => self.analysis.time_of(k, committed, p.t_range.clone()),
                    _ => None,
                })
                .collect(),
            None => vec![],
        };
        self.curve_times = Some((k, committed.clone(), v.clone()));
        v
    }

    pub fn select_range(&mut self, k: usize, start: usize, end: usize) -> bool {
        let Some(text) = self.committed.get(k) else { return false };
        let found = self.analysis.path_in_cell(k, text, start).into_iter().find(|n| n.start == start && n.end == end);
        match found {
            Some(n) => {
                let text = self.committed[k].clone();
                self.set_sel(Some(Sel { cell: k, start, end, node: n.node, label: n.label, text }));
                true
            }
            None => false,
        }
    }

    /// Auswahl aus der Cursorstellung ableiten: ein markierter Bereich, der genau ein Ausdruck ist, sonst der
    /// innerste Ausdruck am Cursor.
    pub fn select_at_cursor(&mut self, k: usize, primary: usize, secondary: usize) {
        if self.cells[k] != self.committed[k] {
            return;
        }
        let (lo, hi) = (primary.min(secondary), primary.max(secondary));
        if lo != hi && self.select_range(k, lo, hi) {
            return;
        }
        let path = self.analysis.path_in_cell(k, &self.committed[k], primary);
        match path.last() {
            Some(n) => {
                if self.sel.as_ref().is_some_and(|s| s.cell == k && s.start == n.start && s.end == n.end) {
                    return;
                }
                let text = self.committed[k].clone();
                let sel =
                    Sel { cell: k, start: n.start, end: n.end, node: n.node.clone(), label: n.label.clone(), text };
                self.set_sel(Some(sel));
            }
            None => {
                if self.sel.is_some() {
                    self.set_sel(None);
                }
            }
        }
    }

    /// Wendet die Reparatur einer Meldung an: ersetzt den Bereich im Text der Zelle und rechnet neu.
    pub fn apply_fix(&mut self, f: &crate::analysis::Fix) {
        let Some(cell) = self.committed.get(f.cell) else { return };
        let cs: Vec<char> = cell.chars().collect();
        if f.start > f.end || f.end > cs.len() || self.cells[f.cell] != self.committed[f.cell] {
            return;
        }
        let mut new: String = cs[..f.start].iter().collect();
        new.push_str(&f.with);
        new.extend(cs[f.end..].iter());
        self.cells[f.cell] = new;
        self.commit(f.cell);
    }

    /// Nach einer Änderung im Ausdruck: Auswahl mit neuem Ende wieder aufnehmen.
    fn reselect(&mut self, k: usize, start: usize, end: usize) {
        if !self.select_range(k, start, end) {
            self.set_sel(None);
        }
    }

    pub fn reanalyze(&mut self) {
        // Gerechnet wird auf dem übernommenen Text; unübernommene Eingaben ändern die Zeilenzuordnung nicht.
        self.analysis = analyze(&self.lib, &self.committed, self.bars, self.from_bar);
        self.sound_cache.clear();
        self.curve_times = None;
        // Die Auswahl gilt nur, solange ihr Zellentext derselbe ist; Knoten und Sonde kommen aus der neuen Analyse.
        if let Some(s) = self.sel.take() {
            let same = self.committed.get(s.cell) == Some(&s.text);
            if !same || !self.select_range(s.cell, s.start, s.end) {
                self.set_sel(None);
            }
        }
    }

    pub fn load_source(&mut self, src: &str) {
        self.cells = split_cells(src);
        self.committed = self.cells.clone();
        self.solo = None;
        self.reanalyze();
        // Ein Song mit Ablauf wird als ganzer Song geladen (sonst nur die ersten 8 Takte)
        if let Some(n) = self.song_bars() {
            self.bars = n.clamp(1, 512);
            self.from_bar = 0;
            self.reanalyze();
        }
        self.request_render();
    }

    /// Zeile des Zellenanfangs im zusammengesetzten Quelltext (1-basiert).
    fn cell_first_line(&self, k: usize) -> usize {
        crate::doc::first_line(&self.committed, k)
    }

    /// F2: Umbenennen für den Namen am Cursor (Zeichenindex in der Zelle) vorbereiten.
    pub fn start_rename(&mut self, k: usize, cursor: usize) {
        self.commit(k);
        if self.cells != self.committed {
            self.status = "Rename: apply the other cells first (Ctrl+Enter)".into();
            return;
        }
        let cell = &self.cells[k];
        let before: String = cell.chars().take(cursor).collect();
        let line_in_cell = before.matches('\n').count();
        let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        let (line, col) = (self.cell_first_line(k) + line_in_cell, col);
        let src = join_cells(&self.committed);
        let parsed = musika_text::parse_with_library(&self.lib, &src);
        match musika_text::rename::plan(&parsed, &src, line, col) {
            Ok(p) => {
                self.rename = Some(RenameState { line, col, old: p.old.clone(), new: p.old, first: true });
            }
            Err(e) => self.status = format!("Rename: {e}"),
        }
    }

    /// Text im offenen Umbenennen-Dialog setzen (für Tests).
    pub fn set_rename_text(&mut self, t: &str) {
        if let Some(r) = self.rename.as_mut() {
            r.new = t.to_string();
        }
    }

    pub fn rename_open(&self) -> bool {
        self.rename.is_some()
    }

    /// Dialog zum Umbenennen mit Vorschau der betroffenen Stellen.
    fn rename_window(&mut self, ui: &mut Ui) {
        let Some(mut st) = self.rename.take() else { return };
        let src = join_cells(&self.committed);
        let result = musika_text::rename::rename(&self.lib, &src, st.line, st.col, &st.new);
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(format!("Rename `{}`", st.old)).collapsible(false).resizable(true).show(ui.ctx(), |ui| {
            let te = ui.add(egui::TextEdit::singleline(&mut st.new).desired_width(240.0));
            if st.first {
                te.request_focus();
                st.first = false;
            }
            match &result {
                Ok((out, plan)) => {
                    ui.label(format!("{} place(s) bound to this name:", plan.edits.len()));
                    let lines: Vec<&str> = out.split('\n').collect();
                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                        let mut seen = vec![];
                        for e in &plan.edits {
                            if seen.contains(&e.line) {
                                continue;
                            }
                            seen.push(e.line);
                            let text = lines.get(e.line - 1).copied().unwrap_or("");
                            ui.label(RichText::new(format!("{:>4}  {}", e.line, text.trim())).monospace().weak());
                        }
                    });
                }
                Err(m) if st.new == st.old => {
                    let _ = m;
                    ui.weak("Type the new name; Enter renames, Esc cancels");
                }
                Err(m) => {
                    ui.label(RichText::new(m).color(Color32::from_rgb(220, 110, 110)));
                }
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(result.is_ok(), egui::Button::new("Rename")).clicked() {
                    apply = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
            if ui.input(|i| i.key_pressed(Key::Enter)) && result.is_ok() {
                apply = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                cancel = true;
            }
        });
        if apply {
            if let Ok((out, plan)) = result {
                self.apply_rename(&out, &plan, &st.new);
            }
        } else if !cancel {
            self.rename = Some(st);
        }
    }

    fn apply_rename(&mut self, out: &str, plan: &musika_text::rename::Plan, new: &str) {
        let cells = split_cells(out);
        if cells.len() != self.cells.len() {
            self.status = "Rename: the cells would change; nothing was renamed".into();
            return;
        }
        if plan.kind == musika_text::rename::Kind::Def && self.solo.as_deref() == Some(plan.old.as_str()) {
            self.solo = Some(new.to_string());
        }
        self.cells = cells;
        self.committed = self.cells.clone();
        self.reanalyze();
        self.request_render();
        self.status = format!("Renamed `{}` to `{new}` ({} places)", plan.old, plan.edits.len());
    }

    /// Länge des Ablaufs in Takten, wenn ein Blatt einen hat.
    fn song_bars(&self) -> Option<i64> {
        self.analysis.infos.iter().find_map(|i| match &i.probe {
            Probe::Flow(f) => Some(f.total.ceil() as i64),
            _ => None,
        })
    }

    fn request_render(&mut self) {
        if self.core.is_none() || (!self.analysis.has_output && self.solo.is_none()) {
            return;
        }
        let mut src = join_cells(&self.committed);
        if let (Some(p), Some(n)) = (&self.part, self.solo.as_deref()) {
            if n.starts_with("heard_part") {
                src.push_str(&format!("\n{n} = {p}\n"));
            }
        }
        // Meldungen aus verworfenen oder früheren Rechnungen gelten nicht mehr
        musika_eval::audio::take_notes();
        self.notes.clear();
        self.pending = Some(self.worker.submit(&self.lib, &src, self.solo.clone(), self.bars, self.from_bar));
        self.status = "rechnet ...".into();
    }

    pub fn play(&mut self) {
        if let Some(c) = &self.core {
            c.set_looping(self.looping);
            c.play();
        }
    }

    pub fn stop(&mut self) {
        if let Some(c) = &self.core {
            c.stop();
        }
    }

    /// Nur den gewählten Teilausdruck abhören: er wird als zusätzliche Definition `heard_part` gerechnet.
    pub fn hear_part(&mut self, expr: &str) {
        self.part = Some(expr.replace('\n', " "));
        // eigener Name, falls das Stück selbst eine Definition `heard_part` hat
        let src = join_cells(&self.committed);
        let mut name = "heard_part".to_string();
        while src.contains(&format!("{name} =")) {
            name.push('_');
        }
        self.solo = Some(name);
        self.autoplay = true;
        self.request_render();
    }

    pub fn hear(&mut self, name: Option<String>) {
        self.part = None;
        self.solo = name;
        self.autoplay = true;
        self.request_render();
    }

    /// Fertige Berechnungen entgegennehmen.
    pub fn poll(&mut self) {
        if let Some(rx) = &self.dialog {
            if let Ok(d) = rx.try_recv() {
                self.dialog = None;
                match d {
                    Dialog::Open(Some(p)) => self.open_file(&p),
                    Dialog::SaveAs(Some(p)) => self.save_file(&p),
                    _ => {}
                }
            }
        }
        let Some(done) = self.worker.poll() else { return };
        if Some(done.id) != self.pending {
            return;
        }
        if done.last {
            self.pending = None;
        }
        match done.result {
            Ok((buf, bar)) => {
                self.bar_secs = bar;
                self.buf_bars = done.bars;
                if let Some(c) = &self.core {
                    c.set_buffer(buf);
                    c.set_growing(!done.last);
                    c.set_looping(self.looping);
                }
                self.status = match (&self.solo, done.last) {
                    (_, false) => format!("Computing ... {} of {} bars", done.bars, self.bars),
                    (Some(n), _) if n.starts_with("heard_part") => "Ready: listening to the selected part".to_string(),
                    (Some(n), _) => format!("Ready: listening to `{n}`"),
                    (None, _) => "Ready: output".into(),
                };
                for n in musika_eval::audio::take_notes() {
                    if !self.notes.contains(&n) {
                        self.notes.push(n);
                    }
                }
                if self.autoplay {
                    self.autoplay = false;
                    self.play();
                }
            }
            // Fehlerhafte Zellen schweigen: der letzte gültige Stand läuft weiter.
            Err(m) => {
                self.status = if self.solo.as_deref().is_some_and(|n| n.starts_with("heard_part")) {
                    format!("This part cannot be heard on its own (it may use names from its surroundings): {m}")
                } else {
                    m
                }
            }
        }
    }

    pub fn open_file(&mut self, p: &std::path::Path) {
        match std::fs::read_to_string(p) {
            Ok(s) => {
                self.load_source(&s);
                self.status = format!("{} geladen", p.display());
                self.path = Some(p.to_path_buf());
            }
            Err(e) => self.status = format!("Loading: {e}"),
        }
    }

    pub fn save_file(&mut self, p: &std::path::Path) {
        self.status = match std::fs::write(p, self.source()) {
            Ok(()) => {
                self.path = Some(p.to_path_buf());
                format!("{} gespeichert", p.display())
            }
            Err(e) => format!("Saving: {e}"),
        };
    }

    /// Dateidialog in einem eigenen Faden, damit die Oberfläche weiterläuft.
    fn ask(&mut self, save: bool) {
        if self.dialog.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.dialog = Some(rx);
        let start = self.path.clone();
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().add_filter("Musika", &["mus"]);
            if let Some(dir) = start.as_ref().and_then(|p| p.parent()) {
                d = d.set_directory(dir);
            }
            let _ = tx.send(if save {
                Dialog::SaveAs(
                    d.set_file_name(
                        start
                            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                            .unwrap_or_else(|| "piece.mus".into()),
                    )
                    .save_file(),
                )
            } else {
                Dialog::Open(d.pick_file())
            });
        });
    }

    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        self.poll();
        let joined = join_cells(&self.cells);
        if joined != self.lint_src {
            self.lint = lint(&self.lib, &self.cells);
            self.lint_src = joined;
        }
        egui::Panel::top("transport").show(ui, |ui| self.transport(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                for k in 0..self.cells.len() {
                    self.cell(ui, k);
                    ui.add_space(6.0);
                }
                if ui.button("+ Cell").clicked() {
                    self.cells.push("neu = 1".into());
                    self.committed.push("neu = 1".into());
                    self.reanalyze();
                }
            });
        });
        self.rename_window(ui);
        self.auto_apply(ui);
        if self.scrub.is_some() && !ui.input(|i| i.pointer.any_down()) {
            self.scrub = None;
            if let Some(c) = &self.core {
                c.release_scrub();
            }
        }
        let playing = self.core.as_ref().is_some_and(|c| c.is_playing());
        if playing {
            // Abspielmarke flüssig halten: jeder Frame (bei vsync), auch wenn die Maus still steht
            ui.ctx().request_repaint();
        } else if self.is_busy() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn transport(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let playing = self.core.as_ref().is_some_and(|c| c.is_playing());
            if ui.button(if playing { "Stop" } else { "Play" }).clicked() {
                if playing {
                    self.stop();
                } else {
                    self.play();
                }
            }
            if ui.checkbox(&mut self.looping, "Loop").changed() {
                if let Some(c) = &self.core {
                    c.set_looping(self.looping);
                }
            }
            let mut bars = self.bars;
            if ui.add(egui::DragValue::new(&mut bars).range(1..=512).suffix(" bars")).changed() {
                self.bars = bars;
                self.reanalyze();
                self.request_render();
            }
            if let Some(n) = self.song_bars() {
                if ui.button("Whole song").on_hover_text("Loop over the whole flow, from bar 1").clicked() {
                    self.set_range(0, n);
                }
            }
            let mut from = self.from_bar + 1;
            if ui.add(egui::DragValue::new(&mut from).range(1..=999).prefix("from bar ")).changed() {
                self.from_bar = from - 1;
                self.seek_fraction(0.0);
                self.reanalyze();
                self.request_render();
            }
            let hearing = match &self.solo {
                Some(n) => format!("listening: {n}"),
                None => "listening: output".into(),
            };
            ui.label(hearing);
            if self.solo.is_some() && ui.button("Output").clicked() {
                self.hear(None);
            }
            if let Some(c) = &self.core {
                let bar = c.position_secs() / self.bar_secs;
                ui.label(format!("Bar {:.2}", self.from_bar as f64 + bar + 1.0));
            }
            ui.separator();
            ui.label(&self.status);
            for n in &self.notes {
                ui.colored_label(ui.visuals().warn_fg_color, n);
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Open...").clicked() {
                self.ask(false);
            }
            if ui.button("Save").clicked() {
                match self.path.clone() {
                    Some(p) => self.save_file(&p),
                    None => self.ask(true),
                }
            }
            if ui.button("Save as...").clicked() {
                self.ask(true);
            }
            ui.label(
                self.path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map_or_else(|| "(no file)".to_string(), |n| n.to_string_lossy().into_owned()),
            );
            ui.weak("Ctrl+Enter applies a cell, Alt+Up/Down turns the number at the cursor. Loop: drag the top of the ruler, Alt+I/O/L");
        });
        match self.ruler(ui) {
            Some(RulerAct::Scrub(f)) => self.scrub_fraction(f),
            Some(RulerAct::Range(from, bars)) => self.set_range(from, bars),
            None => {}
        }
        self.range_keys(ui);
    }

    /// Schleifenbereich setzen (0-basierter erster Takt, Anzahl Takte); die Marke springt an den Anfang.
    pub fn set_range(&mut self, from: i64, bars: i64) {
        let (from, bars) = (from.clamp(0, 998), bars.clamp(1, 512));
        if (from, bars) == (self.from_bar, self.bars) {
            return;
        }
        // Liegt die Marke im neuen Bereich, bleibt sie dort stehen
        let at = self.core.as_ref().map(|c| self.from_bar as f64 + c.position_secs() / self.bar_secs);
        self.from_bar = from;
        self.bars = bars;
        match at.filter(|a| *a >= from as f64 && *a < (from + bars) as f64) {
            Some(a) => {
                let secs = ((a - from as f64) * self.bar_secs).min((self.buffer_bars() as f64 - 0.01) * self.bar_secs);
                if let Some(c) = &self.core {
                    c.seek_secs(secs.max(0.0));
                }
            }
            None => self.seek_fraction(0.0),
        }
        self.reanalyze();
        self.request_render();
    }

    /// Tastenkürzel: Alt+I Schleifenanfang an die Marke, Alt+O Schleifenende an die Marke, Alt+L ganzer Song.
    fn range_keys(&mut self, ui: &mut Ui) {
        let (i_key, o_key, l_key) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::ALT, Key::I),
                i.consume_key(Modifiers::ALT, Key::O),
                i.consume_key(Modifiers::ALT, Key::L),
            )
        });
        let here = self.core.as_ref().map(|c| self.from_bar + (c.position_secs() / self.bar_secs).floor() as i64);
        if let (true, Some(h)) = (i_key, here) {
            // Anfang an die Marke; das Ende bleibt, wo es war
            let end = self.from_bar + self.bars;
            self.set_range(h, (end - h).max(1));
        }
        if let (true, Some(h)) = (o_key, here) {
            // Ende hinter den Takt der Marke
            self.set_range(self.from_bar, (h + 1 - self.from_bar).max(1));
        }
        if l_key {
            if let Some(n) = self.song_bars() {
                self.set_range(0, n);
            }
        }
    }

    /// Takte des Puffers, der gerade läuft (während der Vorschau weniger als `bars`).
    fn buffer_bars(&self) -> i64 {
        if self.buf_bars > 0 {
            self.buf_bars
        } else {
            self.bars
        }
    }

    /// Playhead as a fraction of the loop (0..1), if there is a player.
    pub fn playhead(&self) -> Option<f32> {
        let c = self.core.as_ref()?;
        let total = self.bars as f64 * self.bar_secs;
        (total > 0.0).then(|| (c.position_secs() / total).clamp(0.0, 1.0) as f32)
    }

    /// Zeit der Abspielmarke in Takten (ab 0).
    fn marker_bars(&self) -> f64 {
        let secs = self.core.as_ref().map_or(0.0, |c| c.position_secs());
        self.from_bar as f64 + secs / self.bar_secs.max(1e-9)
    }

    /// Klangsonde: Tabs scope/spectrum zeichnen und das Fenster um die Abspielmarke rechnen; andere Sonden
    /// bleiben unverändert.
    fn sound_view(&mut self, ui: &mut Ui, key: (usize, bool), probe: &Probe) -> Probe {
        let Probe::Sound(snd) = probe else { return probe.clone() };
        let mode = *self.sound_mode.get(&key).unwrap_or(&SoundMode::Scope);
        ui.horizontal(|ui| {
            for (m, label) in [(SoundMode::Scope, "scope"), (SoundMode::Spectrum, "spectrum")] {
                if ui.selectable_label(mode == m, label).clicked() {
                    self.sound_mode.insert(key, m);
                }
            }
        });
        let mode = *self.sound_mode.get(&key).unwrap_or(&SoundMode::Scope);
        let at = self.marker_bars();
        let bar_idx = at.floor().max(0.0) as i64;
        let sr = musika_eval::audio::SR;
        let Some(it) = self.analysis.interp.clone() else { return Probe::None };
        // je Zelle einmal pro Takt rechnen: ein Takt Vorlauf (ausklingende Klänge) und 0,15 s dahinter
        let cached = self.sound_cache.get(&key).is_some_and(|c| c.0 == bar_idx);
        if !cached {
            let from = (bar_idx - 1).max(0) as f64;
            let secs = (bar_idx as f64 + 1.0 - from) * self.bar_secs + 0.15;
            match it.sound_buffer(&snd.0, from, secs) {
                Ok(buf) => {
                    self.sound_cache.insert(key, (bar_idx, from, buf));
                }
                Err(m) => return Probe::Text(format!("not available here: {m}")),
            }
        }
        let (_, from, buf) = &self.sound_cache[&key];
        let at_s = (at - from) * self.bar_secs;
        let cut = |pre: f64, len: usize| -> Vec<f64> {
            let off = ((at_s - pre).max(0.0) * sr) as usize;
            (off..off + len).map(|i| buf.get(i).copied().unwrap_or(0.0)).collect()
        };
        match mode {
            SoundMode::Scope => {
                let len = (crate::scope::SCOPE_SECS * sr) as usize;
                Probe::Scope(crate::scope::scope_of(&cut(crate::scope::SCOPE_SECS / 2.0, len * 2), len))
            }
            SoundMode::Spectrum => {
                Probe::Spectrum(crate::scope::spectrum_of(&cut(0.0, crate::scope::SPECTRUM_LEN), sr))
            }
        }
    }

    /// Scrubben mit der Maus: jede Bewegung spielt kurz, bei stillstehender Maus ist es still.
    fn scrub_fraction(&mut self, f: f32) {
        if self.scrub.is_some_and(|l| (l - f).abs() < 1e-6) {
            return;
        }
        self.scrub = Some(f);
        if let Some(c) = &self.core {
            let secs = (f.clamp(0.0, 1.0) as f64 * self.bars as f64).min(self.buffer_bars() as f64 - 0.01);
            c.scrub_to(secs * self.bar_secs, 0.12);
        }
    }

    pub fn seek_fraction(&mut self, f: f32) {
        if let Some(c) = &self.core {
            // während der Vorschau nur bis zu ihrem Ende (sonst läge die Marke hinter dem Puffer)
            let secs = (f.clamp(0.0, 1.0) as f64 * self.bars as f64).min(self.buffer_bars() as f64 - 0.01);
            c.seek_secs(secs * self.bar_secs);
        }
    }

    /// Takte, die die Leiste zeigt: der ganze Song (bei einem Ablauf), mindestens der Schleifenbereich.
    fn ruler_total(&self) -> i64 {
        self.song_bars().unwrap_or(0).max(self.from_bar + self.bars).max(1)
    }

    /// Taktleiste über den ganzen Song mit Schleifenbereich und Marke. Ziehen im oberen Streifen (Beschriftung)
    /// zieht einen neuen Schleifenbereich auf Taktgrenzen auf; Klick und Ziehen im unteren Streifen scrubbt.
    fn ruler(&mut self, ui: &mut Ui) -> Option<RulerAct> {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 2.0, Color32::from_gray(30));
        let total = self.ruler_total();
        let (from, bars) = (self.from_bar, self.bars.max(1));
        let x_of = |b: f32| rect.left() + b / total as f32 * rect.width();
        let bar_at = |x: f32| (((x - rect.left()) / rect.width()) * total as f32).floor() as i64;
        let step = (total as f32 / (rect.width() / 28.0).max(1.0)).ceil().max(1.0) as i64;
        for b in 0..total {
            let x = x_of(b as f32);
            p.line_segment(
                [egui::pos2(x, rect.top() + 12.0), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, Color32::from_gray(80)),
            );
            if b % step == 0 {
                p.text(
                    egui::pos2(x + 3.0, rect.top() + 1.0),
                    egui::Align2::LEFT_TOP,
                    (b + 1).to_string(),
                    egui::FontId::proportional(10.0),
                    Color32::from_gray(150),
                );
            }
        }
        // Aufziehen im oberen Streifen: Vorschau auf Taktgrenzen
        if resp.hovered() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|h| h.y < rect.top() + 10.0) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            p.rect_filled(
                egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 10.0)),
                0.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            );
        }
        let top_strip = |y: f32| y < rect.top() + 10.0;
        let id = resp.id.with("range_drag");
        if resp.drag_started() {
            let origin = ui.input(|i| i.pointer.press_origin());
            let start = origin.filter(|o| top_strip(o.y)).map(|o| bar_at(o.x).clamp(0, total - 1));
            ui.data_mut(|d| d.insert_temp(id, start));
        }
        let anchor = ui.data(|d| d.get_temp::<Option<i64>>(id)).flatten();
        let mut act = None;
        let mut picking = None;
        if let (Some(a), true) = (anchor, resp.dragged() || resp.drag_stopped()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let b = bar_at(pos.x).clamp(0, total - 1);
                picking = Some((a.min(b), a.max(b) + 1));
            }
        }
        if picking.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            picking = None;
            ui.data_mut(|d| d.insert_temp(id, None::<i64>));
        }
        if resp.drag_stopped() {
            if let Some((a, e)) = picking.take() {
                act = Some(RulerAct::Range(a, e - a));
            }
            ui.data_mut(|d| d.remove::<Option<i64>>(id));
        }
        // Schleifenbereich: außerhalb abdunkeln, innen Rahmen
        let shown = picking.unwrap_or((from, from + bars));
        if total > shown.1 - shown.0 {
            for (x0, x1) in [(rect.left(), x_of(shown.0 as f32)), (x_of(shown.1 as f32), rect.right())] {
                if x1 > x0 {
                    let r = egui::Rect::from_min_max(egui::pos2(x0, rect.top()), egui::pos2(x1, rect.bottom()));
                    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                }
            }
            let win = egui::Rect::from_min_max(
                egui::pos2(x_of(shown.0 as f32), rect.top()),
                egui::pos2(x_of(shown.1 as f32), rect.bottom()),
            );
            let col =
                if picking.is_some() { Color32::from_rgb(120, 200, 255) } else { Color32::from_rgb(240, 180, 60) };
            p.rect_stroke(win, 0.0, egui::Stroke::new(1.5, col), egui::StrokeKind::Inside);
        }
        // noch nicht fertig gerechnet: Rest des Bereichs dunkel mit Hinweis
        if self.pending.is_some() && self.buf_bars > 0 && self.buf_bars < bars {
            let x = x_of((from + self.buf_bars) as f32);
            let rest = egui::Rect::from_min_max(
                egui::pos2(x, rect.top()),
                egui::pos2(x_of((from + bars) as f32), rect.bottom()),
            );
            p.rect_filled(rest, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
            p.text(
                rest.center(),
                egui::Align2::CENTER_CENTER,
                "computing ...",
                egui::FontId::proportional(10.0),
                Color32::from_gray(170),
            );
        }
        if let Some(f) = self.playhead() {
            let x = x_of(from as f32 + f * bars as f32);
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, Color32::from_rgb(240, 180, 60)),
            );
        }
        if act.is_some() || anchor.is_some() {
            return act;
        }
        if resp.clicked() || resp.dragged() {
            // Scrubben im unteren Streifen: Anteil der Schleife (außerhalb der Schleife bleibt es am Rand)
            return resp.interact_pointer_pos().map(|pos| {
                let b = (pos.x - rect.left()) / rect.width() * total as f32;
                RulerAct::Scrub(((b - from as f32) / bars as f32).clamp(0.0, 1.0))
            });
        }
        None
    }

    fn accept_completion(
        &mut self,
        ui: &mut Ui,
        k: usize,
        id: egui::Id,
        comp: &Completion,
        item: &complete::Item,
        cursor: usize,
    ) {
        let (text, at) = complete::apply(&self.cells[k], cursor, comp, item);
        self.cells[k] = text;
        if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
            st.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                egui::text::CharIndex(at),
            ))));
            st.store(ui.ctx(), id);
        }
        self.popup = None;
        ui.ctx().request_repaint();
    }

    fn cell(&mut self, ui: &mut Ui, k: usize) {
        let info = self.analysis.infos.get(k).cloned();
        let id = egui::Id::unique(("zelle", k));
        let frame = egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_else(|| "?".into());
                if musika_core::model::is_unnamed(&name) {
                    ui.label(RichText::new("(unnamed)").weak());
                    // Mit eigener Definition `output` klingt eine namenlose Zeile nicht von selbst
                    let own_output = self.analysis.infos.iter().any(|i| i.name.as_deref() == Some("output"));
                    if own_output && info.as_ref().is_some_and(|i| i.sound) {
                        ui.label(RichText::new("not in output").color(Color32::from_rgb(200, 150, 70)));
                    }
                    if ui.small_button("Mute").on_hover_text("Comment the line out (#-)").clicked() {
                        self.cells[k] = crate::doc::mute_cell(&self.cells[k]);
                        self.commit(k);
                    }
                } else if crate::doc::is_muted(&self.cells[k]) {
                    ui.label(RichText::new("(muted)").weak());
                    if ui.small_button("Unmute").clicked() {
                        self.cells[k] = crate::doc::unmute_cell(&self.cells[k]);
                        self.commit(k);
                    }
                } else {
                    ui.label(RichText::new(&name).strong());
                }
                match info.as_ref().and_then(|i| i.ty.clone()) {
                    Some(t) => ui.label(RichText::new(t).weak()),
                    None => ui.label(RichText::new("silent").color(Color32::from_rgb(200, 90, 90))),
                };
                if let Some(i) = info.as_ref().filter(|i| !i.used_by.is_empty()) {
                    ui.weak("used by");
                    for &u in &i.used_by {
                        let n = self.analysis.infos.get(u).and_then(|x| x.name.clone()).unwrap_or_else(|| "?".into());
                        if ui.small_button(n).clicked() {
                            self.scroll_to = Some(u);
                        }
                    }
                }
                if info.as_ref().is_some_and(|i| i.sound) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Listen").clicked() {
                            self.hear(Some(name.clone()));
                        }
                    });
                }
            });
            let focused = ui.ctx().memory(|m| m.has_focus(id));
            let mut commit = false;
            let mut bump = None;
            let mut want_rename = false;
            if focused {
                ui.input_mut(|i| {
                    if i.consume_key(Modifiers::NONE, Key::F2) {
                        want_rename = true;
                    }
                    if i.consume_key(Modifiers::COMMAND, Key::Enter) {
                        commit = true;
                    }
                    if i.consume_key(Modifiers::ALT, Key::ArrowUp) {
                        bump = Some(true);
                    }
                    if i.consume_key(Modifiers::ALT, Key::ArrowDown) {
                        bump = Some(false);
                    }
                });
            }
            // Vorschlagsliste: Tab übernimmt, Pfeile wählen, Esc schließt
            let mut accept = None;
            if focused {
                if let Some((pk, comp, sel, cur)) = self.popup.clone() {
                    if pk == k {
                        ui.input_mut(|i| {
                            if i.consume_key(Modifiers::NONE, Key::Tab) {
                                accept = Some((comp.clone(), comp.items[sel.min(comp.items.len() - 1)].clone(), cur));
                            } else if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                                if let Some(p) = self.popup.as_mut() {
                                    p.2 = (sel + 1) % comp.items.len();
                                }
                            } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                                if let Some(p) = self.popup.as_mut() {
                                    p.2 = (sel + comp.items.len() - 1) % comp.items.len();
                                }
                            } else if i.consume_key(Modifiers::NONE, Key::Escape) {
                                self.dismissed = Some(self.cells[k].clone());
                                self.popup = None;
                            }
                        });
                    }
                }
            }
            if let Some((comp, item, cur)) = accept.take() {
                self.accept_completion(ui, k, id, &comp, &item, cur);
            }
            let rows = self.cells[k].lines().count().max(1);
            let dark = ui.visuals().dark_mode;
            let names: std::collections::HashMap<String, String> = scope_of(&self.analysis).names.into_iter().collect();
            let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let job = crate::highlight::layout_job(text.as_str(), &names, font, dark, ui.visuals().text_color());
                ui.ctx().fonts_mut(|f| f.layout_job(job))
            };
            let mut out = egui::TextEdit::multiline(&mut self.cells[k])
                .id(id)
                .code_editor()
                .layouter(&mut layouter)
                .desired_width(f32::INFINITY)
                .desired_rows(rows)
                .show(ui);
            if let (Some(up), Some(range)) = (bump, out.cursor_range) {
                if let Some((text, cur)) = bump_number(&self.cells[k], range.primary.index.0, up) {
                    self.cells[k] = text;
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                        egui::text::CharIndex(cur),
                    ))));
                    out.state.store(ui.ctx(), id);
                    // Beim Drehen sofort übernehmen: Ohr statt Tastatur entscheidet.
                    commit = true;
                }
            }
            if want_rename {
                if let Some(range) = out.cursor_range {
                    self.start_rename(k, range.primary.index.0);
                }
            }
            if out.response.changed() {
                self.note_edit(k);
            }
            if out.response.lost_focus() && self.rename.is_none() {
                commit = true;
            }
            // Vorschläge für die Stelle am Cursor
            if out.response.has_focus() {
                let cur = out.cursor_range.map(|r| r.primary.index.0);
                let comp = cur
                    .filter(|_| self.dismissed.as_deref() != Some(self.cells[k].as_str()))
                    .and_then(|c| complete::complete(&self.cells[k], c, &scope_of(&self.analysis)).map(|x| (x, c)));
                match comp {
                    Some((c, cur)) => {
                        let sel = match &self.popup {
                            Some((pk, old, sel, _)) if *pk == k && old.items == c.items => *sel,
                            _ => 0,
                        };
                        self.popup = Some((k, c, sel, cur));
                    }
                    None => {
                        if self.popup.as_ref().is_some_and(|p| p.0 == k) {
                            self.popup = None;
                        }
                    }
                }
                let shown = self.popup.clone().filter(|p| p.0 == k);
                // Ohne Vorschlagsliste: die Signatur der Funktion unter dem Cursor, der aktuelle Eingang hervorgehoben
                if shown.is_none() {
                    if let Some((name, params, active)) = cur.and_then(|c| complete::call_hint(&self.cells[k], c)) {
                        egui::Area::new(egui::Id::unique(("signature", k)))
                            .order(egui::Order::Foreground)
                            .fixed_pos(out.response.rect.left_bottom())
                            .show(ui.ctx(), |ui| {
                                egui::Frame::popup(ui.style()).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 0.0;
                                        ui.label(format!("{name}("));
                                        for (n, p) in params.iter().enumerate() {
                                            if n > 0 {
                                                ui.label(", ");
                                            }
                                            let t = egui::RichText::new(p);
                                            ui.label(if n == active {
                                                t.strong().color(egui::Color32::from_rgb(250, 200, 90))
                                            } else {
                                                t
                                            });
                                        }
                                        ui.label(")");
                                    });
                                    let d = complete::describe(&name);
                                    if !d.is_empty() {
                                        ui.weak(d);
                                    }
                                });
                            });
                    }
                }
                if let Some((_, comp, sel, cur)) = shown {
                    let mut clicked = None;
                    egui::Area::new(egui::Id::unique(("complete", k)))
                        .order(egui::Order::Foreground)
                        .fixed_pos(out.response.rect.left_bottom())
                        .show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                for (n, it) in comp.items.iter().enumerate() {
                                    let text = format!("{}   {}", it.label, it.detail);
                                    let r = ui.selectable_label(n == sel, text);
                                    if r.clicked() {
                                        clicked = Some(it.clone());
                                    }
                                    if n == sel && !it.doc.is_empty() {
                                        ui.weak(format!("   {}", it.doc));
                                    }
                                }
                                ui.weak("Tab inserts, Up/Down select, Esc closes");
                            });
                        });
                    if let Some(it) = clicked {
                        self.accept_completion(ui, k, id, &comp, &it, cur);
                    }
                }
            } else if self.popup.as_ref().is_some_and(|p| p.0 == k) && !ui.ctx().memory(|m| m.has_focus(id)) {
                self.popup = None;
            }
            if commit {
                self.commit_formatted(k);
            }
            if let Some(i) = &info {
                let live = self.cells[k] != self.committed[k];
                let msgs: Vec<String> =
                    if live { self.lint.get(k).cloned().unwrap_or_default() } else { i.messages.clone() };
                if live && !msgs.is_empty() {
                    ui.weak("while typing:");
                }
                for m in &msgs {
                    ui.label(RichText::new(m).monospace().color(Color32::from_rgb(220, 110, 110)));
                }
                // Ausweg aus der Meldung als Taste (nur für übernommenen Text)
                if !live {
                    for f in i.fixes.clone() {
                        if ui
                            .small_button(format!("fix: {}", f.label))
                            .on_hover_text("Replaces the expression in the text")
                            .clicked()
                        {
                            self.apply_fix(&f);
                        }
                    }
                }
                let has_focus = out.response.has_focus();
                if has_focus && !live {
                    if let Some(r) = out.cursor_range {
                        self.select_at_cursor(k, r.primary.index.0, r.secondary.index.0);
                    }
                }
                // Während des Ziehens im Fach-Editor ist der Text der Zelle noch nicht übernommen: der Editor bleibt.
                let editing =
                    self.drag_cell == Some(k) && ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
                if !editing && self.drag_cell == Some(k) {
                    // Zug ohne Loslass-Meldung (Fokusverlust o. ä.): trotzdem übernehmen, sonst bliebe der Text hängen
                    self.drag_cell = None;
                    if self.cells[k] != self.committed[k] {
                        self.commit(k);
                    }
                }
                let sel = self.sel.clone().filter(|s| s.cell == k && (!live || editing));
                if let Some(sel) = sel.as_ref() {
                    // Pfad-Leiste: die umgebenden Ausdrücke, anklickbar
                    let path = self.analysis.path_in_cell(k, &self.committed[k], sel.start);
                    let mut clicked = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.weak("node:");
                        for n in path.iter().filter(|n| !n.label.is_empty()) {
                            let here = n.start == sel.start && n.end == sel.end;
                            if ui.selectable_label(here, RichText::new(&n.label).monospace()).clicked() {
                                clicked = Some((n.start, n.end));
                            }
                            if n.start == sel.start && n.end == sel.end {
                                break;
                            }
                        }
                    });
                    // Umbau: Ausdruck als Definition herausziehen oder eine Definition wieder einsetzen. Gerechnet wird
                    // nur, wenn sich Zelle oder Auswahl ändern; gesperrt, solange Text noch nicht übernommen ist.
                    let applied = self.cells[k] == self.committed[k];
                    let key = (k, sel.start, sel.end, join_cells(&self.committed));
                    if self.repair.as_ref().is_none_or(|r| r.0 != key) {
                        let f = crate::analysis::repair_facts(&self.lib, &self.committed, k, sel.start, sel.end);
                        self.repair = Some((key, f));
                    }
                    let facts = self.repair.as_ref().map(|r| r.1.clone()).unwrap_or_default();
                    let cell = self.committed[k].clone();
                    let (ba, bb) = (char_to_byte(&cell, sel.start), char_to_byte(&cell, sel.end));
                    let name = crate::repair::fresh_name(&self.committed, "part");
                    let can_extract =
                        crate::repair::extract(&cell, ba, bb, &name).filter(|_| applied && !facts.has_local);
                    let can_inline = facts
                        .def_cell
                        .filter(|&d| d != k && applied)
                        .and_then(|d| crate::repair::inline(&cell, ba, bb, &self.committed[d]));
                    let why_extract = if !applied {
                        "First apply the cell (Ctrl+Enter)"
                    } else if facts.has_local {
                        "The expression uses a local name (parameter or block value) and cannot leave its scope"
                    } else {
                        "Moves the selected expression into its own cell and refers to it by name"
                    };
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_extract.is_some(), egui::Button::new("extract as definition").small())
                            .on_hover_text(why_extract)
                            .on_disabled_hover_text(why_extract)
                            .clicked()
                        {
                            if let Some((def, new)) = &can_extract {
                                self.cells[k] = new.clone();
                                self.committed[k] = new.clone();
                                self.cells.insert(k, def.clone());
                                self.committed.insert(k, def.clone());
                                // Indizes der Zellen haben sich verschoben
                                self.popup = None;
                                self.curve_times = None;
                                self.edit_clock = None;
                                self.set_sel(None);
                                self.reanalyze();
                                self.request_render();
                            }
                        }
                        let why_inline = if !applied {
                            "First apply the cell (Ctrl+Enter)"
                        } else if can_inline.is_some() {
                            "Replaces the name by the expression it stands for"
                        } else {
                            "Select a name that refers to a one-line definition of another cell"
                        };
                        if ui
                            .add_enabled(can_inline.is_some(), egui::Button::new("insert definition").small())
                            .on_hover_text(why_inline)
                            .on_disabled_hover_text(why_inline)
                            .clicked()
                        {
                            if let Some(new) = &can_inline {
                                self.cells[k] = new.clone();
                                self.commit(k);
                                self.set_sel(None);
                            }
                        }
                        let is_sound = matches!(self.sel_probe, Some(Probe::Sound(_)));
                        let why_hear = if !applied {
                            "First apply the cell (Ctrl+Enter)"
                        } else if is_sound {
                            "Plays only the selected expression"
                        } else {
                            "The selected expression has no sound of its own"
                        };
                        if ui
                            .add_enabled(is_sound && applied, egui::Button::new("listen to this part").small())
                            .on_hover_text(why_hear)
                            .on_disabled_hover_text(why_hear)
                            .clicked()
                        {
                            let text =
                                self.committed[k].chars().skip(sel.start).take(sel.end - sel.start).collect::<String>();
                            self.hear_part(&text);
                        }
                    });
                    if let Some((a, b)) = clicked {
                        if self.select_range(k, a, b) {
                            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(egui::text::CharIndex(a)),
                                    egui::text::CCursor::new(egui::text::CharIndex(b)),
                                )));
                                st.store(ui.ctx(), id);
                            }
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                    }
                }
                let mut pattern_shown = false;
                if !live || editing {
                    let cell = self.cells[k].clone();
                    let times = self.curve_times_for(k);
                    // Fach-Editor: ersetzt nur den Textbereich seines Knotens (ohne Auswahl: erstes Literal der Zelle)
                    let eid = egui::Id::unique(("editor", k));
                    let labels = self.analysis.labels.get(k).cloned().flatten();
                    let (shown, keep) = match &sel {
                        Some(sel) => {
                            let (a, b) = (char_to_byte(&cell, sel.start), char_to_byte(&cell, sel.end));
                            let mut sh = node_editor(ui, eid, labels.as_ref(), &cell[a..b], &[]);
                            let mut keep = None;
                            if let Some(t) = sh.as_mut().and_then(|s| s.text.as_mut()) {
                                keep = Some(sel.start + t.chars().count());
                                *t = format!("{}{}{}", &cell[..a], t, &cell[b..]);
                            }
                            (sh, keep)
                        }
                        None => (cell_editor(ui, eid, labels.as_ref(), &cell, &times), None),
                    };
                    if let Some(sh) = shown {
                        pattern_shown = sh.pattern;
                        if let Some(new) = sh.text {
                            self.cells[k] = new;
                            if let (Some(s), Some(e)) = (self.sel.as_mut(), keep) {
                                s.end = e;
                            }
                            if !sh.finished {
                                self.drag_cell = Some(k);
                            }
                        }
                        if sh.finished {
                            self.drag_cell = None;
                            // Beim Loslassen übernehmen und rechnen. Bewusst `commit` statt Autoformat: der Text
                            // soll sich unter der Hand nicht umsetzen.
                            let range = self.sel.as_ref().filter(|s| s.cell == k).map(|s| (s.start, s.end));
                            if self.cells[k] != self.committed[k] {
                                self.commit(k);
                                if let Some((a, b)) = range {
                                    self.reselect(k, a, b);
                                }
                            }
                        }
                    }
                }
                let sel_probe = sel.as_ref().and(self.sel_probe.clone());
                let (bars, from, playhead) = (self.analysis.probe_bars, self.analysis.probe_from, self.playhead());
                let mut scrub = None;
                let mut range_req = None;
                if pattern_shown {
                    // Das Musterblatt zeigt das Muster selbst; folgen Umformungen, steht das Ergebnis blass darunter.
                    if !literal_only(&self.committed[k]) {
                        ui.weak("result");
                        ui.scope(|ui| {
                            ui.set_opacity(0.45);
                            scrub = draw_probe(ui, &i.probe, bars, from, playhead, &mut range_req);
                        });
                    }
                } else {
                    let in_sel = sel_probe.is_some();
                    let probe = sel_probe.as_ref().unwrap_or(&i.probe);
                    let shown = self.sound_view(ui, (k, in_sel), probe);
                    scrub = draw_probe(ui, &shown, bars, from, playhead, &mut range_req);
                }
                if let Some(f) = scrub {
                    self.scrub_fraction(f);
                }
                if let Some((a, n)) = range_req {
                    self.set_range(a, n);
                }
            }
        });
        if self.scroll_to == Some(k) {
            self.scroll_to = None;
            frame.response.scroll_to_me(Some(egui::Align::Center));
        }
    }
}

/// Byte-Index zu einem Zeichenindex.
fn char_to_byte(s: &str, idx: usize) -> usize {
    s.char_indices().nth(idx).map_or(s.len(), |(b, _)| b)
}

/// Fach-Editor für den Text eines einzelnen Ausdrucks: Zahl, Wahrheitswert, Muster, Notenblatt, Kurve.
fn node_editor(
    ui: &mut Ui,
    id: egui::Id,
    labels: Option<&crate::analysis::RowLabels>,
    sub: &str,
    times: &[Option<f64>],
) -> Option<Shown> {
    let changed = |t: Option<String>| t.map(|t| Shown { text: Some(t), finished: true, pattern: false });
    if let Some(k) = crate::knob::find_bare(sub) {
        return changed(number_slider(ui, &k, sub));
    }
    if sub == "true" || sub == "false" {
        let mut on = sub == "true";
        let label = sub.to_string();
        return changed(ui.checkbox(&mut on, label).changed().then(|| on.to_string()));
    }
    const SCALES: [&str; 8] =
        ["major", "minor", "major_pentatonic", "minor_pentatonic", "dorian", "mixolydian", "phrygian", "lydian"];
    if SCALES.contains(&sub) {
        let mut chosen = None;
        egui::ComboBox::from_id_salt("node_choice").selected_text(sub).show_ui(ui, |ui| {
            for s in SCALES {
                if ui.selectable_label(s == sub, s).clicked() {
                    chosen = Some(s.to_string());
                }
            }
        });
        return changed(chosen.filter(|c| c != sub));
    }
    pattern_editor(ui, id, labels, sub).or_else(|| blatt_editor(ui, id, labels, sub, times))
}

/// Bedienung der Taktleiste.
enum RulerAct {
    /// Scrubben: Anteil der Schleife
    Scrub(f32),
    /// neuer Schleifenbereich: erster Takt (0-basiert), Anzahl
    Range(i64, i64),
}

/// Ergebnis eines Fach-Editors in diesem Bild.
struct Shown {
    text: Option<String>,
    /// Bedienung abgeschlossen (Loslassen, Klick): jetzt übernehmen und rechnen
    finished: bool,
    /// Das Musterblatt ist zu sehen
    pattern: bool,
}

/// Notenblatt oder Kurve, wenn der Text eines enthält.
fn blatt_editor(
    ui: &mut Ui,
    id: egui::Id,
    labels: Option<&crate::analysis::RowLabels>,
    text: &str,
    times: &[Option<f64>],
) -> Option<Shown> {
    let out =
        crate::sheet::note_sheet(ui, id, labels, text).or_else(|| crate::sheet::curve_sheet(ui, id, text, times))?;
    Some(Shown { text: out.text, finished: out.finished, pattern: false })
}

fn pattern_editor(ui: &mut Ui, id: egui::Id, labels: Option<&crate::analysis::RowLabels>, text: &str) -> Option<Shown> {
    crate::sheet::pattern_sheet(ui, id, labels, text).map(|o| Shown {
        text: o.text,
        finished: o.finished,
        pattern: true,
    })
}

/// Fach-Editor für das erste passende Literal der Zelle (ohne Auswahl).
fn cell_editor(
    ui: &mut Ui,
    id: egui::Id,
    labels: Option<&crate::analysis::RowLabels>,
    cell: &str,
    times: &[Option<f64>],
) -> Option<Shown> {
    let changed = |t: Option<String>| t.map(|t| Shown { text: Some(t), finished: true, pattern: false });
    knob_row(ui, cell)
        .map(|t| changed(Some(t)))
        .unwrap_or_else(|| pattern_editor(ui, id, labels, cell).or_else(|| blatt_editor(ui, id, labels, cell, times)))
}

/// Besteht der Zellentext (ohne Kommentare) nur aus `name = "muster"`?
fn literal_only(cell: &str) -> bool {
    let code: String = cell.lines().map(|l| l.split('#').next().unwrap_or("")).collect::<Vec<_>>().join(" ");
    let Some((_, rest)) = code.split_once('=') else { return false };
    let r = rest.trim();
    r.len() >= 2 && r.starts_with('"') && r.ends_with('"') && r[1..r.len() - 1].find('"').is_none()
}

fn number_slider(ui: &mut Ui, k: &crate::knob::Knob, text: &str) -> Option<String> {
    let (lo, hi) = k.bounds();
    let mut v = k.value;
    let log = matches!(k.unit.trim(), "Hz" | "kHz");
    let step = 10f64.powi(-(k.digits() as i32));
    let resp = ui.add(
        egui::Slider::new(&mut v, lo.min(k.value)..=hi.max(k.value))
            .logarithmic(log)
            .step_by(step)
            .suffix(k.unit.clone())
            .clamping(egui::SliderClamping::Never),
    );
    resp.changed().then(|| k.set(text, v))
}

/// Regler für `name = zahl [einheit]`; gibt den neuen Zellentext zurück, wenn er bewegt wurde.
fn knob_row(ui: &mut Ui, text: &str) -> Option<String> {
    let k = crate::knob::find(text)?;
    let (lo, hi) = k.bounds();
    let mut v = k.value;
    let log = matches!(k.unit.trim(), "Hz" | "kHz");
    let step = 10f64.powi(-(k.digits() as i32));
    let resp = ui.add(
        egui::Slider::new(&mut v, lo.min(k.value)..=hi.max(k.value))
            .logarithmic(log)
            .step_by(step)
            .suffix(k.unit.clone())
            .clamping(egui::SliderClamping::Never),
    );
    resp.changed().then(|| k.set(text, v))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum SoundMode {
    Scope,
    Spectrum,
}

fn draw_probe(
    ui: &mut Ui,
    probe: &Probe,
    bars: i64,
    from: i64,
    playhead: Option<f32>,
    range: &mut Option<(i64, i64)>,
) -> Option<f32> {
    let h = 64.0;
    match probe {
        Probe::None => None,
        Probe::Flow(f) => draw_flow(ui, f, from, bars, playhead, range),
        Probe::Text(t) => {
            ui.label(RichText::new(t).weak());
            None
        }
        Probe::Events(evs) => {
            // Scrubben bleibt der Taktleiste oben vorbehalten: Vorschauen hören nicht auf Klicks.
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            grid(&p, rect, bars);
            if evs.is_empty() {
                return finish_probe(&p, rect, &resp, playhead);
            }
            let (lo, hi) = evs.iter().fold((f64::MAX, f64::MIN), |(a, b), e| (a.min(e.y), b.max(e.y)));
            let span = (hi - lo).max(1.0);
            for e in evs {
                let x0 = rect.left() + (e.start / bars as f64) as f32 * rect.width();
                let w = ((e.dur / bars as f64) as f32 * rect.width()).max(2.0);
                let y = rect.bottom() - 6.0 - ((e.y - lo) / span) as f32 * (h - 14.0);
                let shade = (120.0 + 120.0 * e.strength.clamp(0.0, 1.0)) as u8;
                p.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(x0, y - 3.0), egui::vec2(w - 1.0, 6.0)),
                    1.0,
                    Color32::from_rgb(90, shade, 200),
                );
            }
            finish_probe(&p, rect, &resp, playhead)
        }
        Probe::Sound(_) => None,
        Probe::Scope(v) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            p.line_segment(
                [egui::pos2(rect.left(), rect.center().y), egui::pos2(rect.right(), rect.center().y)],
                egui::Stroke::new(1.0, Color32::from_gray(52)),
            );
            // Maßstab: mindestens ±1, bei größerem Ausschlag die Spitze; ±1 bleibt als Linie sichtbar
            let peak = v.iter().fold(1.0f32, |m, y| m.max(y.abs())).max(1.0);
            let half = rect.height() * 0.5 - 4.0;
            if peak > 1.0 {
                for sgn in [-1.0f32, 1.0] {
                    let y = rect.center().y - sgn * half / peak;
                    p.line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        egui::Stroke::new(1.0, Color32::from_rgb(120, 70, 70)),
                    );
                }
            }
            let n = v.len().max(2) - 1;
            let pts: Vec<egui::Pos2> = v
                .iter()
                .enumerate()
                .map(|(i, y)| {
                    egui::pos2(rect.left() + i as f32 / n as f32 * rect.width(), rect.center().y - y / peak * half)
                })
                .collect();
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, Color32::from_rgb(120, 200, 140))));
            p.text(
                rect.left_top() + egui::vec2(4.0, 2.0),
                egui::Align2::LEFT_TOP,
                format!("20 ms, ±{peak:.1}"),
                egui::FontId::proportional(10.0),
                Color32::from_gray(140),
            );
            None
        }
        Probe::Spectrum(v) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 96.0), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            // senkrechte Linien bei 100 Hz, 1 kHz, 10 kHz; waagrechte bei -20, -40, -60 dB
            for f in [100.0f32, 1000.0, 10000.0] {
                let x = rect.left() + (f / 20.0).ln() / 1000f32.ln() * rect.width();
                p.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    egui::Stroke::new(1.0, Color32::from_gray(52)),
                );
                p.text(
                    egui::pos2(x + 2.0, rect.bottom() - 2.0),
                    egui::Align2::LEFT_BOTTOM,
                    if f >= 1000.0 { format!("{} kHz", f / 1000.0) } else { format!("{f} Hz") },
                    egui::FontId::proportional(10.0),
                    Color32::from_gray(140),
                );
            }
            for db in [0.0f32, -20.0, -40.0, -60.0] {
                let y = rect.top() + (6.0 - db) / 96.0 * rect.height();
                p.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    egui::Stroke::new(1.0, Color32::from_gray(52)),
                );
                p.text(
                    egui::pos2(rect.right() - 2.0, y - 1.0),
                    egui::Align2::RIGHT_BOTTOM,
                    format!("{db:.0} dB"),
                    egui::FontId::proportional(10.0),
                    Color32::from_gray(140),
                );
            }
            let n = v.len().max(2) - 1;
            let pts: Vec<egui::Pos2> = v
                .iter()
                .enumerate()
                .map(|(i, db)| {
                    egui::pos2(
                        rect.left() + i as f32 / n as f32 * rect.width(),
                        rect.top() + ((6.0 - db.clamp(-90.0, 6.0)) / 96.0) * rect.height(),
                    )
                })
                .collect();
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, Color32::from_rgb(120, 170, 230))));
            None
        }
        Probe::Curve(v) => {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            grid(&p, rect, bars);
            let vals: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
            if vals.is_empty() {
                return finish_probe(&p, rect, &resp, playhead);
            }
            let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
            let span = (hi - lo).max(1e-9);
            let n = v.len().max(2) - 1;
            let pts: Vec<egui::Pos2> = v
                .iter()
                .enumerate()
                .filter(|(_, y)| y.is_finite())
                .map(|(i, y)| {
                    egui::pos2(
                        rect.left() + i as f32 / n as f32 * rect.width(),
                        rect.bottom() - 6.0 - ((y - lo) / span) as f32 * (h - 12.0),
                    )
                })
                .collect();
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.5, Color32::from_rgb(120, 200, 140))));
            finish_probe(&p, rect, &resp, playhead)
        }
    }
}

fn grid(p: &egui::Painter, rect: egui::Rect, bars: i64) {
    for b in 0..=bars {
        let x = rect.left() + b as f32 / bars as f32 * rect.width();
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, Color32::from_gray(52)),
        );
    }
}

/// Draws the playhead into a probe and reports a click or drag as a fraction of its width.
fn finish_probe(p: &egui::Painter, rect: egui::Rect, resp: &egui::Response, playhead: Option<f32>) -> Option<f32> {
    if let Some(f) = playhead {
        let x = rect.left() + f * rect.width();
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.5, Color32::from_rgb(240, 180, 60)),
        );
    }
    if resp.clicked() || resp.dragged() {
        return resp.interact_pointer_pos().map(|pos| (pos.x - rect.left()) / rect.width());
    }
    None
}

/// Ablaufleiste: Abschnitte als Blöcke über die Songzeit, darunter je Feld eine Spur.
/// Der Schleifenbereich (die ersten `loop_bars` Takte) ist markiert. Nur lesend.
fn draw_flow(
    ui: &mut Ui,
    f: &crate::analysis::FlowView,
    from: i64,
    loop_bars: i64,
    playhead: Option<f32>,
    range: &mut Option<(i64, i64)>,
) -> Option<f32> {
    let lane_h = 9.0;
    let h = 22.0 + lane_h * f.lanes.len() as f32 + 4.0;
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(crate::sheet::sheet_width(ui), h), egui::Sense::click_and_drag());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, Color32::from_gray(24));
    let total = f.total.max(1.0) as f32;
    let x_of = |t: f64| rect.left() + t as f32 / total * rect.width();
    let palette = [
        Color32::from_rgb(70, 110, 170),
        Color32::from_rgb(90, 150, 110),
        Color32::from_rgb(170, 120, 80),
        Color32::from_rgb(140, 100, 160),
    ];
    for (i, s) in f.sections.iter().enumerate() {
        let r = egui::Rect::from_min_max(
            egui::pos2(x_of(s.start), rect.top() + 2.0),
            egui::pos2(x_of(s.start + s.len) - 1.0, rect.top() + 20.0),
        );
        p.rect_filled(r, 2.0, palette[i % palette.len()]);
        p.text(
            r.left_center() + egui::vec2(3.0, 0.0),
            egui::Align2::LEFT_CENTER,
            &s.name,
            egui::FontId::proportional(10.0),
            Color32::WHITE,
        );
    }
    for (n, lane) in f.lanes.iter().enumerate() {
        let top = rect.top() + 22.0 + lane_h * n as f32;
        for (start, len, d) in &lane.spans {
            let r = egui::Rect::from_min_max(
                egui::pos2(x_of(*start), top + 1.0),
                egui::pos2(x_of(start + len) - 1.0, top + lane_h - 1.0),
            );
            p.rect_filled(r, 1.0, Color32::from_rgb(90, (120.0 + 120.0 * d) as u8, 200));
        }
        p.text(
            egui::pos2(rect.left() + 3.0, top + lane_h / 2.0),
            egui::Align2::LEFT_CENTER,
            &lane.name,
            egui::FontId::proportional(8.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 150),
        );
    }
    // Schleifenbereich
    let (l0, l1) = (x_of(from as f64).min(rect.right()), x_of((from + loop_bars) as f64).min(rect.right()));
    let win = egui::Rect::from_min_max(egui::pos2(l0, rect.top()), egui::pos2(l1.max(l0 + 1.0), rect.bottom()));
    p.rect_stroke(win, 0.0, egui::Stroke::new(1.5, Color32::from_rgb(240, 180, 60)), egui::StrokeKind::Inside);
    // Abspielmarke (Anteil der Schleife) auf die Songzeit umgerechnet
    if let Some(fr) = playhead {
        let x = x_of(from as f64 + fr as f64 * loop_bars as f64);
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(2.0, Color32::from_rgb(255, 230, 120)),
        );
    }
    // Doppelklick auf einen Abschnitt: genau diesen Abschnitt in Schleife legen
    if resp.double_clicked() {
        let pos = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.latest_pos()))?;
        let bar = ((pos.x - rect.left()) / rect.width()) as f64 * total as f64;
        if let Some(sec) = f.sections.iter().find(|sec| sec.start <= bar && bar < sec.start + sec.len) {
            let (a, b) = (sec.start.round() as i64, (sec.start + sec.len).round() as i64);
            *range = Some((a, (b - a).max(1)));
        }
        return None;
    }
    // Klick oder Ziehen springt (innerhalb der Schleife)
    if resp.clicked() || resp.dragged() {
        let pos = resp.interact_pointer_pos()?;
        let bar = ((pos.x - rect.left()) / rect.width()) as f64 * total as f64;
        let fr = (bar - from as f64) / loop_bars.max(1) as f64;
        return Some(fr.clamp(0.0, 1.0) as f32);
    }
    None
}
