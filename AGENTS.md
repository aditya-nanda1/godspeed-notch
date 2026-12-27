# Godspeed Notch engineering specification

Godspeed Notch is an offline, privacy-friendly, native Windows 11 x64 floating notch, written in Rust. The visual identity is Hyperglass, with compact and expanded states, a top-centre placement, honest system data, graceful unsupported-feature states, and low idle resource use.

## Requirements
- Use Rust, the official `windows` crate, and native Windows APIs. Do not use web UI frameworks, .NET, Tokio, or unnecessary dependencies.
- Keep OS access separate from rendering. Never fabricate system values or claim hardware tests that were not run.
- Show time, active media metadata where supported, and a configurable water reminder in the collapsed notch. Expanded view should show CPU, a 60-second CPU history, RAM, and top five processes; GPU, connectivity, brightness, battery, and media controls must report availability honestly.
- Use system APIs for data. Poll system statistics only while expanded. Handle unsupported hardware and permission failures without crashing.
- Persist settings beneath `%APPDATA%\GodspeedNotch`. No telemetry, network access, admin requirement, keyboard hooks, or process termination.
- Provide tray controls, single-instance behaviour, DPI-aware placement, graceful shutdown, accessible reduced effects, release optimization, documentation, and tagged Windows x64 release automation.
- Do not report performance targets without measurements. Do not claim release readiness for features that remain unavailable.

## Build and validation
Target `x86_64-pc-windows-msvc`. Run `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo build --release` after meaningful milestones. Document hardware-dependent and API-limited features and provide manual verification steps.

## Product identity
Name: GODSPEED NOTCH. Tagline: THE FUTURE, DECODED. Use a restrained dark glass surface, a single cyan accent, Segoe UI typography, rounded geometry, and readable contrast.

## Islet reference and originality
The public Islet repository is an interaction and engineering reference only: https://github.com/arnavnotavailable/Islet. Do not copy its code, assets, branding, screenshots, layout measurements, or bundled fonts. Create original Godspeed source, visual assets, proportions, and interaction details. Verify each third-party asset license before adding it. Read `docs/RENDERING.md` before changing the rendering backend.

## Rendering direction
The target renderer is D3D11 + DirectComposition with Direct2D/DirectWrite drawing, as documented in `docs/RENDERING.md`. Native Win32 remains the window, input, monitor, and message-loop layer. GDI is a temporary baseline and must not be described as the final Hyperglass renderer. Use composition animations and a frame timer only while motion is active. Keep system sampling stopped while collapsed; arm the local clock only to its next minute boundary. Window regions must match the visible silhouette.
