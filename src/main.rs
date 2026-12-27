#![windows_subsystem = "windows"]

mod animation;
mod input;
mod persistence;
mod renderer;
mod settings;
mod slides;
mod system;
mod tray;
mod window;

fn main() {
    if let Err(error) = window::run() {
        eprintln!("Godspeed Notch failed to start: {error}");
    }
}
