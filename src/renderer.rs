use crate::animation::NotchMetrics;
use std::ffi::c_void;
use std::mem::{size_of, ManuallyDrop};
use windows::core::{s, w, Interface, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1GradientStopCollection, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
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
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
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
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;

macro_rules! pt {
    ($x:expr, $y:expr) => {{
        let mut p = D2D1_ARC_SEGMENT::default().point;
        p.X = $x;
        p.Y = $y;
        p
    }};
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

/// Attempts to enable DWM frame extension and optional acrylic blur on the window.
/// Note: On Windows 10/11, `ACCENT_ENABLE_ACRYLICBLURBEHIND` often turns solid on inactive
/// (`WS_EX_NOACTIVATE`) windows; Stage 0 tests this empirically.
pub fn configure_window_glass(hwnd: HWND, try_acrylic: bool) {
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    // SAFETY: `DwmExtendFrameIntoClientArea` is called with a valid window handle and stack MARGINS.
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }

    if !try_acrylic {
        return;
    }

    // SAFETY: Dynamically resolves `SetWindowCompositionAttribute` from `user32.dll` if present
    // and passes a valid `WindowCompositionAttribData` pointing to a stack `AccentPolicy`.
    unsafe {
        if let Ok(user32) = GetModuleHandleW(w!("user32.dll")) {
            if let Some(proc_addr) =
                GetProcAddress(HMODULE(user32.0), s!("SetWindowCompositionAttribute"))
            {
                let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc_addr);
                let mut policy = AccentPolicy {
                    accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                    accent_flags: 2,
                    gradient_color: 0x010A_0F1C,
                    animation_id: 0,
                };
                let mut data = WindowCompositionAttribData {
                    attrib: 19, // WCA_ACCENT_POLICY
                    pv_data: (&mut policy as *mut AccentPolicy).cast(),
                    cb_data: size_of::<AccentPolicy>(),
                };
                let _ = func(hwnd, &mut data);
            }
        }
    }
}

struct CachedBrushes {
    navy_glass: ID2D1SolidColorBrush,
    border_rim: ID2D1SolidColorBrush,
    inner_highlight: ID2D1SolidColorBrush,
    cyan: ID2D1SolidColorBrush,
    text_primary: ID2D1SolidColorBrush,
    text_secondary: ID2D1SolidColorBrush,
}

impl CachedBrushes {
    fn new(ctx: &ID2D1DeviceContext) -> windows::core::Result<Self> {
        let make =
            |r: f32, g: f32, b: f32, a: f32| -> windows::core::Result<ID2D1SolidColorBrush> {
                // SAFETY: `CreateSolidColorBrush` is called on a valid `ID2D1DeviceContext` with a stack color.
                unsafe { ctx.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
            };
        Ok(Self {
            // Deep navy glass base
            navy_glass: make(0.039, 0.059, 0.118, 0.90)?,
            border_rim: make(0.85, 0.92, 1.0, 0.18)?,
            inner_highlight: make(0.90, 0.96, 1.0, 0.24)?,
            cyan: make(0.18, 0.86, 0.98, 1.0)?,
            text_primary: make(0.96, 0.97, 1.0, 0.96)?,
            text_secondary: make(0.68, 0.74, 0.86, 0.90)?,
        })
    }
}

struct TextFormats {
    collapsed_time: IDWriteTextFormat,
    collapsed_water: IDWriteTextFormat,
    expanded_title: IDWriteTextFormat,
    expanded_sub: IDWriteTextFormat,
    expanded_badge: IDWriteTextFormat,
}

impl TextFormats {
    fn new(factory: &IDWriteFactory) -> windows::core::Result<Self> {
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
        Ok(Self {
            collapsed_time: make(
                display,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                13.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            )?,
            collapsed_water: make(
                ui,
                DWRITE_FONT_WEIGHT_MEDIUM,
                11.0,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            )?,
            expanded_title: make(
                display,
                DWRITE_FONT_WEIGHT_BOLD,
                16.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            )?,
            expanded_sub: make(
                ui,
                DWRITE_FONT_WEIGHT_MEDIUM,
                12.0,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            )?,
            expanded_badge: make(
                ui,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                10.5,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            )?,
        })
    }
}

pub struct GlassRenderer {
    d2d_factory: ID2D1Factory1,
    d2d_ctx: ID2D1DeviceContext,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    swap_chain: IDXGISwapChain1,
    brushes: CachedBrushes,
    formats: TextFormats,
    width_px: u32,
    height_px: u32,
    dpi: f32,
}

impl GlassRenderer {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<Self> {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);
        let d3d_device = create_d3d11_device()?;

