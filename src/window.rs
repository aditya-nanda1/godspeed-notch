use crate::animation::{interpolate_notch, ClickRipple, NotchMetrics, Spring};
use crate::input::{ImeTextField, TextTarget, WheelSlideNavigator};
use crate::persistence::{
    load_app_data, local_date_key, now_epoch_ms, save_app_data, set_startup_enabled, AccentMode,
    AppData, CustomReminderRule, ReminderCard, ReminderKind, TodoItem,
};
use crate::renderer::{enable_dwm_transparency, GlassRenderer, RenderFrameInput};
use crate::slides::{Action, SlideHitMap};
use crate::system::{cpu_delta, sample_cpu_times, sample_memory, CpuTimes};
use crate::tray::{
    add_tray_icon, create_tray_icon, remove_tray_icon, show_tray_menu, IDM_OPEN, IDM_PIN, IDM_QUIT,
    IDM_REDUCE_EFFECTS, IDM_SETTINGS, WM_APP_TRAY,
};
use std::cell::RefCell;
use std::mem::size_of;
use std::time::Instant;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM,
    LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowRect, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW,
    TranslateMessage, EN_CHANGE, HICON, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW,
    MA_ACTIVATE, MA_NOACTIVATE, SM_CXSCREEN, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WA_INACTIVE,
    WM_ACTIVATE, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const TIMER_HOVER_OPEN: usize = 1;
