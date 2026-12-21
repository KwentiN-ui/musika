//! Musika-Oberfläche. `App` ist unabhängig von eframe, damit sie ohne Fenster testbar ist.

pub mod app;
pub mod chain;
pub mod tile_editor;
pub mod timeline;

pub use app::App;
