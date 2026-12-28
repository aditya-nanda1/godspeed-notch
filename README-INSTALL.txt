GODSPEED NOTCH — LARGE SYSTEM MONITOR PERCENTAGES PATCH

Contents:
  src/slides/system_mon.rs

What changes:
  - Restores large, bold percentage values using the existing 48px hero text style.
  - CPU shows its percentage with “Total system load” underneath.
  - MEMORY shows its percentage with used/total GB underneath.
  - Keeps the existing two-card layout and Disk/Uptime/Battery strip.
  - Keeps CPU and memory history drawing, positioned below the large values.

Install (run from the project root):
  1. Close GODSPEED NOTCH.
  2. Back up: Copy-Item .\src\slides\system_mon.rs .\src\slides\system_mon.rs.before-large-percentages -Force
  3. Extract this ZIP into the project root, preserving the src/slides path and overwrite the file.
  4. Run: cargo fmt --all
  5. Run: cargo check
  6. Build to a fresh target folder if the old EXE is locked:
       cargo build --release --target-dir .\target-large-percentages
  7. Launch:
       .\target-large-percentages\release\godspeed-notch.exe

Note: This patch changes only the System Monitor rendering file. It does not change
telemetry collection or other slides. Compile and visually verify on the target machine.
