use crate::animation::{ClickRipple, NotchMetrics};
use crate::d2d_pt;
use crate::input::TextTarget;
use crate::persistence::{AccentMode, AppData};
use crate::settings;
use crate::slides::{
    clock, fill_circle, fill_rounded, focus, is_hovered, linear_gradient, notifications, rgba,
    stroke_rounded, system_mon, text_muted, text_primary, text_secondary, todo, water, with_alpha,
    Action, DrawCtx, HitRegion, SlideHitMap, TextBank,
};
use std::mem::ManuallyDrop;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1GradientStopCollection, ID2D1PathGeometry, ID2D1RadialGradientBrush, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Controls::MARGINS;

pub struct RenderFrameInput<'a> {
    pub metrics: NotchMetrics,
    pub slide_pos: f32,
    pub pinned: bool,
    pub show_settings: bool,
    pub reduce_effects: bool,
    pub hover: Option<(f32, f32)>,
    pub data: &'a AppData,
    pub now_ms: u64,
    pub anim_time: f32,
    pub aurora_phase: f32,
    pub droplet_age: Option<f32>,
    pub ripples: &'a [ClickRipple],
    pub todo_scroll: f32,
    pub active_input: Option<TextTarget>,
    pub input_text: &'a str,
    pub custom_interval_mins: u32,
    pub cpu_samples: &'a [Option<f32>; 60],
    pub ram_samples: &'a [Option<f32>; 60],
    pub sample_head: usize,
    pub monitor_label: &'a str,
}

