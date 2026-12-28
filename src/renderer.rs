use crate::animation::{ClickRipple, NotchMetrics};
use crate::d2d_pt;
use crate::input::TextTarget;
use crate::media_audio::MediaAudioState;
use crate::persistence::AppData;
use crate::settings;
use crate::slides::{
    clock, draw_glass_card, draw_pill_btn, draw_ring, draw_text, draw_text_ellipsis, fill_circle,
    fill_rounded, focus, insights, is_hovered, linear_gradient, media, rgba, stroke_rounded,
    system_mon, text_muted, text_primary, text_secondary, water, with_alpha, Action, DrawCtx,
    HitRegion, SlideHitMap, TextBank,
};
use crate::system::SystemSnapshot;
use crate::theme;
use std::mem::ManuallyDrop;
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    ID2D1PathGeometry, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_SWEEP_DIRECTION_CLOCKWISE,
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
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, STREAM_SEEK_SET};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Controls::MARGINS;

#[derive(Clone, Debug)]
pub struct ActiveAlert {
    pub title: String,
    pub body: String,
}

pub struct RenderFrameInput<'a> {
    pub metrics: NotchMetrics,
    pub slide_pos: f32,
    pub slide_vel: f32,
    pub pinned: bool,
    pub show_settings: bool,
    pub reduce_effects: bool,
    pub hover: Option<(f32, f32)>,
    pub data: &'a AppData,
    pub now_ms: u64,
    pub anim_time: f32,
    pub startup_age: Option<f32>,
    pub open_bolt_age: Option<f32>,
    pub close_collapse_age: Option<f32>,
    pub arc_burst_age: Option<f32>,
    pub border_pulse_age: Option<f32>,
    pub droplet_age: Option<f32>,
    pub ripples: &'a [ClickRipple],
    pub todo_scroll: f32,
    pub active_input: Option<TextTarget>,
    pub input_text: &'a str,
    pub custom_interval_mins: u32,
    pub cpu_samples: &'a [Option<f32>; 60],
    pub ram_samples: &'a [Option<f32>; 60],
    pub sample_head: usize,
    pub sys: &'a SystemSnapshot,
    pub media: &'a MediaAudioState,
    pub active_alert: Option<&'a ActiveAlert>,
    pub update_msg: Option<&'a str>,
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

struct CachedBrushes {
    collapsed_black: ID2D1SolidColorBrush,
    navy_glass: ID2D1SolidColorBrush,
    border_rim: ID2D1SolidColorBrush,
    inner_highlight: ID2D1SolidColorBrush,
}

impl CachedBrushes {
    fn new(ctx: &ID2D1DeviceContext) -> windows::core::Result<Self> {
        let make = |c: D2D1_COLOR_F| -> windows::core::Result<ID2D1SolidColorBrush> {
            // SAFETY: `CreateSolidColorBrush` is called on a valid `ID2D1DeviceContext`.
            unsafe { ctx.CreateSolidColorBrush(&c, None) }
        };
        Ok(Self {
            collapsed_black: make(theme::bg_bot(0.99))?,
            navy_glass: make(theme::panel(0.95))?,
            border_rim: make(theme::yellow(0.28))?,
            inner_highlight: make(theme::bolt(0.32))?,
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
        // SAFETY: `CreateTextFormat` is called on a valid `IDWriteFactory`.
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
        body_center: make(
            ui,
            DWRITE_FONT_WEIGHT_MEDIUM,
            13.0,
            DWRITE_TEXT_ALIGNMENT_CENTER,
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
    wic: IWICImagingFactory,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    swap_chain: IDXGISwapChain1,
    brushes: CachedBrushes,
    text: TextBank,
    logo_bitmap: Option<ID2D1Bitmap>,
    thumb_bitmap: Option<ID2D1Bitmap>,
    thumb_hash: u64,
    width_px: u32,
    height_px: u32,
    dpi: f32,
}

impl GlassRenderer {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<Self> {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);
        let d3d_device = create_d3d11_device()?;

        // SAFETY: Creates D3D11/DXGI/D2D/DWrite/WIC/DComp COM objects on the UI thread.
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
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let logo_bitmap = decode_downscaled_thumb(
                &wic,
                &d2d_ctx,
                include_bytes!("../assets/godspeed_logo.png"),
            );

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
                wic,
                dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                swap_chain,
                brushes,
                text,
                logo_bitmap,
                thumb_bitmap: None,
                thumb_hash: 0,
                width_px,
                height_px,
                dpi,
            })
        }
    }

