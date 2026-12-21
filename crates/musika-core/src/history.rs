use std::sync::Arc;

/// Rückgängig/Wiederholen über unveränderliche Stände (hier das Projekt).
pub struct History<S> {
    states: Vec<Arc<S>>,
    cursor: usize,
    last_key: Option<u64>,
}

impl<S> History<S> {
    pub fn new(s: S) -> Self {
        History { states: vec![Arc::new(s)], cursor: 0, last_key: None }
    }

    pub fn current(&self) -> &Arc<S> {
        &self.states[self.cursor]
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.states.len()
    }

    /// Legt `next` als neuen Stand ab. Mit `coalesce` werden aufeinanderfolgende Änderungen mit
    /// gleichem Schlüssel (z. B. Drehen einer Zahl) zu einem Schritt.
    pub fn push(&mut self, next: S, coalesce: Option<u64>) {
        let next = Arc::new(next);
        self.states.truncate(self.cursor + 1);
        if coalesce.is_some() && coalesce == self.last_key && self.cursor > 0 {
            self.states[self.cursor] = next;
        } else {
            self.states.push(next);
            self.cursor += 1;
        }
        self.last_key = coalesce;
    }

    /// Die nächste Änderung beginnt einen neuen Schritt.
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

    #[test]
    fn undo_redo_and_coalesce() {
        let mut h = History::new(0);
        h.push(100, None);
        h.push(110, Some(1));
        h.push(120, Some(1));
        assert_eq!(**h.current(), 120);
        assert!(h.undo());
        assert_eq!(**h.current(), 100, "Ziehen ist ein Schritt");
        assert!(h.undo());
        assert_eq!(**h.current(), 0);
        assert!(!h.undo());
        assert!(h.redo() && h.redo());
        h.undo();
        h.push(90, None);
        assert!(!h.can_redo());
    }
}
