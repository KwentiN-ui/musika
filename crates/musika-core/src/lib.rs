//! Datenmodell, Zeit, Typen, Typprüfer und Befehle von Musika.
//! Keine I/O, kein Audio, keine GUI.

pub mod command;
pub mod history;
pub mod id;
pub mod model;
pub mod time;
pub mod typecheck;

pub use command::{apply, Command, CommandError};
pub use history::History;
pub use id::{AnyId, Id};
pub use model::*;
pub use time::{Span, Time};
pub use typecheck::{check, CheckedProject, Diagnostic};
