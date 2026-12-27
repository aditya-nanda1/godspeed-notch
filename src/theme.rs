use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

pub const fn hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a,
    }
}

/// Godspeed Gold palette (defined once)
pub const BG_TOP: u32 = 0x1E1309;
pub const BG_BOT: u32 = 0x090604;
pub const PANEL: u32 = 0x17100A;
pub const YELLOW: u32 = 0xFFD21F;
pub const ORANGE: u32 = 0xFF8A00;
pub const DEEP_ORANGE: u32 = 0xFF4D00;
pub const BOLT: u32 = 0xFFF8DC;
pub const TEXT: u32 = 0xF3E6C8;

pub const fn bg_top(a: f32) -> D2D1_COLOR_F {
    hex(BG_TOP, a)
}

pub const fn bg_bot(a: f32) -> D2D1_COLOR_F {
    hex(BG_BOT, a)
}

pub const fn panel(a: f32) -> D2D1_COLOR_F {
    hex(PANEL, a)
}

pub const fn yellow(a: f32) -> D2D1_COLOR_F {
    hex(YELLOW, a)
}

pub const fn orange(a: f32) -> D2D1_COLOR_F {
    hex(ORANGE, a)
}

pub const fn deep_orange(a: f32) -> D2D1_COLOR_F {
    hex(DEEP_ORANGE, a)
}

pub const fn bolt(a: f32) -> D2D1_COLOR_F {
    hex(BOLT, a)
}

pub const fn text(a: f32) -> D2D1_COLOR_F {
    hex(TEXT, a)
}
