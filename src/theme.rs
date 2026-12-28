use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(3);

pub fn set_theme(id: u8) {
    ACTIVE_THEME.store(id.min(4), Ordering::Relaxed);
}
pub fn active_theme() -> u8 {
    ACTIVE_THEME.load(Ordering::Relaxed)
}

pub const fn hex(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a,
    }
}
fn palette() -> [u32; 8] {
    match active_theme() {
        1 => [
            0x071426, 0x030A14, 0x0D2038, 0x4DA3FF, 0xD8E8F8, 0xE13D4B, 0xF4F7FC, 0xB8CBE0,
        ],
        2 => [
            0x111712, 0x050806, 0x17221A, 0x78D69A, 0xC4E8D0, 0x4B9A68, 0xF0F5F0, 0xB8C8BC,
        ],
        3 => [
            0x1B070B, 0x080306, 0x24090F, 0xFF334F, 0xFF9AA8, 0xB20F2F, 0xFFF0F1, 0xE5C8CE,
        ],
        4 => [
            0x100D18, 0x05040A, 0x191426, 0xA879FF, 0xD9C5FF, 0x6338A8, 0xF4EEFF, 0xC8BCE0,
        ],
        _ => [
            0x1E1309, 0x090604, 0x17100A, 0xFFD21F, 0xFFF8DC, 0xFF8A00, 0xF3E6C8, 0xD9C69D,
        ],
    }
}
pub fn bg_top(a: f32) -> D2D1_COLOR_F {
    hex(palette()[0], a)
}
pub fn bg_bot(a: f32) -> D2D1_COLOR_F {
    hex(palette()[1], a)
}
pub fn panel(a: f32) -> D2D1_COLOR_F {
    hex(palette()[2], a)
}
pub fn yellow(a: f32) -> D2D1_COLOR_F {
    hex(palette()[3], a)
}
pub fn bolt(a: f32) -> D2D1_COLOR_F {
    hex(palette()[4], a)
}
pub fn orange(a: f32) -> D2D1_COLOR_F {
    hex(palette()[5], a)
}
pub fn deep_orange(a: f32) -> D2D1_COLOR_F {
    hex(palette()[5], a)
}
pub fn text(a: f32) -> D2D1_COLOR_F {
    hex(palette()[6], a)
}
pub fn muted(a: f32) -> D2D1_COLOR_F {
    hex(palette()[7], a)
}
