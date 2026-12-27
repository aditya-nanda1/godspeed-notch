# Godspeed Notch engineering specification

Godspeed Notch is an offline, privacy-friendly, native Windows 10/11 x64 top-centre notch, written in Rust. The visual identity is Hyperglass with a solid near-black collapsed pill and an expanded 6-slide panel.

## Requirements
- Use Rust, the official `windows` crate, `serde`, `serde_json`, and native Windows APIs. Do not use web UI frameworks, .NET, Tokio, or unapproved dependencies.
- Keep OS access separate from rendering. Never fabricate system values or claim tests that were not run.
- Collapsed notch priority: Focus timer countdown when running, then active media (thumbnail left, animated bars right), then idle (time left, water ring right).
- Expanded view has 6 slides in order: 1. Media + Volume, 2. Home (Clock/Summary), 3. Water, 4. Focus, 5. To-Do, 6. System Monitor (CPU %, CPU/RAM graphs, RAM used/total GB & %, free disk, uptime, battery).
- Alerts (due reminders, battery charging started, battery <= 20%) briefly expand the notch with a dismissible card without stealing focus, suppressed over fullscreen apps.
- Persist settings and data beneath `%APPDATA%\GodspeedNotch\data.json` with atomic write. No telemetry, network access, admin requirement, or keyboard hooks.
- Provide `--install` / `--uninstall` per-user to `%LOCALAPPDATA%\Programs\GodspeedNotch` (Start Menu shortcut, Installed Apps entry, Start with Windows on by default unless disabled by user).
- Keep private memory within 65 MB collapsed / 80 MB expanded with media playing (one downscaled thumbnail only), CPU ~0% idle and <3% animating.

## Build and validation
Target `x86_64-pc-windows-msvc`. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release` after each stage.

## Product identity
Name: GODSPEED NOTCH. Tagline: THE FUTURE, DECODED. Use a restrained dark glass surface, a single cyan accent, Segoe UI typography, rounded geometry, and readable contrast.

## Islet reference and originality
The public Islet repository is an interaction and engineering reference only: https://github.com/arnavnotavailable/Islet. Do not copy its code, assets, branding, screenshots, layout measurements, or bundled fonts. Create original Godspeed source, visual assets, proportions, and interaction details. Verify each third-party asset license before adding it. Read `docs/RENDERING.md` before changing the rendering backend.

## Rendering direction
The target renderer is D3D11 + DirectComposition with Direct2D/DirectWrite drawing, as documented in `docs/RENDERING.md`. Native Win32 remains the window, input, monitor, and message-loop layer. GDI is a temporary baseline and must not be described as the final Hyperglass renderer. Use composition animations and a frame timer only while motion is active. Keep system sampling stopped while collapsed; arm the local clock only to its next minute boundary. Window regions must match the visible silhouette.
