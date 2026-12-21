//! Sprachkern von Musika: Ausdrucksbaum, eingebaute Bausteine, Projekt.
//! Keine I/O, kein Audio, keine GUI. Text (Einlesen und Drucken) steht in `musika-text`.

pub mod builtins;
pub mod check;
pub mod history;
pub mod id;
pub mod model;
pub mod time;
pub mod ty;

pub use builtins::{BuiltinField, BuiltinId, BuiltinParam};
pub use check::{check, Checked, Class, Diagnostic};
pub use history::History;
pub use id::Id;
pub use model::*;
pub use time::{t, Span, Time};
pub use ty::{Dim, EvTy, FuncRef, Ty};
