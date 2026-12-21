use crate::command::{apply, Command, CommandError};
use crate::model::Project;
use std::sync::Arc;

/// Rückgängig/Wiederholen über unveränderliche Projektstände.
pub struct History {
    states: Vec<Arc<Project>>,
    cursor: usize,
    last_key: Option<u64>,
}

impl History {
    pub fn new(p: Project) -> Self {
        History { states: vec![Arc::new(p)], cursor: 0, last_key: None }
    }

    pub fn current(&self) -> &Arc<Project> {
        &self.states[self.cursor]
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.states.len()
    }

    /// Wendet an. Mit `coalesce` werden aufeinanderfolgende Änderungen mit gleichem
    /// Schlüssel (z. B. Ziehen eines Reglers) zu einem Schritt.
    pub fn apply(&mut self, cmd: &Command, coalesce: Option<u64>) -> Result<(), CommandError> {
        let next = Arc::new(apply(self.current(), cmd)?);
        self.states.truncate(self.cursor + 1);
        if coalesce.is_some() && coalesce == self.last_key && self.cursor > 0 {
            self.states[self.cursor] = next;
        } else {
            self.states.push(next);
            self.cursor += 1;
        }
        self.last_key = coalesce;
        Ok(())
    }

    /// Die nächste Änderung beginnt einen neuen Schritt (z. B. nach Loslassen der Maus).
    pub fn break_coalesce(&mut self) {
        self.last_key = None;
    }

    pub fn undo(&mut self) -> bool {
        self.last_key = None;
        if self.can_undo() {
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        self.last_key = None;
        if self.can_redo() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn number_source(p: &Project) -> crate::Id<SourceNode> {
        match &*p.binding(p.tempo).unwrap().expr {
            Expr::Source { id, .. } => *id,
            _ => panic!(),
        }
    }

    fn tempo(p: &Project) -> f64 {
        match &*p.binding(p.tempo).unwrap().expr {
            Expr::Source { source: Source::Number(v, _), .. } => *v,
            _ => panic!(),
        }
    }

    #[test]
    fn undo_redo_and_coalesce() {
        let mut h = History::new(Project::startup());
        let s = number_source(h.current());
        h.apply(&Command::SetNumber { source: s, value: 100.0 }, None).unwrap();
        h.apply(&Command::SetNumber { source: s, value: 110.0 }, Some(1)).unwrap();
        h.apply(&Command::SetNumber { source: s, value: 120.5 }, Some(1)).unwrap();
        assert_eq!(tempo(h.current()), 120.5);
        assert!(h.undo());
        assert_eq!(tempo(h.current()), 100.0, "Ziehen ist ein Schritt");
        assert!(h.undo());
        assert_eq!(tempo(h.current()), 120.0);
        assert!(!h.undo());
        assert!(h.redo() && h.redo());
        // Neue Änderung verwirft Redo
        h.undo();
        h.apply(&Command::SetNumber { source: s, value: 90.0 }, None).unwrap();
        assert!(!h.can_redo());
    }
}
