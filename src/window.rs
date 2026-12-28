use crate::animation::{interpolate_notch, ClickRipple, NotchMetrics, Spring};
use crate::input::{ImeTextField, TextTarget, WheelSlideNavigator};
use crate::media_audio::{MediaAudioController, MediaAudioState, MediaCmd, WM_APP_MEDIA_AUDIO};
use crate::persistence::{
    load_app_data, local_date_key, now_epoch_ms, save_app_data, set_startup_enabled, AppData,
    CustomReminderRule, ReminderCard, ReminderKind, TodoItem,
};
use crate::renderer::{enable_dwm_transparency, ActiveAlert, GlassRenderer, RenderFrameInput};
use crate::slides::{Action, SlideHitMap};
use crate::system::{
    cpu_delta, sample_battery, sample_cpu_times, sample_disk_free, sample_memory,
    sample_uptime_secs, CpuTimes, SystemSnapshot,
};
use crate::tray::{
    add_tray_icon, create_tray_icon, remove_tray_icon, show_tray_menu, update_tray_tooltip,
    IDM_OPEN, IDM_PIN, IDM_QUIT, IDM_REDUCE_EFFECTS, IDM_SETTINGS, IDM_STARTUP, WM_APP_TRAY,
};
use crate::updater::{
    check_for_updates_async, download_and_apply_async, UpdateStatus, WM_APP_UPDATE_STATUS,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM,
    LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONULL,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, UnregisterHotKey,
    HOT_KEY_MODIFIERS, MOD_SHIFT, MOD_WIN, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_LEFT,
    VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetClassNameW,
    GetForegroundWindow, GetMessageW, GetShellWindow, GetSystemMetrics, GetWindowLongW,
    GetWindowRect, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, EN_CHANGE, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GWL_STYLE,
    HICON, HTCLIENT, HWND_TOPMOST, IDC_ARROW, MA_ACTIVATE, MA_NOACTIVATE, SM_CXSCREEN,
    SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WA_INACTIVE, WINEVENT_OUTOFCONTEXT, WM_ACTIVATE, WM_APP,
    WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCHITTEST, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_THICKFRAME,
};

const TIMER_HOVER_OPEN: usize = 1;
const TIMER_HOVER_CLOSE: usize = 2;
const TIMER_ANIM: usize = 3;
const TIMER_CLOCK: usize = 4;
const TIMER_TICK_1S: usize = 5;
const TIMER_FULLSCREEN: usize = 7;
const TIMER_ALERT_HIDE: usize = 8;
const TIMER_MEDIA_BARS: usize = 9;
const WM_APP_FULLSCREEN_RECHECK: u32 = WM_APP + 30;
const WM_APP_ACTIVATE_INSTANCE: u32 = WM_APP + 31;
const HOTKEY_TOGGLE_ID: i32 = 1;

const SURFACE_W: f32 = 720.0;
const SURFACE_H: f32 = 244.0;

// Native window regions make the transparent area genuinely click-through to
// other processes. SetWindowRgn takes ownership of a region after success.
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreatePolygonRgn(points: *const POINT, point_count: i32, fill_mode: i32) -> isize;
    fn DeleteObject(object: isize) -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowRgn(hwnd: HWND, region: isize, redraw: BOOL) -> i32;
}

const GDI_WINDING: i32 = 2;

#[inline]
fn notch_x_offset(m: NotchMetrics) -> f32 {
    ((SURFACE_W - m.total_w) * 0.5).max(0.0)
}

const HOVER_OPEN_DELAY_MS: u32 = 150;
const HOVER_CLOSE_DELAY_MS: u32 = 400;

#[derive(Clone)]
struct MonitorTarget {
    name: String,
    rect: RECT,
}

struct AppState {
    hwnd: HWND,
    renderer: Option<GlassRenderer>,
    media_ctrl: Option<MediaAudioController>,
    media: MediaAudioState,
    data: AppData,
    hit_map: SlideHitMap,
    spring: Spring,
    slide_spring: Spring,
    animating: bool,
    last_anim_tick: Instant,
    expanded: bool,
    pinned: bool,
    show_settings: bool,
    hovered: bool,
    hover_pt: Option<(f32, f32)>,
    bars_active: bool,
    anim_time: f32,
    startup_age: Option<f32>,
    open_bolt_age: Option<f32>,
    close_collapse_age: Option<f32>,
    arc_burst_age: Option<f32>,
    border_pulse_age: Option<f32>,
    last_pulse_at: Option<Instant>,
    droplet_age: Option<f32>,
    ripples: Vec<ClickRipple>,
    dragging_volume: Option<(f32, f32)>,
    tracking_leave: bool,
    dpi: f32,
    notch_region_key: Option<(i32, i32, i32, i32, i32)>,
    os_reduce_motion: bool,
    fullscreen_hidden: bool,
    monitors: Vec<MonitorTarget>,
    wheel: WheelSlideNavigator,
    ime: ImeTextField,
    todo_scroll: f32,
    custom_interval_mins: u32,
    cpu_samples: [Option<f32>; 60],
    ram_samples: [Option<f32>; 60],
    sample_head: usize,
    last_cpu_times: Option<CpuTimes>,
    sys: SystemSnapshot,
    next_water_alert_ms: u64,
    next_break_alert_ms: u64,
    last_charging: Option<bool>,
    low_battery_alerted: bool,
    active_alert: Option<ActiveAlert>,
    pending_alerts: VecDeque<ActiveAlert>,
    update_status: Arc<Mutex<UpdateStatus>>,
    tray_icon: Option<HICON>,
    taskbar_created_msg: u32,
}

impl AppState {
    fn reduce_effects(&self) -> bool {
        self.data.settings.reduce_effects || self.os_reduce_motion
    }

    fn selected_monitor_rect(&self) -> RECT {
        if let Some(name) = &self.data.settings.monitor_name {
            if let Some(m) = self.monitors.iter().find(|m| &m.name == name) {
                return m.rect;
            }
        }
        self.monitors.first().map(|m| m.rect).unwrap_or(RECT {
            left: 0,
            top: 0,
            right: unsafe { GetSystemMetrics(SM_CXSCREEN) },
            bottom: 1080,
        })
    }

    fn monitor_label(&self) -> String {
        if let Some(name) = &self.data.settings.monitor_name {
            if let Some(idx) = self.monitors.iter().position(|m| &m.name == name) {
                return format!("Display {}", idx + 1);
            }
        }
        "Primary".to_string()
    }
}

