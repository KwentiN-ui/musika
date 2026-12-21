//! Musika-Werkbank. `App` ist unabhängig von eframe, damit sie ohne Fenster testbar ist.
pub mod analysis;
pub mod app;
pub mod complete;
pub mod doc;
pub mod render;
pub mod tiles;

pub use app::App;
