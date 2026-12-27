# Godspeed Notch

**THE FUTURE, DECODED.** A small native Windows system notch, written in Rust.

> This repository is an early engineering build, not a completed public release. The live capabilities currently implemented are a floating expandable window, CPU sampling, physical memory totals, and top five processes by working set. Features listed in the original product brief that are not implemented are identified below.

## Features

- Native Win32 popup window, top-centred and flush with the primary display's top edge, with a top-flat capsule silhouette and collapsed/expanded layouts.
- Dark translucent window surface and rounded edges. Transparency is controlled by the Windows layered-window API. This build does not implement live backdrop blur, Windows.UI.Composition, Direct2D, DirectWrite, or animated transitions.
- CPU utilization calculated from successive `GetSystemTimes` samples; a 60-sample history is retained while expanded.
- Used and total physical RAM from `GlobalMemoryStatusEx`.
- Five processes with the largest working sets, enumerated with Toolhelp and `GetProcessMemoryInfo`; inaccessible processes are skipped. Process CPU is derived from successive `GetProcessTimes` samples and normalized by elapsed time and logical processor count.
- A named local mutex prevents a second application instance.
- A single 45-minute deadline timer can set the collapsed water-due indicator without polling system statistics while collapsed. Done, snooze, interval settings, and persistence are not yet implemented.
- No telemetry or network code.

## Requirements and build

- Windows 11 x64 and the MSVC Rust toolchain.
- Rust stable with target `x86_64-pc-windows-msvc`.

```powershell
cargo fmt
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

The optimized executable is `target\release\godspeed-notch.exe`. The release profile uses size optimization, LTO, one codegen unit, panic abort, and stripping. The executable is unsigned.

## Use

Launch the executable and click the notch to toggle the expanded system view. Close it through Task Manager. The present build has no tray menu, persisted settings, or reminder controls.

## Architecture

- `src/app.rs`: Win32 window lifecycle, drawing, and expanded-state timer.
- `src/system.rs`: CPU, memory, and process APIs.
- `src/main.rs`: Windows GUI entry point.
- `.github/workflows/release.yml`: tagged Windows x64 build, validation, checksum, and GitHub Release attachment.

## Limitations

The following requested features are not implemented: Windows.UI.Composition or DirectComposition, live blur and animations, Direct2D/DirectWrite rendering, multi-monitor and DPI change handling, fullscreen awareness, tray integration, settings persistence, water reminder done/snooze actions, GPU counters and GPU memory, Wi-Fi/Bluetooth controls, brightness, media session metadata and controls, battery reporting, event-driven system updates, reduced-motion preferences, Explorer recovery, and automatic outside-click collapse. The clock uses Windows local time. The expanded window uses a one-second UI timer and obtains process snapshots synchronously, so process enumeration can cause brief delays. No hardware validation has been performed.

The translucent surface is not a live blurred glass backdrop. Some requested connectivity and display APIs require capabilities and permission flows that are not present in this build; no values are fabricated for them.

## Performance

No idle/expanded RAM or CPU measurements are published because the application has not been manually run and sampled in this environment. Build size can be read from the release executable after compilation.

## Privacy and security

The app contains no network or telemetry implementation and requests no administrator privileges. Statistics are read locally from Windows APIs. Process names and working-set values are displayed locally only.

## Uninstallation

Exit the app and delete the executable. This build does not install services or persist settings.

## Screenshots

Screenshots will be added after visual validation on Windows. No mock screenshot is presented as a real application capture.

## Unsigned executable

GitHub workflow artifacts are unsigned. Windows SmartScreen may show a warning until the executable is signed with a trusted certificate.
