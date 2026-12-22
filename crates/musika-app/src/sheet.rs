//! Musterblatt: Anzeige und Editor eines flachen Musterliterals in einem Bild. Spalten sind die Schritte,
//! Zeilen die Werte. Ziehen verschiebt eine Note (seitlich in den Schritten, auf und ab im Wert), Ziehen am
//! rechten Rand ändert die Länge (`1@3`), Klick auf Leeres setzt, Klick auf eine Note oder Rechtsklick löscht.
//! Der Text läuft beim Ziehen mit; übernommen und gerechnet wird beim Loslassen.
use crate::analysis::RowLabels;
use crate::curve::{self, At};
use crate::roll::{self, Frac};
use crate::tiles::{self, Note};
use egui::{Color32, Ui};

/// Ergebnis eines Frames: neuer Zellentext (falls geändert) und ob die Bedienung damit abgeschlossen ist.
pub struct SheetOut {
    pub text: Option<String>,
    pub finished: bool,
}

#[derive(Clone)]
enum Grab {
    /// Auswahl verschieben (`copy`: Strg beim Greifen, die Vorlagen bleiben stehen). `snap` ist der Zustand beim Greifen,
    /// `sel` die gewählten Anfangsspalten darin, `col0`/`row0` Spalte und Wert unter der Maus beim Greifen.
    Move {
        snap: Vec<Note>,
        sel: Vec<usize>,
        copy: bool,
        col0: i64,
        row0: i64,
    },
    Resize {
        start: usize,
    },
    /// Rahmen aufziehen; `base` ist die vorherige Auswahl (mit Umschalt bleibt sie erhalten)
    Band {
        origin: egui::Pos2,
        base: Vec<usize>,
    },
}

/// Tasten, die ein fokussiertes Blatt für seine Auswahl liest (Regel 3 aus `fach-editoren.md`).
#[derive(Default)]
struct Keys {
    dx: i64,
    dy: i64,
    delete: bool,
    duplicate: bool,
    escape: bool,
}

fn read_keys(ui: &Ui, focused: bool, has_sel: bool) -> Keys {
    let mut k = Keys::default();
    if !focused {
        return k;
    }
    ui.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        // Pfeile, Entf und Strg+D gehören dem Blatt nur, wenn etwas gewählt ist
        if has_sel {
            for (key, dx, dy) in [
                (egui::Key::ArrowLeft, -1, 0),
                (egui::Key::ArrowRight, 1, 0),
                (egui::Key::ArrowUp, 0, 1),
                (egui::Key::ArrowDown, 0, -1),
            ] {
                while i.consume_key(none, key) {
                    k.dx += dx;
                    k.dy += dy;
                }
            }
            k.delete = i.consume_key(none, egui::Key::Delete) | i.consume_key(none, egui::Key::Backspace);
            k.duplicate = i.consume_key(egui::Modifiers::COMMAND, egui::Key::D);
        }
        k.escape = i.consume_key(none, egui::Key::Escape);
    });
    k
}

fn sel_id(id: egui::Id) -> egui::Id {
    id.with("sel")
}

/// Die Auswahl gehört zu einem Inhalt (`key`: Schlüssel des Literals, wie es im Text steht). Passt er nicht mehr, weil der
/// Text von Hand oder in einem anderen Literal derselben Zelle geändert wurde, gilt keine Auswahl.
fn sel_get(ui: &Ui, id: egui::Id, key: &str) -> Vec<usize> {
    ui.data(|d| d.get_temp::<(String, Vec<usize>)>(sel_id(id)))
        .filter(|(k, _)| k == key)
        .map(|(_, s)| s)
        .unwrap_or_default()
}

/// Speichert die Auswahl samt Schlüssel des Inhalts nach den eigenen Änderungen des Blatts.
fn sel_set(ui: &Ui, id: egui::Id, key: String, sel: Vec<usize>) {
    ui.data_mut(|d| d.insert_temp(sel_id(id), (key, sel)));
}

/// Hält Pfeile und Esc beim Blatt (egui würde sonst den Fokus weiterreichen), solange etwas gewählt ist; Esc ohne Auswahl
/// gibt den Fokus ab.
fn hold_keys(ui: &Ui, resp: &egui::Response, escaped: bool, sel_was_empty: bool) {
    if !resp.has_focus() {
        return;
    }
    if escaped && sel_was_empty {
        resp.surrender_focus();
        ui.data_mut(|d| d.insert_temp(resp.id.with("had_focus"), 0u64));
        return;
    }
    let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, escape: true, tab: false };
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
}

fn toggled(mut sel: Vec<usize>, x: usize) -> Vec<usize> {
    match sel.iter().position(|&v| v == x) {
        Some(p) => {
            sel.remove(p);
        }
        None => sel.push(x),
    }
    sel
}

const SEL_COLOR: Color32 = Color32::from_rgb(250, 250, 250);
const BAND_STROKE: egui::Stroke = egui::Stroke { width: 1.0, color: SEL_COLOR };

/// Verschiebt die gewählten Noten um `dc` Spalten und `dv` Werte (oder kopiert sie dorthin). `None`, wenn sie nicht
/// passen (aus dem Blatt oder auf eine andere Note). Liefert die neuen Noten und die neuen Anfangsspalten der Auswahl.
fn move_group(
    snap: &[Note],
    sel: &[usize],
    copy: bool,
    (dc, dv): (i64, i64),
    cols: usize,
    (lo, hi): (i64, i64),
) -> Option<(Vec<Note>, Vec<usize>)> {
    let moving: Vec<&Note> = snap.iter().filter(|n| sel.contains(&n.start)).collect();
    if moving.is_empty() {
        return None;
    }
    let min_s = moving.iter().map(|n| n.start).min()? as i64;
    let max_e = moving.iter().map(|n| n.start + n.len).max()? as i64;
    if min_s + dc < 0 || max_e + dc > cols as i64 {
        return None;
    }
    // Der Wertversatz gilt für die ganze Gruppe: stößt eine Note an den Rand, bleiben die Abstände erhalten
    let values: Vec<i64> = moving.iter().filter_map(|n| value(&n.tok)).collect();
    let dv = match (values.iter().min(), values.iter().max()) {
        (Some(&mn), Some(&mx)) => dv.clamp(lo - mn, hi - mx),
        _ => 0,
    };
    let moved: Vec<Note> = moving
        .iter()
        .map(|n| Note {
            start: (n.start as i64 + dc) as usize,
            len: n.len,
            tok: value(&n.tok).map_or(n.tok.clone(), |v| (v + dv).to_string()),
        })
        .collect();
    let mut rest: Vec<Note> = snap.iter().filter(|n| copy || !sel.contains(&n.start)).cloned().collect();
    let clash = moved.iter().any(|m| rest.iter().any(|r| m.start < r.start + r.len && r.start < m.start + m.len));
    if clash {
        return None;
    }
    let starts = moved.iter().map(|n| n.start).collect();
    rest.extend(moved);
    rest.sort_by_key(|n| n.start);
    Some((rest, starts))
}

