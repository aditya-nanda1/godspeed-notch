# Godspeed Notch — Progress

## Current Stage
Stages 0–6 complete.

## Done
- **Stage 0**: Inactive `WS_EX_NOACTIVATE` Hyperglass prototype with concave shoulders, spring morph (`200×32` ↔ `640×220`), D3D11 + DirectComposition + Direct2D/DirectWrite renderer.
- **Stage 1**: Per-Monitor DPI v2, multi-monitor enumeration & monitor selection, `WM_NCHITTEST` transparent click-through outside the notch silhouette, fullscreen auto-hide (`SHQueryUserNotificationState`), single-instance mutex, system tray (`Open`, `Pin`, `Reduce Effects`, `Settings`, `Quit`), `TaskbarCreated` recovery.
- **Stage 2**: 150 ms hover open, 400 ms leave collapse, re-entry cancellation, Pin toggle, collapse guards while typing/pinned.
- **Stage 3**: 6-slide horizontal carousel with spring/fade/parallax, wheel gesture accumulator (1 slide per gesture), clickable dots, arrow keys, versioned `%APPDATA%\GodspeedNotch\data.json` atomic persistence + corrupt backup.
- **Stage 4**: All 6 slides (Clock, Water with 7-day history & midnight rollover, Reminders with in-app cards & custom creator, Focus 25/5 timer surviving sleep/restart, System Monitor 1 Hz CPU/RAM with gap preservation, To-Do with native Win32 IME `EDIT` control & isolated wheel scroll) + Settings view (`Start with Windows` off by default).
- **Stage 5**: Aurora gradient (30 FPS, pauses after 10 s idle, off when collapsed), cursor glow, hover lift, click ripples, time-of-day accent shift, `Reduce Effects` + `SPI_GETCLIENTAREAANIMATION`.
- **Stage 6**: `WM_POWERBROADCAST` sleep/wake resync, `README.md`, `LICENSE` (MIT), `.gitignore`, 60-second collapsed/expanded profiling, and unit tests.

## Measured Performance (Release x64)
- **Executable size**: `395,264` bytes
- **Startup to visible**: `272 ms` (target `< 300 ms`)
- **Collapsed (60s avg)**: `0.0521%` CPU (target `~0%`), `72.95 MB` Working Set, `60.16 MB` Private Memory
- **Expanded (60s avg)**: `0.2490%` CPU (target `< 3%`), `88.46 MB` Working Set, `74.41 MB` Private Memory

## Unverified
- Multi-monitor unplug/re-plug hardware test (single-monitor environment during automated run).
- Physical sleep/wake cycle and midnight rollover on live OS clock (verified via unit tests and `WM_POWERBROADCAST` handler).
- IME composition with non-ASCII input method (e.g., Japanese/Chinese IME) in live UI.

## Known Issues
- Private memory (`60.16 MB` collapsed / `74.41 MB` expanded) is above the `50 MB` (`30 MB` stretch) target because D3D11/D2D/DComp resources remain resident while collapsed.
