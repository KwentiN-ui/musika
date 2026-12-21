//! Timeline-Zeile der Spur: Einträge der Anordnung mit Beginn und Länge.
//! Muster `layout / paint / interact`.
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use musika_core::{Command, Entry, Id, Time};
use num_rational::Ratio;

pub const ROW_H: f32 = 44.0;
pub const RULER_H: f32 = 18.0;
const HANDLE_W: f32 = 8.0;
/// Raster für Verschieben/Ziehen: Viertelschläge eines Taktes.
pub const SNAP: i64 = 4;

#[derive(Clone, Debug)]
pub struct EntryModel {
    pub id: Id<Entry>,
    pub start: Time,
    pub length: Time,
}

#[derive(Clone, Debug)]
pub struct EntryBox {
    pub id: Id<Entry>,
    pub rect: Rect,
    /// Griff am rechten Rand (Länge ziehen).
    pub handle: Rect,
}

#[derive(Clone, Debug)]
pub struct Geometry {
    pub rect: Rect,
    pub ruler: Rect,
    pub px_per_bar: f32,
    pub bars: i64,
    pub entries: Vec<EntryBox>,
}

fn f(t: Time) -> f32 {
    *t.numer() as f32 / *t.denom() as f32
}

pub fn to_time(bars: f32) -> Time {
    Ratio::new((bars * SNAP as f32).round() as i64, SNAP)
}

/// Rein: Rechtecke und Trefferflächen.
pub fn layout(entries: &[EntryModel], rect: Rect) -> Geometry {
    let end = entries.iter().map(|e| f(e.start + e.length)).fold(0.0, f32::max);
    let bars = (end.ceil() as i64 + 2).max(8);
    let px_per_bar = rect.width() / bars as f32;
    let ruler = Rect::from_min_size(rect.min, Vec2::new(rect.width(), RULER_H));
    let boxes = entries
        .iter()
        .map(|e| {
            let x0 = rect.left() + f(e.start) * px_per_bar;
            let r = Rect::from_min_max(
                Pos2::new(x0, ruler.bottom() + 4.0),
                Pos2::new(x0 + f(e.length) * px_per_bar, rect.bottom() - 2.0),
            );
            let handle = Rect::from_min_max(Pos2::new(r.right() - HANDLE_W, r.top()), r.right_bottom());
            EntryBox { id: e.id, rect: r, handle }
        })
        .collect();
    Geometry { rect, ruler, px_per_bar, bars, entries: boxes }
}