const EDGE: f32 = 6.0;

fn value(tok: &str) -> Option<i64> {
    tok.parse::<i64>().ok()
}

/// Zeigt das Musterblatt für das erste flache Muster in `text`. `None`, wenn es keines gibt.
pub fn pattern_sheet(ui: &mut Ui, id: egui::Id, labels: Option<&RowLabels>, text: &str) -> Option<SheetOut> {
    let t = tiles::find(text)?;
    let (mut notes, mut cols) = tiles::notes_of(&t.tokens);
    // Nur gesperrte Blöcke: das Blatt hätte nichts zu bieten, bearbeitet wird im Text
    if !notes.is_empty()
        && notes.iter().all(|n| tiles::is_opaque(&n.tok))
        && t.tokens.iter().all(|x| tiles::is_opaque(x))
    {
        return None;
    }
    let orig = notes.clone();
    let orig_cols = cols;
    // Zeilenbereich: kleinster bis größter Wert plus zwei Zeilen Rand. Während eines Zugs bleibt er fest,
    // sonst wüchse die Fläche unter der Maus mit (Wert läuft davon); neu bemessen wird nach dem Loslassen.
    let sheet_id = id.with("pattern_sheet");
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
        // Werte unter 0 gibt es nur, wenn das Muster welche hat
        let lo = (lo - 2).max(if lo < 0 { i64::MIN } else { 0 });
        (lo, (hi + 2).max(lo + 4))
    });
    // Schlagzeugraster: alle Klänge als Zeilen, auch die unbenutzten
    let (lo, hi) = labels.and_then(|l| l.drum_rows).map_or((lo, hi), |n| (lo.min(1), n.max(hi)));
    let rows = (hi - lo + 1) as usize;
    let row_h = if rows <= 8 { 16.0f32 } else { 12.0 };
    let height = rows.min(16) as f32 * row_h;
    let mut result = SheetOut { text: None, finished: false };
    if let Some(w) = &t.wrap {
        ui.weak(format!(
            "inside {}{}",
            w.text,
            w.per_cycle.map_or(String::new(), |n| format!(": {n} steps per bar, thick lines mark the bars"))
        ));
    }
    let scroll = rows > 16;
    let mut draw = |ui: &mut Ui| {
        let (rect, resp) = area(ui, egui::vec2(sheet_width(ui), rows as f32 * row_h), sheet_id.with("area"));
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
        draw_row_labels(&p, labels, rect, lo, rows, row_h, false);
        for c in 0..=cols {
            let x = rect.left() + c as f32 * cw;
            let every = t.wrap.as_ref().and_then(|w| w.per_cycle).unwrap_or(4);
            let g = if c % every == 0 { 62 } else { 40 };
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, Color32::from_gray(g)),
            );
        }
        let rect_of = |n: &Note| {
            if tiles::is_opaque(&n.tok) {
                // Blöcke gehören zu keinem Wert: sie reichen über die ganze Höhe
                return egui::Rect::from_min_size(
                    egui::pos2(rect.left() + n.start as f32 * cw + 1.0, rect.top() + 1.0),
                    egui::vec2(n.len as f32 * cw - 2.0, rect.height() - 2.0),
                );
            }
            let y = value(&n.tok).map_or(rect.bottom() - row_h, y_of);
            egui::Rect::from_min_size(
                egui::pos2(rect.left() + n.start as f32 * cw + 1.0, y + 1.0),
                egui::vec2(n.len as f32 * cw - 2.0, row_h - 2.0),
            )
        };
        for n in &notes {
            let r = rect_of(n);
            // Was das Blatt nicht zerlegt (`<a b>*2`, `[1 2]`), steht gesperrt als blasser Block (Regel 9)
            let opaque = tiles::is_opaque(&n.tok);
            if opaque {
                p.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(90, 115, 170, 60));
                p.rect_stroke(
                    r,
                    2.0,
                    egui::Stroke::new(1.0, Color32::from_rgb(90, 115, 170)),
                    egui::StrokeKind::Inside,
                );
            } else {
                p.rect_filled(r, 2.0, Color32::from_rgb(70, 200, 170));
            }
            p.with_clip_rect(r.shrink2(egui::vec2(1.0, 0.0))).text(
                if opaque { r.left_top() + egui::vec2(4.0, 2.0) } else { r.left_center() + egui::vec2(4.0, 0.0) },
                if opaque { egui::Align2::LEFT_TOP } else { egui::Align2::LEFT_CENTER },
                &n.tok,
                egui::FontId::monospace(10.0),
                if opaque { Color32::from_gray(225) } else { Color32::BLACK },
            );
        }
        draw_row_labels(&p, labels, rect, lo, rows, row_h, true);
        let at = |notes: &[Note], c: usize| notes.iter().position(|n| n.start <= c && c < n.start + n.len);
        let weights = t.wrap.as_ref().is_none_or(|w| w.weights);
        let near_edge = |n: &Note, x: f32| {
            weights && !tiles::is_opaque(&n.tok) && x > rect.left() + (n.start + n.len) as f32 * cw - EDGE
        };
        if let Some(pos) = resp.hover_pos() {
            if at(&notes, col_of(pos.x)).is_some_and(|i| near_edge(&notes[i], pos.x)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
        }
        let grab_id = resp.id.with("grab");
        let key0 = format!("{orig:?}");
        let mut sel = sel_get(ui, resp.id, &key0);
        let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(frozen_id, (lo, hi)));
            resp.request_focus();
            // gegriffen wird dort, wo die Maustaste gedrückt wurde, nicht wo der Zug erkannt wurde
            let grab = ui.input(|i| i.pointer.press_origin()).map(|pos| {
                let c = col_of(pos.x);
                match at(&notes, c) {
                    Some(i) if near_edge(&notes[i], pos.x) => {
                        sel = vec![notes[i].start];
                        Grab::Resize { start: notes[i].start }
                    }
                    Some(i) => {
                        let s = notes[i].start;
                        if !sel.contains(&s) {
                            sel = if shift { toggled(sel.clone(), s) } else { vec![s] };
                        }
                        Grab::Move {
                            snap: notes.clone(),
                            sel: sel.clone(),
                            copy: ctrl,
                            col0: c as i64,
                            row0: value_of(pos.y),
                        }
                    }
                    None => Grab::Band { origin: pos, base: if shift { sel.clone() } else { vec![] } },
                }
            });
            ui.data_mut(|d| d.insert_temp(grab_id, grab));
        }
        if resp.dragged() {
            let held = ui.data(|d| d.get_temp::<Option<Grab>>(grab_id)).flatten();
            if let (Some(grab), Some(pos)) = (held, resp.interact_pointer_pos()) {
                match grab {
                    Grab::Move { snap, sel: from, copy, col0, row0 } => {
                        let (dc, dv) = (col_of(pos.x) as i64 - col0, value_of(pos.y) - row0);
                        let moved = move_group(&snap, &from, copy, (dc, dv), cols, (lo, hi))
                            .or_else(|| move_group(&snap, &from, copy, (0, dv), cols, (lo, hi)));
                        if let Some((n, s)) = moved {
                            notes = n;
                            sel = s;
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
                    Grab::Band { origin, base } => {
                        let band = egui::Rect::from_two_pos(origin, pos);
                        p.rect_stroke(band, 0.0, BAND_STROKE, egui::StrokeKind::Inside);
                        sel = base;
                        for n in notes.iter().filter(|n| band.intersects(rect_of(n))) {
                            if !sel.contains(&n.start) {
                                sel.push(n.start);
                            }
                        }
                    }
                }
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            resp.request_focus();
            if let Some(pos) = resp.interact_pointer_pos() {
                let c = col_of(pos.x);
                match at(&notes, c) {
                    // Gelöscht wird nur mit Rechtsklick; ein Linksklick wählt
                    Some(i) if resp.secondary_clicked() && tiles::is_opaque(&notes[i].tok) => {}
                    Some(i) if resp.secondary_clicked() => {
                        let s = notes.remove(i).start;
                        sel.retain(|&v| v != s);
                    }
                    Some(i) => {
                        let s = notes[i].start;
                        sel = if shift { toggled(sel.clone(), s) } else { vec![s] };
                    }
                    None if resp.clicked() => {
                        let plain = || notes.iter().rev().find(|n| !tiles::is_opaque(&n.tok));
                        let tok = if notes.iter().any(|n| value(&n.tok).is_some()) || plain().is_none() {
                            value_of(pos.y).to_string()
                        } else {
                            plain().map_or("1".into(), |n| n.tok.clone())
                        };
                        notes.push(Note { start: c, len: 1, tok });
                        sel = vec![c];
                    }
                    None => {}
                }
            }
            result.finished = true;
        }
        // Tasten: Pfeile verschieben die Auswahl um einen Schritt oder Wert, Entf löscht, Strg+D verdoppelt dahinter
        let sel_was_empty = sel.is_empty();
        let keys = read_keys(ui, resp.has_focus(), !sel_was_empty);
        hold_keys(ui, &resp, keys.escape, sel_was_empty);
        if keys.escape {
            sel.clear();
        }
        if !sel.is_empty() {
            if keys.dx != 0 || keys.dy != 0 {
                // Obergrenze `hi + 1`: nach oben darf die Auswahl über den Bereich hinaus, das Blatt wächst dann mit
                if let Some((n, s)) = move_group(&notes, &sel, false, (keys.dx, keys.dy), cols, (lo, hi + 1)) {
                    notes = n;
                    sel = s;
                    result.finished = true;
                }
            }
            if keys.delete {
                notes.retain(|n| !sel.contains(&n.start) || tiles::is_opaque(&n.tok));
                sel.retain(|s| notes.iter().any(|n| n.start == *s));
                result.finished = true;
            }
            if keys.duplicate {
                let min_s = notes.iter().filter(|n| sel.contains(&n.start)).map(|n| n.start).min().unwrap_or(0);
                let max_e = notes.iter().filter(|n| sel.contains(&n.start)).map(|n| n.start + n.len).max().unwrap_or(0);
                let off = max_e - min_s;
                // Das Blatt wächst dabei nicht (mehr Schritte hießen: alle Noten würden schneller); passt die Kopie
                // nicht hinter die Auswahl, geschieht nichts.
                if let Some((n, s)) = move_group(&notes, &sel, true, (off as i64, 0), cols, (lo, hi)) {
                    notes = n;
                    sel = s;
                    result.finished = true;
                }
            }
        }
        sel.retain(|s| notes.iter().any(|n| n.start == *s));
        let key1 = {
            let mut sorted = notes.clone();
            sorted.sort_by_key(|n| n.start);
            format!("{sorted:?}")
        };
        sel_set(ui, resp.id, key1, sel.clone());
        for n in notes.iter().filter(|n| sel.contains(&n.start)) {
            p.rect_stroke(rect_of(n), 2.0, egui::Stroke::new(1.5, SEL_COLOR), egui::StrokeKind::Outside);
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
        result.text = Some(tiles::write(text, &t, &tiles::steps_of(&notes, cols, tiles::rest_glyph(&t.tokens))));
    }
    Some(result)
}

/// Zeit auf dem Raster `den` (Teilung eines Taktes): runden.
fn snap_den(t: f64, den: i64) -> Frac {
    Frac((t * den as f64).round().max(0.0) as i64, den)
}

/// Zum Setzen eines neuen Elements: die Rasterzelle unter der Maus (abrunden).
fn floor_den(t: f64, den: i64) -> Frac {
    Frac((t * den as f64).floor().max(0.0) as i64, den)
}

/// Raster beim Ziehen: das gewählte, mit Alt frei (1/256).
fn grid_of(free: bool, grid: i64) -> i64 {
    if free {
        256
    } else {
        grid
    }
}

fn fadd(a: Frac, b: Frac) -> Frac {
    Frac(a.0 * b.1 + b.0 * a.1, a.1 * b.1).reduced()
}

fn fsub(a: Frac, b: Frac) -> Frac {
    Frac(a.0 * b.1 - b.0 * a.1, a.1 * b.1).reduced()
}

/// Rasterwahl (Regel 4): Viertel, Achtel, Sechzehntel, Zweiunddreißigstel, Achteltriolen. Gilt je Blatt.
fn grid_choice(ui: &mut Ui, id: egui::Id) -> i64 {
    let cur = ui.data(|d| d.get_temp::<i64>(id)).unwrap_or(16);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("grid").small().weak());
        for (d, label) in [(4, "1/4"), (8, "1/8"), (16, "1/16"), (32, "1/32"), (12, "triplets")] {
            if ui.selectable_label(cur == d, egui::RichText::new(label).small()).clicked() {
                ui.data_mut(|data| data.insert_temp(id, d));
            }
        }
    });
    ui.data(|d| d.get_temp::<i64>(id)).unwrap_or(16)
}

