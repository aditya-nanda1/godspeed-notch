pub mod clock;
pub mod focus;
pub mod insights;
pub mod media;
pub mod system_mon;
pub mod water;

use crate::persistence::AppData;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Brush, ID2D1DeviceContext, ID2D1Factory1, ID2D1GradientStopCollection,
    ID2D1LinearGradientBrush, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ARC_SEGMENT,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, DWRITE_MEASURING_MODE_NATURAL, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER,
};

#[macro_export]
macro_rules! d2d_pt {
    ($x:expr, $y:expr) => {{
        let mut p = windows::Win32::Graphics::Direct2D::D2D1_ARC_SEGMENT::default().point;
        p.X = $x;
        p.Y = $y;
        p
    }};
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    None,
    TogglePin,
    ToggleSettings,
    SelectSlide(usize),
    // Media + Volume
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MediaSeek(f32, f32, u64),
    VolumeSlider(f32, f32),
    ToggleMute,
    CycleAudioDevice,
    // Water
    WaterAdd(u32),
    WaterUndo,
    ToggleWaterHistory,
    // Alerts & Reminders
    DismissAlert,
    DismissReminder(u64),
    FocusCustomReminderInput,
    CycleCustomInterval,
    AddCustomReminder,
    // Focus
    FocusStartPause,
    FocusReset,
    FocusSkip,
    FocusCyclePreset,
    DismissFocusAlert,
    // Todo
    FocusTodoInput,
    AddTodo,
    ToggleTodo(u64),
    DeleteTodo(u64),
    // Settings
    AdjustWaterGoal(i32),
    AdjustWaterInterval(i32),
    AdjustBreakInterval(i32),
    ToggleReduceEffects,
    CycleMonitor,
    ToggleStartWithWindows,
    SelectTheme(u8),
    CheckForUpdates,
}

#[derive(Clone)]
pub struct HitRegion {
    pub rect: D2D_RECT_F,
    pub action: Action,
}

#[derive(Default)]
pub struct SlideHitMap {
    pub regions: Vec<HitRegion>,
    pub todo_list_rect: Option<D2D_RECT_F>,
}

impl SlideHitMap {
    pub fn hit_test(&self, x: f32, y: f32) -> Action {
        for r in self.regions.iter().rev() {
            if x >= r.rect.left && x <= r.rect.right && y >= r.rect.top && y <= r.rect.bottom {
                return r.action;
            }
        }
        Action::None
    }

    pub fn is_over_todo_list(&self, x: f32, y: f32) -> bool {
        if let Some(r) = self.todo_list_rect {
            x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
        } else {
            false
        }
    }
}

pub struct TextBank {
    pub hero: IDWriteTextFormat,
    pub title: IDWriteTextFormat,
    pub title_center: IDWriteTextFormat,
    pub body: IDWriteTextFormat,
    pub body_center: IDWriteTextFormat,
    pub caption: IDWriteTextFormat,
    pub caption_center: IDWriteTextFormat,
    pub caption_right: IDWriteTextFormat,
    pub label: IDWriteTextFormat,
}

pub struct DrawCtx<'a> {
    pub ctx: &'a ID2D1DeviceContext,
    pub factory: &'a ID2D1Factory1,
    pub dwrite: &'a IDWriteFactory,
    pub text: &'a TextBank,
    pub accent: D2D1_COLOR_F,
    pub alpha: f32,
    pub hover: Option<(f32, f32)>,
    pub reduce_effects: bool,
    pub data: &'a AppData,
    pub now_ms: u64,
    pub anim_time: f32,
    pub droplet_age: Option<f32>,
    pub todo_scroll: f32,
    pub active_input: Option<crate::input::TextTarget>,
    pub input_text: &'a str,
    pub custom_interval_mins: u32,
    pub cpu_samples: &'a [Option<f32>; 60],
    pub ram_samples: &'a [Option<f32>; 60],
    pub sample_head: usize,
    pub sys: &'a crate::system::SystemSnapshot,
    pub media: &'a crate::media_audio::MediaAudioState,
    pub update_msg: Option<&'a str>,
    pub monitor_label: &'a str,
}

pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub fn with_alpha(c: D2D1_COLOR_F, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: (c.a * a).clamp(0.0, 1.0),
    }
}

pub fn text_primary(a: f32) -> D2D1_COLOR_F {
    crate::theme::bolt(0.96 * a)
}

pub fn text_secondary(a: f32) -> D2D1_COLOR_F {
    crate::theme::text(0.90 * a)
}

pub fn text_muted(a: f32) -> D2D1_COLOR_F {
    crate::theme::text(0.60 * a)
}

pub fn solid(ctx: &ID2D1DeviceContext, color: D2D1_COLOR_F) -> Option<ID2D1SolidColorBrush> {
    // SAFETY: Creates a solid brush on a valid D2D device context.
    unsafe { ctx.CreateSolidColorBrush(&color, None).ok() }
}

pub fn fill_rounded(ctx: &ID2D1DeviceContext, rect: D2D_RECT_F, r: f32, color: D2D1_COLOR_F) {
    if let Some(b) = solid(ctx, color) {
        // SAFETY: Draws a rounded rectangle on a valid D2D device context.
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: r,
                    radiusY: r,
                },
                &b,
            );
        }
    }
}

pub fn stroke_rounded(
    ctx: &ID2D1DeviceContext,
    rect: D2D_RECT_F,
    r: f32,
    color: D2D1_COLOR_F,
    width: f32,
) {
    if let Some(b) = solid(ctx, color) {
        // SAFETY: Strokes a rounded rectangle on a valid D2D device context.
        unsafe {
            ctx.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: r,
                    radiusY: r,
                },
                &b,
                width,
                None,
            );
        }
    }
}

pub fn fill_circle(ctx: &ID2D1DeviceContext, cx: f32, cy: f32, r: f32, color: D2D1_COLOR_F) {
    if let Some(b) = solid(ctx, color) {
        // SAFETY: Draws an ellipse on a valid D2D device context.
        unsafe {
            ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: d2d_pt!(cx, cy),
                    radiusX: r,
                    radiusY: r,
                },
                &b,
            );
        }
    }
}

pub fn draw_glass_card(ctx: &ID2D1DeviceContext, rect: D2D_RECT_F, r: f32, alpha: f32) {
    fill_rounded(ctx, rect, r, crate::theme::panel(0.76 * alpha));
    stroke_rounded(ctx, rect, r, crate::theme::yellow(0.22 * alpha), 1.0);
}