static EVENT_HOOK_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn win_event_cb(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if id_object != 0 {
        return;
    }
    let raw = EVENT_HOOK_HWND.load(std::sync::atomic::Ordering::Relaxed);
    if raw != 0 {
        let _ = PostMessageW(
            Some(HWND(raw as *mut _)),
            WM_APP_FULLSCREEN_RECHECK,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn install_win_event_hooks(hwnd: HWND) -> Vec<HWINEVENTHOOK> {
    EVENT_HOOK_HWND.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    let mut hooks = Vec::new();
    // SAFETY: Installs out-of-context WinEvent hooks on our UI thread for foreground, location, and minimize changes.
    unsafe {
        for (min_ev, max_ev) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
        ] {
            let h = SetWinEventHook(
                min_ev,
                max_ev,
                None,
                Some(win_event_cb),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if !h.is_invalid() {
                hooks.push(h);
            }
        }
    }
    hooks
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
    // SAFETY: Standard Win32 DPI awareness and STA COM initialization on the main UI thread.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        SetLastError(ERROR_SUCCESS);
        let _mutex = CreateMutexW(None, true, w!("Local\\GodspeedNotch.App.v3"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let mut existing = FindWindowW(w!("GodspeedNotchWindow"), None).ok();
            if existing.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(150));
                existing = FindWindowW(w!("GodspeedNotchWindow"), None).ok();
            }
            if let Some(hwnd_existing) = existing {
                let _ = PostMessageW(
                    Some(hwnd_existing),
                    WM_APP_ACTIVATE_INSTANCE,
                    WPARAM(0),
                    LPARAM(0),
                );
                return Ok(());
            }
        }

        let data = load_app_data();
        let monitors = enumerate_monitors();
        let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hInstance: instance,
            lpszClassName: w!("GodspeedNotchWindow"),
            lpfnWndProc: Some(wndproc),
            ..Default::default()
        };
        RegisterClassW(&class);

        let initial_m = interpolate_notch(0.0);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            w!("GodspeedNotchWindow"),
            w!("Godspeed Notch"),
            WS_POPUP,
            0,
            0,
            SURFACE_W.round() as i32,
            SURFACE_H.round() as i32,
            None,
            None,
            Some(instance),
            None,
        )?;

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        enable_dwm_transparency(hwnd);

        let scale = dpi / 96.0;
        let w_px = (SURFACE_W * scale).round() as u32;
        let h_px = (SURFACE_H * scale).round() as u32;
        let renderer = GlassRenderer::new(hwnd, w_px, h_px, dpi).ok();
        let media_ctrl = MediaAudioController::start(hwnd);
        let tray_icon = create_tray_icon();
        add_tray_icon(hwnd, tray_icon);

        let now_ms = now_epoch_ms();
        let next_water_alert_ms = now_ms + u64::from(data.settings.water_interval_mins) * 60_000;
        let next_break_alert_ms = now_ms + u64::from(data.settings.break_interval_mins) * 60_000;
        let active_slide = data.active_slide as f32;
        let init_bat = sample_battery().ok();

        let startup_age = if data.settings.reduce_effects || !windows_animations_enabled() {
            None
        } else {
            Some(0.0)
        };

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd,
                renderer,
                media_ctrl: Some(media_ctrl),
                media: MediaAudioState::default(),
                data,
                hit_map: SlideHitMap::default(),
                spring: Spring::new(0.0),
                slide_spring: Spring::new(active_slide),
                animating: false,
                last_anim_tick: Instant::now(),
                expanded: false,
                pinned: false,
                show_settings: false,
                hovered: false,
                hover_pt: None,
                bars_active: false,
                anim_time: 0.0,
                startup_age,
                open_bolt_age: None,
                close_collapse_age: None,
                arc_burst_age: None,
                border_pulse_age: None,
                last_pulse_at: None,
                droplet_age: None,
                ripples: Vec::new(),
                dragging_volume: None,
                tracking_leave: false,
                dpi,
                notch_region_key: None,
                os_reduce_motion: !windows_animations_enabled(),
                fullscreen_hidden: false,
                monitors,
                wheel: WheelSlideNavigator::new(),
                ime: ImeTextField::new(),
                todo_scroll: 0.0,
                custom_interval_mins: 30,
                cpu_samples: [None; 60],
                ram_samples: [None; 60],
                sample_head: 0,
                last_cpu_times: None,
                sys: SystemSnapshot::default(),
                next_water_alert_ms,
                next_break_alert_ms,
                last_charging: init_bat.map(|b| b.charging),
                low_battery_alerted: init_bat.and_then(|b| b.percent).is_some_and(|p| p <= 20),
                active_alert: None,
                pending_alerts: VecDeque::new(),
                update_status: Arc::new(Mutex::new(UpdateStatus::default())),
                tray_icon,
                taskbar_created_msg,
            });
        });

        try_with_state(|s| {
            sync_window_geometry(s, initial_m);
            render_frame(s, initial_m);
            if s.startup_age.is_some() {
                start_anim_timer(s);
            }
        });

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        arm_clock_timer(hwnd);
        let _ = SetTimer(Some(hwnd), TIMER_FULLSCREEN, 2000, None);
        let event_hooks = install_win_event_hooks(hwnd);
        let _ = RegisterHotKey(
            Some(hwnd),
            HOTKEY_TOGGLE_ID,
            HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0),
            b'G' as u32,
        );

        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_TOGGLE_ID);
        for hook in event_hooks {
            let _ = UnhookWinEvent(hook);
        }
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut taskbar_restore = None;
    try_with_state(|s| {
        if s.taskbar_created_msg != 0 && msg == s.taskbar_created_msg {
            taskbar_restore = Some(s.tray_icon);
        }
    });
    if let Some(icon) = taskbar_restore {
        add_tray_icon(hwnd, icon);
        return LRESULT(0);
    }

    match msg {
        WM_APP_MEDIA_AUDIO => {
            try_with_state(|s| {
                if let Some(ctrl) = &s.media_ctrl {
                    s.media = ctrl.snapshot();
                }
                if let Some(r) = s.renderer.as_mut() {
                    r.update_thumbnail(s.media.thumbnail_hash, s.media.thumbnail_bytes.as_deref());
                }
                update_bars_timer(s);
                update_1s_timer(s);
                refresh_tray_tooltip(s);
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_HOTKEY if wparam.0 == HOTKEY_TOGGLE_ID as usize => {
            try_with_state(|s| {
                if s.fullscreen_hidden {
                    return;
                }
                if s.expanded {
                    s.pinned = false;
                    begin_morph(s, 0.0);
                } else {
                    s.pinned = true;
                    open_with_default_slide(s);
                }
            });
            LRESULT(0)
        }
        WM_APP_UPDATE_STATUS => {
            try_with_state(|s| {
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_APP_FULLSCREEN_RECHECK => {
            try_with_state(check_fullscreen);
            LRESULT(0)
        }
        WM_APP_ACTIVATE_INSTANCE => {
            try_with_state(|s| {
                if !s.fullscreen_hidden {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    s.pinned = true;
                    open_with_default_slide(s);
                }
            });
            LRESULT(0)
        }
        // The native window region already excludes every transparent pixel.
        // Any point delivered here is therefore part of the visible notch.
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => {
            let mut allow_focus = false;
            try_with_state(|s| {
                if s.expanded {
                    if let Some((hx, hy)) = s.hover_pt {
                        let act = s.hit_map.hit_test(hx, hy);
                        allow_focus = matches!(
                            act,
                            Action::FocusTodoInput | Action::FocusCustomReminderInput
                        );
                    }
                }
            });
            if allow_focus {
                LRESULT(MA_ACTIVATE as isize)
            } else {
                LRESULT(MA_NOACTIVATE as isize)
            }
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 & 0xffff) as u32;
            if ev == WM_LBUTTONUP {
                try_with_state(|s| {
                    s.pinned = true;
                    open_with_default_slide(s);
                });
            } else if ev == WM_RBUTTONUP {
                let mut params = (false, false, false);
                try_with_state(|s| {
                    params = (
                        s.pinned,
                        s.data.settings.reduce_effects,
                        s.data.settings.start_with_windows,
                    );
                });
                show_tray_menu(hwnd, params.0, params.1, params.2);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xffff;
            let notif = (wparam.0 >> 16) & 0xffff;
            if id == 9001 && notif == EN_CHANGE as usize {
                try_with_state(|s| {
                    s.ime.sync_from_control();
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                });
                return LRESULT(0);
            }
            match id {
                IDM_OPEN => try_with_state(|s| {
                    s.pinned = true;
                    open_with_default_slide(s);
                }),
                IDM_PIN => try_with_state(|s| {
                    s.pinned = !s.pinned;
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }),
                IDM_REDUCE_EFFECTS => try_with_state(|s| {
                    s.data.settings.reduce_effects = !s.data.settings.reduce_effects;
                    save_app_data(&s.data);
                    update_bars_timer(s);
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }),
                IDM_STARTUP => try_with_state(|s| {
                    let target = !s.data.settings.start_with_windows;
                    if set_startup_enabled(target) {
                        s.data.settings.start_with_windows = target;
                        s.data.settings.startup_initialized = true;
                        save_app_data(&s.data);
                    }
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }),
                IDM_SETTINGS => try_with_state(|s| {
                    s.pinned = true;
                    s.show_settings = true;
                    begin_morph(s, 1.0);
                }),
                IDM_QUIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x_px = (lparam.0 & 0xffff) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            try_with_state(|s| {
                let scale = s.dpi / 96.0;
                let x = x_px / scale;
                let y = y_px / scale;
                s.hover_pt = Some((x, y));
                if !s.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        s.tracking_leave = true;
                    }
                }
                let was_hovered = s.hovered;
                if let Some((l, r)) = s.dragging_volume {
                    let vol = ((x - l) / (r - l).max(1.0)).clamp(0.0, 1.0);
                    s.media.volume_scalar = vol;
                    if let Some(ctrl) = &s.media_ctrl {
                        ctrl.send(MediaCmd::SetVolume(vol));
                    }
                } else if !s.hovered {
                    s.hovered = true;
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    let _ = KillTimer(Some(hwnd), TIMER_ALERT_HIDE);
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_OPEN, HOVER_OPEN_DELAY_MS, None);
                }
                if s.expanded || s.dragging_volume.is_some() || !was_hovered {
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            try_with_state(|s| {
                s.hovered = false;
                s.hover_pt = None;
                s.tracking_leave = false;
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                if !s.pinned && s.ime.active.is_none() && s.dragging_volume.is_none() {
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, HOVER_CLOSE_DELAY_MS, None);
                }
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x_px = (lparam.0 & 0xffff) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            try_with_state(|s| {
                let scale = s.dpi / 96.0;
                let lx = x_px / scale;
                let ly = y_px / scale;
                if s.expanded {
                    if let Action::VolumeSlider(l, r) = s.hit_map.hit_test(lx, ly) {
                        let _ = SetCapture(hwnd);
                        s.dragging_volume = Some((l, r));
                        let vol = ((lx - l) / (r - l).max(1.0)).clamp(0.0, 1.0);
                        s.media.volume_scalar = vol;
                        if let Some(ctrl) = &s.media_ctrl {
                            ctrl.send(MediaCmd::SetVolume(vol));
                        }
                    } else if !s.reduce_effects() {
                        let x_off = notch_x_offset(interpolate_notch(s.spring.pos));
                        s.ripples.push(ClickRipple {
                            x: lx - x_off,
                            y: ly,
                            age: 0.0,
                        });
                        start_anim_timer(s);
                    }
                }
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xffff) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            try_with_state(|s| {
                if s.dragging_volume.take().is_some() {
                    let _ = ReleaseCapture();
                    return;
                }
                if !s.expanded {
                    return;
                }
                let scale = s.dpi / 96.0;
                let lx = x_px / scale;
                let ly = y_px / scale;
                let action = s.hit_map.hit_test(lx, ly);
                if let Action::MediaSeek(l, r, dur) = action {
                    let frac = ((lx - l) / (r - l).max(1.0)).clamp(0.0, 1.0);
                    let target_secs = (dur as f32 * frac).round() as u64;
                    s.media.position_secs = target_secs;
                    if let Some(c) = &s.media_ctrl {
                        c.send(MediaCmd::SeekSecs(target_secs));
                    }
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                } else {
                    handle_action(s, action);
                }
            });
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            try_with_state(|s| {
                if !s.expanded {
                    let cmd = if s.media.media_active {
                        MediaCmd::PlayPause
                    } else {
                        MediaCmd::ToggleMute
                    };
                    if let Some(c) = &s.media_ctrl {
                        c.send(cmd);
                    }
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let mut menu_info = None;
            try_with_state(|s| {
                if !s.expanded {
                    menu_info = Some((
                        s.pinned,
                        s.data.settings.reduce_effects,
                        s.data.settings.start_with_windows,
                    ));
                }
            });
            if let Some((pinned, reduce_fx, start_win)) = menu_info {
                crate::tray::show_tray_menu(hwnd, pinned, reduce_fx, start_win);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let raw_delta = ((wparam.0 >> 16) & 0xffff) as i16 as i32;
            let delta = if msg == WM_MOUSEHWHEEL {
                -raw_delta
            } else {
                raw_delta
            };
            try_with_state(|s| {
                // Scrolling over the collapsed pill adjusts system volume in 5% steps
                if !s.expanded && msg == WM_MOUSEWHEEL && s.media.audio_available {
                    let step = if delta > 0 { 0.05 } else { -0.05 };
                    let vol = (s.media.volume_scalar + step).clamp(0.0, 1.0);
                    s.media.volume_scalar = vol;
                    if let Some(c) = &s.media_ctrl {
                        c.send(MediaCmd::SetVolume(vol));
                    }
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                    return;
                }
                if !s.expanded
                    || s.show_settings
                    || s.active_alert.is_some()
                    || s.dragging_volume.is_some()
                {
                    return;
                }
                let step = s.wheel.on_wheel(delta);
                if step != 0 {
                    let next = (s.data.active_slide as i32 + step).clamp(0, 5) as usize;
                    select_slide(s, next);
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            try_with_state(|s| {
                if vk == VK_ESCAPE.0 {
                    if s.ime.active.is_some() {
                        s.ime.blur(hwnd);
                    } else if s.active_alert.is_some() {
                        s.active_alert = None;
                        begin_morph(s, 0.0);
                    } else if s.expanded {
                        s.pinned = false;
                        begin_morph(s, 0.0);
                    }
                } else if vk == VK_RETURN.0 && s.ime.active.is_some() {
                    commit_active_text(s);
                } else if s.expanded
                    && !s.show_settings
                    && s.active_alert.is_none()
                    && s.ime.active.is_none()
                {
                    if vk == VK_LEFT.0 && s.data.active_slide > 0 {
                        select_slide(s, s.data.active_slide - 1);
                    } else if vk == VK_RIGHT.0 && s.data.active_slide < 5 {
                        select_slide(s, s.data.active_slide + 1);
                    }
                }
            });
            LRESULT(0)
        }
        WM_ACTIVATE if (wparam.0 & 0xffff) == WA_INACTIVE as usize => {
            try_with_state(|s| {
                if s.ime.active.is_some() {
                    s.ime.blur(hwnd);
                }
                if s.expanded && !s.pinned && !s.hovered && s.dragging_volume.is_none() {
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, HOVER_CLOSE_DELAY_MS, None);
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_HOVER_OPEN => {
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                    try_with_state(open_with_default_slide);
                }
                TIMER_HOVER_CLOSE => {
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    try_with_state(|s| {
                        if !s.hovered
                            && !s.pinned
                            && s.ime.active.is_none()
                            && s.dragging_volume.is_none()
                        {
                            s.active_alert = None;
                            begin_morph(s, 0.0);
                        }
                    });
                }
                TIMER_ALERT_HIDE => {
                    let _ = KillTimer(Some(hwnd), TIMER_ALERT_HIDE);
                    try_with_state(|s| {
                        if !s.hovered && !s.pinned && s.active_alert.is_some() {
                            s.active_alert = None;
                            begin_morph(s, 0.0);
                        }
                    });
                }
                TIMER_ANIM => try_with_state(step_animations),
                TIMER_MEDIA_BARS => try_with_state(|s| {
                    s.anim_time += 0.066;
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }),
                TIMER_CLOCK => {
                    arm_clock_timer(hwnd);
                    try_with_state(|s| {
                        check_rollover_and_alerts(s);
                        let m = interpolate_notch(s.spring.pos);
                        render_frame(s, m);
                    });
                }
                TIMER_TICK_1S => try_with_state(on_tick_1s),
                TIMER_FULLSCREEN => try_with_state(check_fullscreen),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            try_with_state(|s| {
                s.monitors = enumerate_monitors();
                s.dpi = GetDpiForWindow(hwnd).max(96) as f32;
                let m = interpolate_notch(s.spring.pos);
                sync_window_geometry(s, m);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            try_with_state(|s| {
                s.os_reduce_motion = !windows_animations_enabled();
                update_bars_timer(s);
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            try_with_state(|s| {
                s.last_cpu_times = None;
                s.cpu_samples[s.sample_head] = None;
                s.ram_samples[s.sample_head] = None;
                s.sample_head = (s.sample_head + 1) % 60;
                check_rollover_and_alerts(s);
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            arm_clock_timer(hwnd);
            LRESULT(1)
        }
        WM_DESTROY => {
            try_with_state(|s| {
                s.ime.destroy();
                save_app_data(&s.data);
            });
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn open_with_default_slide(s: &mut AppState) {
    if !s.expanded && !s.show_settings && s.active_alert.is_none() {
        let target_slide = if s.media.playing { 0 } else { 1 };
        s.data.active_slide = target_slide;
        s.slide_spring.set_target(target_slide as f32, true);
    }
    begin_morph(s, 1.0);
}

fn handle_action(s: &mut AppState, action: Action) {
    let mut dirty = false;
    let now_ms = now_epoch_ms();
    match action {
        Action::None | Action::VolumeSlider(_, _) | Action::MediaSeek(_, _, _) => {}
        Action::TogglePin => s.pinned = !s.pinned,
        Action::ToggleSettings => {
            s.active_alert = None;
            s.show_settings = !s.show_settings;
            s.ime.blur(s.hwnd);
            update_1s_timer(s);
        }
        Action::SelectSlide(idx) => {
            s.active_alert = None;
            s.show_settings = false;
            select_slide(s, idx);
        }
        Action::MediaPrev => {
            if let Some(c) = &s.media_ctrl {
                c.send(MediaCmd::Previous);
            }
        }
        Action::MediaPlayPause => {
            if let Some(c) = &s.media_ctrl {
                c.send(MediaCmd::PlayPause);
            }
        }
        Action::MediaNext => {
            if let Some(c) = &s.media_ctrl {
                c.send(MediaCmd::Next);
            }
        }
        Action::ToggleMute => {
            if let Some(c) = &s.media_ctrl {
                c.send(MediaCmd::ToggleMute);
            }
        }
        Action::CycleAudioDevice => {
            if let Some(c) = &s.media_ctrl {
                c.send(MediaCmd::CycleOutputDevice);
            }
        }
        Action::WaterAdd(ml) => {
            let today = local_date_key();
            s.data
                .water
                .rollover_if_needed(&today, s.data.settings.water_goal_ml);
            let prev = s.data.water.consumed_ml;
            s.data.water.add(ml);
            s.droplet_age = Some(0.0);
            if prev < s.data.settings.water_goal_ml
                && s.data.water.consumed_ml >= s.data.settings.water_goal_ml
                && !s.reduce_effects()
            {
                s.arc_burst_age = Some(0.0);
            }
            start_anim_timer(s);
            dirty = true;
        }
        Action::WaterUndo => {
            if s.data.water.undo() {
                dirty = true;
            }
        }
        Action::ToggleWaterHistory => {
            s.data.settings.water_show_history = !s.data.settings.water_show_history;
            dirty = true;
        }
        Action::DismissAlert => {
            s.active_alert = None;
            if let Some(next) = s.pending_alerts.pop_front() {
                trigger_alert(s, next);
            } else if !s.hovered && !s.pinned {
                begin_morph(s, 0.0);
            }
        }
        Action::DismissReminder(id) => {
            s.data.reminders.retain(|r| r.id != id);
            dirty = true;
        }
        Action::FocusCustomReminderInput => {
            s.ime.focus(s.hwnd, TextTarget::CustomReminderTitle, "");
        }
        Action::CycleCustomInterval => {
            s.custom_interval_mins = match s.custom_interval_mins {
                15 => 30,
                30 => 60,
                60 => 90,
                _ => 15,
            };
        }
        Action::AddCustomReminder => commit_custom_reminder(s),
        Action::FocusStartPause => {
            if s.data.focus.running {
                s.data.focus.pause(now_ms);
            } else {
                s.data.focus.start_or_resume(now_ms);
            }
            update_1s_timer(s);
            dirty = true;
        }
        Action::FocusReset => {
            s.data.focus.reset();
            update_1s_timer(s);
            dirty = true;
        }
        Action::FocusSkip => {
            s.data.focus.skip();
            update_1s_timer(s);
            dirty = true;
        }
        Action::FocusCyclePreset => {
            if !s.data.focus.running {
                s.data.focus.cycle_preset();
                update_1s_timer(s);
                dirty = true;
            }
        }
        Action::DismissFocusAlert => {
            s.data.focus.completed_alert_pending = false;
            dirty = true;
        }
        Action::FocusTodoInput => s.ime.focus(s.hwnd, TextTarget::Todo, ""),
        Action::AddTodo => commit_todo(s),
        Action::ToggleTodo(id) => {
            if let Some(item) = s.data.todos.iter_mut().find(|t| t.id == id) {
                item.completed = !item.completed;
                if item.completed && !s.reduce_effects() {
                    s.arc_burst_age = Some(0.0);
                    start_anim_timer(s);
                }
                dirty = true;
            }
        }
        Action::DeleteTodo(id) => {
            s.data.todos.retain(|t| t.id != id);
            dirty = true;
        }
        Action::AdjustWaterGoal(delta) => {
            s.data.settings.water_goal_ml =
                (s.data.settings.water_goal_ml as i32 + delta).clamp(500, 6000) as u32;
            dirty = true;
        }
        Action::AdjustWaterInterval(delta) => {
            let next = (s.data.settings.water_interval_mins as i32 + delta).clamp(5, 240) as u32;
            s.data.settings.water_interval_mins = next;
            s.next_water_alert_ms = now_ms + u64::from(next) * 60_000;
            dirty = true;
        }
        Action::AdjustBreakInterval(delta) => {
            let next = (s.data.settings.break_interval_mins as i32 + delta).clamp(10, 240) as u32;
            s.data.settings.break_interval_mins = next;
            s.next_break_alert_ms = now_ms + u64::from(next) * 60_000;
            dirty = true;
        }
        Action::ToggleReduceEffects => {
            s.data.settings.reduce_effects = !s.data.settings.reduce_effects;
            update_bars_timer(s);
            dirty = true;
        }
        Action::CycleMonitor => {
            if !s.monitors.is_empty() {
                let next_idx = match &s.data.settings.monitor_name {
                    None => 0,
                    Some(cur) => {
                        let idx = s.monitors.iter().position(|m| &m.name == cur).unwrap_or(0);
                        (idx + 1) % s.monitors.len()
                    }
                };
                s.data.settings.monitor_name = Some(s.monitors[next_idx].name.clone());
                let m = interpolate_notch(s.spring.pos);
                sync_window_geometry(s, m);
                dirty = true;
            }
        }
        Action::SelectTheme(id) => {
            s.data.settings.theme_id = id.min(4);
            crate::theme::set_theme(s.data.settings.theme_id);
            dirty = true;
        }
        Action::ToggleStartWithWindows => {
            let target = !s.data.settings.start_with_windows;
            if set_startup_enabled(target) {
                s.data.settings.start_with_windows = target;
                s.data.settings.startup_initialized = true;
                dirty = true;
            }
        }
        Action::CheckForUpdates => {
            let dl_url = s.update_status.lock().unwrap().download_url.clone();
            if let Some(url) = dl_url {
                download_and_apply_async(s.hwnd, s.update_status.clone(), url);
            } else {
                check_for_updates_async(s.hwnd, s.update_status.clone());
            }
        }
    }
    if dirty {
        save_app_data(&s.data);
        refresh_tray_tooltip(s);
    }
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
}

fn commit_active_text(s: &mut AppState) {
    match s.ime.active {
        Some(TextTarget::Todo) => commit_todo(s),
        Some(TextTarget::CustomReminderTitle) => commit_custom_reminder(s),
        None => {}
    }
}

fn commit_todo(s: &mut AppState) {
    s.ime.sync_from_control();
    let txt = s.ime.text.trim().to_string();
    if txt.is_empty() {
        return;
    }
    let id = s.data.alloc_id();
    s.data.todos.insert(
        0,
        TodoItem {
            id,
            text: txt,
            completed: false,
        },
    );
    s.ime.clear();
    s.ime.blur(s.hwnd);
    save_app_data(&s.data);
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
}

fn commit_custom_reminder(s: &mut AppState) {
    s.ime.sync_from_control();
    let title = s.ime.text.trim().to_string();
    if title.is_empty() {
        return;
    }
    let now_ms = now_epoch_ms();
    let id = s.data.alloc_id();
    s.data.custom_rules.push(CustomReminderRule {
        id,
        title: title.clone(),
        interval_mins: s.custom_interval_mins,
        next_fire_epoch_ms: now_ms + u64::from(s.custom_interval_mins) * 60_000,
    });
    let card_id = s.data.alloc_id();
    s.data.reminders.insert(
        0,
        ReminderCard {
            id: card_id,
            kind: ReminderKind::Custom,
            title,
            body: format!("Repeats every {} min", s.custom_interval_mins),
            created_hhmm: local_hhmm(),
        },
    );
    s.ime.clear();
    s.ime.blur(s.hwnd);
    save_app_data(&s.data);
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
}

fn select_slide(s: &mut AppState, idx: usize) {
    let idx = idx.min(5);
    if s.data.active_slide == idx {
        return;
    }
    if s.data.active_slide == 5 && idx != 5 {
        s.last_cpu_times = None;
        s.cpu_samples[s.sample_head] = None;
        s.ram_samples[s.sample_head] = None;
        s.sample_head = (s.sample_head + 1) % 60;
    }
    s.data.active_slide = idx;
    s.ime.blur(s.hwnd);
    s.slide_spring.set_target(idx as f32, s.reduce_effects());
    if idx == 5 {
        seed_system_monitor(s);
    }
    save_app_data(&s.data);
    update_1s_timer(s);
    if s.reduce_effects() {
        let m = interpolate_notch(s.spring.pos);
        render_frame(s, m);
    } else {
        start_anim_timer(s);
    }
}

fn begin_morph(s: &mut AppState, target: f32) {
    let expand = target > 0.5;
    s.expanded = expand;
    if !expand {
        s.show_settings = false;
        s.ime.blur(s.hwnd);
        s.last_cpu_times = None;
        if !s.reduce_effects() {
            s.close_collapse_age = Some(0.0);
        }
    } else {
        check_rollover_and_alerts(s);
        if s.data.active_slide == 5 && !s.show_settings {
            seed_system_monitor(s);
        }
        if !s.reduce_effects() {
            s.open_bolt_age = Some(0.0);
        }
    }
    update_1s_timer(s);
    update_bars_timer(s);

    let rm = s.reduce_effects();
    s.spring.set_target(target, rm);
    if rm {
        s.animating = false;
        let m = interpolate_notch(s.spring.pos);
        sync_window_geometry(s, m);
        render_frame(s, m);
    } else {
        start_anim_timer(s);
    }
}

fn start_anim_timer(s: &mut AppState) {
    if !s.animating {
        s.animating = true;
        s.last_anim_tick = Instant::now();
        // SAFETY: Arms 60Hz animation timer only while spring/ripples/droplet are active.
        unsafe {
            let _ = SetTimer(Some(s.hwnd), TIMER_ANIM, 16, None);
        }
    }
}

fn step_animations(s: &mut AppState) {
    let now = Instant::now();
    let dt = now
        .duration_since(s.last_anim_tick)
        .as_secs_f32()
        .clamp(0.001, 0.033);
    s.last_anim_tick = now;
    s.anim_time += dt;

    let rm = s.reduce_effects();
    let m_moving = s.spring.step(dt, rm);
    let s_moving = s.slide_spring.step_slide(dt, rm);

    if let Some(age) = s.startup_age.as_mut() {
        *age += dt;
        if *age >= 0.58 {
            s.startup_age = None;
        }
    }
    if let Some(age) = s.open_bolt_age.as_mut() {
        *age += dt;
        if *age >= 0.30 {
            s.open_bolt_age = None;
        }
    }
    if let Some(age) = s.close_collapse_age.as_mut() {
        *age += dt;
        if *age >= 0.22 {
            s.close_collapse_age = None;
        }
    }
    if let Some(age) = s.arc_burst_age.as_mut() {
        *age += dt;
        if *age >= 0.36 {
            s.arc_burst_age = None;
        }
    }
    if let Some(age) = s.border_pulse_age.as_mut() {
        *age += dt;
        if *age >= 0.36 {
            s.border_pulse_age = None;
        }
    }
    if let Some(age) = s.droplet_age.as_mut() {
        *age += dt;
        if *age >= 0.7 {
            s.droplet_age = None;
        }
    }
    for rip in &mut s.ripples {
        rip.age += dt;
    }
    s.ripples.retain(|r| r.age < 0.18);

    let wave_active = s.expanded && s.data.active_slide == 2 && !rm && s.data.water.consumed_ml > 0;
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);

    if !m_moving
        && !s_moving
        && s.startup_age.is_none()
        && s.open_bolt_age.is_none()
        && s.close_collapse_age.is_none()
        && s.arc_burst_age.is_none()
        && s.border_pulse_age.is_none()
        && s.droplet_age.is_none()
        && s.ripples.is_empty()
        && !wave_active
    {
        s.animating = false;
        // SAFETY: Stops animation timer once all springs and transient effects finish.
        unsafe {
            let _ = KillTimer(Some(s.hwnd), TIMER_ANIM);
        }
    }
}

fn update_bars_timer(s: &mut AppState) {
    let want = !s.expanded
        && !s.fullscreen_hidden
        && !s.data.focus.running
        && s.media.media_active
        && s.media.playing
        && !s.reduce_effects();
    if want && !s.bars_active {
        s.bars_active = true;
        // SAFETY: Animates collapsed decorative media bars at ~15 FPS only while playing & visible.
        unsafe {
            let _ = SetTimer(Some(s.hwnd), TIMER_MEDIA_BARS, 66, None);
        }
    } else if !want && s.bars_active {
        s.bars_active = false;
        // SAFETY: Stops decorative media bar timer when paused, hidden, or expanded.
        unsafe {
            let _ = KillTimer(Some(s.hwnd), TIMER_MEDIA_BARS);
        }
    }
}

fn update_1s_timer(s: &mut AppState) {
    let media_tick = s.expanded
        && !s.show_settings
        && s.data.active_slide == 0
        && s.media.playing
        && s.media.duration_secs > 0;
    let need_1s = !s.fullscreen_hidden
        && (s.data.focus.running
            || media_tick
            || (s.expanded
                && !s.show_settings
                && (s.data.active_slide == 1 || s.data.active_slide == 5)));
    // SAFETY: Arms or kills 1s timer depending on running timer or Home/Media/System slide visibility.
    unsafe {
        if need_1s {
            let _ = SetTimer(Some(s.hwnd), TIMER_TICK_1S, 1000, None);
        } else {
            let _ = KillTimer(Some(s.hwnd), TIMER_TICK_1S);
        }
    }
}

fn seed_system_monitor(s: &mut AppState) {
    s.last_cpu_times = sample_cpu_times().ok();
    s.sys.ram = sample_memory();
    s.sys.disk_free_bytes = sample_disk_free();
    s.sys.uptime_secs = sample_uptime_secs();
    s.sys.battery = sample_battery();
    if let Ok((_, _, pct)) = s.sys.ram {
        s.ram_samples[s.sample_head] = Some(pct);
    }
}

fn on_tick_1s(s: &mut AppState) {
    check_rollover_and_alerts(s);
    if s.expanded
        && !s.show_settings
        && s.data.active_slide == 0
        && s.media.playing
        && s.media.duration_secs > 0
    {
        s.media.position_secs = (s.media.position_secs + 1).min(s.media.duration_secs);
    }
    if s.expanded && !s.show_settings && s.data.active_slide == 5 {
        let now_cpu = sample_cpu_times();
        let cpu_res = match (s.last_cpu_times, &now_cpu) {
            (Some(prev), Ok(curr)) => Ok(cpu_delta(prev, *curr)),
            (None, Ok(_)) => Err("Sampling CPU…".to_string()),
            (_, Err(e)) => Err(e.clone()),
        };
        s.last_cpu_times = now_cpu.ok();

        let ram_res = sample_memory();
        s.sys.cpu_pct = cpu_res.clone();
        s.sys.ram = ram_res.clone();
        s.sys.disk_free_bytes = sample_disk_free();
        s.sys.uptime_secs = sample_uptime_secs();
        s.sys.battery = sample_battery();

        s.cpu_samples[s.sample_head] = cpu_res.ok();
        s.ram_samples[s.sample_head] = ram_res.ok().map(|(_, _, pct)| pct);
        s.sample_head = (s.sample_head + 1) % 60;
    }
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
}

fn trigger_alert(s: &mut AppState, alert: ActiveAlert) {
    if s.fullscreen_hidden {
        s.pending_alerts.push_back(alert);
        return;
    }
    s.active_alert = Some(alert);
    if !s.reduce_effects() {
        let can_pulse = s
            .last_pulse_at
            .is_none_or(|t| t.elapsed().as_millis() >= 340);
        if can_pulse {
            s.last_pulse_at = Some(Instant::now());
            s.border_pulse_age = Some(0.0);
            start_anim_timer(s);
        }
    }
    if !s.expanded {
        begin_morph(s, 1.0);
    }
    // SAFETY: Auto-dismisses alert card after 5 seconds without stealing focus.
    unsafe {
        let _ = SetTimer(Some(s.hwnd), TIMER_ALERT_HIDE, 5000, None);
    }
}

fn check_rollover_and_alerts(s: &mut AppState) {
    let mut dirty = false;
    let today = local_date_key();
    if s.data
        .water
        .rollover_if_needed(&today, s.data.settings.water_goal_ml)
    {
        dirty = true;
    }
    if s.data.focus.rollover_if_needed(&today) {
        dirty = true;
    }

    let now_ms = now_epoch_ms();
    if s.data.focus.poll_completion(now_ms) {
        update_1s_timer(s);
        if !s.reduce_effects() {
            s.arc_burst_age = Some(0.0);
            start_anim_timer(s);
        }
        trigger_alert(
            s,
            ActiveAlert {
                title: "Focus session complete".into(),
                body: "Great work — take a short break".into(),
            },
        );
        dirty = true;
    }
    if now_ms >= s.next_water_alert_ms {
        let id = s.data.alloc_id();
        s.data.reminders.insert(
            0,
            ReminderCard {
                id,
                kind: ReminderKind::Water,
                title: "Hydration reminder".into(),
                body: "Time to drink water".into(),
                created_hhmm: local_hhmm(),
            },
        );
        s.next_water_alert_ms = now_ms + u64::from(s.data.settings.water_interval_mins) * 60_000;
        trigger_alert(
            s,
            ActiveAlert {
                title: "Hydration reminder".into(),
                body: "Time for a glass of water".into(),
            },
        );
        dirty = true;
    }
    if now_ms >= s.next_break_alert_ms {
        let id = s.data.alloc_id();
        s.data.reminders.insert(
            0,
            ReminderCard {
                id,
                kind: ReminderKind::Break,
                title: "Break reminder".into(),
                body: "Rest your eyes and stretch".into(),
                created_hhmm: local_hhmm(),
            },
        );
        s.next_break_alert_ms = now_ms + u64::from(s.data.settings.break_interval_mins) * 60_000;
        trigger_alert(
            s,
            ActiveAlert {
                title: "Break reminder".into(),
                body: "Rest your eyes and stretch".into(),
            },
        );
        dirty = true;
    }

    let hhmm = local_hhmm();
    let mut fired_cards = Vec::new();
    for rule in &mut s.data.custom_rules {
        if now_ms >= rule.next_fire_epoch_ms {
            fired_cards.push((
                rule.title.clone(),
                format!("Every {} min", rule.interval_mins),
            ));
            rule.next_fire_epoch_ms = now_ms + u64::from(rule.interval_mins) * 60_000;
            dirty = true;
        }
    }
    for (title, body) in fired_cards {
        let id = s.data.alloc_id();
        s.data.reminders.insert(
            0,
            ReminderCard {
                id,
                kind: ReminderKind::Custom,
                title: title.clone(),
                body: body.clone(),
                created_hhmm: hhmm.clone(),
            },
        );
        trigger_alert(s, ActiveAlert { title, body });
    }

    // Battery alerts: charging started & battery <= 20% (once per event)
    if let Ok(bat) = sample_battery() {
        if bat.present {
            // Charger connect/disconnect is intentionally a compact-notch status animation,
            // not a full alert. Only genuinely important low-battery events expand the notch.
            s.last_charging = Some(bat.charging);

            if let Some(pct) = bat.percent {
                if pct <= 20 && !bat.charging && !s.low_battery_alerted {
                    s.low_battery_alerted = true;
                    trigger_alert(
                        s,
                        ActiveAlert {
                            title: "Low battery".into(),
                            body: format!("Battery at {pct}% — connect charger"),
                        },
                    );
                } else if pct > 22 || bat.charging {
                    s.low_battery_alerted = false;
                }
            }
        }
    }

    if dirty {
        save_app_data(&s.data);
        refresh_tray_tooltip(s);
    }
}

fn is_fullscreen_on_notch_monitor(s: &AppState) -> bool {
    let notch_mon = s.selected_monitor_rect();
    // SAFETY: Queries foreground window, class name, style, and monitor rect on the UI thread.
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == s.hwnd || fg == GetShellWindow() {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut cls_buf);
        let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
        if matches!(
            cls.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }

        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONULL);
        if fg_mon.0.is_null() {
            return false;
        }
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return false;
        }
        // Fullscreen on another monitor does not hide our notch
        if mi.rcMonitor.left != notch_mon.left
            || mi.rcMonitor.top != notch_mon.top
            || mi.rcMonitor.right != notch_mon.right
            || mi.rcMonitor.bottom != notch_mon.bottom
        {
            return false;
        }

        let mut rc = RECT::default();
        if GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        let covers_monitor = rc.left <= mi.rcMonitor.left
            && rc.top <= mi.rcMonitor.top
            && rc.right >= mi.rcMonitor.right
            && rc.bottom >= mi.rcMonitor.bottom;
        if !covers_monitor {
            return false;
        }

        // Ignore normal maximized desktop windows that have a sizing frame unless QUNS reports fullscreen
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let has_thick_frame = (style & WS_THICKFRAME.0) != 0;
        let quns_fs = match SHQueryUserNotificationState() {
            Ok(st) => {
                st == QUNS_BUSY
                    || st == QUNS_RUNNING_D3D_FULL_SCREEN
                    || st == QUNS_PRESENTATION_MODE
            }
            Err(_) => false,
        };
        quns_fs || !has_thick_frame
    }
}

fn check_fullscreen(s: &mut AppState) {
    let is_fs = is_fullscreen_on_notch_monitor(s);
    if is_fs != s.fullscreen_hidden {
        s.fullscreen_hidden = is_fs;
        if is_fs {
            s.expanded = false;
            s.hovered = false;
            s.hover_pt = None;
            s.ime.blur(s.hwnd);
        }
        // SAFETY: Hides or shows our notch window without activating it.
        unsafe {
            let _ = ShowWindow(s.hwnd, if is_fs { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
        update_1s_timer(s);
        update_bars_timer(s);
        if !is_fs {
            let m = interpolate_notch(s.spring.pos);
            render_frame(s, m);
            if let Some(next) = s.pending_alerts.pop_front() {
                trigger_alert(s, next);
            }
        }
    }
}

fn sync_window_geometry(s: &mut AppState, _m: NotchMetrics) {
    let scale = s.dpi / 96.0;
    let w_px = (SURFACE_W * scale).round() as i32;
    let h_px = (SURFACE_H * scale).round() as i32;
    let mon = s.selected_monitor_rect();
    let mon_w = mon.right - mon.left;
    let x = mon.left + (mon_w - w_px) / 2;

    // SAFETY: Repositions `hwnd` flush to the top-centre of the selected monitor without activation.
    unsafe {
        let _ = SetWindowPos(
            s.hwnd,
            Some(HWND_TOPMOST),
            x,
            mon.top,
            w_px,
            h_px,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    if let Some(r) = s.renderer.as_mut() {
        let _ = r.resize(w_px as u32, h_px as u32, s.dpi);
    }
}

// Apply a polygonal Win32 region that follows the same silhouette as the
// Direct2D notch path. The region is updated only when its pixel geometry changes.
fn sync_notch_window_region(s: &mut AppState, m: NotchMetrics) {
    let scale = s.dpi / 96.0;
    let x_offset = notch_x_offset(m);
    let sr = m.shoulder_r.min(m.height * 0.45);
    let br = m.bottom_r.min(m.body_w * 0.5).min(m.height - sr);

    let px = |v: f32| (v * scale).round() as i32;
    let key = (px(x_offset), px(m.total_w), px(m.height), px(sr), px(br));
    if s.notch_region_key == Some(key) {
        return;
    }

    let points = build_notch_region_points(x_offset, m.total_w, m.height, sr, br, scale);
    if points.len() < 3 {
        return;
    }

    // SAFETY: points remain alive for the call. On success Windows owns the HRGN;
    // on failure we release it ourselves.
    unsafe {
        let region = CreatePolygonRgn(points.as_ptr(), points.len() as i32, GDI_WINDING);
        if region == 0 {
            return;
        }
        if SetWindowRgn(s.hwnd, region, BOOL(1)) != 0 {
            s.notch_region_key = Some(key);
        } else {
            let _ = DeleteObject(region);
        }
    }
}

fn build_notch_region_points(
    x_offset: f32,
    w: f32,
    h: f32,
    sr: f32,
    br: f32,
    scale: f32,
) -> Vec<POINT> {
    let mut points = Vec::with_capacity(64);
    let mut push = |x: f32, y: f32| {
        points.push(POINT {
            x: ((x_offset + x) * scale).round() as i32,
            y: (y * scale).round() as i32,
        });
    };

    // Top edge and right shoulder cubic (same control points as the D2D path).
    push(0.0, 0.0);
    push(w, 0.0);
    let p0 = (w, 0.0);
    let p1 = (w - sr * 0.55, 0.0);
    let p2 = (w - sr, sr * 0.45);
    let p3 = (w - sr, sr);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        push(x, y);
    }

    // Right lower quarter-circle.
    let cx = w - sr - br;
    let cy = h - br;
    for i in 1..=12 {
        let a = (i as f32 / 12.0) * std::f32::consts::FRAC_PI_2;
        push(cx + br * a.cos(), cy + br * a.sin());
    }

    // Bottom edge and left lower quarter-circle.
    push(sr + br, h);
    let cx = sr + br;
    let cy = h - br;
    for i in 1..=12 {
        let a = std::f32::consts::FRAC_PI_2 + (i as f32 / 12.0) * std::f32::consts::FRAC_PI_2;
        push(cx + br * a.cos(), cy + br * a.sin());
    }

    // Left shoulder cubic back to the top-left corner.
    push(sr, sr);
    let p0 = (sr, sr);
    let p1 = (sr, sr * 0.45);
    let p2 = (sr * 0.55, 0.0);
    let p3 = (0.0, 0.0);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        push(x, y);
    }
    points
}

fn render_frame(s: &mut AppState, m: NotchMetrics) {
    if s.fullscreen_hidden {
        return;
    }
    sync_notch_window_region(s, m);
    let Some(r) = s.renderer.as_ref() else {
        return;
    };
    let mon_label = s.monitor_label();
    let upd_msg = {
        let g = s.update_status.lock().unwrap();
        if g.message.is_empty() {
            None
        } else {
            Some(g.message.clone())
        }
    };
    let input = RenderFrameInput {
        metrics: m,
        slide_pos: s.slide_spring.pos,
        slide_vel: s.slide_spring.vel,
        pinned: s.pinned,
        show_settings: s.show_settings,
        reduce_effects: s.reduce_effects(),
        hover: s.hover_pt.map(|(hx, hy)| (hx - notch_x_offset(m), hy)),
        data: &s.data,
        now_ms: now_epoch_ms(),
        anim_time: s.anim_time,
        startup_age: s.startup_age,
        open_bolt_age: s.open_bolt_age,
        close_collapse_age: s.close_collapse_age,
        arc_burst_age: s.arc_burst_age,
        border_pulse_age: s.border_pulse_age,
        droplet_age: s.droplet_age,
        ripples: &s.ripples,
        todo_scroll: s.todo_scroll,
        active_input: s.ime.active,
        input_text: &s.ime.text,
        custom_interval_mins: s.custom_interval_mins,
        cpu_samples: &s.cpu_samples,
        ram_samples: &s.ram_samples,
        sample_head: s.sample_head,
        sys: &s.sys,
        media: &s.media,
        active_alert: s.active_alert.as_ref(),
        update_msg: upd_msg.as_deref(),
        monitor_label: &mon_label,
    };
    match r.render(&input) {
        Ok(hits) => s.hit_map = hits,
        Err(_) => {
            let scale = s.dpi / 96.0;
            let w_px = (m.total_w * scale).round().max(1.0) as u32;
            let h_px = (m.height * scale).round().max(1.0) as u32;
            s.renderer = GlassRenderer::new(s.hwnd, w_px, h_px, s.dpi).ok();
        }
    }
}

fn enumerate_monitors() -> Vec<MonitorTarget> {
    unsafe extern "system" fn cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<MonitorTarget>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, (&mut info as *mut MONITORINFOEXW).cast()).as_bool() {
            let end = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let name = String::from_utf16_lossy(&info.szDevice[..end]);
            let is_primary = (info.monitorInfo.dwFlags & 1) != 0;
            let target = MonitorTarget {
                name,
                rect: info.monitorInfo.rcMonitor,
            };
            if is_primary {
                list.insert(0, target);
            } else {
                list.push(target);
            }
        }
        BOOL(1)
    }

    let mut list = Vec::new();
    // SAFETY: Enumerates connected monitors into a stack `Vec<MonitorTarget>`.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(cb),
            LPARAM((&mut list as *mut Vec<MonitorTarget>) as isize),
        );
    }
    list
}

fn refresh_tray_tooltip(s: &AppState) {
    let tip = if s.data.focus.running {
        let rem = s.data.focus.effective_remaining_secs(now_epoch_ms());
        format!("GODSPEED · Focus {:02}:{:02}", rem / 60, rem % 60)
    } else if s.media.media_active && !s.media.title.is_empty() {
        format!("GODSPEED · {}", s.media.title)
    } else {
        let goal = s.data.settings.water_goal_ml.max(1);
        let pct = ((s.data.water.consumed_ml as f32 / goal as f32) * 100.0).round() as u32;
        format!("GODSPEED · Water {pct}%")
    };
    update_tray_tooltip(s.hwnd, &tip);
}

fn arm_clock_timer(hwnd: HWND) {
    // SAFETY: Arms `TIMER_CLOCK` to fire right after the next local minute boundary.
    unsafe {
        let local = GetLocalTime();
        let ms = (60u32.saturating_sub(u32::from(local.wSecond))) * 1000 + 50;
        let _ = SetTimer(Some(hwnd), TIMER_CLOCK, ms, None);
    }
}

fn local_hhmm() -> String {
    // SAFETY: `GetLocalTime` writes to a stack `SYSTEMTIME`.
    let lt = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", lt.wHour, lt.wMinute)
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

#[allow(dead_code)]
fn _keep_set_focus() {
    let _ = SetFocus;
}
