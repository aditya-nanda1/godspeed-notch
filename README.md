# Godspeed Notch

A native Windows 10/11 x64 Dynamic Island-style notch fixed at the top centre of the screen that expands downward on hover into a **Godspeed Gold** Hyperglass panel with six interactive slides.

## Features

- **Top-Centre Notch**: Solid near-black collapsed pill flush to the top screen edge with smooth concave shoulders, morphing into a warm dark-gold (`#1E1309` → `#090604`) panel with `#FFD21F` / `#FF8A00` / `#FFF8DC` accents.
- **Hover Morph & Pin**: Opens after 150 ms of hover (`200 × 32` → `640 × 220` logical px) without stealing focus; collapses 400 ms after mouse leave (cancelled on re-entry, blocked while typing, dragging volume, or pinned).
- **Fullscreen & Game Hiding**: Automatically hides when an exclusive or borderless fullscreen app, video, or game covers the notch's monitor (`SetWinEventHook` + `SHQueryUserNotificationState`), and restores when exiting or alt-tabbing.
- **Six Interactive Slides** (opens on **Media** when playing, otherwise **Home**):
  1. **Media & Volume**: SMTC media metadata, downscaled thumbnail, progress bar with bolt head, transport controls, and `IAudioEndpointVolume` slider + mute synced with hardware keys and device changes.
  2. **Home**: Clock, date, greeting, seconds ring with spark tip, and summary (water left, next task, timer).
  3. **Water**: Configurable daily goal, `+250 ml`, `+500 ml`, `Undo`, golden energy wave, goal arc burst, toggleable 7-day history graph, and local-midnight rollover.
  4. **Focus Timer**: 25/5 Pomodoro ring backed by stored epoch end time (accurate across sleep/restart) with countdown in the collapsed notch while running.
  5. **To-Do**: Native Win32 IME-capable text input, add, complete (lightning strike-through), undo, delete, and isolated list scrolling.
  6. **System Monitor**: 1 Hz CPU (`GetSystemTimes`) and RAM (`GlobalMemoryStatusEx`) graphs sampled only while visible, plus free disk, uptime, and battery.
- **Alerts & Settings**: Due reminders (created/managed in Settings), charging started, and battery ≤ 20% briefly expand a dismissible card without stealing focus (held during fullscreen). Includes GitHub Releases auto-updater (`Check Update` in Settings).

## Controls

- **Hover top-centre notch**: Expand after 150 ms; move away to collapse after 400 ms.
- **Mouse wheel / Touchpad**: Moves 1 slide per gesture in both directions (when over the To-Do list, scrolls the list instead).
- **Slide dots / Left & Right Arrow keys**: Switch slides.
- **Tray right-click**: `Open`, `Pin`, `Reduce Effects`, `Start with Windows`, `Settings`, `Quit`.
- **Esc**: Blur active text field or collapse panel.

## Install, Auto-Start & Uninstall

Per-user installation (no admin required) to `%LOCALAPPDATA%\Programs\GodspeedNotch`:

```powershell
.\godspeed-notch.exe --install
```

Creates the Start Menu shortcut, Installed Apps entry, and `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` auto-start entry (on by default; respects toggling off in Settings, Tray, or Task Manager).

To uninstall (removes startup entry, shortcut, Installed Apps entry, and prompts before deleting `%APPDATA%\GodspeedNotch`):

```powershell
.\godspeed-notch.exe --uninstall
```

## Data Location

All user data and settings are stored offline in `%APPDATA%\GodspeedNotch\data.json` using temp-file + flush + atomic rename (damaged files are backed up as `data.json.corrupt.<timestamp>.bak`).

## Build

Requires Windows 10/11 x64 and the Rust `x86_64-pc-windows-msvc` toolchain:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-pc-windows-msvc
```