/// Sortiert `items` nach `key` (stabil) und führt die Auswahl mit.
fn sort_keep_sel<T: Clone>(items: &mut Vec<T>, key: impl Fn(&T) -> f64, sel: &mut Vec<usize>) {
    let mut idx: Vec<usize> = (0..items.len()).collect();
    idx.sort_by(|&a, &b| key(&items[a]).total_cmp(&key(&items[b])));
    *sel = sel.iter().filter_map(|s| idx.iter().position(|x| x == s)).collect();
    *items = idx.into_iter().map(|i| items[i].clone()).collect();
}

/// Bereich eines Blatts (Wertebereich und Zeitachse), der während eines Zugs stehen bleibt.
#[derive(Clone, Copy)]
struct Frame {
    lo: f64,
    hi: f64,
    end: f64,
}

type RollNote = (Frac, Frac, i64);

/// Schlüssel eines Notenblatt-Inhalts (gekürzte Brüche, damit er den Weg durch den Text übersteht)
fn roll_key(notes: &[RollNote]) -> String {
    format!("{:?}", notes.iter().map(|n| (n.0.reduced(), n.1.reduced(), n.2)).collect::<Vec<_>>())
}

#[derive(Clone)]
enum RollGrab {
    /// Auswahl verschieben: Zustand beim Greifen, gegriffenes Element, Abstand der Maus zu seinem Anfang, Zeile
    Move {
        snap: Vec<RollNote>,
        sel: Vec<usize>,
        g: usize,
        off: f64,
        row0: i64,
        /// bei Strg-Ziehen: Zahl der Elemente vor den Kopien
        copies_from: Option<usize>,
    },
    Resize {
        i: usize,
    },
    Band {
        origin: egui::Pos2,
        base: Vec<usize>,
    },
}

