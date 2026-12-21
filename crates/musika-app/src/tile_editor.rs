//! Kachel-Editor mit abgerollter Vorschau. Muster `layout / paint / interact`.
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use musika_core::{Id, Tile, TileKind, Value};
use musika_eval::Event;

pub const EDITOR_H: f32 = 120.0;
pub const PREVIEW_H: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoxKind {
    Rest,
    Leaf(i32),
    Seq,
    Alt,
    Stack,
}

#[derive(Clone, Debug)]
pub struct TileBox {
    pub id: Id<Tile>,
    pub rect: Rect,
    pub kind: BoxKind,
    pub weight: u32,
}

const PAD: f32 = 3.0;

/// Rein: verschachtelte Kacheln. Folge teilt waagerecht nach Gewicht,
/// Wechsel und Gleichzeitig teilen senkrecht. Eltern stehen vor ihren Kindern.
pub fn layout(root: &Tile, rect: Rect) -> Vec<TileBox> {
    let mut out = vec![];
    lay(root, rect, &mut out);
    out
}

fn lay(t: &Tile, rect: Rect, out: &mut Vec<TileBox>) {
    let kind = match &t.kind {
        TileKind::Rest => BoxKind::Rest,
        TileKind::Value { value: Value::Degree(d), .. } => BoxKind::Leaf(*d),
        TileKind::Value { .. } => BoxKind::Rest,
        TileKind::Seq(_) => BoxKind::Seq,
        TileKind::Alt(_) => BoxKind::Alt,
        TileKind::Stack(_) => BoxKind::Stack,
    };
    out.push(TileBox { id: t.id, rect, kind, weight: t.weight });
    let inner = rect.shrink(PAD);
    match &t.kind {
        TileKind::Seq(kids) => {
            let total: f32 = kids.iter().map(|k| k.weight as f32).sum();
            let mut x = inner.left();
            for k in kids {
                let w = inner.width() * k.weight as f32 / total;
                lay(k, Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(w, inner.height())), out);
                x += w;
            }
        }
        TileKind::Alt(kids) | TileKind::Stack(kids) => {
            let h = inner.height() / kids.len().max(1) as f32;
            for (i, k) in kids.iter().enumerate() {
                lay(
                    k,
                    Rect::from_min_size(
                        Pos2::new(inner.left(), inner.top() + h * i as f32),
                        Vec2::new(inner.width(), h),
                    ),
                    out,
                );
            }
        }
        _ => {}
    }
}

pub fn degree_color(d: i32) -> Color32 {
    let hue = ((d - 1).rem_euclid(7)) as f32 / 7.0;
    egui::ecolor::Hsva::new(hue, 0.55, 0.85, 1.0).into()
}

pub fn is_leaf(k: BoxKind) -> bool {
    matches!(k, BoxKind::Rest | BoxKind::Leaf(_))
}

