# Rendering and interaction decision

## Reference observations

The public Islet README describes a notch that rests flush at the top edge, changes between compact and larger layouts, and responds to hover, clicks, and active media. It emphasizes a single continuous glass surface, a media presentation whose artwork and title travel between states, and an event-driven event loop that lets its frame timer sleep when motion settles. It documents a Direct3D 11 + DirectComposition renderer, Direct2D drawing, optional WARP fallback, transition-only blur, and a window region updated at transition boundaries. These are observations from the project's public documentation, not claims about independently measured behavior.

Godspeed adopts the engineering goals, not Islet's source, assets, branding, typography, exact dimensions, or screenshot composition. Godspeed's visual direction stays Hyperglass: charcoal glass, cyan signal color, Segoe UI Variable, a top-edge capsule with curved lower corners, and a compact system-status hierarchy. Its expanded view prioritizes system health and media, with system widgets arranged on a shared glass surface.

Reference: [Islet repository and README](https://github.com/arnavnotavailable/Islet).

## Backend evaluation

| Option | Strengths | Costs and risks | Decision |
| --- | --- | --- | --- |
| Windows.UI.Composition | High-level implicit and keyframe animations; native compositor and effects. | WinRT activation and interop from Rust add apartment, object-lifetime, and versioning concerns; integrating a custom native rendering surface still needs interop. | Not the first backend. Reconsider only if DirectComposition proves insufficient. |
| DirectComposition alone | Native compositor visual tree, transforms, clips, and animation; can animate without a CPU paint loop. | It does not provide a convenient 2D text and widget drawing API. | Use as the animation and composition layer. |
| D3D11 + DirectComposition | Hardware-backed composition surface and predictable native animation; supports a fallback D3D device path where available. | More COM setup and device-loss handling; extra GPU resources; not justified for static UI alone. | Selected for the final animated glass surface. |
| Direct2D + DirectWrite | Native high-quality geometry, gradients, text layout, Segoe font access, and drawing into a compatible surface. | Needs a render target and device-loss recovery; composition still belongs to another API. | Pair with D3D11 and DirectComposition. |

### Selected architecture

Use a native Win32 popup and message loop for lifecycle, input, accessibility integration, monitors, and timers. Create a D3D11 device, expose a DirectComposition visual tree, and draw the visual surface with Direct2D/DirectWrite. Let DirectComposition animate size/transform/opacity and clipped visuals. Use native window regions for click hit-testing. A D3D/WARP fallback may be added if device creation fails; a solid dark GDI/Win32 fallback remains the startup recovery path. No external rendering framework or runtime is needed; the official `windows` crate supplies bindings.

Use one renderer-owned device and cached resources. Handle device loss by rebuilding resources once and falling back to the solid native surface if recovery fails. Allocate blur only during state transitions, then detach it. Use system backdrop material only if its native capability is present and stable for the supported Windows build; otherwise show a dark translucent fallback and report that live blur is unavailable.

## Original interaction and layout

- The collapsed capsule is anchored at the primary monitor's top centre with its top edge flush to the screen edge and rounded lower corners. The silhouette region excludes transparent pixels from hit testing.
- The collapsed content is local time, active media title when a session reports playback, and a due reminder signal. Time changes schedule one timer at the next minute boundary; media and battery use native notifications where available.
- The expanded surface is one continuous glass plane. Put media and album art in the first visual group, a system summary row beneath it, and process/activity details below. Keep the cyan accent consistent and use readable text contrast. Exact sizes are selected for Godspeed and should adapt to DPI and monitor work area.
- Open on click and media/system events. Collapse on outside deactivation when no expanded control owns focus. Use a spring state model and update the silhouette at transition boundaries; do not resize/repaint with a permanent loop. Respect reduced motion by settling immediately or using a short opacity/size transition.

These are target decisions. Current code in `src/app.rs` uses GDI and a Win32 timer while expanded; it does not yet implement the selected composition renderer, animated state machine, media transitions, blur, or control-focus rules.

## Idle and measurement policy

No statistics polling while collapsed. Sampling begins on expansion and stops on collapse. The only collapsed scheduled update is the next visible clock minute or a reminder deadline. Event callbacks invalidate only the affected content. Animation scheduling is active only until the spring settles. Report idle private working set, expanded working set, and CPU sampling only after measuring the running release build; do not reuse Islet's published figures.

## License and asset policy

This document and all Godspeed implementation remain independent. The reference repository identifies its code as MIT, but any font or asset has its own license. Godspeed will not reuse those assets; any future font or image must be separately sourced and license-checked.
