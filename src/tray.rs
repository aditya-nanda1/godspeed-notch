use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadImageW,
    SetForegroundWindow, TrackPopupMenu, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, TPM_RIGHTBUTTON, WM_APP,
};

pub const WM_APP_TRAY: u32 = WM_APP + 10;
const TRAY_ICON_ID: u32 = 1;

pub const IDM_OPEN: usize = 1001;
pub const IDM_PIN: usize = 1002;
pub const IDM_REDUCE_EFFECTS: usize = 1003;
pub const IDM_STARTUP: usize = 1004;
pub const IDM_SETTINGS: usize = 1005;
pub const IDM_QUIT: usize = 1006;

pub fn create_tray_icon() -> Option<HICON> {
    // SAFETY: Loads the embedded 16x16 icon resource (ID 1) from the current module.
    unsafe {
        if let Ok(hmod) = GetModuleHandleW(None) {
            #[allow(clippy::manual_dangling_ptr)]
            if let Ok(h) = LoadImageW(
                Some(HINSTANCE(hmod.0)),
                PCWSTR(1usize as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_DEFAULTCOLOR,
            ) {
                return Some(HICON(h.0));
            }
        }
    }
    const W: i32 = 16;
    const H: i32 = 16;
    let mut xor_mask = [0u8; (W * H * 4) as usize];
    let mut and_mask = [0u8; (W * H / 8) as usize];
    for y in 0..H {
        for x in 0..W {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * W + x) * 4) as usize;
            if dist <= 6.8 {
                if dist >= 3.8 {
                    // Cyan ring (BGRA)
                    xor_mask[idx] = 250;
                    xor_mask[idx + 1] = 219;
                    xor_mask[idx + 2] = 46;
                    xor_mask[idx + 3] = 255;
                } else {
                    // Deep navy center
                    xor_mask[idx] = 30;
                    xor_mask[idx + 1] = 15;
                    xor_mask[idx + 2] = 10;
                    xor_mask[idx + 3] = 255;
                }
            } else {
                let byte_idx = ((y * W + x) / 8) as usize;
                let bit = 7 - ((y * W + x) % 8);
                and_mask[byte_idx] |= 1 << bit;
            }
        }
    }
    // SAFETY: `CreateIcon` receives valid 16x16 1bpp AND and 32bpp XOR masks of exact required size.
    unsafe { CreateIcon(None, W, H, 1, 32, and_mask.as_ptr(), xor_mask.as_ptr()).ok() }
}

pub fn add_tray_icon(hwnd: HWND, icon: Option<HICON>) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_TIP | NIF_ICON,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: icon.unwrap_or_default(),
        ..Default::default()
    };
    for (i, ch) in "GODSPEED".encode_utf16().take(127).enumerate() {
        nid.szTip[i] = ch;
    }
    // SAFETY: `Shell_NotifyIconW` adds the tray icon for valid `hwnd`.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn update_tray_tooltip(hwnd: HWND, tip: &str) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_TIP,
        ..Default::default()
    };
    for (i, ch) in tip.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = ch;
    }
    // SAFETY: Updates tooltip text on the existing tray icon for valid `hwnd`.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    // SAFETY: `Shell_NotifyIconW` removes the tray icon registered on `hwnd`.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

pub fn show_tray_menu(hwnd: HWND, pinned: bool, reduce_effects: bool, start_with_windows: bool) {
    // SAFETY: Creates a popup menu, appends items, tracks it at cursor position, and destroys it.
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN, w!("Open"));
        let pin_flags = if pinned {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, pin_flags, IDM_PIN, w!("Pin"));
        let eff_flags = if reduce_effects {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, eff_flags, IDM_REDUCE_EFFECTS, w!("Reduce Effects"));
        let start_flags = if start_with_windows {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, start_flags, IDM_STARTUP, w!("Start with Windows"));
        let _ = AppendMenuW(menu, MF_STRING, IDM_SETTINGS, &HSTRING::from("Settings"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, IDM_QUIT, w!("Quit"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None);
        let _ = DestroyMenu(menu);
    }
}