/// Verschiebt die gewählten Noten: `g` (die gegriffene) auf `new_start`, alle anderen um denselben Abstand, und um `dv`
/// Werte. Der Abstand wird so begrenzt, dass keine Note vor 0 oder hinter `end` landet.
fn move_notes(
    snap: &[RollNote],
    sel: &[usize],
    g: usize,
    (new_start, dv): (Frac, i64),
    end: f64,
    (lo, hi): (i64, i64),
    den: i64,
) -> Vec<RollNote> {
    let mut dt = fsub(new_start, snap[g].0);
    let values: Vec<i64> = sel.iter().filter_map(|&i| snap.get(i)).map(|n| n.2).collect();
    let dv = match (values.iter().min(), values.iter().max()) {
        (Some(&mn), Some(&mx)) => dv.clamp(lo - mn, hi - mx),
        _ => 0,
    };
    let chosen = || sel.iter().filter_map(|&i| snap.get(i));
    let min_dt = chosen().map(|n| -n.0.f()).fold(f64::MIN, f64::max);
    let max_dt = chosen().map(|n| (end - n.1.f() - n.0.f()).max(0.0)).fold(f64::MAX, f64::min);
    if dt.f() < min_dt {
        dt = Frac((min_dt * den as f64).ceil() as i64, den);
    }
    if dt.f() > max_dt {
        dt = Frac((max_dt * den as f64).floor() as i64, den);
    }
    snap.iter().enumerate().map(|(i, n)| if sel.contains(&i) { (fadd(n.0, dt), n.1, n.2 + dv) } else { *n }).collect()
}

