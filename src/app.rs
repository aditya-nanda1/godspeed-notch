use crate::system::{self, CpuTimes, Snapshot};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteObject,
    EndPaint, Ellipse, FillRect, GetStockObject, InvalidateRect, LineTo, MoveToEx, RoundRect,
    SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TextOutW, HBRUSH, HGDIOBJ, HFONT,
    PAINTSTRUCT, TRANSPARENT, WHITE_BRUSH, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, OUT_DEFAULT_PRECIS, PS_SOLID,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER: usize = 1;
const REMINDER_TIMER: usize = 2;
const COLLAPSED: (i32, i32) = (360, 64);
const EXPANDED: (i32, i32) = (700, 520);
struct State {
    expanded: bool,
    last_cpu: Option<CpuTimes>,
    stats: Snapshot,
    history: [f32; 60],
    history_len: usize,
    process_times: Vec<(u32, u64)>,
    last_process_sample: Option<Instant>,
    reminder: Instant,
    due: bool,
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();
fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| {
        Mutex::new(State {
            expanded: false,
            last_cpu: None,
            stats: Snapshot::default(),
            history: [0.0; 60],
            history_len: 0,
            process_times: Vec::new(),
            last_process_sample: None,
            reminder: Instant::now() + Duration::from_secs(45 * 60),
            due: false,
        })
    })
}