        // SAFETY: All COM interfaces are created in order from valid parent interfaces on the UI thread.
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
            let formats = TextFormats::new(&dwrite)?;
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
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                swap_chain,
                brushes,
                formats,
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

    pub fn render(&self, m: NotchMetrics, time_str: &str) -> windows::core::Result<()> {
        // SAFETY: Acquires backbuffer 0, wraps it in a D2D target bitmap, draws, presents with
        // DXGI vsync (1), and commits the DirectComposition tree.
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

            self.draw_scene(m, time_str);

            let end_res = self.d2d_ctx.EndDraw(None, None);
            self.d2d_ctx.SetTarget(None);
            end_res?;

            let present_res = self.swap_chain.Present(1, DXGI_PRESENT(0));
            if present_res == DXGI_ERROR_DEVICE_REMOVED || present_res == DXGI_ERROR_DEVICE_RESET {
                return Err(windows::core::Error::from(present_res));
            }
            present_res.ok()?;
            self.dcomp_device.Commit()?;
            Ok(())
        }
    }

    unsafe fn draw_scene(&self, m: NotchMetrics, time_str: &str) {
        let Some(shape) = build_notch_with_shoulders(&self.d2d_factory, m) else {
            return;
        };

        // 1. Deep navy glass fill
        self.d2d_ctx
            .FillGeometry(&shape, &self.brushes.navy_glass, None);

        // 2. Clip interior depth, sheen, and content to the notch silhouette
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

        // Soft diffused cyan / violet / pink radial glows
        for (cx, cy, rx, ry, r, g, b, a) in [
            (0.22, 0.22, 0.42, 0.75, 0.18, 0.86, 0.98, 0.20),
            (0.62, 0.78, 0.38, 0.70, 0.56, 0.38, 0.98, 0.16),
            (0.88, 0.32, 0.32, 0.60, 0.96, 0.45, 0.72, 0.13),
        ] {
            let px = m.shoulder_r + m.body_w * cx;
            let py = m.height * cy;
            let rad_x = m.body_w * rx;
            let rad_y = m.height * ry;
            if let Some(glow) = radial_glow(&self.d2d_ctx, px, py, rad_x, rad_y, r, g, b, a) {
                self.d2d_ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt!(px, py),
                        radiusX: rad_x,
                        radiusY: rad_y,
                    },
                    &glow,
                );
            }
        }

        // Top glass sheen gradient
        if let Some(sheen) = linear_gradient(
            &self.d2d_ctx,
            0.0,
            0.0,
            0.0,
            m.height.min(90.0),
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.09,
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.0,
                    },
                },
            ],
        ) {
            self.d2d_ctx.FillRectangle(
                &D2D_RECT_F {
                    left: 0.0,
                    top: 0.0,
                    right: m.total_w,
                    bottom: m.height.min(90.0),
                },
                &sheen,
            );
        }

        // 3. Cross-fade collapsed pill content -> expanded panel prototype content
        if m.progress < 0.45 {
            let a = (1.0 - (m.progress / 0.45)).clamp(0.0, 1.0);
            self.brushes.text_primary.SetOpacity(a);
            self.brushes.text_secondary.SetOpacity(a);
            self.brushes.cyan.SetOpacity(a);

            let left = m.shoulder_r + 14.0;
            let right = m.total_w - m.shoulder_r - 14.0;
            self.d2d_ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: pt!(left + 4.0, m.height * 0.5),
                    radiusX: 3.0,
                    radiusY: 3.0,
                },
                &self.brushes.cyan,
            );
            draw_text(
                &self.d2d_ctx,
                &self.formats.collapsed_time,
                time_str,
                D2D_RECT_F {
                    left: left + 13.0,
                    top: 0.0,
                    right: left + 75.0,
                    bottom: m.height,
                },
                &self.brushes.text_primary,
            );
            draw_text(
                &self.d2d_ctx,
                &self.formats.collapsed_water,
                "0 / 2.0 L",
                D2D_RECT_F {
                    left: right - 80.0,
                    top: 0.0,
                    right,
                    bottom: m.height,
                },
                &self.brushes.text_secondary,
            );
        }

        if m.progress > 0.2 {
            let a = ((m.progress - 0.2) / 0.8).clamp(0.0, 1.0);
            self.brushes.text_primary.SetOpacity(a);
            self.brushes.text_secondary.SetOpacity(a);
            self.brushes.cyan.SetOpacity(a);

            let left = m.shoulder_r + 24.0;
            let right = m.total_w - m.shoulder_r - 24.0;
            draw_text(
                &self.d2d_ctx,
                &self.formats.expanded_title,
                "GODSPEED NOTCH",
                D2D_RECT_F {
                    left,
                    top: 22.0,
                    right: left + 260.0,
                    bottom: 48.0,
                },
                &self.brushes.text_primary,
            );
            draw_text(
                &self.d2d_ctx,
                &self.formats.expanded_sub,
                "Stage 0 — Inactive Hyperglass Prototype (640 × 220)",
                D2D_RECT_F {
                    left,
                    top: 52.0,
                    right,
                    bottom: 76.0,
                },
                &self.brushes.text_secondary,
            );
            draw_text(
                &self.d2d_ctx,
                &self.formats.expanded_badge,
                time_str,
                D2D_RECT_F {
                    left: right - 64.0,
                    top: 22.0,
                    right,
                    bottom: 46.0,
                },
                &self.brushes.cyan,
            );

            // Slide indicator dots preview
            let dot_y = m.height - 20.0;
            let cx = m.total_w * 0.5;
            for i in 0..6 {
                let dx = cx + (i as f32 - 2.5) * 14.0;
                let brush = if i == 0 {
                    &self.brushes.cyan
                } else {
                    &self.brushes.text_secondary
                };
                self.d2d_ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: pt!(dx, dot_y),
                        radiusX: if i == 0 { 3.5 } else { 2.2 },
                        radiusY: if i == 0 { 3.5 } else { 2.2 },
                    },
                    brush,
                );
            }
        }

        // Restore default full opacity on shared brushes
        self.brushes.text_primary.SetOpacity(1.0);
        self.brushes.text_secondary.SetOpacity(1.0);
        self.brushes.cyan.SetOpacity(1.0);

        self.d2d_ctx.PopLayer();

        // 4. Thin light border + inner top highlight
        self.d2d_ctx
            .DrawGeometry(&shape, &self.brushes.border_rim, 1.0, None);
        self.d2d_ctx.DrawLine(
            pt!(m.shoulder_r, 0.5),
            pt!(m.total_w - m.shoulder_r, 0.5),
            &self.brushes.inner_highlight,
            1.0,
            None,
        );
    }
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

    // SAFETY: Creates and closes a `ID2D1PathGeometry` on the valid `ID2D1Factory1`.
    unsafe {
        let geo = factory.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;

        // Start flush at top-left outer shoulder edge
        sink.BeginFigure(pt!(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        // Flat top edge across to top-right outer shoulder edge
        sink.AddLine(pt!(w, 0.0));
        // Smooth concave top-right shoulder joining screen edge down to right vertical wall
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt!(w - sr * 0.55, 0.0),
            point2: pt!(w - sr, sr * 0.45),
            point3: pt!(w - sr, sr),
        });
        // Right vertical edge
        sink.AddLine(pt!(w - sr, h - br));
        // Bottom-right rounded corner
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: pt!(w - sr - br, h),
            size: D2D_SIZE_F {
                width: br,
                height: br,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        // Bottom edge
        sink.AddLine(pt!(sr + br, h));
        // Bottom-left rounded corner
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: pt!(sr, h - br),
            size: D2D_SIZE_F {
                width: br,
                height: br,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        // Left vertical edge up to shoulder
        sink.AddLine(pt!(sr, sr));
        // Smooth concave top-left shoulder back to (0, 0)
        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
            point1: pt!(sr, sr * 0.45),
            point2: pt!(sr * 0.55, 0.0),
            point3: pt!(0.0, 0.0),
        });

        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close().ok()?;
        Some(geo.into())
    }
}

fn linear_gradient(
    ctx: &ID2D1DeviceContext,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stops: &[D2D1_GRADIENT_STOP],
) -> Option<ID2D1Brush> {
    // SAFETY: Creates a gradient stop collection and linear gradient brush on a valid D2D context.
    unsafe {
        let col: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )
        .ok()?;
        let brush: ID2D1LinearGradientBrush = ctx
            .CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: pt!(x0, y0),
                    endPoint: pt!(x1, y1),
                },
                None,
                &col,
            )
            .ok()?;
        brush.cast().ok()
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
            color: D2D1_COLOR_F { r, g, b, a },
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: D2D1_COLOR_F { r, g, b, a: 0.0 },
        },
    ];
    // SAFETY: Creates a radial gradient brush on a valid D2D context.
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
                    center: pt!(cx, cy),
                    gradientOriginOffset: pt!(0.0, 0.0),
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

unsafe fn draw_text(
    ctx: &ID2D1DeviceContext,
    format: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    brush: &ID2D1SolidColorBrush,
) {
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    ctx.DrawText(
        &wide,
        format,
        &rect,
        brush,
        D2D1_DRAW_TEXT_OPTIONS_CLIP,
        windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
    );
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
