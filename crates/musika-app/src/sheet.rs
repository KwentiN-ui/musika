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

use crate::curve;
use crate::roll::{self, Frac};

/// Raster: Sechzehntel eines Taktes.
fn snap16(t: f64) -> Frac {
    Frac((t * 16.0).round().max(0.0) as i64, 16)
}

fn frac_f(f: Frac) -> f64 {
    f.f()
}

/// Notenblatt für `notes(...)`: freie Zeit im Sechzehntelraster, sonst wie das Musterblatt.
pub fn note_sheet(ui: &mut Ui, text: &str) -> Option<SheetOut> {
    let r = roll::find(text)?;
    let mut notes: Vec<(Frac, Frac, i64)> = r.notes.iter().map(|n| (n.start, n.dur, n.value)).collect();
    let orig = notes.clone();
    let end = notes.iter().map(|n| (frac_f(n.0) + frac_f(n.1)).ceil() as i64).max().unwrap_or(0).max(4) as f64;
    let (mut lo, mut hi) = (i64::MAX, i64::MIN);
    for n in &notes {
        lo = lo.min(n.2);
        hi = hi.max(n.2);
    }
    if lo > hi {
        (lo, hi) = (1, 5);
    }
    let (lo, hi) = (lo - 2, (hi + 2).max(lo + 5));
    // Beim Ziehen bleibt der Wertebereich stehen, sonst läuft die Note in der obersten Zeile davon.
    let frozen_id = ui.next_auto_id().with("range");
    let frozen = ui.data(|d| d.get_temp::<(i64, i64)>(frozen_id)).filter(|_| ui.input(|i| i.pointer.any_down()));
    let (lo, hi) = frozen.unwrap_or((lo, hi));
    let rows = (hi - lo + 1) as usize;
    let row_h = 12.0f32;
    let height = rows.min(16) as f32 * row_h;
    let mut result = SheetOut { text: None, finished: false };
    let mut draw = |ui: &mut Ui| {
        let (rect, resp) = ui
            .allocate_exact_size(egui::vec2(ui.available_width(), rows as f32 * row_h), egui::Sense::click_and_drag());
        let t_of = |x: f32| ((x - rect.left()) / rect.width()) as f64 * end;
        let x_of = |t: f64| rect.left() + (t / end) as f32 * rect.width();
        let value_of = |y: f32| lo + ((rect.bottom() - y) / row_h).floor() as i64;
        let y_of = |v: i64| rect.bottom() - (v - lo + 1) as f32 * row_h;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 2.0, Color32::from_gray(24));
        for q in 0..=(end as i64 * 4) {
            let strong = q % 4 == 0;
            let x = x_of(q as f64 / 4.0);
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, Color32::from_gray(if strong { 62 } else { 36 })),
            );
        }
        let note_rect = |n: &(Frac, Frac, i64)| {
            let (x0, x1) = (x_of(frac_f(n.0)), x_of(frac_f(n.0) + frac_f(n.1)));
            egui::Rect::from_min_max(
                egui::pos2(x0 + 0.5, y_of(n.2) + 1.0),
                egui::pos2((x1 - 0.5).max(x0 + 3.0), y_of(n.2) + row_h - 1.0),
            )
        };
        for n in &notes {
            p.rect_filled(note_rect(n), 2.0, Color32::from_rgb(70, 200, 170));
        }
        let hit = |notes: &[(Frac, Frac, i64)], pos: egui::Pos2| notes.iter().position(|n| note_rect(n).contains(pos));
        let id = resp.id.with("grab");
        if resp.drag_started() {
            let grab = ui.input(|i| i.pointer.press_origin()).and_then(|pos| {
                let i = hit(&notes, pos)?;
                let r = note_rect(&notes[i]);
                let edge = pos.x > r.right() - EDGE;
                Some((i, edge, t_of(pos.x) - frac_f(notes[i].0)))
            });
            ui.data_mut(|d| d.insert_temp(id, grab));
            ui.data_mut(|d| d.insert_temp(frozen_id, (lo, hi)));
        }
        if resp.drag_stopped() {
            ui.data_mut(|d| d.remove::<(i64, i64)>(frozen_id));
        }
        if resp.dragged() {
            let held = ui.data(|d| d.get_temp::<Option<(usize, bool, f64)>>(id)).flatten();
            if let (Some((i, edge, off)), Some(pos)) = (held, resp.interact_pointer_pos()) {
                let free = ui.input(|inp| inp.modifiers.alt);
                let snap = |t: f64| if free { Frac((t * 256.0).round().max(0.0) as i64, 256) } else { snap16(t) };
                if edge {
                    let d = (t_of(pos.x) - frac_f(notes[i].0)).max(1.0 / 16.0);
                    notes[i].1 = if free { snap(d) } else { Frac((d * 16.0).round().max(1.0) as i64, 16) };
                } else {
                    notes[i].0 = snap(t_of(pos.x) - off);
                    notes[i].2 = value_of(pos.y);
                }
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                match hit(&notes, pos) {
                    Some(i) if resp.secondary_clicked() => {
                        notes.remove(i);
                    }
                    Some(_) => {}
                    None if resp.clicked() => {
                        let dur = notes.last().map_or(Frac(1, 4), |n| n.1);
                        notes.push((snap16(t_of(pos.x)), dur, value_of(pos.y)));
                    }
                    None => {}
                }
            }
            result.finished = true;
        }
        if resp.drag_stopped() {
            result.finished = true;
        }
    };
    if rows > 16 {
        egui::ScrollArea::vertical().max_height(height).show(ui, |ui| draw(ui));
    } else {
        draw(ui);
    }
    if notes != orig {
        result.text = Some(r.write(text, &notes));
    }
    Some(result)
}

