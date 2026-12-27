#![windows_subsystem = "windows"]

mod animation;
mod renderer;
mod window;

fn main() {
    if let Err(error) = window::run() {
        eprintln!("Godspeed Notch failed to start: {error}");
    }
}
