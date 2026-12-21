use crate::analysis::{analyze, Analysis, Probe};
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
    pub bars: i64,
    pub looping: bool,
    /// Zelle, die allein gehört wird; sonst der Ausgang
    pub solo: Option<String>,
    /// Zuletzt geladene oder gespeicherte Datei
    pub path: Option<std::path::PathBuf>,
    dialog: Option<std::sync::mpsc::Receiver<Dialog>>,
    bar_secs: f64,
}

impl App {
    /// Mit Tonausgabe (`audio = true`) oder ohne (Tests).
    pub fn new(audio: bool) -> App {
        let (core, out, status) = if audio {
            match Output::start() {
                Ok(o) => (Some(o.core.clone()), Some(o), String::new()),
                Err(e) => (None, None, format!("Kein Ton: {e}")),
            }
        } else {
            (Some(Core::new()), None, String::new())
        };
        let cells = split_cells(START);
        let committed = cells.clone();
        let analysis = analyze(LIBRARY, &cells, 4);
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
            bars: 8,
            looping: true,
            solo: None,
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

    pub fn reanalyze(&mut self) {
        self.analysis = analyze(&self.lib, &self.cells, 4);
    }

    pub fn load_source(&mut self, src: &str) {
        self.cells = split_cells(src);
        self.committed = self.cells.clone();
        self.solo = None;
        self.reanalyze();
        self.request_render();
    }

    fn request_render(&mut self) {
        if self.core.is_none() || (!self.analysis.has_output && self.solo.is_none()) {
            return;
        }
        let src = join_cells(&self.committed);
        self.pending = Some(self.worker.submit(&self.lib, &src, self.solo.clone(), self.bars));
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

    pub fn hear(&mut self, name: Option<String>) {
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
        self.pending = None;
        match done.result {
            Ok((buf, bar)) => {
                self.bar_secs = bar;
                if let Some(c) = &self.core {
                    c.set_buffer(buf);
                    c.set_looping(self.looping);
                }
                self.status = match &self.solo {
                    Some(n) => format!("Bereit: hört `{n}`"),
                    None => "Bereit: Ausgang".into(),
                };
                if self.autoplay {
                    self.autoplay = false;
                    self.play();
                }
            }
            // Fehlerhafte Zellen schweigen: der letzte gültige Stand läuft weiter.
            Err(m) => self.status = m,
        }
    }

    pub fn open_file(&mut self, p: &std::path::Path) {
        match std::fs::read_to_string(p) {
            Ok(s) => {
                self.load_source(&s);
                self.status = format!("{} geladen", p.display());
                self.path = Some(p.to_path_buf());
            }
            Err(e) => self.status = format!("Laden: {e}"),
        }
    }

    pub fn save_file(&mut self, p: &std::path::Path) {
        self.status = match std::fs::write(p, self.source()) {
            Ok(()) => {
                self.path = Some(p.to_path_buf());
                format!("{} gespeichert", p.display())
            }
            Err(e) => format!("Speichern: {e}"),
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
        egui::Panel::top("transport").show(ui, |ui| self.transport(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                for k in 0..self.cells.len() {
                    self.cell(ui, k);
                    ui.add_space(6.0);
                }
                if ui.button("+ Zelle").clicked() {
                    self.cells.push("neu = 1".into());
                    self.committed.push("neu = 1".into());
                    self.reanalyze();
                }
            });
        });
        let playing = self.core.as_ref().is_some_and(|c| c.is_playing());
        if self.is_busy() || playing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn transport(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let playing = self.core.as_ref().is_some_and(|c| c.is_playing());
            if ui.button(if playing { "Stopp" } else { "Spielen" }).clicked() {
                if playing {
                    self.stop();
                } else {
                    self.play();
                }
            }
            if ui.checkbox(&mut self.looping, "Schleife").changed() {
                if let Some(c) = &self.core {
                    c.set_looping(self.looping);
                }
            }
            let mut bars = self.bars;
            if ui.add(egui::DragValue::new(&mut bars).range(1..=64).suffix(" Takte")).changed() {
                self.bars = bars;
                self.request_render();
            }
            let hearing = match &self.solo {
                Some(n) => format!("hört: {n}"),
                None => "hört: Ausgang".into(),
            };
            ui.label(hearing);
            if self.solo.is_some() && ui.button("Ausgang").clicked() {
                self.hear(None);
            }
            if let Some(c) = &self.core {
                let bar = c.position_secs() / self.bar_secs;
                ui.label(format!("Takt {:.2}", bar + 1.0));
            }
            ui.separator();
            ui.label(&self.status);
        });
        ui.horizontal(|ui| {
            if ui.button("Öffnen...").clicked() {
                self.ask(false);
            }
            if ui.button("Speichern").clicked() {
                match self.path.clone() {
                    Some(p) => self.save_file(&p),
                    None => self.ask(true),
                }
            }
            if ui.button("Speichern unter...").clicked() {
                self.ask(true);
            }
            ui.label(
                self.path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map_or_else(|| "(ohne Datei)".to_string(), |n| n.to_string_lossy().into_owned()),
            );
            ui.weak("Strg+Enter übernimmt eine Zelle, Alt+Pfeil hoch/runter dreht die Zahl am Cursor");
        });
    }

    fn cell(&mut self, ui: &mut Ui, k: usize) {
        let info = self.analysis.infos.get(k).cloned();
        let id = egui::Id::unique(("zelle", k));
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                let name = info.as_ref().and_then(|i| i.name.clone()).unwrap_or_else(|| "?".into());
                ui.label(RichText::new(&name).strong());
                match info.as_ref().and_then(|i| i.ty.clone()) {
                    Some(t) => ui.label(RichText::new(t).weak()),
                    None => ui.label(RichText::new("schweigt").color(Color32::from_rgb(200, 90, 90))),
                };
                if info.as_ref().is_some_and(|i| i.sound) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Hören").clicked() {
                            self.hear(Some(name.clone()));
                        }
                    });
                }
            });
            let focused = ui.ctx().memory(|m| m.has_focus(id));
            let mut commit = false;
            let mut bump = None;
            if focused {
                ui.input_mut(|i| {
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
            let rows = self.cells[k].lines().count().max(1);
            let mut out = egui::TextEdit::multiline(&mut self.cells[k])
                .id(id)
                .code_editor()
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
            if out.response.lost_focus() {
                commit = true;
            }
            if commit {
                self.commit(k);
            }
            if let Some(i) = &info {
                for m in &i.messages {
                    ui.label(RichText::new(m).monospace().color(Color32::from_rgb(220, 110, 110)));
                }
                draw_probe(ui, &i.probe, self.analysis.probe_bars);
            }
        });
    }
}

fn draw_probe(ui: &mut Ui, probe: &Probe, bars: i64) {
    let h = 64.0;
    match probe {
        Probe::None => {}
        Probe::Text(t) => {
            ui.label(RichText::new(t).weak());
        }
        Probe::Events(evs) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            grid(&p, rect, bars);
            if evs.is_empty() {
                return;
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
        }
        Probe::Curve(v) => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 2.0, Color32::from_gray(24));
            grid(&p, rect, bars);
            let vals: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
            if vals.is_empty() {
                return;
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