pub fn paint(ui: &Ui, boxes: &[TileBox], selected: Option<Id<Tile>>) {
    let p = ui.painter();
    for b in boxes {
        match b.kind {
            BoxKind::Seq => {
                p.rect_stroke(b.rect, 3.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
            }
            BoxKind::Alt => {
                p.rect_filled(b.rect, 3.0, Color32::from_rgb(70, 55, 25));
                p.text(
                    b.rect.left_top() + Vec2::new(4.0, 1.0),
                    egui::Align2::LEFT_TOP,
                    "Wechsel",
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(230, 190, 100),
                );
            }
            BoxKind::Stack => {
                p.rect_filled(b.rect, 3.0, Color32::from_rgb(25, 55, 70));
                p.text(
                    b.rect.left_top() + Vec2::new(4.0, 1.0),
                    egui::Align2::LEFT_TOP,
                    "Gleichzeitig",
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(120, 200, 230),
                );
            }
            BoxKind::Rest => {
                p.rect_filled(b.rect.shrink(1.0), 3.0, Color32::from_gray(38));
                p.rect_stroke(
                    b.rect.shrink(1.0),
                    3.0,
                    Stroke::new(1.5, Color32::from_gray(120)),
                    egui::StrokeKind::Inside,
                );
            }
            BoxKind::Leaf(d) => {
                let r = b.rect.shrink(1.0);
                p.rect_filled(r, 3.0, Color32::from_gray(38));
                p.rect_stroke(r, 3.0, Stroke::new(1.5, Color32::from_gray(120)), egui::StrokeKind::Inside);
                // Balkenhöhe nach Stufe
                let h = r.height() * (0.25 + 0.75 * (((d - 1).rem_euclid(7)) as f32 + 1.0) / 7.0);
                let bar = Rect::from_min_max(
                    Pos2::new(r.left() + 2.0, r.bottom() - h),
                    Pos2::new(r.right() - 2.0, r.bottom() - 2.0),
                );
                p.rect_filled(bar, 3.0, degree_color(d));
                p.text(
                    r.center_top() + Vec2::new(0.0, 4.0),
                    egui::Align2::CENTER_TOP,
                    d.to_string(),
                    egui::FontId::proportional(15.0),
                    Color32::WHITE,
                );
            }
        }
        if selected == Some(b.id) {
            p.rect_stroke(b.rect, 3.0, Stroke::new(2.5, Color32::from_rgb(255, 210, 70)), egui::StrokeKind::Inside);
        }
    }
}

/// Klick wählt die Kachel (tiefste getroffene).
pub fn interact(ui: &mut Ui, boxes: &[TileBox]) -> Option<Id<Tile>> {
    let mut clicked = None;
    for b in boxes {
        let r = ui.interact(b.rect, egui::Id::unique(("tile", b.id.raw())), Sense::click());
        if r.clicked() {
            clicked = Some(b.id); // spätere (tiefere) Kacheln überschreiben
        }
    }
    clicked
}

/// Nächste/vorige Blatt-Kachel in Lesereihenfolge.
pub fn neighbour_leaf(boxes: &[TileBox], from: Id<Tile>, step: i32) -> Option<Id<Tile>> {
    let leaves: Vec<_> = boxes.iter().filter(|b| is_leaf(b.kind)).collect();
    let i = leaves.iter().position(|b| b.id == from)? as i32 + step;
    leaves.get(usize::try_from(i).ok()?).map(|b| b.id)
}

/// Rein: Ereignisse in einem Rechteck über `cycles` Durchläufe (Zeit 0..cycles*length).
pub fn preview_layout(events: &[Event], rect: Rect, total_bars: f32) -> Vec<(Rect, i32)> {
    let degs = || events.iter().filter_map(|e| if let Value::Degree(d) = e.value { Some(d) } else { None });
    // Zeilenbereich folgt den vorkommenden Stufen (mindestens 1..8), Oktaven darüber/darunter bleiben sichtbar.
    let lo = degs().min().unwrap_or(1).min(1);
    let hi = degs().max().unwrap_or(8).max(8);
    let rows = (hi - lo + 1) as f32;
    events
        .iter()
        .filter_map(|e| {
            let Value::Degree(d) = e.value else { return None };
            let x0 =
                rect.left() + rect.width() * (*e.span.start.numer() as f32 / *e.span.start.denom() as f32) / total_bars;
            let x1 =
                rect.left() + rect.width() * (*e.span.end.numer() as f32 / *e.span.end.denom() as f32) / total_bars;
            let h = rect.height() / rows;
            let y = rect.bottom() - h - (d - lo) as f32 * h;
            Some((
                Rect::from_min_max(Pos2::new(x0 + 1.0, y + 1.0), Pos2::new((x1 - 1.0).max(x0 + 2.0), y + h - 1.0)),
                d,
            ))
        })
        .collect()
}

pub fn paint_preview(ui: &Ui, rect: Rect, notes: &[(Rect, i32)], cycles: u32) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 2.0, Color32::from_gray(24));
    for c in 0..=cycles {
        let x = rect.left() + rect.width() * c as f32 / cycles as f32;
        p.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0, Color32::from_gray(60)),
        );
    }
    for (r, d) in notes {
        p.rect_filled(*r, 2.0, degree_color(*d));
    }
}
