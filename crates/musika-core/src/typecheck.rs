use crate::id::{AnyId, Id};
use crate::model::*;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub target: AnyId,
    pub message: String,
}

/// Projekt mit vollständiger Typtabelle und Diagnosen. Nur dieses lässt sich kompilieren.
#[derive(Clone, Debug)]
pub struct CheckedProject {
    project: Arc<Project>,
    types: HashMap<AnyId, Type>,
    diagnostics: Vec<Diagnostic>,
    playable: Vec<Id<Binding>>,
}

impl CheckedProject {
    pub fn project(&self) -> &Arc<Project> {
        &self.project
    }
    pub fn type_of(&self, id: AnyId) -> Option<Type> {
        self.types.get(&id).copied()
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    pub fn diagnostics_for(&self, id: AnyId) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter().filter(move |d| d.target == id)
    }
    /// Spuren ohne Fehler (nur diese klingen).
    pub fn playable_tracks(&self) -> &[Id<Binding>] {
        &self.playable
    }
}

enum State {
    Running,
    Done(Option<Type>),
}

struct Checker<'a> {
    p: &'a Project,
    types: HashMap<AnyId, Type>,
    diags: Vec<Diagnostic>,
    states: HashMap<Id<Binding>, State>,
}

pub fn check(project: &Arc<Project>) -> CheckedProject {
    let mut c = Checker { p: project, types: HashMap::new(), diags: vec![], states: HashMap::new() };
    for b in &project.bindings {
        c.binding_type(b.id);
    }
    let mut playable = vec![];
    for &tr in &project.tracks {
        match c.binding_type(tr) {
            Some(Type { content: Content::Amplitude, form: TimeForm::Continuous }) => playable.push(tr),
            Some(_) => c.err(AnyId::Binding(tr), "Spur liefert kein Tonsignal"),
            None => {}
        }
    }
    CheckedProject { project: project.clone(), types: c.types, diagnostics: c.diags, playable }
}

