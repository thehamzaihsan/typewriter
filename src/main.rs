// No console window behind the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod doc;
mod export;
mod fonts;
mod machine;
mod settings;
mod sound;
mod stats;
mod storage;
mod toolbar;

fn main() { app::run(); }
