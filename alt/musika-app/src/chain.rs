//! Kartenkette der gewählten Spur: `[Anordnung] → [Tonart] → [Synth] → [Lautstärke]`.
use crate::timeline::{to_time, SNAP};
use egui::{Color32, Ui};
use musika_core::{
    AnyId, Binding, CheckedProject, Command, Content, Entry, Expr, FuncId, Id, InputId, Project, Source, SourceNode,
    Unit, Wave, MAIN_INPUT,
};
use num_rational::Ratio;

pub type Cmds = Vec<(Command, Option<u64>)>;

/// Kette von außen (Ausgang) nach innen (Quelle).
pub fn chain_of(project: &Project, track: Id<Binding>) -> Vec<&Expr> {
    let mut out = vec![];
    let Some(b) = project.binding(track) else { return out };
    let mut cur: &Expr = &b.expr;
    loop {
        out.push(cur);
        match cur.input(MAIN_INPUT) {
            Some(next) => cur = next,
            None => break,
        }
    }
    out
}

fn f(t: musika_core::Time) -> f64 {
    *t.numer() as f64 / *t.denom() as f64
}

pub fn show(
    ui: &mut Ui,
    project: &Project,
    checked: &CheckedProject,
    track: Id<Binding>,
    entry: Option<Id<Entry>>,
) -> Cmds {
    let mut cmds = Cmds::new();
    let chain = chain_of(project, track);
    ui.horizontal_top(|ui| {
        for (i, e) in chain.iter().rev().enumerate() {
            if i > 0 {
                ui.label(">");
            }
            card(ui, project, e, checked, entry, &mut cmds);
        }
    });
    cmds
}

fn card(ui: &mut Ui, project: &Project, e: &Expr, checked: &CheckedProject, entry: Option<Id<Entry>>, cmds: &mut Cmds) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.vertical(|ui| match e {
            Expr::Source { id, source: Source::Arrangement(a) } => {
                ui.strong("Anordnung");
                ui.label(format!("{} Einträge", a.entries.len()));
                let end = a.entries.iter().map(|x| x.start + x.length).max().unwrap_or(Ratio::from_integer(0));
                if ui.button("+ Eintrag").clicked() {
                    cmds.push((
                        Command::AddEntry { arrangement: *id, start: end.ceil(), length: Ratio::from_integer(4) },
                        None,
                    ));
                }
                if let Some(en) = entry.and_then(|id| a.entries.iter().find(|x| x.id == id)) {
                    let (mut s, mut l) = (f(en.start), f(en.length));
                    ui.horizontal(|ui| {
                        ui.label("Beginn");
                        if ui
                            .add(egui::DragValue::new(&mut s).speed(0.25).range(0.0..=64.0).fixed_decimals(2))
                            .changed()
                        {
                            cmds.push((
                                Command::MoveEntry { entry: en.id, start: to_time(s as f32) },
                                Some(en.id.raw() << 1),
                            ));
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Länge");
                        if ui
                            .add(egui::DragValue::new(&mut l).speed(0.25).range(0.25..=64.0).fixed_decimals(2))
                            .changed()
                        {
                            cmds.push((
                                Command::SetEntryLength { entry: en.id, length: to_time(l as f32) },
                                Some(en.id.raw() << 1 | 1),
                            ));
                        }
                    });
                    if ui.button("Eintrag löschen").clicked() {
                        cmds.push((Command::DeleteEntry { entry: en.id }, None));
                    }
                }
                let _ = SNAP;
            }
            Expr::Call { id, func, inputs } => {
                ui.strong(func.sig().label);
                for spec in func.sig().inputs.iter().skip(1) {
                    let Some((_, ex)) = inputs.iter().find(|(n, _)| *n == spec.id) else { continue };
                    match (&**ex, spec.content) {
                        (Expr::Source { id: sid, source: Source::Number(v, unit) }, Content::Number(_)) => {
                            number_field(ui, spec.label, spec.id, *func, *sid, *v, *unit, cmds);
                        }
                        (Expr::Ref { target, .. }, Content::List(_)) => {
                            let name = project.binding(*target).map(|b| b.name.as_str()).unwrap_or("fehlt");
                            ui.label(format!("{}: {name}", spec.label));
                        }
                        _ => {
                            ui.label(format!("{}: (Ausdruck)", spec.label));
                        }
                    }
                }
                for d in checked.diagnostics_for(AnyId::Call(*id)) {
                    ui.colored_label(Color32::LIGHT_RED, &d.message);
                }
            }
            _ => {
                ui.label("(unbekannte Karte)");
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn number_field(
    ui: &mut Ui,
    label: &str,
    id: InputId,
    func: FuncId,
    sid: Id<SourceNode>,
    v: f64,
    unit: Unit,
    cmds: &mut Cmds,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        if func == FuncId::Synth && id == InputId::Wave {
            let mut w = Wave::from_index(v);
            let before = w;
            egui::ComboBox::from_id_salt(("wave", sid.raw())).selected_text(w.label()).show_ui(ui, |ui| {
                for c in Wave::ALL {
                    ui.selectable_value(&mut w, c, c.label());
                }
            });
            if w != before {
                cmds.push((Command::SetNumber { source: sid, value: w as i32 as f64 }, None));
            }
            return;
        }
        let mut x = v;
        let (speed, range, dec) = match unit {
            Unit::Hz => (20.0, 20.0..=18000.0, 0),
            Unit::Seconds => (0.005, 0.0..=5.0, 3),
            Unit::Fraction => (0.01, 0.0..=1.0, 2),
            Unit::Db => (0.2, -60.0..=12.0, 1),
            Unit::Bpm => (0.5, 20.0..=300.0, 0),
            Unit::None => (0.1, -8.0..=8.0, 0),
        };
        let suffix = if unit.label().is_empty() { String::new() } else { format!(" {}", unit.label()) };
        if ui.add(egui::DragValue::new(&mut x).speed(speed).range(range).fixed_decimals(dec).suffix(suffix)).changed() {
            cmds.push((Command::SetNumber { source: sid, value: x }, Some(sid.raw())));
        }
    });
}