impl Checker<'_> {
    fn err(&mut self, target: AnyId, msg: impl Into<String>) {
        self.diags.push(Diagnostic { target, message: msg.into() });
    }

    fn binding_type(&mut self, id: Id<Binding>) -> Option<Type> {
        match self.states.get(&id) {
            Some(State::Done(t)) => return *t,
            Some(State::Running) => {
                self.err(AnyId::Binding(id), "Zyklus: der Name verweist auf sich selbst");
                return None;
            }
            None => {}
        }
        let b = self.p.binding(id)?.clone();
        self.states.insert(id, State::Running);
        let t = self.expr_type(&b.expr);
        self.states.insert(id, State::Done(t));
        if let Some(t) = t {
            self.types.insert(AnyId::Binding(id), t);
        }
        t
    }

    fn expr_type(&mut self, e: &Expr) -> Option<Type> {
        let (id, t) = match e {
            Expr::Source { id, source } => (AnyId::Source(*id), self.source_type(*id, source)),
            Expr::Ref { id, target } => {
                let t = if self.p.binding(*target).is_none() {
                    self.err(AnyId::Ref(*id), "Name nicht gefunden");
                    None
                } else {
                    self.binding_type(*target)
                };
                (AnyId::Ref(*id), t)
            }
            Expr::Call { id, func, inputs } => (AnyId::Call(*id), self.call_type(*id, *func, inputs)),
        };
        if let Some(t) = t {
            self.types.insert(id, t);
        }
        t
    }

    fn source_type(&mut self, id: Id<SourceNode>, s: &Source) -> Option<Type> {
        let me = AnyId::Source(id);
        match s {
            Source::Number(_, u) => Some(Type { content: Content::Number(*u), form: TimeForm::Const }),
            Source::List(l) => match l.elem() {
                Some(e) => Some(Type { content: Content::List(e), form: TimeForm::Const }),
                None => {
                    self.err(me, "Liste ist leer oder mischt verschiedene Arten");
                    None
                }
            },
            Source::Tiles(tiles) => {
                let mut ok = true;
                if tiles.length <= Time::from_integer(0) {
                    self.err(me, "Länge muss positiv sein");
                    ok = false;
                }
                check_tile_values(&tiles.root, &mut |t| {
                    self.diags
                        .push(Diagnostic { target: AnyId::Tile(t.id), message: "Kachel braucht eine Nummer".into() });
                    ok = false;
                });
                ok.then_some(Type { content: Content::Index, form: TimeForm::Events })
            }
            Source::Arrangement(arr) => {
                let mut content: Option<Content> = None;
                let mut ok = true;
                for en in &arr.entries {
                    if en.length <= Time::from_integer(0) {
                        self.err(AnyId::Entry(en.id), "Länge muss positiv sein");
                        ok = false;
                    }
                    let Some(t) = self.expr_type(&en.content) else {
                        ok = false;
                        continue;
                    };
                    if t.form != TimeForm::Events {
                        self.err(AnyId::Entry(en.id), "Eintrag braucht Ereignisse");
                        ok = false;
                    } else if content.is_some_and(|c| c != t.content) {
                        self.err(AnyId::Entry(en.id), "Einträge haben verschiedene Inhalte");
                        ok = false;
                    } else {
                        content = Some(t.content);
                    }
                }
                ok.then_some(Type { content: content.unwrap_or(Content::Index), form: TimeForm::Events })
            }
        }
    }

    fn call_type(&mut self, id: Id<CallNode>, func: FuncId, inputs: &[(InputId, Arc<Expr>)]) -> Option<Type> {
        let me = AnyId::Call(id);
        let sig = func.sig();
        let mut ok = true;
        let mut picked: Option<Elem> = None;
        for (name, _) in inputs {
            if !sig.inputs.iter().any(|s| s.id == *name) {
                self.err(me, format!("Unbekannter Eingang '{name:?}'"));
                ok = false;
            }
        }
        for spec in &sig.inputs {
            let Some((_, expr)) = inputs.iter().find(|(n, _)| *n == spec.id) else {
                if spec.default.is_none() {
                    self.err(me, format!("Eingang '{}' fehlt", spec.label));
                    ok = false;
                }
                continue;
            };
            let Some(t) = self.expr_type(expr) else {
                ok = false;
                continue;
            };
            let target = node_id(expr);
            if func == FuncId::Pick && spec.id == InputId::From {
                // `pick` liefert den Elementtyp der Liste.
                match t.content {
                    Content::List(e) if t.form == TimeForm::Const => picked = Some(e),
                    Content::List(_) => {
                        self.err(target, "Passt nicht zu 'Liste': die Liste muss fest sein");
                        ok = false;
                    }
                    other => {
                        self.err(
                            target,
                            format!("Passt nicht zu 'Liste': braucht eine Liste, bekommt {}", content_name(other)),
                        );
                        ok = false;
                    }
                }
            } else if t.content != spec.content {
                self.err(
                    target,
                    format!(
                        "Passt nicht zu '{}': braucht {}, bekommt {}",
                        spec.label,
                        content_name(spec.content),
                        content_name(t.content)
                    ),
                );
                ok = false;
            } else if !form_accepted(t.form, spec.accepts) {
                self.err(target, format!("Passt nicht zu '{}': falsche Zeitform", spec.label));
                ok = false;
            }
        }
        if func == FuncId::Pick && picked.is_none() && ok {
            self.err(me, "Eingang 'Liste' fehlt");
            ok = false;
        }
        match picked {
            Some(e) => ok.then_some(Type { content: e.content(), form: TimeForm::Events }),
            None => ok.then_some(sig.output),
        }
    }
}

pub fn content_name(c: Content) -> &'static str {
    match c {
        Content::Number(_) => "eine Zahl",
        Content::Index => "Nummern",
        Content::Pitch => "Tonhöhen",
        Content::Sound => "Klänge",
        Content::Amplitude => "ein Tonsignal",
        Content::List(Elem::Pitch) => "eine Tonart",
        Content::List(Elem::Sound) => "ein Kit",
        Content::List(_) => "eine Liste",
    }
}

/// `Const` passt überall; `Events → Continuous` durch Halten.
fn form_accepted(form: TimeForm, accepts: &[TimeForm]) -> bool {
    form == TimeForm::Const
        || accepts.contains(&form)
        || (form == TimeForm::Events && accepts.contains(&TimeForm::Continuous))
}