pub fn paint(
    ui: &Ui,
    g: &Geometry,
    selected: Option<Id<Entry>>,
    looped: &[Id<Entry>],
    loop_range: Option<(f32, f32)>,
    playhead_bars: Option<f32>,
) {
    let p = ui.painter_at(g.rect);
    p.rect_filled(g.rect, 2.0, Color32::from_gray(28));
    for b in 0..=g.bars {
        let x = g.rect.left() + b as f32 * g.px_per_bar;
        p.line_segment(
            [Pos2::new(x, g.ruler.top()), Pos2::new(x, g.rect.bottom())],
            Stroke::new(1.0, Color32::from_gray(55)),
        );
        p.text(
            Pos2::new(x + 3.0, g.ruler.top() + 1.0),
            egui::Align2::LEFT_TOP,
            format!("{}", b + 1),
            egui::FontId::proportional(11.0),
            Color32::GRAY,
        );
    }
    if let Some((a, b)) = loop_range {
        let band = Rect::from_min_max(
            Pos2::new(g.rect.left() + a * g.px_per_bar, g.ruler.top()),
            Pos2::new(g.rect.left() + b * g.px_per_bar, g.ruler.bottom()),
        );
        p.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(255, 150, 40, 90));
    }
    for e in &g.entries {
        let sel = selected == Some(e.id);
        p.rect_filled(e.rect, 4.0, if sel { Color32::from_rgb(70, 120, 190) } else { Color32::from_rgb(60, 85, 120) });
        p.rect_stroke(
            e.rect,
            4.0,
            Stroke::new(if sel { 2.0 } else { 1.0 }, Color32::from_gray(200)),
            egui::StrokeKind::Inside,
        );
        if looped.contains(&e.id) {
            p.rect_stroke(
                e.rect.shrink(1.0),
                4.0,
                Stroke::new(3.0, Color32::from_rgb(255, 150, 40)),
                egui::StrokeKind::Inside,
            );
        }
        p.rect_filled(e.handle, 2.0, Color32::from_white_alpha(40));
        p.text(
            e.rect.left_center() + Vec2::new(6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Kacheln",
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
    if let Some(ph) = playhead_bars {
        let x = g.rect.left() + ph * g.px_per_bar;
        p.line_segment(
            [Pos2::new(x, g.rect.top()), Pos2::new(x, g.rect.bottom())],
            Stroke::new(2.0, Color32::from_rgb(255, 200, 60)),
        );
    }
}

#[derive(Default)]
pub struct Interaction {
    pub commands: Vec<(Command, Option<u64>)>,
    pub select: Option<Id<Entry>>,
    /// Rechtsklick: `(Eintrag oder leer, Shift gehalten)` für den Loop-Bereich.
    pub loop_click: Option<(Option<Id<Entry>>, bool)>,
    /// Klick auf das Lineal: dorthin springen.
    pub seek: Option<Time>,
}

#[derive(Clone, Copy)]
struct DragOrigin {
    start: Time,
    length: Time,
}

pub fn interact(ui: &mut Ui, g: &Geometry, models: &[EntryModel]) -> Interaction {
    let mut out = Interaction::default();
    let shift = ui.input(|i| i.modifiers.shift);
    // Hintergrund zuerst: Einträge liegen darüber.
    let bg = ui.interact(g.rect, egui::Id::unique("timeline-bg"), Sense::click());
    if bg.secondary_clicked() {
        out.loop_click = Some((None, shift));
    }
    let ruler = ui.interact(g.ruler, egui::Id::unique("timeline-ruler"), Sense::click_and_drag());
    if ruler.clicked() || ruler.dragged() {
        if let Some(pos) = ruler.interact_pointer_pos() {
            out.seek = Some(to_time(((pos.x - g.rect.left()) / g.px_per_bar).max(0.0)));
        }
    }
    for (b, m) in g.entries.iter().zip(models) {
        let key = egui::Id::unique(("entry-drag", b.id.raw()));
        // Griff zuerst (liegt über dem Eintrag)
        let body = ui.interact(b.rect, key.with("body"), Sense::click_and_drag());
        let grip = ui.interact(b.handle, key.with("grip"), Sense::drag());
        if grip.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if body.secondary_clicked() {
            out.loop_click = Some((Some(b.id), shift));
        }
        if body.clicked() || body.drag_started() || grip.drag_started() {
            out.select = Some(b.id);
        }
        for (resp, resize) in [(&grip, true), (&body, false)] {
            if resp.drag_started() {
                ui.ctx().data_mut(|d| d.insert_temp(key, DragOrigin { start: m.start, length: m.length }));
            }
            if resp.dragged() {
                let (Some(origin), Some(pos), Some(press)) = (
                    ui.ctx().data(|d| d.get_temp::<DragOrigin>(key)),
                    resp.interact_pointer_pos(),
                    ui.input(|i| i.pointer.press_origin()),
                ) else {
                    continue;
                };
                let d = to_time((pos.x - press.x) / g.px_per_bar);
                let coalesce = Some(b.id.raw() << 1 | resize as u64);
                if resize {
                    let len = (origin.length + d).max(Ratio::new(1, SNAP));
                    out.commands.push((Command::SetEntryLength { entry: b.id, length: len }, coalesce));
                } else {
                    let start = (origin.start + d).max(Ratio::from_integer(0));
                    out.commands.push((Command::MoveEntry { entry: b.id, start }, coalesce));
                }
                break;
            }
        }
    }
    out
}