pub fn run() -> windows::core::Result<()> {
    unsafe {
        SetLastError(ERROR_SUCCESS);
        let _instance_mutex = CreateMutexW(None, true, w!("Local\\GodspeedNotch.Instance.v3"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hInstance: instance,
            lpszClassName: w!("GodspeedNotchWindow"),
            lpfnWndProc: Some(wndproc),
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&class);
        let (sw, _) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            w!("GodspeedNotchWindow"),
            w!("Godspeed Notch"),
            WS_POPUP,
            (sw - COLLAPSED.0) / 2,
            0,
            COLLAPSED.0,
            COLLAPSED.1,
            None,
            None,
            Some(instance),
            None,
        )?;
        let region = CreateRoundRectRgn(0, -32, COLLAPSED.0, COLLAPSED.1, 64, 64);
        let _ = SetWindowRgn(hwnd, Some(region), true);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetTimer(Some(hwnd), REMINDER_TIMER, 45 * 60 * 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONUP => {
            let mut s = state().lock().unwrap();
            s.expanded = !s.expanded;
            let (w, h) = if s.expanded {
                s.last_cpu = system::cpu_times();
                EXPANDED
            } else {
                COLLAPSED
            };
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect).ok();
            let x = rect.left + (rect.right - rect.left - w) / 2;
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                0,
                w,
                h,
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            // Let the rounded top pass above the client so the visible edge is
            // flat against the screen; the lower corners remain rounded.
            let curve = if w == COLLAPSED.0 { 64 } else { 84 };
            let region = CreateRoundRectRgn(0, -curve / 2, w, h, curve, curve);
            let _ = SetWindowRgn(hwnd, Some(region), true);
            if s.expanded {
                let _ = SetTimer(Some(hwnd), TIMER, 1000, None);
                let _ = refresh(&mut s);
            } else {
                let _ = KillTimer(Some(hwnd), TIMER);
            }
            drop(s);
            let _ = InvalidateRect(Some(hwnd), None, true);
            LRESULT(0)
        }
        WM_ACTIVATE if (wparam.0 & 0xffff) == WA_INACTIVE as usize => {
            collapse(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            let mut s = state().lock().unwrap();
            if wparam.0 == REMINDER_TIMER {
                let _ = KillTimer(Some(hwnd), REMINDER_TIMER);
                s.due = true;
                drop(s);
                let _ = InvalidateRect(Some(hwnd), None, false);
            } else if s.expanded {
                let _ = refresh(&mut s);
                drop(s);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn collapse(hwnd: HWND) {
    let mut s = state().lock().unwrap();
    if !s.expanded {
        return;
    }
    s.expanded = false;
    let _ = unsafe { KillTimer(Some(hwnd), TIMER) };
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    let x = rect.left + (rect.right - rect.left - COLLAPSED.0) / 2;
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            0,
            COLLAPSED.0,
            COLLAPSED.1,
            SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
    };
    let region = unsafe { CreateRoundRectRgn(0, -32, COLLAPSED.0, COLLAPSED.1, 64, 64) };
    let _ = unsafe { SetWindowRgn(hwnd, Some(region), true) };
    drop(s);
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

fn refresh(s: &mut State) -> windows::core::Result<()> {
    let now = system::cpu_times();
    if let (Some(prev), Some(curr)) = (s.last_cpu, now) {
        let usage = system::cpu_delta(prev, curr);
        s.history[s.history_len % 60] = usage;
        s.history_len += 1;
        s.stats.cpu = Some(usage);
    }
    s.last_cpu = now;
    let elapsed = s.last_process_sample.map(|last| last.elapsed());
    s.last_process_sample = Some(Instant::now());
    let mut fresh = system::snapshot(&s.process_times, elapsed);
    s.process_times = fresh
        .processes
        .iter()
        .map(|process| (process.id, process.cpu_time_100ns))
        .collect();
    fresh.cpu = s.stats.cpu;
    s.stats = fresh;
    if Instant::now() >= s.reminder {
        s.due = true;
    }
    Ok(())
}
unsafe fn text(hdc: windows::Win32::Graphics::Gdi::HDC, x: i32, y: i32, value: &str) {
    let wide: Vec<u16> = value.encode_utf16().collect();
    let _ = TextOutW(hdc, x, y, &wide);
}
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let brush = windows::Win32::Graphics::Gdi::CreateSolidBrush(COLORREF(0x001b1714));
    let _ = FillRect(hdc, &rc, brush);
    let _ = DeleteObject(HGDIOBJ(brush.0));
    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, COLORREF(0x00f7f4ef));
    let s = state().lock().unwrap();
    if !s.expanded {
        let now = chrono_free_time();
        let reminder = if s.due { "  •  WATER" } else { "" };
        text(
            hdc,
            24,
            16,
            &format!("◉   {now}                                      {reminder}"),
        );
    } else {
        text(hdc, 28, 22, "GODSPEED NOTCH");
        text(hdc, 28, 43, "THE FUTURE, DECODED.");
        text(
            hdc,
            28,
            82,
            &format!(
                "CPU     {}",
                s.stats
                    .cpu
                    .map(|v| format!("{v:.0}%"))
                    .unwrap_or_else(|| "Unavailable".into())
            ),
        );
        text(
            hdc,
            278,
            82,
            &format!(
                "MEMORY     {} / {}",
                system::fmt_bytes(s.stats.ram_used),
                system::fmt_bytes(s.stats.ram_total)
            ),
        );
        text(hdc, 28, 113, "CPU HISTORY   ·   60 SECONDS");
        for i in 0..s.history_len.min(60) {
            let v = s.history[(s.history_len.saturating_sub(60) + i) % 60];
            let height = (v * 0.65) as i32;
            let _ = windows::Win32::Graphics::Gdi::MoveToEx(hdc, 30 + i as i32 * 7, 180, None);
            let _ = windows::Win32::Graphics::Gdi::LineTo(hdc, 30 + i as i32 * 7, 180 - height);
        }
        text(hdc, 28, 207, "TOP PROCESSES BY MEMORY");
        for (i, p) in s.stats.processes.iter().enumerate() {
            text(
                hdc,
                28,
                238 + i as i32 * 31,
                &format!(
                    "{:>2}.  {:<20}  {:>7}  {:>5}",
                    i + 1,
                    p.name,
                    system::fmt_bytes(p.memory),
                    p.cpu_usage
                        .map(|value| format!("{value:.1}%"))
                        .unwrap_or_else(|| "—".into())
                ),
            );
        }
        text(
            hdc,
            28,
            414,
            "GPU · NETWORK · MEDIA · BRIGHTNESS   |   Native support pending",
        );
    }
    let _ = EndPaint(hwnd, &ps);
}
fn chrono_free_time() -> String {
    let local = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", local.wHour, local.wMinute)
}
