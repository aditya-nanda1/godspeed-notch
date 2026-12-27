# Godspeed Notch — Progress

## Current Stage
Stage 0 — Glass prototype (awaiting approval before Stage 1)

## Done
- Saved `SPEC.md` in project root.
- Backed up prior `Godspeed Notch` work to git branch `backup/notch-v1`.
- Configured `Cargo.toml` with `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`.
- Implemented Stage 0 modules:
  - `src/main.rs`
  - `src/animation.rs` (spring morph `200×32` ↔ `640×220`, concave shoulder & corner radius interpolation, 3 unit tests)
  - `src/renderer.rs` (D3D11 + DirectComposition + Direct2D/DirectWrite, cached brushes & text formats, concave-shoulder notch geometry, radial cyan/violet/pink glows)
  - `src/window.rs` (inactive `WS_EX_NOACTIVATE` + `MA_NOACTIVATE` top-centre window, 150 ms hover open / 400 ms leave collapse, minute clock timer, DPI change handling)
- Verified `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (3/3 passed), and `cargo build --release` (`147,968` bytes).
- Tested inactive acrylic (`ACCENT_ENABLE_ACRYLICBLURBEHIND`): confirmed it blurs the outer rectangular HWND behind the concave shoulders and dims/flattens when inactive; switched to clean DWM frame extension + painted translucent deep-navy D2D glass.
- Measured live Stage 0 release build:
  - Startup to visible: `238 ms` (target `< 300 ms`)
  - Focus stolen on hover: `False` (`FG_UNCHANGED=True`)
  - Collapsed memory: `82.94 MB` Working Set / `66.41 MB` Private
  - Expanded memory: `82.98 MB` Working Set / `66.42 MB` Private

## Unverified
- 60-second sustained CPU average (collapsed vs expanded/animating).
- Multi-monitor / monitor-unplug / fullscreen-hide (scheduled for Stage 1).
- Transparent click-through outside the concave-shoulder silhouette (scheduled for Stage 1).

## Known Issues
- Collapsed private memory (`66.41 MB`) exceeds the `50 MB` target (and `30 MB` stretch) because D3D11 + Direct2D + DirectComposition remain allocated while collapsed. In Stage 1, we should evaluate creating heavy D3D11/DComp resources on expand and releasing them on collapse (with a lightweight GDI layered pill while collapsed) to hit `< 50 MB` / `< 30 MB` idle.

## Next Step
Wait for user approval of Stage 0, commit Stage 0 to `main`, then begin Stage 1 (Window, glass, DPI, monitors, tray, Quit).
