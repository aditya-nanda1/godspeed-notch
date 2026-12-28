#![allow(dead_code)]
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const fn hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a,
    }
}

pub const BG: u32 = 0x0A0807;
pub const CARD: u32 = 0x15120F;
pub const RAISED: u32 = 0x1E1A15;
pub const HAIRLINE: u32 = 0xFFFFFF; // Use with 0.08 alpha
pub const TEXT: u32 = 0xF5F0E8;
pub const MUTED: u32 = 0x9A9188;
pub const ACCENT_START: u32 = 0xFFD630;
pub const ACCENT_END: u32 = 0xFF5800;
pub const ALERT: u32 = 0xFF4D4D;

pub const fn bg(a: f32) -> D2D1_COLOR_F {
    hex(BG, a)
}
pub const fn card(a: f32) -> D2D1_COLOR_F {
    hex(CARD, a)
}
pub const fn raised(a: f32) -> D2D1_COLOR_F {
    hex(RAISED, a)
}
pub const fn hairline(a: f32) -> D2D1_COLOR_F {
    hex(HAIRLINE, a * 0.08)
}
pub const fn text(a: f32) -> D2D1_COLOR_F {
    hex(TEXT, a)
}
pub const fn muted(a: f32) -> D2D1_COLOR_F {
    hex(MUTED, a)
}
pub const fn accent_start(a: f32) -> D2D1_COLOR_F {
    hex(ACCENT_START, a)
}
pub const fn accent_end(a: f32) -> D2D1_COLOR_F {
    hex(ACCENT_END, a)
}
pub const fn alert(a: f32) -> D2D1_COLOR_F {
    hex(ALERT, a)
}

// Compatibility Aliases
pub const fn bg_top(a: f32) -> D2D1_COLOR_F {
    bg(a)
}
pub const fn bg_bot(a: f32) -> D2D1_COLOR_F {
    bg(a)
}
pub const fn panel(a: f32) -> D2D1_COLOR_F {
    bg(a)
}
pub const fn yellow(a: f32) -> D2D1_COLOR_F {
    accent_start(a)
}
pub const fn orange(a: f32) -> D2D1_COLOR_F {
    accent_end(a)
}
pub const fn deep_orange(a: f32) -> D2D1_COLOR_F {
    accent_end(a)
}
pub const fn bolt(a: f32) -> D2D1_COLOR_F {
    accent_start(a)
}
