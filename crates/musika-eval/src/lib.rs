//! Auswerter: rechnet Ausdrücke nach den Regeln aus `sprache.md` aus. Der Prüfer in `musika-core`
//! entscheidet statisch, dieser Teil rechnet dynamisch nach denselben Regeln.
mod arith;
mod interp;
pub mod pat;
pub mod value;

pub use interp::{Env, Interp};
pub use pat::Pat;
pub use value::{Event, ListV, ScaleKind, SigV, Value};
