//! Musika-Werkbank. `App` ist unabhängig von eframe, damit sie ohne Fenster testbar ist.
pub mod analysis;
pub mod app;
pub mod complete;
pub mod curve;
pub mod doc;
pub mod highlight;
pub mod knob;
pub mod render;
pub mod repair;
pub mod roll;
pub mod scope;
pub mod sheet;
pub mod tiles;

pub use app::App;