pub fn is_hovered(hover: Option<(f32, f32)>, rect: D2D_RECT_F) -> bool {
    let Some((x, y)) = hover else {
        return false;
    };
    x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

pub fn draw_pill_btn(
    d: &DrawCtx<'_>,
    rect: D2D_RECT_F,
    label: &str,
    primary: bool,
    action: Action,
    hits: &mut SlideHitMap,
) {
    let hov = is_hovered(d.hover, rect);
    let lift = if hov && !d.reduce_effects { -1.0 } else { 0.0 };
    let r = D2D_RECT_F {
        left: rect.left,
        top: rect.top + lift,
        right: rect.right,
        bottom: rect.bottom + lift,
    };
    let fill = if primary {
        crate::theme::orange(if hov { 0.34 } else { 0.22 } * d.alpha)
    } else if hov {
        crate::theme::yellow(0.16 * d.alpha)
    } else {
        crate::theme::panel(0.80 * d.alpha)
    };
    let border = if primary {
        crate::theme::bolt(if hov { 0.80 } else { 0.55 } * d.alpha)
    } else if hov {
        crate::theme::yellow(0.65 * d.alpha)
    } else {
        crate::theme::orange(0.32 * d.alpha)
    };
    fill_rounded(d.ctx, r, 9.0, fill);
    stroke_rounded(d.ctx, r, 9.0, border, 1.0);
    draw_text(
        d.ctx,
        &d.text.caption_center,
        label,
        r,
        if primary || hov {
            crate::theme::bolt(d.alpha)
        } else {
            text_secondary(d.alpha)
        },
    );
    hits.regions.push(HitRegion { rect, action });
}

pub fn draw_text(
    ctx: &ID2D1DeviceContext,
    format: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    if text.is_empty() {
        return;
    }
    if let Some(brush) = solid(ctx, color) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: `DrawText` is called with valid UTF-16 slice, format, rect, and brush.
        unsafe {
            ctx.DrawText(
                &wide,
                format,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

pub fn draw_text_ellipsis(
    d: &DrawCtx<'_>,
    format: &IDWriteTextFormat,
    text: &str,
    rect: D2D_RECT_F,
    color: D2D1_COLOR_F,
) {
    if text.is_empty() {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    let max_w = (rect.right - rect.left).max(1.0);
    let max_h = (rect.bottom - rect.top).max(1.0);
    // SAFETY: Creates a temporary DirectWrite `IDWriteTextLayout` with character ellipsis trimming.
    unsafe {
        if let Ok(layout) = d.dwrite.CreateTextLayout(&wide, format, max_w, max_h) {
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            if let Ok(sign) = d.dwrite.CreateEllipsisTrimmingSign(format) {
                let _ = layout.SetTrimming(&trimming, Some(&sign));
            }
            if let Some(brush) = solid(d.ctx, color) {
                d.ctx.DrawTextLayout(
                    d2d_pt!(rect.left, rect.top),
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
        }
    }
}

pub fn linear_gradient(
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
                    startPoint: d2d_pt!(x0, y0),
                    endPoint: d2d_pt!(x1, y1),
                },
                None,
                &col,
            )
            .ok()?;
        brush.cast().ok()
    }
}

pub fn draw_ring(
    d: &DrawCtx<'_>,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    fraction: f32,
    glow: bool,
) {
    let frac = fraction.clamp(0.0, 1.0);
    // Track
    if let Some(track) = solid(d.ctx, rgba(1.0, 1.0, 1.0, 0.09 * d.alpha)) {
        // SAFETY: Strokes background ring on valid D2D context.
        unsafe {
            d.ctx.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: d2d_pt!(cx, cy),
                    radiusX: radius,
                    radiusY: radius,
                },
                &track,
                thickness,
                None,
            );
        }
    }
    if frac <= 0.001 {
        return;
    }

    let start_ang = -std::f32::consts::FRAC_PI_2;
    let sweep = std::f32::consts::TAU * frac.min(0.9999);
    let end_ang = start_ang + sweep;
    let p0 = d2d_pt!(cx + radius * start_ang.cos(), cy + radius * start_ang.sin());
    let p1 = d2d_pt!(cx + radius * end_ang.cos(), cy + radius * end_ang.sin());

    // SAFETY: Builds arc path geometry for the active ring progress.
    unsafe {
        if let Ok(geo) = d.factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(
                    p0,
                    windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_HOLLOW,
                );
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: p1,
                    size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
                        width: radius,
                        height: radius,
                    },
                    rotationAngle: 0.0,
                    sweepDirection:
                        windows::Win32::Graphics::Direct2D::D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if sweep > std::f32::consts::PI {
                        windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_LARGE
                    } else {
                        windows::Win32::Graphics::Direct2D::D2D1_ARC_SIZE_SMALL
                    },
                });
                sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_OPEN);
                if sink.Close().is_ok() {
                    if glow && !d.reduce_effects {
                        if let Some(gb) = solid(d.ctx, crate::theme::orange(0.34 * d.alpha)) {
                            d.ctx.DrawGeometry(&geo, &gb, thickness + 5.0, None);
                        }
                    }
                    if let Some(b) = solid(d.ctx, crate::theme::yellow(0.95 * d.alpha)) {
                        d.ctx.DrawGeometry(&geo, &b, thickness, None);
                    }
                    // Energy-current pale-gold spark tip at arc head
                    if !d.reduce_effects {
                        fill_circle(
                            d.ctx,
                            p1.X,
                            p1.Y,
                            thickness * 0.65,
                            crate::theme::bolt(d.alpha),
                        );
                    }
                }
            }
        }
    }
}