    /// Keeps at most one downscaled (64×64) thumbnail bitmap in GPU memory.
    pub fn update_thumbnail(&mut self, hash: u64, bytes: Option<&[u8]>) {
        if hash == 0 {
            self.thumb_hash = 0;
            self.thumb_bitmap = None;
            return;
        }
        if hash == self.thumb_hash && self.thumb_bitmap.is_some() {
            return;
        }
        if let Some(raw) = bytes {
            self.thumb_hash = hash;
            self.thumb_bitmap = decode_downscaled_thumb(&self.wic, &self.d2d_ctx, raw);
        }
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) -> windows::core::Result<()> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        if (dpi - self.dpi).abs() > 0.1 {
            self.dpi = dpi;
            // SAFETY: Sets DPI on valid D2D device context.
            unsafe {
                self.d2d_ctx.SetDpi(dpi, dpi);
            }
        }
        if w != self.width_px || h != self.height_px {
            self.width_px = w;
            self.height_px = h;
            // SAFETY: Detaches target before resizing swapchain buffers.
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
        theme::set_theme(f.data.settings.theme_id);
        let mut hits = SlideHitMap::default();
        // SAFETY: Acquires backbuffer, draws scene, presents with vsync, commits DComp.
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

            let surf_w = self.width_px as f32 / (self.dpi / 96.0);
            let x_offset = ((surf_w - f.metrics.total_w) * 0.5).max(0.0);
            #[repr(C)]
            struct RawMatrix3x2([f32; 6]);
            let translate = RawMatrix3x2([1.0, 0.0, 0.0, 1.0, x_offset, 0.0]);
            let identity = RawMatrix3x2([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
            self.d2d_ctx
                .SetTransform(&translate as *const _ as *const _);
            self.draw_scene(f, &mut hits);
            self.d2d_ctx.SetTransform(&identity as *const _ as *const _);

            for r in &mut hits.regions {
                r.rect.left += x_offset;
                r.rect.right += x_offset;
                if let Action::MediaSeek(l, r_edge, d) = r.action {
                    r.action = Action::MediaSeek(l + x_offset, r_edge + x_offset, d);
                } else if let Action::VolumeSlider(l, r_edge) = r.action {
                    r.action = Action::VolumeSlider(l + x_offset, r_edge + x_offset);
                }
            }
            if let Some(tr) = &mut hits.todo_list_rect {
                tr.left += x_offset;
                tr.right += x_offset;
            }

            let end_res = self.d2d_ctx.EndDraw(None, None);
            self.d2d_ctx.SetTarget(None);
            end_res?;

            let present_res = self.swap_chain.Present(0, DXGI_PRESENT(0));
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
        let accent = theme::yellow(1.0);
        let Some(shape) = build_notch_with_shoulders(&self.d2d_factory, m) else {
            return;
        };

        let base_brush = if m.progress < 0.05 {
            &self.brushes.collapsed_black
        } else {
            &self.brushes.navy_glass
        };
        self.d2d_ctx.FillGeometry(&shape, base_brush, None);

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

        // Background gradient #1E1309 -> #090604 + faint static speed lines & bolt watermark (5-8%)
        if m.progress > 0.05 {
            if let Some(bg_grad) = linear_gradient(
                &self.d2d_ctx,
                0.0,
                0.0,
                0.0,
                m.height,
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: theme::bg_top(0.95 * m.progress),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: theme::bg_bot(0.98 * m.progress),
                    },
                ],
            ) {
                self.d2d_ctx.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: m.total_w,
                        bottom: m.height,
                    },
                    &bg_grad,
                );
            }
            if let Some(wm) = crate::slides::solid(&self.d2d_ctx, theme::yellow(0.06 * m.progress))
            {
                let cx = m.total_w * 0.5;
                for i in 0..3 {
                    let y = 52.0 + i as f32 * 48.0;
                    self.d2d_ctx.DrawLine(
                        d2d_pt!(m.shoulder_r + 24.0, y + 12.0),
                        d2d_pt!(m.total_w - m.shoulder_r - 24.0, y - 12.0),
                        &wm,
                        1.0,
                        None,
                    );
                }
                self.d2d_ctx.DrawLine(
                    d2d_pt!(cx + 18.0, 38.0),
                    d2d_pt!(cx - 10.0, 108.0),
                    &wm,
                    3.0,
                    None,
                );
                self.d2d_ctx.DrawLine(
                    d2d_pt!(cx - 10.0, 108.0),
                    d2d_pt!(cx + 16.0, 108.0),
                    &wm,
                    3.0,
                    None,
                );
                self.d2d_ctx.DrawLine(
                    d2d_pt!(cx + 16.0, 108.0),
                    d2d_pt!(cx - 16.0, 182.0),
                    &wm,
                    3.0,
                    None,
                );
            }
        }

        // Slide-change speed trails in scroll direction (250ms)
        if !f.reduce_effects && m.progress > 0.5 && f.slide_vel.abs() > 0.25 {
            let dir = -f.slide_vel.signum();
            let intensity = (f.slide_vel.abs() / 8.0).clamp(0.0, 1.0);
            for i in 0..3 {
                let y = 58.0 + i as f32 * 44.0;
                let len = 80.0 + i as f32 * 30.0;
                let x0 = m.total_w * 0.5 + dir * 90.0;
                let x1 = x0 + dir * len;
                if let Some(trail) = crate::slides::solid(
                    &self.d2d_ctx,
                    if i % 2 == 0 {
                        theme::yellow(0.36 * intensity)
                    } else {
                        theme::orange(0.36 * intensity)
                    },
                ) {
                    self.d2d_ctx.DrawLine(
                        d2d_pt!(x0, y),
                        d2d_pt!(x1, y - 4.0 * dir),
                        &trail,
                        2.0,
                        None,
                    );
                }
            }
        }

        if m.progress < 0.40 {
            let a = (1.0 - (m.progress / 0.40)).clamp(0.0, 1.0);
            self.draw_collapsed(f, accent, a);
        }

        if m.progress > 0.15 {
            let a = ((m.progress - 0.15) / 0.85).clamp(0.0, 1.0);
            self.draw_expanded(f, accent, a, hits);
        }

        // Click spark burst (180ms, 7 sparks from pointer)
        if !f.reduce_effects {
            for rip in f.ripples {
                let t = (rip.age / 0.18).clamp(0.0, 1.0);
                let fade = 1.0 - t;
                let rad = 4.0 + t * 24.0;
                if let Some(sb) = crate::slides::solid(&self.d2d_ctx, theme::bolt(fade * 0.90)) {
                    for k in 0..7 {
                        let ang = k as f32 * (std::f32::consts::TAU / 7.0) + 0.25;
                        let r0 = rad * 0.45;
                        let r1 = rad * 1.25;
                        self.d2d_ctx.DrawLine(
                            d2d_pt!(rip.x + ang.cos() * r0, rip.y + ang.sin() * r0),
                            d2d_pt!(rip.x + ang.cos() * r1, rip.y + ang.sin() * r1),
                            &sb,
                            1.4,
                            None,
                        );
                    }
                }
            }

            // Goal / timer / task done short arc burst
            if let Some(age) = f.arc_burst_age {
                let t = (age / 0.36).clamp(0.0, 1.0);
                let r = 18.0 + t * 110.0;
                if let Some(ab) = crate::slides::solid(&self.d2d_ctx, theme::bolt((1.0 - t) * 0.70))
                {
                    self.d2d_ctx.DrawEllipse(
                        &D2D1_ELLIPSE {
                            point: d2d_pt!(m.total_w * 0.5, 16.0),
                            radiusX: r * 1.4,
                            radiusY: r * 0.55,
                        },
                        &ab,
                        1.8,
                        None,
                    );
                }
            }

            // Close (220ms): border light drains to top centre
            if let Some(age) = f.close_collapse_age {
                let t = (age / 0.22).clamp(0.0, 1.0);
                let span = (1.0 - t) * m.body_w * 0.48;
                if let Some(cb) = crate::slides::solid(&self.d2d_ctx, theme::bolt((1.0 - t) * 0.85))
                {
                    let cx = m.total_w * 0.5;
                    self.d2d_ctx.DrawLine(
                        d2d_pt!(cx - span, 1.5),
                        d2d_pt!(cx + span, 1.5),
                        &cb,
                        2.0,
                        None,
                    );
                }
            }
        }

        self.d2d_ctx.PopLayer();

        // Charged gold border (brightens on hover)
        if f.hover.is_some() && !f.reduce_effects {
            if let Some(hb) = crate::slides::solid(&self.d2d_ctx, theme::yellow(0.62)) {
                self.d2d_ctx.DrawGeometry(&shape, &hb, 1.2, None);
            }
        } else {
            self.d2d_ctx
                .DrawGeometry(&shape, &self.brushes.border_rim, 1.0, None);
        }
        if m.progress > 0.05 {
            self.d2d_ctx.DrawLine(
                d2d_pt!(m.shoulder_r, 0.5),
                d2d_pt!(m.total_w - m.shoulder_r, 0.5),
                &self.brushes.inner_highlight,
                1.0,
                None,
            );
        }

        if !f.reduce_effects {
            // Startup (up to 600ms): three trails shoot in + bolt strikes
            if let Some(age) = f.startup_age {
                let t = (age / 0.58).clamp(0.0, 1.0);
                let x_head = m.total_w * t;
                for i in 0..3 {
                    let y = 4.0 + i as f32 * 8.0;
                    let x_tail = (x_head - (55.0 + i as f32 * 14.0)).max(0.0);
                    if let Some(tb) =
                        crate::slides::solid(&self.d2d_ctx, theme::yellow((1.0 - t) * 0.85))
                    {
                        self.d2d_ctx.DrawLine(
                            d2d_pt!(x_tail, y),
                            d2d_pt!(x_head, y),
                            &tb,
                            1.8,
                            None,
                        );
                    }
                }
                if let Some(bb) = crate::slides::solid(&self.d2d_ctx, theme::bolt((1.0 - t) * 0.95))
                {
                    self.d2d_ctx.DrawLine(
                        d2d_pt!((x_head - 40.0).max(0.0), 2.0),
                        d2d_pt!(x_head, 2.0),
                        &bb,
                        2.4,
                        None,
                    );
                }
            }
            // Open (300ms): two sparks race from top corners and meet at bottom
            if let Some(age) = f.open_bolt_age {
                let t = (age / 0.30).clamp(0.0, 1.0);
                let cx = m.total_w * 0.5;
                let xl = m.shoulder_r + (cx - m.shoulder_r) * t;
                let xr = (m.total_w - m.shoulder_r) - (cx - m.shoulder_r) * t;
                if let Some(sb) = crate::slides::solid(&self.d2d_ctx, theme::bolt((1.0 - t) * 0.90))
                {
                    fill_circle(&self.d2d_ctx, xl, m.height - 1.5, 2.6, theme::bolt(1.0 - t));
                    fill_circle(&self.d2d_ctx, xr, m.height - 1.5, 2.6, theme::bolt(1.0 - t));
                    self.d2d_ctx.DrawLine(
                        d2d_pt!((xl - 36.0).max(m.shoulder_r), m.height - 1.5),
                        d2d_pt!(xl, m.height - 1.5),
                        &sb,
                        1.8,
                        None,
                    );
                    self.d2d_ctx.DrawLine(
                        d2d_pt!((xr + 36.0).min(m.total_w - m.shoulder_r), m.height - 1.5),
                        d2d_pt!(xr, m.height - 1.5),
                        &sb,
                        1.8,
                        None,
                    );
                }
            }
            // Charging / reminder border pulse
            if let Some(age) = f.border_pulse_age {
                let t = (age / 0.36).clamp(0.0, 1.0);
                if let Some(pb) =
                    crate::slides::solid(&self.d2d_ctx, theme::yellow((1.0 - t) * 0.80))
                {
                    self.d2d_ctx.DrawGeometry(&shape, &pb, 2.0, None);
                }
            }
        }
    }

    unsafe fn draw_collapsed(&self, f: &RenderFrameInput<'_>, accent: D2D1_COLOR_F, alpha: f32) {
        let m = f.metrics;
        let left = m.shoulder_r + 12.0;
        let right = m.total_w - m.shoulder_r - 12.0;
        let cy = m.height * 0.5;

        // Priority 1: Focus timer countdown while running
        if f.data.focus.running {
            let rem = f.data.focus.effective_remaining_secs(f.now_ms);
            fill_circle(
                &self.d2d_ctx,
                left + 4.0,
                cy,
                3.0,
                with_alpha(accent, alpha),
            );
            draw_text(
                &self.d2d_ctx,
                &self.text.caption,
                "FOCUS",
                D2D_RECT_F {
                    left: left + 12.0,
                    top: 0.0,
                    right: left + 70.0,
                    bottom: m.height,
                },
                text_secondary(alpha),
            );
            draw_text(
                &self.d2d_ctx,
                &self.text.caption_right,
                &format!("{:02}:{:02}", rem / 60, rem % 60),
                D2D_RECT_F {
                    left: right - 60.0,
                    top: 0.0,
                    right,
                    bottom: m.height,
                },
                with_alpha(accent, alpha),
            );
            return;
        }

        // Priority 2: Active media (thumbnail left, title, animated decorative bars right)
        if f.media.media_active {
            let art_r = D2D_RECT_F {
                left,
                top: cy - 9.0,
                right: left + 18.0,
                bottom: cy + 9.0,
            };
            if let Some(bmp) = &self.thumb_bitmap {
                ID2D1RenderTarget::DrawBitmap(
                    &self.d2d_ctx,
                    bmp,
                    Some(&art_r),
                    alpha,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            } else {
                fill_rounded(&self.d2d_ctx, art_r, 4.0, with_alpha(accent, 0.25 * alpha));
            }
            let bar_zone_l = right - 18.0;
            let d_tmp = DrawCtx {
                ctx: &self.d2d_ctx,
                factory: &self.d2d_factory,
                dwrite: &self.dwrite,
                text: &self.text,
                accent,
                alpha,
                hover: None,
                reduce_effects: f.reduce_effects,
                data: f.data,
                now_ms: f.now_ms,
                anim_time: f.anim_time,
                droplet_age: None,
                todo_scroll: 0.0,
                active_input: None,
                input_text: "",
                custom_interval_mins: 30,
                cpu_samples: f.cpu_samples,
                ram_samples: f.ram_samples,
                sample_head: f.sample_head,
                sys: f.sys,
                media: f.media,
                update_msg: f.update_msg,
                monitor_label: f.monitor_label,
            };
            draw_text_ellipsis(
                &d_tmp,
                &self.text.caption,
                &f.media.title,
                D2D_RECT_F {
                    left: art_r.right + 7.0,
                    top: 0.0,
                    right: bar_zone_l - 6.0,
                    bottom: m.height,
                },
                text_primary(alpha),
            );
            // Slanted equalizer bars (stop when paused or reduce_effects)
            for i in 0..3 {
                let h = if f.media.playing && !f.reduce_effects {
                    4.0 + ((f.anim_time * 7.5 + i as f32 * 1.9).sin() * 0.5 + 0.5) * 9.0
                } else {
                    4.0
                };
                let bx = bar_zone_l + i as f32 * 5.0;
                let col = match i {
                    0 => theme::yellow(alpha),
                    1 => theme::orange(alpha),
                    _ => theme::deep_orange(alpha),
                };
                fill_rounded(
                    &self.d2d_ctx,
                    D2D_RECT_F {
                        left: bx,
                        top: cy - h * 0.5,
                        right: bx + 3.0,
                        bottom: cy + h * 0.5,
                    },
                    1.5,
                    col,
                );
            }
            return;
        }

        // Priority 3: Idle clock. Give the time a clear hierarchy and a quiet
        // secondary date line; keep the notch free of camera-like dots and labels.
        let lt = GetLocalTime();
        let time_str = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
        let center = (left + right) * 0.5;

        // Single-line clock: vertically and horizontally centred.
        // The collapsed notch is only 32px high, so no overlapping date.
        draw_text(
            &self.d2d_ctx,
            &self.text.body_center,
            &time_str,
            D2D_RECT_F {
                left: center - 65.0,
                top: 0.0,
                right: center + 65.0,
                bottom: m.height,
            },
            text_primary(alpha),
        );

        // A restrained, animated energy underline makes the collapsed state
        // feel intentional without adding persistent particles or extra polling.
        let sweep = if f.reduce_effects {
            0.0
        } else {
            (f.anim_time * 1.35).sin() * 7.0
        };
        let underline_w = 26.0 + sweep.abs();
        fill_rounded(
            &self.d2d_ctx,
            D2D_RECT_F {
                left: center - underline_w * 0.5,
                top: m.height - 3.0,
                right: center + underline_w * 0.5,
                bottom: m.height - 1.5,
            },
            1.0,
            with_alpha(accent, alpha * 0.72),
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

        let title_str = if f.active_alert.is_some() {
            "ALERT"
        } else if f.show_settings {
            "SETTINGS"
        } else {
            match f.data.active_slide {
                0 => "MEDIA & VOLUME",
                1 => "HOME",
                2 => "HYDRATION",
                3 => "FOCUS TIMER",
                4 => "WEEKLY INSIGHTS",
                _ => "SYSTEM MONITOR",
            }
        };
        draw_text(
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
            sys: f.sys,
            media: f.media,
            update_msg: f.update_msg,
            monitor_label: f.monitor_label,
        };

        if let Some(alert) = f.active_alert {
            let card = D2D_RECT_F {
                left: content_area.left + 12.0,
                top: content_area.top + 18.0,
                right: content_area.right - 12.0,
                bottom: content_area.bottom - 18.0,
            };
            draw_glass_card(&self.d2d_ctx, card, 16.0, alpha);
            draw_text_ellipsis(
                &d,
                &self.text.title,
                &alert.title,
                D2D_RECT_F {
                    left: card.left + 20.0,
                    top: card.top + 18.0,
                    right: card.right - 120.0,
                    bottom: card.top + 48.0,
                },
                with_alpha(accent, alpha),
            );
            draw_text_ellipsis(
                &d,
                &self.text.body,
                &alert.body,
                D2D_RECT_F {
                    left: card.left + 20.0,
                    top: card.top + 52.0,
                    right: card.right - 120.0,
                    bottom: card.bottom - 18.0,
                },
                text_primary(alpha),
            );
            draw_pill_btn(
                &d,
                D2D_RECT_F {
                    left: card.right - 108.0,
                    top: (card.top + card.bottom) * 0.5 - 16.0,
                    right: card.right - 20.0,
                    bottom: (card.top + card.bottom) * 0.5 + 16.0,
                },
                "Dismiss",
                true,
                Action::DismissAlert,
                hits,
            );
        } else if f.show_settings {
            settings::draw(&d, content_area, self.logo_bitmap.as_ref(), hits);
        } else {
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
                let sd = DrawCtx { alpha: fade, ..d };
                match idx {
                    0 => media::draw(&sd, slide_rect, self.thumb_bitmap.as_ref(), hits),
                    1 => clock::draw(&sd, slide_rect),
                    2 => water::draw(&sd, slide_rect, hits),
                    3 => focus::draw(&sd, slide_rect, hits),
                    4 => insights::draw(&sd, slide_rect),
                    _ => system_mon::draw(&sd, slide_rect),
                }
            }
            self.d2d_ctx.PopAxisAlignedClip();
        }

        let dot_y = m.height - 13.0;
        let cx = m.total_w * 0.5;
        for i in 0..6 {
            let dx = cx + (i as f32 - 2.5) * 16.0;
            let active = !f.show_settings && f.active_alert.is_none() && i == f.data.active_slide;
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
        theme::orange(0.26 * alpha)
    } else if hovered {
        theme::yellow(0.14 * alpha)
    } else {
        theme::panel(0.80 * alpha)
    };
    let border = if active {
        theme::bolt(0.65 * alpha)
    } else if hovered {
        theme::yellow(0.55 * alpha)
    } else {
        theme::orange(0.28 * alpha)
    };
    fill_rounded(ctx, rect, 7.0, fill);
    stroke_rounded(ctx, rect, 7.0, border, 1.0);
    draw_text(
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

fn weekday_short(day: u16) -> &'static str {
    match day {
        0 => "SUN",
        1 => "MON",
        2 => "TUE",
        3 => "WED",
        4 => "THU",
        5 => "FRI",
        _ => "SAT",
    }
}

fn month_short(month: u16) -> &'static str {
    match month {
        1 => "JAN",
        2 => "FEB",
        3 => "MAR",
        4 => "APR",
        5 => "MAY",
        6 => "JUN",
        7 => "JUL",
        8 => "AUG",
        9 => "SEP",
        10 => "OCT",
        11 => "NOV",
        _ => "DEC",
    }
}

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

fn decode_downscaled_thumb(
    wic: &IWICImagingFactory,
    ctx: &ID2D1DeviceContext,
    bytes: &[u8],
) -> Option<ID2D1Bitmap> {
    // SAFETY: Decodes and scales thumbnail to 64×64 PBGRA using WIC, then uploads one D2D bitmap.
    unsafe {
        let stream =
            CreateStreamOnHGlobal(windows::Win32::Foundation::HGLOBAL::default(), true).ok()?;
        let mut written = 0u32;
        stream
            .Write(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                Some(&mut written),
            )
            .ok()
            .ok()?;
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;

        let decoder = wic
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, 64, 64, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = wic.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .ok()?;
        ID2D1RenderTarget::CreateBitmapFromWicBitmap(ctx, &converter, None).ok()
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
