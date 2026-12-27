use crate::animation::{interpolate_notch, NotchMetrics, Spring};
use crate::renderer::{configure_window_glass, GlassRenderer};
use std::cell::RefCell;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM,
    LRESULT, WPARAM,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, KillTimer,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, SM_CXSCREEN,
    SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_DESTROY, WM_DPICHANGED, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const TIMER_HOVER_OPEN: usize = 1;
const TIMER_HOVER_CLOSE: usize = 2;
const TIMER_ANIM: usize = 3;
const TIMER_CLOCK: usize = 4;

const HOVER_OPEN_DELAY_MS: u32 = 150;
const HOVER_CLOSE_DELAY_MS: u32 = 400;

struct AppState {
    hwnd: HWND,
    renderer: Option<GlassRenderer>,
    spring: Spring,
    animating: bool,
    last_tick: Instant,
    hovered: bool,
    tracking_leave: bool,
    dpi: f32,
    reduced_motion: bool,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn try_with_state<F>(f: F)
where
    F: FnOnce(&mut AppState),
{
    STATE.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(s) = guard.as_mut() {
                f(s);
            }
        }
    });
}

pub fn run() -> windows::core::Result<()> {
    // SAFETY: Standard Win32 process-level DPI awareness and single-threaded COM initialization.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        SetLastError(ERROR_SUCCESS);
        let _mutex = CreateMutexW(None, true, w!("Local\\GodspeedNotch.Stage0.v1"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }

        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hInstance: instance,
            lpszClassName: w!("GodspeedNotchStage0"),
            lpfnWndProc: Some(wndproc),
            ..Default::default()
        };
        RegisterClassW(&class);

        let initial_m = interpolate_notch(0.0);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            w!("GodspeedNotchStage0"),
            w!("Godspeed Notch"),
            WS_POPUP,
            0,
            0,
            initial_m.total_w.round() as i32,
            initial_m.height.round() as i32,
            None,
            None,
            Some(instance),
            None,
        )?;

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        let reduced_motion = !windows_animations_enabled();
        // Acrylic tested: ACCENT_ENABLE_ACRYLICBLURBEHIND blurs the outer rectangular HWND
        // behind concave shoulders and turns dim/flat when inactive; use clean DWM + D2D navy glass.
        configure_window_glass(hwnd, false);

        let scale = dpi / 96.0;
        let w_px = (initial_m.total_w * scale).round() as u32;
        let h_px = (initial_m.height * scale).round() as u32;
        let renderer = GlassRenderer::new(hwnd, w_px, h_px, dpi).ok();

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd,
                renderer,
                spring: Spring::new(0.0),
                animating: false,
                last_tick: Instant::now(),
                hovered: false,
                tracking_leave: false,
                dpi,
                reduced_motion,
            });
        });

        try_with_state(|s| {
            sync_window_geometry(s, initial_m);
            render_frame(s, initial_m);
        });

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        arm_clock_timer(hwnd);

        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Never steal focus on hover or click in Stage 0 prototype
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            try_with_state(|s| {
                if !s.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    // SAFETY: `TrackMouseEvent` receives a valid `TRACKMOUSEEVENT` for `hwnd`.
                    if TrackMouseEvent(&mut tme).is_ok() {
                        s.tracking_leave = true;
                    }
                }
                if !s.hovered {
                    s.hovered = true;
                    // SAFETY: Cancels any pending close timer and arms the 150ms open timer.
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_OPEN, HOVER_OPEN_DELAY_MS, None);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            try_with_state(|s| {
                s.hovered = false;
                s.tracking_leave = false;
                // SAFETY: Cancels pending open timer and arms 400ms collapse timer.
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, HOVER_CLOSE_DELAY_MS, None);
            });
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_HOVER_OPEN => {
                    // SAFETY: One-shot hover open timer cleanup.
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                    try_with_state(|s| begin_morph(s, 1.0));
                }
                TIMER_HOVER_CLOSE => {
                    // SAFETY: One-shot hover close timer cleanup.
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    try_with_state(|s| begin_morph(s, 0.0));
                }
                TIMER_ANIM => {
                    try_with_state(step_morph);
                }
                TIMER_CLOCK => {
                    arm_clock_timer(hwnd);
                    try_with_state(|s| {
                        let m = interpolate_notch(s.spring.pos);
                        render_frame(s, m);
                    });
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            try_with_state(|s| {
                // SAFETY: Queries current DPI for our valid `hwnd`.
                s.dpi = GetDpiForWindow(hwnd).max(96) as f32;
                let m = interpolate_notch(s.spring.pos);
                sync_window_geometry(s, m);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Posts quit message to terminate the thread message loop cleanly.
            PostQuitMessage(0);
            LRESULT(0)
        }
        // SAFETY: Forwards unhandled messages to default Win32 window procedure.
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn begin_morph(s: &mut AppState, target: f32) {
    s.spring.set_target(target, s.reduced_motion);
    if s.reduced_motion {
        s.animating = false;
        let m = interpolate_notch(s.spring.pos);
        sync_window_geometry(s, m);
        render_frame(s, m);
        return;
    }
    if !s.animating {
        s.animating = true;
        s.last_tick = Instant::now();
        // SAFETY: Arms 60Hz animation timer only while spring is active.
        unsafe {
            let _ = SetTimer(Some(s.hwnd), TIMER_ANIM, 16, None);
        }
    }
}

fn step_morph(s: &mut AppState) {
    let now = Instant::now();
    let dt = now.duration_since(s.last_tick).as_secs_f32();
    s.last_tick = now;

    let still_moving = s.spring.step(dt, s.reduced_motion);
    let m = interpolate_notch(s.spring.pos);
    sync_window_geometry(s, m);
    render_frame(s, m);

    if !still_moving {
        s.animating = false;
        // SAFETY: Stops animation timer as soon as spring settles.
        unsafe {
            let _ = KillTimer(Some(s.hwnd), TIMER_ANIM);
        }
    }
}

fn sync_window_geometry(s: &mut AppState, m: NotchMetrics) {
    let scale = s.dpi / 96.0;
    let w_px = (m.total_w * scale).round() as i32;
    let h_px = (m.height * scale).round() as i32;

    // SAFETY: Queries primary screen width and repositions `hwnd` flush at top-centre without activation.
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let x = (sw - w_px) / 2;
        let _ = SetWindowPos(
            s.hwnd,
            Some(HWND_TOPMOST),
            x,
            0,
            w_px,
            h_px,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }

    if let Some(r) = s.renderer.as_mut() {
        let _ = r.resize(w_px as u32, h_px as u32, s.dpi);
    }
}

fn render_frame(s: &mut AppState, m: NotchMetrics) {
    let time_str = local_time_hhmm();
    if let Some(r) = s.renderer.as_ref() {
        if r.render(m, &time_str).is_err() {
            let scale = s.dpi / 96.0;
            let w_px = (m.total_w * scale).round().max(1.0) as u32;
            let h_px = (m.height * scale).round().max(1.0) as u32;
            s.renderer = GlassRenderer::new(s.hwnd, w_px, h_px, s.dpi).ok();
        }
    }
}

fn arm_clock_timer(hwnd: HWND) {
    // SAFETY: `GetLocalTime` writes to a stack `SYSTEMTIME` and `SetTimer` arms the next minute boundary.
    unsafe {
        let local = GetLocalTime();
        let ms = (60u32.saturating_sub(u32::from(local.wSecond))) * 1000 + 50;
        let _ = SetTimer(Some(hwnd), TIMER_CLOCK, ms, None);
    }
}

fn local_time_hhmm() -> String {
    // SAFETY: `GetLocalTime` is a standard Win32 call returning local wall-clock time.
    let local = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", local.wHour, local.wMinute)
}

fn windows_animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: `SystemParametersInfoW` writes a 4-byte `BOOL` into `enabled`.
    unsafe {
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            return enabled != 0;
        }
    }
    true
}