/// Notenblatt für `notes(...)`: freie Zeit auf einem wählbaren Raster, sonst wie das Musterblatt. Wertebereich und
/// Zeitachse bleiben beim Ziehen stehen und werden nach dem Loslassen neu bemessen. Auswahl, Rahmen, Pfeiltasten,
/// Entf und Strg+D wie im Musterblatt.
pub fn note_sheet(ui: &mut Ui, id: egui::Id, labels: Option<&RowLabels>, text: &str) -> Option<SheetOut> {
    let r = roll::find(text)?;
    let mut notes: Vec<RollNote> = r.notes.iter().map(|n| (n.start, n.dur, n.value)).collect();
    let orig = notes.clone();
    let mut end = notes.iter().map(|n| (n.0.f() + n.1.f()).ceil() as i64).max().unwrap_or(0).max(4) as f64;
    let (mut lo, mut hi) = (i64::MAX, i64::MIN);
    for n in &notes {
        lo = lo.min(n.2);
        hi = hi.max(n.2);
    }
    if lo > hi {
        (lo, hi) = (1, 5);
    }
    let (mut lo, mut hi) = (lo - 2, (hi + 2).max(lo + 5));
    let frozen_id = id.with("notes_frame");
    if let Some(f) = ui.data(|d| d.get_temp::<Frame>(frozen_id)).filter(|_| ui.input(|i| i.pointer.any_down())) {
        (lo, hi, end) = (f.lo as i64, f.hi as i64, f.end);
    }
    let grid = ui.data(|d| d.get_temp::<i64>(frozen_id.with("grid"))).unwrap_or(16);
    let (lo, hi) = labels.and_then(|l| l.drum_rows).map_or((lo, hi), |n| (lo.min(1), n.max(hi)));
    let rows = (hi - lo + 1) as usize;
    let row_h = 12.0f32;
    let height = rows.min(16) as f32 * row_h;
    let mut result = SheetOut { text: None, finished: false };
    let mut draw = |ui: &mut Ui| {
        let (rect, resp) = area(ui, egui::vec2(sheet_width(ui), rows as f32 * row_h), frozen_id.with("area"));
        let t_of = |x: f32| ((x - rect.left()) / rect.width()) as f64 * end;
        let x_of = |t: f64| rect.left() + (t / end) as f32 * rect.width();
        let value_of = |y: f32| (lo + ((rect.bottom() - y) / row_h).floor() as i64).clamp(lo, hi);
        let y_of = |v: i64| rect.bottom() - (v - lo + 1) as f32 * row_h;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 2.0, Color32::from_gray(24));
        draw_row_labels(&p, labels, rect, lo, rows, row_h, false);
        for q in 0..=(end as i64 * grid) {
            let strong = q % grid == 0;
            let x = x_of(q as f64 / grid as f64);
            p.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0, Color32::from_gray(if strong { 62 } else { 36 })),
            );
        }
        let note_rect = |n: &RollNote| {
            let (x0, x1) = (x_of(n.0.f()), x_of(n.0.f() + n.1.f()));
            egui::Rect::from_min_max(
                egui::pos2(x0 + 0.5, y_of(n.2) + 1.0),
                egui::pos2((x1 - 0.5).max(x0 + 3.0), y_of(n.2) + row_h - 1.0),
            )
        };
        for n in &notes {
            p.rect_filled(note_rect(n), 2.0, Color32::from_rgb(70, 200, 170));
        }
        draw_row_labels(&p, labels, rect, lo, rows, row_h, true);
        let hit = |notes: &[RollNote], pos: egui::Pos2| notes.iter().position(|n| note_rect(n).contains(pos));
        let id = resp.id.with("grab");
        let mut sel = sel_get(ui, resp.id, &roll_key(&orig));
        let (shift, ctrl, free) = ui.input(|i| (i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
        let mut resort = false;
        if resp.drag_started() {
            resp.request_focus();
            let grab = ui.input(|i| i.pointer.press_origin()).map(|pos| match hit(&notes, pos) {
                Some(i) => {
                    let r = note_rect(&notes[i]);
                    if pos.x > r.right() - EDGE.min(r.width() / 3.0) {
                        sel = vec![i];
                        return RollGrab::Resize { i };
                    }
                    if !sel.contains(&i) {
                        sel = if shift { toggled(sel.clone(), i) } else { vec![i] };
                    }
                    let mut g = i;
                    let mut copies_from = None;
                    if ctrl {
                        // Strg: die Kopien werden gegriffen, die Vorlagen bleiben
                        copies_from = Some(notes.len());
                        let copies: Vec<RollNote> = sel.iter().map(|&s| notes[s]).collect();
                        g = notes.len() + sel.iter().position(|&s| s == i).unwrap_or(0);
                        sel = (notes.len()..notes.len() + copies.len()).collect();
                        notes.extend(copies);
                    }
                    RollGrab::Move {
                        snap: notes.clone(),
                        sel: sel.clone(),
                        g,
                        off: t_of(pos.x) - notes[g].0.f(),
                        row0: value_of(pos.y),
                        copies_from,
                    }
                }
                None => RollGrab::Band { origin: pos, base: if shift { sel.clone() } else { vec![] } },
            });
            ui.data_mut(|d| d.insert_temp(id, grab));
            ui.data_mut(|d| d.insert_temp(frozen_id, Frame { lo: lo as f64, hi: hi as f64, end }));
        }
        if resp.dragged() {
            let held = ui.data(|d| d.get_temp::<Option<RollGrab>>(id)).flatten();
            if let (Some(grab), Some(pos)) = (held, resp.interact_pointer_pos()) {
                let den = grid_of(free, grid);
                match grab {
                    RollGrab::Resize { i } => {
                        if let Some(n) = notes.get(i).copied() {
                            let d =
                                (t_of(pos.x) - n.0.f()).clamp(1.0 / den as f64, (end - n.0.f()).max(1.0 / den as f64));
                            notes[i].1 = Frac((d * den as f64).round().max(1.0) as i64, den);
                        }
                    }
                    RollGrab::Move { snap, sel: from, g, off, row0, .. } => {
                        let new_start = snap_den(t_of(pos.x) - off, den);
                        notes = move_notes(&snap, &from, g, (new_start, value_of(pos.y) - row0), end, (lo, hi), den);
                        sel = from;
                    }
                    RollGrab::Band { origin, base } => {
                        let band = egui::Rect::from_two_pos(origin, pos);
                        p.rect_stroke(band, 0.0, BAND_STROKE, egui::StrokeKind::Inside);
                        sel = base;
                        for (i, n) in notes.iter().enumerate() {
                            if band.intersects(note_rect(n)) && !sel.contains(&i) {
                                sel.push(i);
                            }
                        }
                    }
                }
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            resp.request_focus();
            if let Some(pos) = resp.interact_pointer_pos() {
                match hit(&notes, pos) {
                    Some(i) if resp.secondary_clicked() => {
                        notes.remove(i);
                        sel = sel.iter().filter(|&&s| s != i).map(|&s| if s > i { s - 1 } else { s }).collect();
                    }
                    Some(i) => sel = if shift { toggled(sel.clone(), i) } else { vec![i] },
                    None if resp.clicked() => {
                        let dur = ui.data(|d| d.get_temp::<Frac>(frozen_id.with("dur"))).unwrap_or(Frac(1, 4));
                        notes.push((floor_den(t_of(pos.x), grid), dur, value_of(pos.y)));
                        sel = vec![notes.len() - 1];
                    }
                    None => {}
                }
            }
        }
        // Tasten
        let sel_was_empty = sel.is_empty();
        let keys = read_keys(ui, resp.has_focus(), !sel_was_empty);
        hold_keys(ui, &resp, keys.escape, sel_was_empty);
        if keys.escape {
            sel.clear();
        }
        if !sel.is_empty() {
            if keys.dx != 0 || keys.dy != 0 {
                let g = sel[0];
                let step = Frac(keys.dx, grid);
                let new_start = fadd(notes[g].0, step);
                let end_now = notes.iter().map(|n| n.0.f() + n.1.f()).fold(end, f64::max) + 1.0;
                notes = move_notes(&notes, &sel, g, (new_start, keys.dy), end_now, (lo, hi + 1), grid);
                result.finished = true;
            }
            if keys.delete {
                let keep: Vec<RollNote> =
                    notes.iter().enumerate().filter(|(i, _)| !sel.contains(i)).map(|(_, n)| *n).collect();
                notes = keep;
                sel.clear();
                result.finished = true;
            }
            if keys.duplicate {
                let min_s = sel.iter().map(|&i| notes[i].0.f()).fold(f64::MAX, f64::min);
                let max_e = sel.iter().map(|&i| notes[i].0.f() + notes[i].1.f()).fold(0.0, f64::max);
                let off = snap_den(max_e - min_s, grid);
                let n0 = notes.len();
                let copies: Vec<RollNote> =
                    sel.iter().map(|&i| (fadd(notes[i].0, off), notes[i].1, notes[i].2)).collect();
                sel = (n0..n0 + copies.len()).collect();
                notes.extend(copies);
                result.finished = true;
            }
            resort = keys.dx != 0 || keys.dy != 0 || keys.duplicate;
        }
        if resp.drag_stopped() {
            ui.data_mut(|d| d.remove::<Frame>(frozen_id));
            // Strg-Ziehen ohne Bewegung: die Kopien liegen genau auf den Vorlagen und werden wieder weggenommen
            if let Some(Some(RollGrab::Move { copies_from: Some(n0), .. })) =
                ui.data(|d| d.get_temp::<Option<RollGrab>>(id))
            {
                if notes.len() > n0 && notes[n0..].iter().all(|c| notes[..n0].contains(c)) {
                    notes.truncate(n0);
                    sel.clear();
                }
            }
            // zuletzt benutzte Dauer für neue Noten merken, Reihenfolge im Text wieder nach der Zeit
            if let Some(Some(RollGrab::Resize { i } | RollGrab::Move { g: i, .. })) =
                ui.data(|d| d.get_temp::<Option<RollGrab>>(id))
            {
                if let Some(n) = notes.get(i) {
                    ui.data_mut(|d| d.insert_temp(frozen_id.with("dur"), n.1));
                }
            }
            resort = true;
        }
        if resort {
            sort_keep_sel(&mut notes, |n| n.0.f(), &mut sel);
        }
        sel.retain(|&s| s < notes.len());
        sel_set(ui, resp.id, roll_key(&notes), sel.clone());
        for &i in &sel {
            p.rect_stroke(note_rect(&notes[i]), 2.0, egui::Stroke::new(1.5, SEL_COLOR), egui::StrokeKind::Outside);
        }
    };
    if rows > 16 {
        egui::ScrollArea::vertical().max_height(height).show(ui, |ui| draw(ui));
    } else {
        draw(ui);
    }
    grid_choice(ui, frozen_id.with("grid"));
    if notes != orig {
        result.text = Some(r.write(text, &notes));
        result.finished |= ui.input(|i| !i.pointer.any_down());
    }
    Some(result)
}

/// Punkt der Kurve: Zeit (fest oder Ausdruck), Anzeigezeit in Takten und Wert.
#[derive(Clone, Debug)]
struct Pt {
    at: At,
    /// Anzeigezeit; bei einem Ausdruck ohne bekannten Wert `None`: der Punkt steht gesperrt am linken Rand
    t: Option<f64>,
    v: f64,
}

#[derive(Clone)]
enum CurveGrab {
    /// Auswahl verschieben: Zustand beim Greifen, gegriffener Punkt, Abstand der Maus zu seiner Zeit und zu seinem Wert
    Move {
        snap: Vec<Pt>,
        sel: Vec<usize>,
        g: usize,
        off: f64,
        dy0: f64,
        copies_from: Option<usize>,
    },
    Band {
        origin: egui::Pos2,
        base: Vec<usize>,
    },
}

/// Schlüssel eines Kurveninhalts: Zahl der Punkte und ihre Zeiten (Werte bleiben außen vor, sie ändern die Zeilen nicht)
fn curve_key<'a>(ats: impl Iterator<Item = &'a At>) -> String {
    ats.map(|a| match a {
        At::Fixed(f) => format!("{:?}", f.reduced()),
        At::Expr(e) => e.clone(),
    })
    .collect::<Vec<_>>()
    .join("|")
}

