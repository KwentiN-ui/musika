//! Musterblatt: Anzeige und Editor eines flachen Musterliterals in einem Bild. Spalten sind die Schritte,
//! Zeilen die Werte. Ziehen verschiebt eine Note (seitlich in den Schritten, auf und ab im Wert), Ziehen am
//! rechten Rand ändert die Länge (`1@3`), Klick auf Leeres setzt, Klick auf eine Note oder Rechtsklick löscht.
//! Der Text läuft beim Ziehen mit; übernommen und gerechnet wird beim Loslassen.
use crate::tiles::{self, Note};
use egui::{Color32, Ui};

/// Ergebnis eines Frames: neuer Zellentext (falls geändert) und ob die Bedienung damit abgeschlossen ist.
pub struct SheetOut {
    pub text: Option<String>,
    pub finished: bool,
}

#[derive(Clone, Copy)]
enum Grab {
    /// Note ab Spalte `start`, gegriffen `off` Spalten hinter ihrem Anfang
    Move {
        start: usize,
        off: usize,
    },
    Resize {
        start: usize,
    },
}

const EDGE: f32 = 6.0;

fn value(tok: &str) -> Option<i64> {
    tok.parse::<i64>().ok().filter(|v| *v >= 0)
}

/// Zeigt das Musterblatt für das erste flache Muster in `text`. `None`, wenn es keines gibt.
pub fn pattern_sheet(ui: &mut Ui, text: &str) -> Option<SheetOut> {
    let t = tiles::find(text)?;
    let (mut notes, mut cols) = tiles::notes_of(&t.tokens);
    let orig = notes.clone();
    let orig_cols = cols;
    // Zeilenbereich: kleinster bis größter Wert plus zwei Zeilen Rand. Während eines Zugs bleibt er fest,
    // sonst wüchse die Fläche unter der Maus mit (Wert läuft davon); neu bemessen wird nach dem Loslassen.
    let sheet_id = ui.next_auto_id();
    let frozen_id = sheet_id.with("range");
    let frozen = ui.data(|d| d.get_temp::<(i64, i64)>(frozen_id)).filter(|_| ui.input(|i| i.pointer.any_down()));
    let (mut lo, mut hi) = (i64::MAX, i64::MIN);
    for v in notes.iter().filter_map(|n| value(&n.tok)) {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo > hi {
        (lo, hi) = (1, 3);
    }
    let (lo, hi) = frozen.unwrap_or_else(|| {
        let lo = (lo - 2).max(0);
        (lo, (hi + 2).max(lo + 4))
    });
    let rows = (hi - lo + 1) as usize;
    let row_h = if rows <= 8 { 16.0f32 } else { 12.0 };
    let height = rows.min(16) as f32 * row_h;
    let mut result = SheetOut { text: None, finished: false };
    let scroll = rows > 16;
    let mut draw = |ui: &mut Ui| {
        let (rect, resp) = ui
            .allocate_exact_size(egui::vec2(ui.available_width(), rows as f32 * row_h), egui::Sense::click_and_drag());
        let cw = rect.width() / cols.max(1) as f32;
        let col_of = |x: f32| (((x - rect.left()) / cw).floor().max(0.0) as usize).min(cols.max(1) - 1);
        let value_of = |y: f32| (lo + ((rect.bottom() - y) / row_h).floor() as i64).clamp(lo, hi);
        let y_of = |v: i64| rect.bottom() - (v - lo + 1) as f32 * row_h;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 2.0, Color32::from_gray(24));
        for r in 0..rows {
            if (lo + r as i64) % 2 == 0 {
                let y = rect.bottom() - (r + 1) as f32 * row_h;
                p.rect_filled(
                    egui::Rect::from_min_size(egui::pos2(rect.left(), y), egui::vec2(rect.width(), row_h)),
                    0.0,
                    Color32::from_gray(27),
                );
            }
        }
        for c in 0..=cols {
            let x = rect.left() + c as f32 * cw;
            let g = if c % 4 == 0 { 62 } else { 40 };
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, Color32::from_gray(g)),
            );
        }
        let rect_of = |n: &Note| {
            let y = value(&n.tok).map_or(rect.bottom() - row_h, y_of);
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + n.start as f32 * cw + 1.0, y + 1.0),
                egui::vec2(n.len as f32 * cw - 2.0, row_h - 2.0),
            )
        };
        for n in &notes {
            let r = rect_of(n);
            p.rect_filled(r, 2.0, Color32::from_rgb(70, 200, 170));
            p.text(
                r.left_center() + egui::vec2(4.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &n.tok,
                egui::FontId::monospace(10.0),
                Color32::BLACK,
            );
        }
        let at = |notes: &[Note], c: usize| notes.iter().position(|n| n.start <= c && c < n.start + n.len);
        let near_edge = |n: &Note, x: f32| x > rect.left() + (n.start + n.len) as f32 * cw - EDGE;
        if let Some(pos) = resp.hover_pos() {
            if at(&notes, col_of(pos.x)).is_some_and(|i| near_edge(&notes[i], pos.x)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
        let grab_id = resp.id.with("grab");
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(frozen_id, (lo, hi)));
            // gegriffen wird dort, wo die Maustaste gedrückt wurde, nicht wo der Zug erkannt wurde
            let grab = ui.input(|i| i.pointer.press_origin()).and_then(|pos| {
                let c = col_of(pos.x);
                let i = at(&notes, c)?;
                let n = &notes[i];
                Some(if near_edge(n, pos.x) {
                    Grab::Resize { start: n.start }
                } else {
                    Grab::Move { start: n.start, off: c - n.start }
                })
            });
            ui.data_mut(|d| d.insert_temp(grab_id, grab));
        }
        if resp.dragged() {
            let held = ui.data(|d| d.get_temp::<Option<Grab>>(grab_id)).flatten();
            if let (Some(grab), Some(pos)) = (held, resp.interact_pointer_pos()) {
                match grab {
                    Grab::Move { start, off } => {
                        if let Some(i) = notes.iter().position(|n| n.start == start) {
                            let len = notes[i].len;
                            let to = (col_of(pos.x) as i64 - off as i64).clamp(0, (cols - len) as i64) as usize;
                            if tiles::fits(&notes, Some(i), to, len, cols) {
                                notes[i].start = to;
                            }
                            if value(&notes[i].tok).is_some() {
                                notes[i].tok = value_of(pos.y).to_string();
                            }
                            let s = notes[i].start;
                            ui.data_mut(|d| d.insert_temp(grab_id, Some(Grab::Move { start: s, off })));
                        }
                    }
                    Grab::Resize { start } => {
                        if let Some(i) = notes.iter().position(|n| n.start == start) {
                            let new_len = (col_of(pos.x) + 1).saturating_sub(start).max(1);
                            if tiles::fits(&notes, Some(i), start, new_len, cols) {
                                notes[i].len = new_len;
                            }
                        }
                    }
                }
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let c = col_of(pos.x);
                match at(&notes, c) {
                    // Gelöscht wird nur mit Rechtsklick; ein Linksklick auf eine Note tut (noch) nichts
                    Some(i) if resp.secondary_clicked() => {
                        notes.remove(i);
                    }
                    Some(_) => {}
                    None if resp.clicked() => {
                        let tok = if notes.iter().any(|n| value(&n.tok).is_some()) || notes.is_empty() {
                            value_of(pos.y).to_string()
                        } else {
                            notes.last().map_or("1".into(), |n| n.tok.clone())
                        };
                        notes.push(Note { start: c, len: 1, tok });
                    }
                    None => {}
                }
            }
            result.finished = true;
        }
        if resp.drag_stopped() {
            result.finished = true;
            ui.data_mut(|d| d.remove::<(i64, i64)>(frozen_id));
        }
        if let Some(pos) = resp.hover_pos() {
            if resp.hovered() && at(&notes, col_of(pos.x)).is_none() && !resp.dragged() {
                let c = col_of(pos.x);
                let r = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + c as f32 * cw + 1.0, y_of(value_of(pos.y)) + 1.0),
                    egui::vec2(cw - 2.0, row_h - 2.0),
                );
                p.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(70, 200, 170, 45));
            }
        }
    };
    if scroll {
        egui::ScrollArea::vertical().max_height(height).show(ui, |ui| draw(ui));
    } else {
        draw(ui);
    }
    // Schritte hinzufügen oder wegnehmen
    ui.horizontal(|ui| {
        if ui.small_button("+ step").clicked() {
            cols += 1;
            result.finished = true;
        }
        if ui.small_button("- step").clicked() && cols > 1 && notes.iter().all(|n| n.start + n.len < cols) {
            cols -= 1;
            result.finished = true;
        }
    });
    notes.sort_by_key(|n| n.start);
    if notes != orig || cols != orig_cols {
        result.text = Some(tiles::write(text, &t, &tiles::steps_of(&notes, cols)));
    }
    Some(result)
}
