GODSPEED NOTCH: MASTER SPECIFICATION

ROLE AND GOAL
Act as a senior Rust and Win32 engineer and motion designer. Build a real, working Windows app: a Dynamic Island-style notch fixed at the top centre of the screen that expands downward on hover into a wide panel with six slides. It is a notch, NOT a floating desktop widget. It is for daily use. No mock-ups, fake data, stubs or TODOs. If code already exists, audit it first and keep what works.

STACK (STRICT)
- Windows 10 and 11, x64, stable Rust, MSVC toolchain
- windows crate with Win32, Direct2D, DirectWrite, DirectComposition and DWM
- Approved crates: windows, serde, serde_json. Ask before adding any other.
- No UI frameworks, Electron, Tauri, WebView, HTML, CSS, JS, .NET or custom shader languages

PRIORITIES WHEN REQUIREMENTS CONFLICT
1. Stability and user data
2. Performance
3. Core interaction
4. Visual effects

PERFORMANCE TARGETS (MEASURE, NEVER INVENT)
- Private memory under 50 MB (stretch: 30 MB)
- About 0% CPU when collapsed, under 3% while animating
- Visibly ready in under 300 ms
- Event-driven message loop, no busy polling or permanent redraw loop
- Render only on change, synced to the display; reuse brushes, layouts and COM objects
- Create heavy resources on first use; release them on collapse
- Release profile: opt-level=3, lto="fat", codegen-units=1, strip=true, panic="abort"
- If a target cannot be met, explain why and give the measured figure

NOTCH WINDOW
- Fixed flush to the top edge, horizontally centred, no gap above it
- Shape: flat top, rounded bottom corners, smooth concave shoulders joining the screen edge
- Collapsed: about 200 x 32 logical px, showing time and water progress
- Expanded: about 640 x 220 logical px, grows downward and outward, stays centred; slide layouts must fit this wide, short shape
- Not draggable; monitor selectable in Settings
- Frameless, always on top, no taskbar button, does not reserve screen space
- Hides while a fullscreen app or game is active; only the notch shape takes clicks
- Handles DPI scaling, resolution changes and unplugged monitors
- Single instance, tray menu (Open, Pin, Reduce Effects, Settings, Quit), no admin rights, no keyboard hooks

HOVER BEHAVIOUR
- Open after 150 ms of hover with a spring morph from notch to panel (width, height, corner radius, opacity, content)
- Collapse 400 ms after the mouse leaves; re-entry cancels
- Never collapse while typing, dragging or selecting, or while a dialog is open
- Pin button disables auto-collapse
- Hover never steals focus; only a click on a control may take it

LOOK
- Deep navy glass with cyan, violet and soft pink accents
- Thin light border, soft glow, inner highlight, subtle depth
- Segoe UI Variable with fallback, generous spacing, readable on bright and dark wallpapers
- The system acrylic backdrop normally turns solid on inactive windows and its API is missing on Windows 10. Test this first. If real blur is unreliable, paint a translucent glass look and say so. Never steal focus to keep blur.

SLIDES (OVERRIDDEN)
Mouse wheel moves exactly one slide per gesture (signed i16 delta, accumulation, gesture lock and cooldown; both directions on mouse and touchpad). Spring, fade and slight parallax. Clickable dots; arrow keys when focused.
Open on Media while something is playing, otherwise Home.

1. Media + Volume: GlobalSystemMediaTransportControlsSessionManager + IAudioEndpointVolume; event-driven; "Nothing playing" when idle
2. Home: time, date, greeting, seconds ring, and summary (water left, next task, timer)
3. Water: configurable daily goal, consumed, remaining and percentage; +250 ml, +500 ml, undo (never negative); liquid wave, droplet ripple, goal celebration; 7-day graph behind a toggle; resets at local midnight, keeps history, survives sleep, restarts and time-zone changes
4. Focus timer: 25/5, ring, start, pause, resume, reset, skip; based on stored end time, correct after sleep or restart; one completion alert; countdown shows in collapsed notch while running
5. To-do: add, complete, undo completion, delete; scrolls inside the panel (wheel over the list scrolls the list, not the slides); long names truncate; empty state
6. System monitor: CPU %, RAM used/total in GB and %, both graphs, free disk, uptime, battery; sample once a second only while visible; show gaps as gaps; show errors, not blank space

ALERTS & REMINDERS
- Reminders slide removed; reminder creation and management live in Settings (existing reminder data preserved).
- Due reminders, battery charging started, and battery <= 20% briefly expand the notch with a dismissible card without stealing focus; suppressed over fullscreen apps and shown afterwards.

WINDOWS APP & INSTALLER
- No console window; app icon and version info; --install / --uninstall per user to %LOCALAPPDATA%\Programs\GodspeedNotch; Start Menu shortcut & Installed Apps entry; Start with Windows on by default.

MEMORY & CPU LIMITS
- Stay within 65 MB collapsed and 80 MB expanded with media playing (one downscaled thumbnail only). CPU < 3% while animating, ~0% when idle.

Before building any text field, propose the simplest reliable method, including IME support.

EFFECTS
Aurora gradient (max 30 FPS, pauses after 10 s without mouse movement, off when collapsed), cursor glow, hover lift, click ripple, accent colour shifting smoothly with time of day.

Reduce Effects turns off aurora, glow, parallax, overshoot and ripples. Respect the Windows animation setting.

SETTINGS
Water goal, reminder intervals, Reduce Effects, accent, start with Windows (off by default).

DATA
- %APPDATA%\GodspeedNotch\data.json, versioned
- Save on meaningful changes only: temp file, flush, atomic replace
- A missing file gives defaults. A damaged file is backed up, never silently overwritten.
- Offline only: no network calls or telemetry

CODE RULES
- Modules for window, rendering, animation, input, persistence, system and each slide
- Comment every unsafe block: the API and why it is safe
- Correct COM initialisation and handle lifetimes

STAGES
0. Glass prototype: inactive, non-focused window morphing from notch to panel
1. Window, glass, DPI, monitors, tray, Quit
2. Hover expand/collapse and pin
3. Slide navigation and persistence
4. Six slides and settings
5. Effects and Reduce Effects
6. Polish, sleep/wake, accessibility, performance, documentation

CHECKS AFTER EVERY STAGE
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
Tests cover date rollover, timer, undo and save/load. Then run the app and check it. If you cannot see or operate it, say so and give a manual test checklist.

FINAL DELIVERABLES
Source, Cargo.toml, Cargo.lock, release exe, README.md (install, controls, data location, uninstall, build, limitations), MIT LICENSE, .gitignore, performance report (working set and private memory, collapsed and expanded; CPU averaged over at least 60 s per state; startup time) and test report listing what was not verified.

WORKING RULES
- Work on one stage at a time. Stop after each and wait for my approval.
- Never claim a visual, interaction or performance result you did not observe or measure.
- Never delete or overwrite my data or working code without asking.
- Do not install anything without asking.
- Commit to Git after each approved stage.
- Keep PROGRESS.md current (stage, done, unverified, known issues, next step) and read it at the start of each session.

START HERE
Do not write app code yet.
1. Save this whole prompt as SPEC.md in the project root.
2. Inspect the folder. If code exists, audit what is broken, wasteful or fake, and what to keep.
3. Check rustc, cargo, MSVC build tools and Windows SDK. Tell me what is missing.
4. Give an implementation plan for stages 0 to 6: files, main APIs, risks, tests.
5. List any requirement that conflicts or is not feasible.
Then wait for my approval. After approval, do Stage 0 only.