/// Verschiebt die gewählten Punkte um `dt` (nur feste Zeiten; Ausdrücke bleiben stehen) und `dv` im Wert. Die Zeit wird
/// so begrenzt, dass kein fester Punkt vor 0 oder hinter `end` landet.
fn move_points(
    snap: &[Pt],
    sel: &[usize],
    dt: Option<Frac>,
    dv: f64,
    (lo, hi): (f64, f64),
    end: f64,
    den: i64,
) -> Vec<Pt> {
    let mut dt = dt;
    if let Some(d) = dt.as_mut() {
        let fixed =
            || sel.iter().filter_map(|&i| snap.get(i)).filter_map(|q| q.t.filter(|_| matches!(q.at, At::Fixed(_))));
        let min_dt = fixed().map(|t| -t).fold(f64::MIN, f64::max);
        let max_dt = fixed().map(|t| (end - t).max(0.0)).fold(f64::MAX, f64::min);
        if d.f() < min_dt {
            *d = Frac((min_dt * den as f64).ceil() as i64, den);
        }
        if d.f() > max_dt {
            *d = Frac((max_dt * den as f64).floor() as i64, den);
        }
    }
    let values: Vec<f64> = sel.iter().filter_map(|&i| snap.get(i)).map(|q| q.v).collect();
    let dv = if values.is_empty() {
        0.0
    } else {
        let (mn, mx) =
            (values.iter().copied().fold(f64::MAX, f64::min), values.iter().copied().fold(f64::MIN, f64::max));
        dv.clamp(lo - mn, hi - mx)
    };
    snap.iter()
        .enumerate()
        .map(|(i, q)| {
            if !sel.contains(&i) {
                return q.clone();
            }
            let mut q = q.clone();
            if let (At::Fixed(f), Some(d)) = (&q.at, dt) {
                let t = fadd(*f, d);
                q.at = At::Fixed(t);
                q.t = Some(t.f());
            }
            q.v += dv;
            q
        })
        .collect()
}