/// Kurve für `curve([at(..), ..])`: Punkte ziehen (Zeit im Sechzehntelraster, Wert), Klick auf die Fläche setzt einen
/// Punkt, Rechtsklick löscht ihn. Punkte stehen in Zeitreihenfolge im Text.
pub fn curve_sheet(ui: &mut Ui, text: &str) -> Option<SheetOut> {
    let c = curve::find(text)?;
    let mut pts: Vec<(Frac, f64)> = c.points.iter().map(|p| (p.t, p.v)).collect();
    let orig = pts.clone();
    let end = pts.iter().map(|p| frac_f(p.0).ceil() as i64).max().unwrap_or(0).max(4) as f64;
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for p in &pts {
        lo = lo.min(p.1);
        hi = hi.max(p.1);
    }
    let mut result = SheetOut { text: None, finished: false };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 100.0), egui::Sense::click_and_drag());
    let t_of = |x: f32| ((x - rect.left()) / rect.width()) as f64 * end;
    let x_of = |t: f64| rect.left() + (t / end) as f32 * rect.width();
    let v_of = |y: f32| lo + ((rect.bottom() - 8.0 - y) / (rect.height() - 16.0)) as f64 * (hi - lo);
    let y_of = |v: f64| rect.bottom() - 8.0 - ((v - lo) / (hi - lo)) as f32 * (rect.height() - 16.0);
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, Color32::from_gray(24));
    for q in 0..=(end as i64 * 4) {
        let x = x_of(q as f64 / 4.0);
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, Color32::from_gray(if q % 4 == 0 { 62 } else { 36 })),
        );
    }
    for (v, a) in [(hi, egui::Align2::LEFT_TOP), (lo, egui::Align2::LEFT_BOTTOM)] {
        p.text(
            egui::pos2(rect.left() + 3.0, y_of(v)),
            a,
            format!("{v:.2}").trim_end_matches('0').trim_end_matches('.'),
            egui::FontId::monospace(9.0),
            Color32::from_gray(110),
        );
    }
    let screen = |pts: &[(Frac, f64)]| -> Vec<egui::Pos2> {
        pts.iter().map(|&(t, v)| egui::pos2(x_of(frac_f(t)), y_of(v))).collect()
    };
    let mut sorted = pts.clone();
    sorted.sort_by(|a, b| frac_f(a.0).total_cmp(&frac_f(b.0)));
    let line = screen(&sorted);
    if let (Some(f), Some(l)) = (line.first(), line.last()) {
        let mut l2 = vec![egui::pos2(rect.left(), f.y)];
        l2.extend(&line);
        l2.push(egui::pos2(rect.right().max(l.x), l.y));
        p.add(egui::Shape::line(l2, egui::Stroke::new(2.0, Color32::from_rgb(70, 200, 170))));
    }
    for d in screen(&pts) {
        p.circle_filled(d, 4.5, Color32::from_rgb(240, 180, 60));
    }
    let near = |pts: &[(Frac, f64)], pos: egui::Pos2| screen(pts).iter().position(|d| d.distance(pos) < 9.0);
    let id = resp.id.with("grab");
    if resp.drag_started() {
        let g = ui.input(|i| i.pointer.press_origin()).and_then(|pos| near(&pts, pos));
        ui.data_mut(|d| d.insert_temp(id, g));
    }
    if resp.dragged() {
        let held = ui.data(|d| d.get_temp::<Option<usize>>(id)).flatten();
        if let (Some(i), Some(pos)) = (held, resp.interact_pointer_pos()) {
            let free = ui.input(|inp| inp.modifiers.alt);
            let t = t_of(pos.x);
            pts[i] = (
                if free { Frac((t * 256.0).round().max(0.0) as i64, 256) } else { snap16(t) },
                v_of(pos.y).clamp(lo, hi),
            );
            // Zeitreihenfolge im Text: den gezogenen Punkt neu einsortieren und merken, wo er jetzt steht
            let moved = pts[i];
            pts.sort_by(|a, b| frac_f(a.0).total_cmp(&frac_f(b.0)));
            let at = pts.iter().position(|q| *q == moved);
            ui.data_mut(|d| d.insert_temp(id, at));
        }
    } else if resp.clicked() || resp.secondary_clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            match near(&pts, pos) {
                Some(i) if resp.secondary_clicked() => {
                    pts.remove(i);
                }
                Some(_) => {}
                None if resp.clicked() => {
                    pts.push((snap16(t_of(pos.x)), v_of(pos.y).clamp(lo, hi)));
                    pts.sort_by(|a, b| frac_f(a.0).total_cmp(&frac_f(b.0)));
                }
                None => {}
            }
        }
        result.finished = true;
    }
    if resp.drag_stopped() {
        result.finished = true;
    }
    if pts != orig {
        result.text = Some(c.write(text, &pts));
    }
    Some(result)
}
