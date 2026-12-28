GODSPEED NOTCH — CLICK-THROUGH HIT-TEST FIX

Contents:
  src/window.rs

What changed:
- Adds a native Win32 polygon window region matching the notch silhouette.
- Updates the region only when its physical-pixel geometry changes.
- Removes the old HTTRANSPARENT fallback; points outside the native region are
  now outside the window and can be hit-tested by other processes.
- Keeps the existing full-size Direct2D surface and rendering pipeline.

Installation (run from the project root):
  1. Close Godspeed Notch.
  2. Back up src/window.rs.
  3. Extract this ZIP into the project root, allowing overwrite.
  4. Run cargo fmt --all, cargo check, and cargo test.

Notes:
- Uses existing windows crate dependencies; Cargo.toml is unchanged.
- SetWindowRgn clips the window to the polygon. The polygon approximates the
  Direct2D Bezier/arc edges with short segments, so the native hit boundary is
  very close to the visual shape but is not subpixel-antialiased.
- This patch has been source-reviewed but not compiled on the user's Windows
  environment. Run the build checks before launching.