pub fn enable_dwm_transparency(hwnd: HWND) {
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // SAFETY: Extends DWM frame into client area so DirectComposition alpha blends cleanly.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

pub fn compute_accent_color(mode: AccentMode) -> D2D1_COLOR_F {
    match mode {
        AccentMode::Cyan => rgba(0.18, 0.86, 0.98, 1.0),
        AccentMode::Violet => rgba(0.60, 0.42, 0.98, 1.0),
        AccentMode::Pink => rgba(0.96, 0.45, 0.72, 1.0),
        AccentMode::Auto => {
            // Smoothly shift accent across time of day: cyan (day) -> violet (evening) -> soft pink/cyan (night/dawn)
            // SAFETY: `GetLocalTime` writes to a stack `SYSTEMTIME`.
            let lt = unsafe { GetLocalTime() };
            let h = f32::from(lt.wHour) + f32::from(lt.wMinute) / 60.0;
            if (6.0..16.0).contains(&h) {
                let t = (h - 6.0) / 10.0;
                lerp_col(rgba(0.24, 0.88, 0.98, 1.0), rgba(0.40, 0.65, 0.98, 1.0), t)
            } else if (16.0..21.0).contains(&h) {
                let t = (h - 16.0) / 5.0;
                lerp_col(rgba(0.40, 0.65, 0.98, 1.0), rgba(0.66, 0.42, 0.98, 1.0), t)
            } else {
                let t = if h >= 21.0 {
                    (h - 21.0) / 9.0
                } else {
                    (h + 3.0) / 9.0
                };
                lerp_col(rgba(0.66, 0.42, 0.98, 1.0), rgba(0.92, 0.46, 0.74, 1.0), t)
            }
        }
    }
}

fn lerp_col(a: D2D1_COLOR_F, b: D2D1_COLOR_F, t: f32) -> D2D1_COLOR_F {
    let t = t.clamp(0.0, 1.0);
    rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

struct CachedBrushes {
    navy_glass: ID2D1SolidColorBrush,
    border_rim: ID2D1SolidColorBrush,
    inner_highlight: ID2D1SolidColorBrush,
}

impl CachedBrushes {
    fn new(ctx: &ID2D1DeviceContext) -> windows::core::Result<Self> {
        let make =
            |r: f32, g: f32, b: f32, a: f32| -> windows::core::Result<ID2D1SolidColorBrush> {
                // SAFETY: `CreateSolidColorBrush` is called on a valid `ID2D1DeviceContext`.
                unsafe { ctx.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
            };
        Ok(Self {
            navy_glass: make(0.039, 0.059, 0.118, 0.90)?,
            border_rim: make(0.85, 0.92, 1.0, 0.18)?,
            inner_highlight: make(0.90, 0.96, 1.0, 0.24)?,
        })
    }
}

fn create_text_bank(factory: &IDWriteFactory) -> windows::core::Result<TextBank> {
    let make = |family: PCWSTR,
                weight,
                size: f32,
                align,
                valign|
     -> windows::core::Result<IDWriteTextFormat> {
        // SAFETY: `CreateTextFormat` is called on a valid `IDWriteFactory` with null-terminated strings.
        unsafe {
            let fmt = factory.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-US"),
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(valign)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(fmt)
        }
    };

    let ui = w!("Segoe UI Variable Text");
    let display = w!("Segoe UI Variable Display");
    Ok(TextBank {
        hero: make(
            display,
            DWRITE_FONT_WEIGHT_BOLD,
            48.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        title: make(
            display,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            18.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        title_center: make(
            display,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            18.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        body: make(
            ui,
            DWRITE_FONT_WEIGHT_MEDIUM,
            13.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        caption: make(
            ui,
            DWRITE_FONT_WEIGHT_NORMAL,
            11.5,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        caption_center: make(
            ui,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            11.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        caption_right: make(
            ui,
            DWRITE_FONT_WEIGHT_NORMAL,
            11.0,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
        label: make(
            ui,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            10.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        )?,
    })
}

pub struct GlassRenderer {
    d2d_factory: ID2D1Factory1,
    d2d_ctx: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    swap_chain: IDXGISwapChain1,
    brushes: CachedBrushes,
    text: TextBank,
    width_px: u32,
    height_px: u32,
    dpi: f32,
}

impl GlassRenderer {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<Self> {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);
        let d3d_device = create_d3d11_device()?;

        // SAFETY: All COM interfaces are created sequentially from valid parent interfaces on the UI thread.
        unsafe {
            let dxgi_device: IDXGIDevice = d3d_device.cast()?;
            let dxgi_adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = dxgi_adapter.GetParent()?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device: ID2D1Device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_ctx = d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d_ctx.SetDpi(dpi, dpi);

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text = create_text_bank(&dwrite)?;
            let brushes = CachedBrushes::new(&d2d_ctx)?;

            let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width_px,
                Height: height_px,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain =
                dxgi_factory.CreateSwapChainForComposition(&d3d_device, &swap_desc, None)?;

            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dcomp_target = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = dcomp_device.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;

            Ok(Self {
                d2d_factory,
                d2d_ctx,
                dwrite,
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                swap_chain,
                brushes,
                text,
                width_px,
                height_px,
                dpi,
            })
        }
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<()> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        if (dpi - self.dpi).abs() > 0.1 {
            self.dpi = dpi;
            // SAFETY: `SetDpi` is called on a valid `ID2D1DeviceContext`.
            unsafe {
                self.d2d_ctx.SetDpi(dpi, dpi);
            }
        }
        if w != self.width_px || h != self.height_px {
            self.width_px = w;
            self.height_px = h;
            // SAFETY: Detaches any bound target before resizing swapchain buffers.
            unsafe {
                self.d2d_ctx.SetTarget(None);
                self.swap_chain.ResizeBuffers(
                    0,
                    w,
                    h,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
            }
        }
        Ok(())
    }

    pub fn render(&self, f: &RenderFrameInput<'_>) -> windows::core::Result<SlideHitMap> {
        let mut hits = SlideHitMap::default();
        // SAFETY: Acquires backbuffer 0, wraps it in a D2D bitmap, draws, presents with vsync, and commits.
        unsafe {
            let backbuffer: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi,
                dpiY: self.dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let target: ID2D1Bitmap1 = self
                .d2d_ctx
                .CreateBitmapFromDxgiSurface(&backbuffer, Some(&props))?;
            self.d2d_ctx.SetTarget(&target);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            self.draw_scene(f, &mut hits);

            let end_res = self.d2d_ctx.EndDraw(None, None);
            self.d2d_ctx.SetTarget(None);
            end_res?;

            let present_res = self.swap_chain.Present(1, DXGI_PRESENT(0));
            if present_res == DXGI_ERROR_DEVICE_REMOVED || present_res == DXGI_ERROR_DEVICE_RESET {
                return Err(windows::core::Error::from(present_res));
            }
            present_res.ok()?;
            self.dcomp_device.Commit()?;
        }
        Ok(hits)
    }

    unsafe fn draw_scene(&self, f: &RenderFrameInput<'_>, hits: &mut SlideHitMap) {
        let m = f.metrics;
        let accent = compute_accent_color(f.data.settings.accent_mode);
        let Some(shape) = build_notch_with_shoulders(&self.d2d_factory, m) else {
            return;
        };

        // 1. Deep navy glass base
        self.d2d_ctx
            .FillGeometry(&shape, &self.brushes.navy_glass, None);

        // 2. Clip interior effects & content to exact notch silhouette
        let mut layer_params = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: m.total_w,
                bottom: m.height,
            },
            geometricMask: ManuallyDrop::new(Some(shape.clone().into())),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            opacity: 1.0,
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            ..Default::default()
        };
        layer_params.maskTransform.M11 = 1.0;
        layer_params.maskTransform.M22 = 1.0;
        self.d2d_ctx.PushLayer(&layer_params, None);

        // Aurora gradient (active when expanded & !reduce_effects)
        if !f.reduce_effects && m.progress > 0.05 {
            let ap = f.aurora_phase;
            let blobs = [
                (
                    0.22 + 0.08 * ap.sin(),
                    0.25 + 0.10 * ap.cos(),
                    0.44,
                    0.75,
                    accent.r,
                    accent.g,
                    accent.b,
                    0.18 * m.progress,
                ),
                (
                    0.60 + 0.10 * (ap * 0.8 + 1.2).cos(),
                    0.76 + 0.08 * ap.sin(),
                    0.40,
                    0.72,
                    0.56,
                    0.38,
                    0.98,
                    0.15 * m.progress,
                ),
                (
                    0.86 + 0.06 * (ap * 1.1).sin(),
                    0.30 + 0.12 * (ap * 0.7).cos(),
                    0.34,
                    0.62,
                    0.96,
                    0.45,
                    0.72,
                    0.12 * m.progress,
                ),
            ];
            for (cx, cy, rx, ry, r, g, b, a) in blobs {
                let px = m.shoulder_r + m.body_w * cx;
                let py = m.height * cy;
                let rad_x = m.body_w * rx;
                let rad_y = m.height * ry;
                if let Some(glow) = radial_glow(&self.d2d_ctx, px, py, rad_x, rad_y, r, g, b, a) {
                    self.d2d_ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: d2d_pt!(px, py),
                            radiusX: rad_x,
                            radiusY: rad_y,
                        },
                        &glow,
                    );
                }
            }
        }

        // Cursor glow
        if !f.reduce_effects && m.progress > 0.2 {
            if let Some((hx, hy)) = f.hover {
                if let Some(cg) = radial_glow(
                    &self.d2d_ctx,
                    hx,
                    hy,
                    110.0,
                    110.0,
                    accent.r,
                    accent.g,
                    accent.b,
                    0.10 * m.progress,
                ) {
                    self.d2d_ctx.FillEllipse(
                        &D2D1_ELLIPSE {
                            point: d2d_pt!(hx, hy),
                            radiusX: 110.0,
                            radiusY: 110.0,
                        },
                        &cg,
                    );
                }
            }
        }

        // Top glass sheen
        if let Some(sheen) = linear_gradient(
            &self.d2d_ctx,
            0.0,
            0.0,
            0.0,
            m.height.min(84.0),
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: rgba(1.0, 1.0, 1.0, 0.085),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: rgba(1.0, 1.0, 1.0, 0.0),
                },
            ],
        ) {
            self.d2d_ctx.FillRectangle(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: m.total_w,
                    bottom: m.height.min(84.0),
                },
                &sheen,
            );
        }

        // 3. Collapsed pill content
        if m.progress < 0.40 {
            let a = (1.0 - (m.progress / 0.40)).clamp(0.0, 1.0);
            let lt = GetLocalTime();
            let time_str = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
            let left = m.shoulder_r + 14.0;
            let right = m.total_w - m.shoulder_r - 14.0;
            fill_circle(
                &self.d2d_ctx,
                left + 4.0,
                m.height * 0.5,
                3.0,
                with_alpha(accent, a),
            );
            crate::slides::draw_text(
                &self.d2d_ctx,
                &self.text.body,
                &time_str,
                D2D_RECT_F {
                    left: left + 13.0,
                    top: 0.0,
                    right: left + 75.0,
                    bottom: m.height,
                },
                text_primary(a),
            );
            let goal = f.data.settings.water_goal_ml.max(1);
            let pct = ((f.data.water.consumed_ml as f32 / goal as f32) * 100.0).round() as u32;
            crate::slides::draw_text(
                &self.d2d_ctx,
                &self.text.caption_right,
                &format!("💧 {pct}%"),
                D2D_RECT_F {
                    left: right - 75.0,
                    top: 0.0,
                    right,
                    bottom: m.height,
                },
                text_secondary(a),
            );
        }

        // 4. Expanded panel content
        if m.progress > 0.15 {
            let a = ((m.progress - 0.15) / 0.85).clamp(0.0, 1.0);
            self.draw_expanded(f, accent, a, hits);
        }

        // Click ripples
        if !f.reduce_effects {
            for rip in f.ripples {
                let t = (rip.age / 0.45).clamp(0.0, 1.0);
                let rad = 6.0 + t * 38.0;
                if let Some(rb) =
                    crate::slides::solid(&self.d2d_ctx, with_alpha(accent, (1.0 - t) * 0.35))
                {
                    self.d2d_ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: d2d_pt!(rip.x, rip.y),
                            radiusX: rad,
                            radiusY: rad,
                        },
                        &rb,
                        1.5,
                        None,
                    );
                }
            }
        }

        self.d2d_ctx.PopLayer();

        // 5. Thin light border + inner top highlight
        self.d2d_ctx
            .DrawGeometry(&shape, &self.brushes.border_rim, 1.0, None);
        self.d2d_ctx.DrawLine(
            d2d_pt!(m.shoulder_r, 0.5),
            d2d_pt!(m.total_w - m.shoulder_r, 0.5),
            &self.brushes.inner_highlight,
            1.0,
            None,
        );
    }

    unsafe fn draw_expanded(
        &self,
        f: &RenderFrameInput<'_>,
        accent: D2D1_COLOR_F,
        alpha: f32,
        hits: &mut SlideHitMap,
    ) {
        let m = f.metrics;
        let left = m.shoulder_r + 18.0;
        let right = m.total_w - m.shoulder_r - 18.0;
        let header_h = 30.0;

        // Header bar: Slide title on left, Pin + Settings buttons on right
        let title_str = if f.show_settings {
            "SETTINGS"
        } else {
            match f.data.active_slide {
                0 => "CLOCK",
                1 => "HYDRATION",
                2 => "REMINDERS",
                3 => "FOCUS TIMER",
                4 => "SYSTEM MONITOR",
                _ => "TO-DO LIST",
            }
        };
        crate::slides::draw_text(
            &self.d2d_ctx,
            &self.text.label,
            &format!("GODSPEED NOTCH  ·  {title_str}"),
            D2D_RECT_F {
                left: left + 6.0,
                top: 8.0,
                right: right - 130.0,
                bottom: header_h,
            },
            text_muted(alpha),
        );

        let pin_rect = D2D_RECT_F {
            left: right - 118.0,
            top: 8.0,
            right: right - 66.0,
            bottom: 28.0,
        };
        let set_rect = D2D_RECT_F {
            left: right - 60.0,
            top: 8.0,
            right: right - 4.0,
            bottom: 28.0,
        };
        draw_header_chip(
            &self.d2d_ctx,
            &self.text.caption_center,
            pin_rect,
            if f.pinned { "Pinned" } else { "Pin" },
            f.pinned,
            is_hovered(f.hover, pin_rect),
            accent,
            alpha,
        );
        hits.regions.push(HitRegion {
            rect: pin_rect,
            action: Action::TogglePin,
        });
        draw_header_chip(
            &self.d2d_ctx,
            &self.text.caption_center,
            set_rect,
            if f.show_settings { "Done" } else { "Settings" },
            f.show_settings,
            is_hovered(f.hover, set_rect),
            accent,
            alpha,
        );
        hits.regions.push(HitRegion {
            rect: set_rect,
            action: Action::ToggleSettings,
        });

        // Content area
        let content_area = D2D_RECT_F {
            left,
            top: 34.0,
            right,
            bottom: m.height - 26.0,
        };

        let d = DrawCtx {
            ctx: &self.d2d_ctx,
            factory: &self.d2d_factory,
            dwrite: &self.dwrite,
            text: &self.text,
            accent,
            alpha,
            hover: f.hover,
            reduce_effects: f.reduce_effects,
            data: f.data,
            now_ms: f.now_ms,
            anim_time: f.anim_time,
            droplet_age: f.droplet_age,
            todo_scroll: f.todo_scroll,
            active_input: f.active_input,
            input_text: f.input_text,
            custom_interval_mins: f.custom_interval_mins,
            cpu_samples: f.cpu_samples,
            ram_samples: f.ram_samples,
            sample_head: f.sample_head,
            monitor_label: f.monitor_label,
        };

        if f.show_settings {
            settings::draw(&d, content_area, hits);
        } else {
            // Slide carousel with horizontal spring offset + fade + slight parallax
            self.d2d_ctx
                .PushAxisAlignedClip(&content_area, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let slide_w = content_area.right - content_area.left;
            for idx in 0..6 {
                let offset = idx as f32 - f.slide_pos;
                if offset.abs() > 1.05 {
                    continue;
                }
                let parallax = if f.reduce_effects { 1.0 } else { 1.04 };
                let dx = offset * slide_w * parallax;
                let fade = (1.0 - offset.abs() * 0.85).clamp(0.0, 1.0) * alpha;
                let slide_rect = D2D_RECT_F {
                    left: content_area.left + dx,
                    top: content_area.top,
                    right: content_area.right + dx,
                    bottom: content_area.bottom,
                };
                let mut sd = DrawCtx { alpha: fade, ..d };
                let _ = &mut sd;
                match idx {
                    0 => clock::draw(&sd, slide_rect),
                    1 => water::draw(&sd, slide_rect, hits),
                    2 => notifications::draw(&sd, slide_rect, hits),
                    3 => focus::draw(&sd, slide_rect, hits),
                    4 => system_mon::draw(&sd, slide_rect),
                    _ => todo::draw(&sd, slide_rect, hits),
                }
            }
            self.d2d_ctx.PopAxisAlignedClip();
        }

        // Bottom clickable slide dots
        let dot_y = m.height - 13.0;
        let cx = m.total_w * 0.5;
        for i in 0..6 {
            let dx = cx + (i as f32 - 2.5) * 16.0;
            let active = !f.show_settings && i == f.data.active_slide;
            let dot_hit = D2D_RECT_F {
                left: dx - 7.0,
                top: dot_y - 8.0,
                right: dx + 7.0,
                bottom: dot_y + 8.0,
            };
            let hov = is_hovered(f.hover, dot_hit);
            fill_circle(
                &self.d2d_ctx,
                dx,
                dot_y,
                if active {
                    3.6
                } else if hov {
                    3.0
                } else {
                    2.2
                },
                if active {
                    with_alpha(accent, alpha)
                } else {
                    rgba(0.72, 0.78, 0.88, if hov { 0.8 } else { 0.45 } * alpha)
                },
            );
            hits.regions.push(HitRegion {
                rect: dot_hit,
                action: Action::SelectSlide(i),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_header_chip(
    ctx: &ID2D1DeviceContext,
    fmt: &IDWriteTextFormat,
    rect: D2D_RECT_F,
    label: &str,
    active: bool,
    hovered: bool,
    accent: D2D1_COLOR_F,
    alpha: f32,
) {
    let fill = if active {
        with_alpha(accent, 0.24 * alpha)
    } else {
        rgba(1.0, 1.0, 1.0, if hovered { 0.12 } else { 0.06 } * alpha)
    };
    let border = if active {
        with_alpha(accent, 0.48 * alpha)
    } else {
        rgba(1.0, 1.0, 1.0, 0.10 * alpha)
    };
    fill_rounded(ctx, rect, 7.0, fill);
    stroke_rounded(ctx, rect, 7.0, border, 1.0);
    crate::slides::draw_text(
        ctx,
        fmt,
        label,
        rect,
        if active {
            with_alpha(accent, alpha)
        } else {
            text_secondary(alpha)
        },
    );
}

/// Builds a top-flat notch silhouette with smooth concave shoulders joining `y = 0`
/// and rounded bottom corners.
fn build_notch_with_shoulders(
    factory: &ID2D1Factory1,
    m: NotchMetrics,
) -> Option<ID2D1PathGeometry> {
    let w = m.total_w;
    let h = m.height;
    let sr = m.shoulder_r.min(h * 0.45);
    let br = m.bottom_r.min(m.body_w * 0.5).min(h - sr);

    // SAFETY: Creates and closes an `ID2D1PathGeometry` on the valid `ID2D1Factory1`.
    unsafe {
        let geo = factory.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;

        sink.BeginFigure(d2d_pt!(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(d2d_pt!(w, 0.0));
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: d2d_pt!(w - sr * 0.55, 0.0),
            point2: d2d_pt!(w - sr, sr * 0.45),
            point3: d2d_pt!(w - sr, sr),
        });
        sink.AddLine(d2d_pt!(w - sr, h - br));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: d2d_pt!(w - sr - br, h),
            size: D2D_SIZE_F {
                width: br,
                height: br,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.AddLine(d2d_pt!(sr + br, h));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: d2d_pt!(sr, h - br),
            size: D2D_SIZE_F {
                width: br,
                height: br,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.AddLine(d2d_pt!(sr, sr));
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: d2d_pt!(sr, sr * 0.45),
            point2: d2d_pt!(sr * 0.55, 0.0),
            point3: d2d_pt!(0.0, 0.0),
        });

        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().ok()?;
        Some(geo.into())
    }
}

#[allow(clippy::too_many_arguments)]
fn radial_glow(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    r: f32,
    g: f32,
    b: f32,
    a: f32,
) -> Option<ID2D1Brush> {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: rgba(r, g, b, a),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: rgba(r, g, b, 0.0),
        },
    ];
    // SAFETY: Creates a radial gradient brush on a valid D2D device context.
    unsafe {
        let col: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            &stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .ok()?;
        let brush: ID2D1RadialGradientBrush = ctx
            .CreateRadialGradientBrush(
                &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: d2d_pt!(cx, cy),
                    gradientOriginOffset: d2d_pt!(0.0, 0.0),
                    radiusX: rx,
                    radiusY: ry,
                },
                None,
                &col,
            )
            .ok()?;
        brush.cast().ok()
    }
}

fn create_d3d11_device() -> windows::core::Result<ID3D11Device> {
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    let levels = [D3D_FEATURE_LEVEL_11_0];
    let mut device = None;
    // SAFETY: `D3D11CreateDevice` is called with valid feature level slice and output pointer.
    unsafe {
        if D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            flags,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
        .is_ok()
        {
            if let Some(dev) = device {
                return Ok(dev);
            }
        }
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_WARP,
            HMODULE::default(),
            flags,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        Ok(device.expect("WARP D3D11 device"))
    }
}