/// Kurve für `curve([at(..), ..])`: Punkte ziehen (Zeit im Sechzehntelraster, Wert), Klick auf die Fläche setzt einen
/// Punkt, Rechtsklick löscht ihn. Punkte mit Zeitausdruck (`flow.r1.start`) tragen ihren Namen und lassen sich nur
/// senkrecht ziehen; ihre Zeit liefert `times` (je Punkt im Text, aus der Analyse).
pub fn curve_sheet(ui: &mut Ui, id: egui::Id, text: &str, times: &[Option<f64>]) -> Option<SheetOut> {
    let c = curve::find(text)?;
    let mut pts: Vec<Pt> = c
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| Pt {
            at: p.t.clone(),
            t: match &p.t {
                At::Fixed(f) => Some(f.f()),
                At::Expr(_) => times.get(i).copied().flatten(),
            },
            v: p.v,
        })
        .collect();
    let key = |ps: &[Pt]| ps.iter().map(|p| (p.at.clone(), p.v)).collect::<Vec<_>>();
    let orig = key(&pts);
    let mut end = pts.iter().filter_map(|p| p.t).map(|t| t.ceil() as i64).max().unwrap_or(0).max(4) as f64;
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for p in &pts {
        lo = lo.min(p.v);
        hi = hi.max(p.v);
    }
    // Rand, damit ein Punkt über den bisherigen Bereich hinaus gezogen werden kann; danach wächst das Blatt mit
    let (label_lo, label_hi) = (lo, hi);
    let pad = (hi - lo) * 0.15;
    (lo, hi) = (lo - pad, hi + pad);
    let frozen_id = id.with("curve_frame");
    if let Some(f) = ui.data(|d| d.get_temp::<Frame>(frozen_id)).filter(|_| ui.input(|i| i.pointer.any_down())) {
        (lo, hi, end) = (f.lo, f.hi, f.end);
    }
    let grid = ui.data(|d| d.get_temp::<i64>(frozen_id.with("grid"))).unwrap_or(16);
    let mut result = SheetOut { text: None, finished: false };
    let (rect, resp) = area(ui, egui::vec2(sheet_width(ui), 100.0), frozen_id.with("area"));
    let t_of = |x: f32| ((x - rect.left()) / rect.width()) as f64 * end;
    let x_of = |t: f64| rect.left() + (t / end) as f32 * rect.width();
    let v_of = |y: f32| (lo + ((rect.bottom() - 8.0 - y) / (rect.height() - 16.0)) as f64 * (hi - lo)).clamp(lo, hi);
    let y_of = |v: f64| rect.bottom() - 8.0 - ((v - lo) / (hi - lo)) as f32 * (rect.height() - 16.0);
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, Color32::from_gray(24));
    for q in 0..=(end as i64 * grid) {
        let x = x_of(q as f64 / grid as f64);
        p.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, Color32::from_gray(if q % grid == 0 { 62 } else { 36 })),
        );
    }
    for (v, a) in [(label_hi, egui::Align2::LEFT_BOTTOM), (label_lo, egui::Align2::LEFT_TOP)] {
        p.text(
            egui::pos2(rect.left() + 3.0, y_of(v)),
            a,
            format!("{v:.2}").trim_end_matches('0').trim_end_matches('.'),
            egui::FontId::monospace(9.0),
            Color32::from_gray(110),
        );
    }
    let screen = |pts: &[Pt]| -> Vec<egui::Pos2> {
        pts.iter().map(|q| egui::pos2(x_of(q.t.unwrap_or(0.0)), y_of(q.v))).collect()
    };
    let mut order: Vec<usize> = (0..pts.len()).collect();
    order.sort_by(|&a, &b| pts[a].t.unwrap_or(0.0).total_cmp(&pts[b].t.unwrap_or(0.0)));
    let dots = screen(&pts);
    let line: Vec<egui::Pos2> = order.iter().map(|&i| dots[i]).collect();
    if let (Some(f), Some(l)) = (line.first(), line.last()) {
        let mut l2 = vec![egui::pos2(rect.left(), f.y)];
        l2.extend(&line);
        l2.push(egui::pos2(rect.right().max(l.x), l.y));
        p.add(egui::Shape::line(l2, egui::Stroke::new(2.0, Color32::from_rgb(70, 200, 170))));
    }
    for (q, d) in pts.iter().zip(&dots) {
        let col = match (&q.at, q.t) {
            (At::Fixed(_), _) => Color32::from_rgb(240, 180, 60),
            (At::Expr(_), Some(_)) => Color32::from_rgb(130, 170, 240),
            (At::Expr(_), None) => Color32::from_gray(110),
        };
        p.circle_filled(*d, 4.5, col);
        if let At::Expr(e) = &q.at {
            p.text(
                *d + egui::vec2(6.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                e,
                egui::FontId::monospace(9.0),
                Color32::from_gray(130),
            );
        }
    }
    let near = |pts: &[Pt], pos: egui::Pos2| screen(pts).iter().position(|d| d.distance(pos) < 9.0);
    let id = resp.id.with("grab");
    let mut sel = sel_get(ui, resp.id, &curve_key(c.points.iter().map(|p| &p.t)));
    let (shift, ctrl, free) = ui.input(|i| (i.modifiers.shift, i.modifiers.command, i.modifiers.alt));
    if resp.drag_started() {
        resp.request_focus();
        let grab = ui.input(|i| i.pointer.press_origin()).map(|pos| match near(&pts, pos) {
            Some(i) => {
                if !sel.contains(&i) {
                    sel = if shift { toggled(sel.clone(), i) } else { vec![i] };
                }
                let mut g = i;
                let mut copies_from = None;
                if ctrl {
                    // Strg: die Kopien werden gegriffen, die Vorlagen bleiben
                    copies_from = Some(pts.len());
                    let copies: Vec<Pt> = sel.iter().map(|&s| pts[s].clone()).collect();
                    g = pts.len() + sel.iter().position(|&s| s == i).unwrap_or(0);
                    sel = (pts.len()..pts.len() + copies.len()).collect();
                    pts.extend(copies);
                }
                CurveGrab::Move {
                    snap: pts.clone(),
                    sel: sel.clone(),
                    g,
                    off: t_of(pos.x) - pts[g].t.unwrap_or(0.0),
                    dy0: v_of(pos.y) - pts[g].v,
                    copies_from,
                }
            }
            None => CurveGrab::Band { origin: pos, base: if shift { sel.clone() } else { vec![] } },
        });
        ui.data_mut(|d| d.insert_temp(id, grab));
        ui.data_mut(|d| d.insert_temp(frozen_id, Frame { lo, hi, end }));
    }
    let mut resort = false;
    if resp.dragged() {
        let held = ui.data(|d| d.get_temp::<Option<CurveGrab>>(id)).flatten();
        if let (Some(grab), Some(pos)) = (held, resp.interact_pointer_pos()) {
            match grab {
                CurveGrab::Move { snap, sel: from, g, off, dy0, .. } => {
                    let den = grid_of(free, grid);
                    let dt = match (&snap[g].at, snap[g].t) {
                        (At::Fixed(f0), _) => Some(fsub(snap_den((t_of(pos.x) - off).clamp(0.0, end), den), *f0)),
                        _ => None,
                    };
                    let dv = v_of(pos.y) - dy0 - snap[g].v;
                    pts = move_points(&snap, &from, dt, dv, (lo, hi), end, den);
                    sel = from;
                }
                CurveGrab::Band { origin, base } => {
                    let band = egui::Rect::from_two_pos(origin, pos);
                    p.rect_stroke(band, 0.0, BAND_STROKE, egui::StrokeKind::Inside);
                    sel = base;
                    for (i, d) in screen(&pts).iter().enumerate() {
                        if band.contains(*d) && !sel.contains(&i) {
                            sel.push(i);
                        }
                    }
                }
            }
        }
    } else if resp.clicked() || resp.secondary_clicked() {
        resp.request_focus();
        if let Some(pos) = resp.interact_pointer_pos() {
            match near(&pts, pos) {
                Some(i) if resp.secondary_clicked() => {
                    pts.remove(i);
                    sel = sel.iter().filter(|&&s| s != i).map(|&s| if s > i { s - 1 } else { s }).collect();
                }
                Some(i) => sel = if shift { toggled(sel.clone(), i) } else { vec![i] },
                None if resp.clicked() => {
                    let f = floor_den(t_of(pos.x), grid);
                    pts.push(Pt { at: At::Fixed(f), t: Some(f.f()), v: v_of(pos.y) });
                    sel = vec![pts.len() - 1];
                }
                None => {}
            }
        }
    }
    // Tasten: Pfeile verschieben um einen Rasterschritt bzw. einen Wertschritt (ein Fünfzigstel des Bereichs, gerundet)
    let sel_was_empty = sel.is_empty();
    let keys = read_keys(ui, resp.has_focus(), !sel_was_empty);
    hold_keys(ui, &resp, keys.escape, sel_was_empty);
    if keys.escape {
        sel.clear();
    }
    if !sel.is_empty() {
        if keys.dx != 0 || keys.dy != 0 {
            let vstep = {
                let raw = ((label_hi - label_lo).abs() / 50.0).max(1e-6);
                let mag = 10f64.powf(raw.log10().floor());
                (raw / mag).round().max(1.0) * mag
            };
            let dt = Frac(keys.dx, grid);
            pts = move_points(&pts, &sel, Some(dt), keys.dy as f64 * vstep, (f64::MIN, f64::MAX), end + 1.0, grid);
            result.finished = true;
            resort = true;
        }
        if keys.delete {
            pts = pts.iter().enumerate().filter(|(i, _)| !sel.contains(i)).map(|(_, q)| q.clone()).collect();
            sel.clear();
            result.finished = true;
        }
        if keys.duplicate {
            let fixed: Vec<f64> = sel.iter().filter_map(|&i| pts[i].t).collect();
            let span = fixed.iter().copied().fold(0.0, f64::max) - fixed.iter().copied().fold(f64::MAX, f64::min);
            let off = snap_den(span.max(1.0 / grid as f64), grid);
            let n0 = pts.len();
            let copies: Vec<Pt> = sel
                .iter()
                .filter_map(|&i| match &pts[i].at {
                    At::Fixed(f) => {
                        let t = fadd(*f, off);
                        Some(Pt { at: At::Fixed(t), t: Some(t.f()), v: pts[i].v })
                    }
                    At::Expr(_) => None,
                })
                .collect();
            sel = (n0..n0 + copies.len()).collect();
            pts.extend(copies);
            result.finished = true;
            resort = true;
        }
    }
    let settled = ui.input(|i| !i.pointer.any_down());
    if resp.drag_stopped() {
        ui.data_mut(|d| d.remove::<Frame>(frozen_id));
        resort = true;
        // Strg-Ziehen ohne Bewegung: die Kopien liegen genau auf den Vorlagen und werden wieder weggenommen
        if let Some(Some(CurveGrab::Move { copies_from: Some(n0), .. })) =
            ui.data(|d| d.get_temp::<Option<CurveGrab>>(id))
        {
            let same = |a: &Pt, b: &Pt| a.at == b.at && a.v == b.v;
            if pts.len() > n0 && pts[n0..].iter().all(|c| pts[..n0].iter().any(|o| same(o, c))) {
                pts.truncate(n0);
                sel.clear();
            }
        }
    }
    // Zeitreihenfolge im Text, aber erst nach dem Loslassen (der Index des gezogenen Punkts bleibt stabil) und nur,
    // wenn alle Zeiten bekannt sind
    if (settled || resort) && pts.iter().all(|q| q.t.is_some()) {
        sort_keep_sel(&mut pts, |q| q.t.unwrap_or(0.0), &mut sel);
    }
    sel.retain(|&s| s < pts.len());
    sel_set(ui, resp.id, curve_key(pts.iter().map(|q| &q.at)), sel.clone());
    for (i, d) in screen(&pts).iter().enumerate() {
        if sel.contains(&i) {
            p.circle_stroke(*d, 6.5, egui::Stroke::new(1.5, SEL_COLOR));
        }
    }
    grid_choice(ui, frozen_id.with("grid"));
    if key(&pts) != orig {
        result.text = Some(c.write(text, &key(&pts)));
        result.finished |= settled;
    }
    Some(result)
}

