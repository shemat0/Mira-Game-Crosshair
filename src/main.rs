#![windows_subsystem = "windows"]
mod gamebar;
mod import;
mod model;
mod motion;
mod playback;
mod presets;
mod render;
mod ui;
mod win;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    win::start(
        args.iter().any(|a| a == "--startup"),
        args.iter().any(|a| a == "--hidden"),
    );
}