const TIMER_HOVER_CLOSE: usize = 2;
const TIMER_ANIM: usize = 3;
const TIMER_CLOCK: usize = 4;
const TIMER_TICK_1S: usize = 5;
const TIMER_AURORA: usize = 6;
const TIMER_FULLSCREEN: usize = 7;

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
    last_mouse_move: Instant,
    aurora_active: bool,
    aurora_phase: f32,
    anim_time: f32,
    droplet_age: Option<f32>,
    ripples: Vec<ClickRipple>,
    tracking_leave: bool,
    dpi: f32,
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
    next_water_alert_ms: u64,
    next_break_alert_ms: u64,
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
        let _mutex = CreateMutexW(None, true, w!("Local\\GodspeedNotch.App.v2"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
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
            initial_m.total_w.round() as i32,
            initial_m.height.round() as i32,
            None,
            None,
            Some(instance),
            None,
        )?;

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        enable_dwm_transparency(hwnd);

        let scale = dpi / 96.0;
        let w_px = (initial_m.total_w * scale).round() as u32;
        let h_px = (initial_m.height * scale).round() as u32;
        let renderer = GlassRenderer::new(hwnd, w_px, h_px, dpi).ok();
        let tray_icon = create_tray_icon();
        add_tray_icon(hwnd, tray_icon);

        let now_ms = now_epoch_ms();
        let next_water_alert_ms = now_ms + u64::from(data.settings.water_interval_mins) * 60_000;
        let next_break_alert_ms = now_ms + u64::from(data.settings.break_interval_mins) * 60_000;
        let active_slide = data.active_slide as f32;

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                hwnd,
                renderer,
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
                last_mouse_move: Instant::now(),
                aurora_active: false,
                aurora_phase: 0.0,
                anim_time: 0.0,
                droplet_age: None,
                ripples: Vec::new(),
                tracking_leave: false,
                dpi,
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
                next_water_alert_ms,
                next_break_alert_ms,
                tray_icon,
                taskbar_created_msg,
            });
        });

        try_with_state(|s| {
            sync_window_geometry(s, initial_m);
            render_frame(s, initial_m);
        });

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        arm_clock_timer(hwnd);
        let _ = SetTimer(Some(hwnd), TIMER_FULLSCREEN, 1000, None);

        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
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
        WM_NCHITTEST => {
            let x_scr = (lparam.0 & 0xffff) as i16 as i32;
            let y_scr = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
            let mut inside = false;
            try_with_state(|s| {
                let mut rc = RECT::default();
                if GetWindowRect(hwnd, &mut rc).is_ok() {
                    let scale = s.dpi / 96.0;
                    let lx = (x_scr - rc.left) as f32 / scale;
                    let ly = (y_scr - rc.top) as f32 / scale;
                    let m = interpolate_notch(s.spring.pos);
                    inside = lx >= m.shoulder_r
                        && lx <= (m.total_w - m.shoulder_r)
                        && ly >= 0.0
                        && ly <= m.height;
                }
            });
            if inside {
                LRESULT(HTCLIENT as isize)
            } else {
                LRESULT(HTTRANSPARENT as isize)
            }
        }
        WM_MOUSEACTIVATE => {
            let mut allow_focus = false;
            try_with_state(|s| {
                if s.expanded {
                    if let Some((hx, hy)) = s.hover_pt {
                        let act = s.hit_map.hit_test(hx, hy);
                        allow_focus = !matches!(act, Action::None);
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
                    begin_morph(s, 1.0);
                });
            } else if ev == WM_RBUTTONUP {
                let mut params = (false, false);
                try_with_state(|s| params = (s.pinned, s.data.settings.reduce_effects));
                show_tray_menu(hwnd, params.0, params.1);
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
                    begin_morph(s, 1.0);
                }),
                IDM_PIN => try_with_state(|s| {
                    s.pinned = !s.pinned;
                    let m = interpolate_notch(s.spring.pos);
                    render_frame(s, m);
                }),
                IDM_REDUCE_EFFECTS => try_with_state(|s| {
                    s.data.settings.reduce_effects = !s.data.settings.reduce_effects;
                    save_app_data(&s.data);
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
                s.hover_pt = Some((x_px / scale, y_px / scale));
                s.last_mouse_move = Instant::now();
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
                if !s.hovered {
                    s.hovered = true;
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_OPEN, HOVER_OPEN_DELAY_MS, None);
                }
                if s.expanded && !s.reduce_effects() {
                    ensure_aurora_timer(s);
                }
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            try_with_state(|s| {
                s.hovered = false;
                s.hover_pt = None;
                s.tracking_leave = false;
                let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                if !s.pinned && s.ime.active.is_none() {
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
                if !s.reduce_effects() && s.expanded {
                    let scale = s.dpi / 96.0;
                    s.ripples.push(ClickRipple {
                        x: x_px / scale,
                        y: y_px / scale,
                        age: 0.0,
                    });
                    start_anim_timer(s);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x_px = (lparam.0 & 0xffff) as i16 as f32;
            let y_px = ((lparam.0 >> 16) & 0xffff) as i16 as f32;
            try_with_state(|s| {
                if !s.expanded {
                    return;
                }
                let scale = s.dpi / 96.0;
                let lx = x_px / scale;
                let ly = y_px / scale;
                let action = s.hit_map.hit_test(lx, ly);
                handle_action(s, action);
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xffff) as i16 as i32;
            try_with_state(|s| {
                if !s.expanded || s.show_settings {
                    return;
                }
                if let Some((hx, hy)) = s.hover_pt {
                    if s.data.active_slide == 5 && s.hit_map.is_over_todo_list(hx, hy) {
                        let max_scroll = (s.data.todos.len() as f32 * 28.0 - 110.0).max(0.0);
                        s.todo_scroll =
                            (s.todo_scroll - (delta as f32 / 120.0) * 28.0).clamp(0.0, max_scroll);
                        let m = interpolate_notch(s.spring.pos);
                        render_frame(s, m);
                        return;
                    }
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
                    } else if s.expanded {
                        s.pinned = false;
                        begin_morph(s, 0.0);
                    }
                } else if vk == VK_RETURN.0 && s.ime.active.is_some() {
                    commit_active_text(s);
                } else if s.expanded && !s.show_settings && s.ime.active.is_none() {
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
                if s.expanded && !s.pinned && !s.hovered {
                    let _ = SetTimer(Some(hwnd), TIMER_HOVER_CLOSE, HOVER_CLOSE_DELAY_MS, None);
                }
            });
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_HOVER_OPEN => {
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_OPEN);
                    try_with_state(|s| begin_morph(s, 1.0));
                }
                TIMER_HOVER_CLOSE => {
                    let _ = KillTimer(Some(hwnd), TIMER_HOVER_CLOSE);
                    try_with_state(|s| {
                        if !s.hovered && !s.pinned && s.ime.active.is_none() {
                            begin_morph(s, 0.0);
                        }
                    });
                }
                TIMER_ANIM => try_with_state(step_animations),
                TIMER_AURORA => try_with_state(step_aurora),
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
                let m = interpolate_notch(s.spring.pos);
                render_frame(s, m);
            });
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            try_with_state(|s| {
                // Record a gap in system monitor samples and resync timers/rollover after sleep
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

fn handle_action(s: &mut AppState, action: Action) {
    let mut dirty = false;
    let now_ms = now_epoch_ms();
    match action {
        Action::None => {}
        Action::TogglePin => {
            s.pinned = !s.pinned;
        }
        Action::ToggleSettings => {
            s.show_settings = !s.show_settings;
            s.ime.blur(s.hwnd);
            update_1s_timer(s);
        }
        Action::SelectSlide(idx) => {
            s.show_settings = false;
            select_slide(s, idx);
        }
        Action::WaterAdd(ml) => {
            let today = local_date_key();
            s.data
                .water
                .rollover_if_needed(&today, s.data.settings.water_goal_ml);
            s.data.water.add(ml);
            s.droplet_age = Some(0.0);
            start_anim_timer(s);
            dirty = true;
        }
        Action::WaterUndo => {
            if s.data.water.undo() {
                dirty = true;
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
        Action::AddCustomReminder => {
            commit_custom_reminder(s);
        }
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
        Action::DismissFocusAlert => {
            s.data.focus.completed_alert_pending = false;
            dirty = true;
        }
        Action::FocusTodoInput => {
            s.ime.focus(s.hwnd, TextTarget::Todo, "");
        }
        Action::AddTodo => {
            commit_todo(s);
        }
        Action::ToggleTodo(id) => {
            if let Some(item) = s.data.todos.iter_mut().find(|t| t.id == id) {
                item.completed = !item.completed;
                dirty = true;
            }
        }
        Action::DeleteTodo(id) => {
            s.data.todos.retain(|t| t.id != id);
            dirty = true;
        }
        Action::AdjustWaterGoal(delta) => {
            let next = (s.data.settings.water_goal_ml as i32 + delta).clamp(500, 6000) as u32;
            s.data.settings.water_goal_ml = next;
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
            dirty = true;
        }
        Action::CycleAccent => {
            s.data.settings.accent_mode = match s.data.settings.accent_mode {
                AccentMode::Auto => AccentMode::Cyan,
                AccentMode::Cyan => AccentMode::Violet,
                AccentMode::Violet => AccentMode::Pink,
                AccentMode::Pink => AccentMode::Auto,
            };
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
        Action::ToggleStartWithWindows => {
            let target = !s.data.settings.start_with_windows;
            if set_startup_enabled(target) {
                s.data.settings.start_with_windows = target;
                dirty = true;
            }
        }
    }
    if dirty {
        save_app_data(&s.data);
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
    if s.data.active_slide == 4 && idx != 4 {
        // Leaving System Monitor slide: reset baseline & insert gap marker
        s.last_cpu_times = None;
        s.cpu_samples[s.sample_head] = None;
        s.ram_samples[s.sample_head] = None;
        s.sample_head = (s.sample_head + 1) % 60;
    }
    s.data.active_slide = idx;
    s.ime.blur(s.hwnd);
    s.slide_spring.set_target(idx as f32, s.reduce_effects());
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
        stop_aurora_timer(s);
    } else {
        check_rollover_and_alerts(s);
        if !s.reduce_effects() {
            ensure_aurora_timer(s);
        }
    }
    update_1s_timer(s);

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

    if let Some(age) = s.droplet_age.as_mut() {
        *age += dt;
        if *age >= 0.7 {
            s.droplet_age = None;
        }
    }
    for rip in &mut s.ripples {
        rip.age += dt;
    }
    s.ripples.retain(|r| r.age < 0.45);

    let wave_active = s.expanded && s.data.active_slide == 1 && !rm && s.data.water.consumed_ml > 0;
    let m = interpolate_notch(s.spring.pos);
    sync_window_geometry(s, m);
    render_frame(s, m);

    if !m_moving && !s_moving && s.droplet_age.is_none() && s.ripples.is_empty() && !wave_active {
        s.animating = false;
        // SAFETY: Stops animation timer once all springs and transient effects finish.
        unsafe {
            let _ = KillTimer(Some(s.hwnd), TIMER_ANIM);
        }
    }
}

fn ensure_aurora_timer(s: &mut AppState) {
    if !s.aurora_active && s.expanded && !s.reduce_effects() {
        s.aurora_active = true;
        // SAFETY: Arms 30 FPS aurora timer while expanded and mouse recently moved.
        unsafe {
            let _ = SetTimer(Some(s.hwnd), TIMER_AURORA, 33, None);
        }
    }
}

fn stop_aurora_timer(s: &mut AppState) {
    if s.aurora_active {
        s.aurora_active = false;
        // SAFETY: Kills aurora timer when collapsed or idle > 10s.
        unsafe {
            let _ = KillTimer(Some(s.hwnd), TIMER_AURORA);
        }
    }
}

fn step_aurora(s: &mut AppState) {
    if !s.expanded || s.reduce_effects() || s.last_mouse_move.elapsed().as_secs() >= 10 {
        stop_aurora_timer(s);
        return;
    }
    s.aurora_phase += 0.035;
    s.anim_time += 0.033;
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
}

fn update_1s_timer(s: &AppState) {
    let need_1s = s.expanded
        && !s.show_settings
        && (s.data.active_slide == 0 || s.data.active_slide == 4 || s.data.focus.running);
    // SAFETY: Arms or kills the 1s tick timer depending on visible slide / running focus timer.
    unsafe {
        if need_1s {
            let _ = SetTimer(Some(s.hwnd), TIMER_TICK_1S, 1000, None);
        } else {
            let _ = KillTimer(Some(s.hwnd), TIMER_TICK_1S);
        }
    }
}

fn on_tick_1s(s: &mut AppState) {
    check_rollover_and_alerts(s);
    if s.expanded && !s.show_settings && s.data.active_slide == 4 {
        let now_cpu = sample_cpu_times();
        let cpu_val = match (s.last_cpu_times, now_cpu) {
            (Some(prev), Some(curr)) => Some(cpu_delta(prev, curr)),
            _ => None,
        };
        s.last_cpu_times = now_cpu;
        let ram_val = sample_memory().map(|(_, _, pct)| pct);

        s.cpu_samples[s.sample_head] = cpu_val;
        s.ram_samples[s.sample_head] = ram_val;
        s.sample_head = (s.sample_head + 1) % 60;
    }
    let m = interpolate_notch(s.spring.pos);
    render_frame(s, m);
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

    let now_ms = now_epoch_ms();
    if s.data.focus.poll_completion(now_ms) {
        let id = s.data.alloc_id();
        s.data.reminders.insert(
            0,
            ReminderCard {
                id,
                kind: ReminderKind::Break,
                title: "Focus session complete".into(),
                body: "Take a short break".into(),
                created_hhmm: local_hhmm(),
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
        dirty = true;
    }
    let hhmm = local_hhmm();
    let mut fired_cards = Vec::new();
    for rule in &mut s.data.custom_rules {
        if now_ms >= rule.next_fire_epoch_ms {
            fired_cards.push((
                rule.title.clone(),
                format!("Custom · every {} min", rule.interval_mins),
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
                title,
                body,
                created_hhmm: hhmm.clone(),
            },
        );
    }
    if dirty {
        save_app_data(&s.data);
    }
}

fn check_fullscreen(s: &mut AppState) {
    // SAFETY: Queries Windows user notification state to detect fullscreen games/apps.
    let is_fs = unsafe {
        match SHQueryUserNotificationState() {
            Ok(st) => {
                st == QUNS_BUSY
                    || st == QUNS_RUNNING_D3D_FULL_SCREEN
                    || st == QUNS_PRESENTATION_MODE
            }
            Err(_) => false,
        }
    };
    if is_fs != s.fullscreen_hidden {
        s.fullscreen_hidden = is_fs;
        // SAFETY: Hides or shows our notch window without activating it.
        unsafe {
            let _ = ShowWindow(s.hwnd, if is_fs { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
    }
}

fn sync_window_geometry(s: &mut AppState, m: NotchMetrics) {
    let scale = s.dpi / 96.0;
    let w_px = (m.total_w * scale).round() as i32;
    let h_px = (m.height * scale).round() as i32;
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

fn render_frame(s: &mut AppState, m: NotchMetrics) {
    let Some(r) = s.renderer.as_ref() else {
        return;
    };
    let mon_label = s.monitor_label();
    let input = RenderFrameInput {
        metrics: m,
        slide_pos: s.slide_spring.pos,
        pinned: s.pinned,
        show_settings: s.show_settings,
        reduce_effects: s.reduce_effects(),
        hover: s.hover_pt,
        data: &s.data,
        now_ms: now_epoch_ms(),
        anim_time: s.anim_time,
        aurora_phase: s.aurora_phase,
        droplet_age: s.droplet_age,
        ripples: &s.ripples,
        todo_scroll: s.todo_scroll,
        active_input: s.ime.active,
        input_text: &s.ime.text,
        custom_interval_mins: s.custom_interval_mins,
        cpu_samples: &s.cpu_samples,
        ram_samples: &s.ram_samples,
        sample_head: s.sample_head,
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