pub fn node_id(e: &Expr) -> AnyId {
    match e {
        Expr::Source { id, .. } => AnyId::Source(*id),
        Expr::Call { id, .. } => AnyId::Call(*id),
        Expr::Ref { id, .. } => AnyId::Ref(*id),
    }
}

fn check_tile_values(t: &Tile, bad: &mut dyn FnMut(&Tile)) {
    match &t.kind {
        TileKind::Rest => {}
        TileKind::Value { value, .. } => {
            if !matches!(value, Value::Index(_)) {
                bad(t)
            }
        }
        TileKind::Seq(k) | TileKind::Alt(k) | TileKind::Stack(k) => {
            for c in k {
                check_tile_values(c, bad)
            }
        }
    }
}

use crate::time::Time;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_has_no_diagnostics() {
        let p = Arc::new(Project::startup());
        let c = check(&p);
        assert!(c.diagnostics().is_empty(), "{:?}", c.diagnostics());
        assert_eq!(c.playable_tracks().len(), 1);
    }

    fn replace_track_expr(p: &mut Project, f: impl FnOnce(&Expr) -> Expr) {
        let tr = p.tracks[0];
        let b = p.bindings.iter_mut().find(|b| b.id == tr).unwrap();
        let new = f(&b.expr);
        Arc::make_mut(b).expr = Arc::new(new);
    }

    #[test]
    fn wrong_content_is_reported() {
        let mut p = Project::startup();
        // gain direkt auf die Anordnung (Degree) statt auf Tonsignal
        replace_track_expr(&mut p, |e| {
            let Expr::Call { id, func, inputs } = e else { panic!() };
            let mut inputs = inputs.clone();
            let Expr::Call { inputs: synth_in, .. } = &*inputs[0].1.clone() else { panic!() };
            inputs[0].1 = synth_in[0].1.clone();
            Expr::Call { id: *id, func: *func, inputs }
        });
        let c = check(&Arc::new(p));
        assert!(!c.diagnostics().is_empty());
        assert!(c.playable_tracks().is_empty());
    }

    #[test]
    fn cycle_and_missing_ref() {
        let mut p = Project::startup();
        let tr = p.tracks[0];
        let rid = p.fresh();
        replace_track_expr(&mut p, |_| Expr::Ref { id: rid, target: tr });
        let c = check(&Arc::new(p));
        assert!(c.diagnostics().iter().any(|d| d.message.contains("Zyklus")));
        assert!(c.playable_tracks().is_empty());

        let mut p = Project::startup();
        let rid = p.fresh();
        replace_track_expr(&mut p, |_| Expr::Ref { id: rid, target: Id::new(9999) });
        let c = check(&Arc::new(p));
        assert!(c.diagnostics_for(AnyId::Ref(rid)).count() == 1);
    }

    fn replace_list(p: &mut Project, id: Id<Binding>, list: List) {
        let b = p.bindings.iter_mut().find(|b| b.id == id).unwrap();
        let Expr::Source { id, .. } = &*b.expr else { panic!() };
        let id = *id;
        Arc::make_mut(b).expr = Arc::new(Expr::Source { id, source: Source::List(list) });
    }

    #[test]
    fn templates_type_check_and_drum_picks_sounds() {
        let mut p = Project::startup();
        p.add_track(TrackTemplate::Drums);
        p.add_track(TrackTemplate::Melody);
        let c = check(&Arc::new(p));
        assert!(c.diagnostics().is_empty(), "{:?}", c.diagnostics());
        assert_eq!(c.playable_tracks().len(), 3);
    }

    #[test]
    fn swapped_chains_report_clear_errors_and_stay_silent() {
        // Schlagzeug in Synth: `pick` zeigt auf das Kit statt auf die Tonart
        let p = Project::startup();
        let kit = p.kit;
        let call = {
            let e = &p.binding(p.tracks[0]).unwrap().expr;
            let synth = e.input(InputId::In).unwrap();
            match &**synth.input(InputId::In).unwrap() {
                Expr::Call { id, .. } => *id,
                _ => panic!(),
            }
        };
        let p = crate::apply(&p, &crate::Command::SetPickSource { call, target: kit }).unwrap();
        let c = check(&Arc::new(p));
        assert!(c.playable_tracks().is_empty(), "fehlerhafte Spur schweigt");
        let msg = &c.diagnostics().iter().find(|d| d.message.contains("braucht")).expect("Typfehler").message;
        assert!(msg.contains("Tonhöhen") && msg.contains("Klänge"), "{msg}");
    }

    #[test]
    fn broken_lists_are_errors() {
        for list in [List::Values(vec![]), List::Values(vec![Value::Index(1), Value::Number(1.0)])] {
            let mut p = Project::startup();
            let key = p.key;
            replace_list(&mut p, key, list);
            let c = check(&Arc::new(p));
            assert!(c.diagnostics().iter().any(|d| d.message.contains("Liste")), "{:?}", c.diagnostics());
        }
    }

    /// Aufruf `pick` (aus Kit/Tonart) der letzten Spur und seine Id.
    fn last_pick(p: &Project) -> Id<CallNode> {
        let gain = &p.binding(*p.tracks.last().unwrap()).unwrap().expr;
        match &**gain.input(InputId::In).unwrap().input(InputId::In).unwrap() {
            Expr::Call { id, func: FuncId::Pick, .. } => *id,
            _ => panic!(),
        }
    }

    #[test]
    fn values_list_between_pattern_and_kit_checks() {
        // Abnahme 3: Arrangement -> pick(from: Values [3 1 2]) -> pick(from: kit) -> play
        let mut p = Project::startup();
        p.add_track(TrackTemplate::Drums);
        let values = p.add_list("Reihenfolge", List::Values(vec![Value::Index(3), Value::Index(1), Value::Index(2)]));
        let call = last_pick(&p);
        let arr = p
            .binding(*p.tracks.last().unwrap())
            .unwrap()
            .expr
            .input(InputId::In)
            .unwrap()
            .input(InputId::In)
            .unwrap()
            .input(InputId::In)
            .unwrap()
            .clone();
        let inner = p.pick_call(arr, values);
        let p = crate::apply(&p, &crate::Command::SetInput { call, input: InputId::In, expr: inner }).unwrap();
        let c = check(&Arc::new(p));
        assert!(c.diagnostics().is_empty(), "{:?}", c.diagnostics());
        assert_eq!(c.playable_tracks().len(), 2);
    }

    #[test]
    fn melody_pick_into_play_is_an_error_and_silent() {
        let mut p = Project::startup();
        p.add_track(TrackTemplate::Drums);
        let (call, key) = (last_pick(&p), p.key);
        let p = crate::apply(&p, &crate::Command::SetPickSource { call, target: key }).unwrap();
        let c = check(&Arc::new(p));
        assert_eq!(c.playable_tracks().len(), 1, "nur die Melodiespur klingt");
        let msg = &c.diagnostics().iter().find(|d| d.message.contains("braucht")).unwrap().message;
        assert!(msg.contains("Klänge") && msg.contains("Tonhöhen"), "{msg}");
    }

    #[test]
    fn pick_from_without_list_says_list() {
        let mut p = Project::startup();
        let tempo = p.tempo;
        p.add_track(TrackTemplate::Melody);
        let call = last_pick(&p);
        let p = crate::apply(&p, &crate::Command::SetPickSource { call, target: tempo }).unwrap();
        let c = check(&Arc::new(p));
        let msg = &c.diagnostics().iter().find(|d| d.message.contains("Liste")).unwrap().message;
        assert!(msg.contains("braucht eine Liste, bekommt eine Zahl"), "{msg}");
    }

    #[test]
    fn events_are_held_for_continuous() {
        // Events -> Continuous ist erlaubt
        assert!(form_accepted(TimeForm::Events, &[TimeForm::Continuous]));
        assert!(!form_accepted(TimeForm::Continuous, &[TimeForm::Events]));
        assert!(form_accepted(TimeForm::Const, &[TimeForm::Events]));
    }
}
