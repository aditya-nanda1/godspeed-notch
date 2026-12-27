#![windows_subsystem = "windows"]

mod app;
mod system;

fn main() {
    if let Err(error) = app::run() {
        eprintln!("Godspeed Notch failed to start: {error}");
    }
}
