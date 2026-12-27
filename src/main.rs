#![windows_subsystem = "windows"]

mod animation;
mod input;
mod installer;
mod media_audio;
mod persistence;
mod renderer;
mod settings;
mod slides;
mod system;
mod theme;
mod tray;
mod updater;
mod window;

fn main() {
    if let Some(code) = installer::handle_cli_if_present() {
        std::process::exit(code);
    }
    if let Err(error) = window::run() {
        eprintln!("Godspeed Notch failed to start: {error}");
    }
}
