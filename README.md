# Godspeed Notch

A native Windows 10/11 x64 Dynamic Island-style notch fixed at the top centre of the screen that expands downward on hover into a wide Hyperglass panel with six interactive slides.

## Features

- **Top-Centre Hyperglass Notch**: Flush to the top screen edge with smooth concave shoulders, deep navy translucent glass, cyan/violet/pink accents, thin light border, and inner highlight.
- **Hover Morph & Pin**: Opens after 150 ms of hover with a spring morph (`200 × 32` → `640 × 220` logical px) without stealing focus; collapses 400 ms after mouse leave (cancelled on re-entry, blocked while typing or pinned).
- **Six Interactive Slides**:
  1. **Clock**: Large time digits, date, time-of-day greeting, glowing seconds ring, and daily summary card.
  2. **Water**: Configurable daily goal, consumed/remaining/percentage, `+250 ml`, `+500 ml`, `Undo` (never negative), animated liquid wave + droplet ripple, 7-day history bar graph, and local-midnight rollover.
  3. **Reminders**: In-app glass cards for water, break, and custom reminders with dismiss and custom reminder creation form.
  4. **Focus Timer**: 25/5 Pomodoro ring, Start / Pause / Resume / Reset / Skip, backed by stored epoch end time so it stays accurate across sleep and restarts.
  5. **System Monitor**: Live CPU (`GetSystemTimes`) and RAM (`GlobalMemoryStatusEx`) graphs sampled at 1 Hz only while visible; gaps are preserved as gaps.
  6. **To-Do**: Native IME-capable text input, add, complete/undo, delete, and mouse-wheel scrolling inside the list without switching slides.
- **System Integration**: Per-Monitor DPI aware, monitor selector in Settings, fullscreen app/game auto-hide, single-instance mutex, system tray menu (`Open`, `Pin`, `Reduce Effects`, `Settings`, `Quit`), `Start with Windows` (off by default), and `Reduce Effects` (respects Windows animation setting).

## Controls

- **Hover top-centre notch**: Expand after 150 ms; move away to collapse after 400 ms.
- **Mouse wheel**: Moves 1 slide per gesture (when over the To-Do list, scrolls the list instead).
- **Slide dots / Left & Right Arrow keys**: Switch slides (arrow keys when focused).
- **Pin button / Tray → Pin**: Keep panel open.
- **Tray right-click**: `Open`, `Pin`, `Reduce Effects`, `Settings`, `Quit`.
- **Esc**: Blur active text field or collapse panel.

## Data Location

All user data and settings are stored offline in:

`%APPDATA%\GodspeedNotch\data.json`

Saves use temp-file + flush + atomic replace. A missing file initializes defaults; a damaged file is backed up as `data.json.corrupt.<timestamp>.bak` rather than overwritten.

## Build & Run

Requires Windows 10/11 x64 and the Rust `x86_64-pc-windows-msvc` toolchain:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-pc-windows-msvc
```

Release executable: `target\x86_64-pc-windows-msvc\release\godspeed-notch.exe`

## Install & Uninstall

- **Install**: Copy `godspeed-notch.exe` to any folder and run it. Optionally enable **Start with Windows** in Settings.
- **Uninstall**: Disable **Start with Windows** (if enabled), quit from the tray icon, delete `godspeed-notch.exe`, and optionally remove `%APPDATA%\GodspeedNotch`.

## Limitations & Notes

- **Private memory**: Measured at `60.16 MB` collapsed / `74.41 MB` expanded due to Direct3D 11 + Direct2D + DirectWrite + DirectComposition GPU/swapchain allocations, which exceeds the `50 MB` (`30 MB` stretch) target.
- **Backdrop blur**: `ACCENT_ENABLE_ACRYLICBLURBEHIND` blurs the outer rectangular HWND corners behind the concave shoulders and dims on inactive windows; Godspeed Notch uses `DwmExtendFrameIntoClientArea` + DirectComposition premultiplied alpha with painted translucent navy glass.
- **Windows system notifications**: Reminders are in-app only; native Windows toast notifications would require an AppUserModelID (AUMID), Start Menu shortcut/package registration, and `ToastNotificationManager` integration.
- **Unsigned executable**: Windows SmartScreen may warn on first launch unless signed.