/// Zeilennamen am rechten Rand (Regel 7): Notennamen oder Klangnamen, Grundtöne der Tonleiter hervorgehoben.
fn draw_row_labels(
    p: &egui::Painter,
    labels: Option<&RowLabels>,
    rect: egui::Rect,
    lo: i64,
    rows: usize,
    row_h: f32,
    text: bool,
) {
    let Some(l) = labels else { return };
    for r in 0..rows {
        let v = lo + r as i64;
        let y = rect.bottom() - (r + 1) as f32 * row_h;
        if !text && l.period.is_some_and(|n| (v + l.root_shift - 1).rem_euclid(n) == 0) {
            p.rect_filled(
                egui::Rect::from_min_size(egui::pos2(rect.left(), y), egui::vec2(rect.width(), row_h)),
                0.0,
                Color32::from_rgba_unmultiplied(70, 200, 170, 22),
            );
        }
        if let Some(name) = l.label(v).filter(|_| text) {
            // dunkler Hintergrund, damit der Name auch auf einer Note lesbar bleibt
            let galley = p.layout_no_wrap(name.to_string(), egui::FontId::monospace(9.0), Color32::from_gray(190));
            let pos = egui::pos2(rect.right() - 4.0 - galley.size().x, y + (row_h - galley.size().y) / 2.0);
            p.rect_filled(
                egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(2.0, 0.0)),
                2.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, 150),
            );
            p.galley(pos, galley, Color32::from_gray(190));
        }
    }
}

/// Fläche eines Blatts mit fester Id (die Auswahl und der Fokus überstehen so Änderungen am Aufbau der Zelle).
fn area(ui: &mut Ui, size: egui::Vec2, id: egui::Id) -> (egui::Rect, egui::Response) {
    let (_, rect) = ui.allocate_space(size);
    let resp = ui.interact(rect, id, egui::Sense::click_and_drag());
    // Verschwindet das Blatt für einen Frame (Neuberechnung), verliert es den Fokus: kurz danach zurückholen, solange
    // nichts anderes ihn hat und nicht daneben geklickt wurde
    let had_id = id.with("had_focus");
    let pass = ui.ctx().cumulative_pass_nr();
    let mut last = ui.data(|d| d.get_temp::<u64>(had_id)).unwrap_or(0);
    if ui.input(|i| i.pointer.any_pressed()) && !resp.contains_pointer() {
        last = 0;
    }
    if last != 0 && pass <= last + 3 && ui.memory(|m| m.focused().is_none()) {
        resp.request_focus();
    }
    let now = resp.has_focus();
    ui.data_mut(|d| d.insert_temp(had_id, if now { pass } else { 0u64 }));
    (rect, resp)
}

/// Breite eines Blatts: der freie Platz, aber nicht über den sichtbaren Rand hinaus (eine lange Textzeile in der
/// Zelle macht die Zelle sonst breiter als das Fenster, und das Blatt liefe rechts hinaus).
pub fn sheet_width(ui: &Ui) -> f32 {
    (ui.clip_rect().right() - ui.cursor().left()).clamp(80.0, ui.available_width().max(80.0))
}
