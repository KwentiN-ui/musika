//! Auswerter: rechnet Ausdrücke nach den Regeln aus `sprache.md` aus. Der Prüfer in `musika-core`
//! entscheidet statisch, dieser Teil rechnet dynamisch nach denselben Regeln.
mod arith;
pub mod audio;
mod interp;
pub mod pat;
pub mod value;
pub mod wav;

pub use interp::{sound_flags, Env, Interp};
pub use pat::Pat;
pub use value::{Event, ListV, ScaleKind, SigV, Value};
