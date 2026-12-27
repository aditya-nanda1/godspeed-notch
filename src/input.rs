use std::time::Instant;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{EM_GETSEL, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowTextLengthW, GetWindowTextW, SendMessageW,
    SetWindowTextW, ES_AUTOHSCROLL, ES_LEFT, HMENU, WS_CHILD,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    Todo,
    CustomReminderTitle,
}

pub struct ImeTextField {
    edit_hwnd: Option<HWND>,
    pub active: Option<TextTarget>,
    pub text: String,
    pub caret: usize,
}

impl ImeTextField {
    pub const fn new() -> Self {
        Self {
            edit_hwnd: None,
            active: None,
            text: String::new(),
            caret: 0,
        }
    }

    pub fn focus(&mut self, parent: HWND, target: TextTarget, initial: &str) {
        if self.edit_hwnd.is_none() {
            // SAFETY: Creates a child Win32 EDIT control for native IME and clipboard support.
            let h = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("EDIT"),
                    w!(""),
                    WS_CHILD
                        | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                            (ES_LEFT | ES_AUTOHSCROLL) as u32,
                        ),
                    -2000,
                    0,
                    240,
                    24,
                    Some(parent),
                    Some(HMENU(9001 as *mut _)),
                    None,
                    None,
                )
            }
            .ok();
            self.edit_hwnd = h;
        }
        self.active = Some(target);
        self.text = initial.to_string();
        self.caret = initial.chars().count();
        if let Some(eh) = self.edit_hwnd {
            let wide = HSTRING::from(initial);
            // SAFETY: Sets text, caret, and keyboard focus on our valid child EDIT handle.
            unsafe {
                let _ = SetWindowTextW(eh, &wide);
                let len = initial.encode_utf16().count();
                let _ = SendMessageW(eh, EM_SETSEL, Some(WPARAM(len)), Some(LPARAM(len as isize)));
                let _ = SetFocus(Some(eh));
            }
        }
    }

    pub fn blur(&mut self, parent: HWND) {
        self.active = None;
        // SAFETY: Moves focus back to `parent` so the child EDIT control stops receiving input.
        unsafe {
            let _ = SetFocus(Some(parent));
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.caret = 0;
        if let Some(eh) = self.edit_hwnd {
            // SAFETY: Clears text in our valid child EDIT control.
            unsafe {
                let _ = SetWindowTextW(eh, w!(""));
            }
        }
    }

    pub fn sync_from_control(&mut self) {
        let Some(eh) = self.edit_hwnd else {
            return;
        };
        // SAFETY: Queries text length, text buffer, and selection from our valid child EDIT control.
        unsafe {
            let len = GetWindowTextLengthW(eh);
            if len <= 0 {
                self.text.clear();
                self.caret = 0;
                return;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let copied = GetWindowTextW(eh, &mut buf);
            self.text = String::from_utf16_lossy(&buf[..copied as usize]);

            let mut start: u32 = 0;
            let mut end: u32 = 0;
            let _ = SendMessageW(
                eh,
                EM_GETSEL,
                Some(WPARAM((&mut start as *mut u32) as usize)),
                Some(LPARAM((&mut end as *mut u32) as isize)),
            );
            let utf16_end = (end as usize).min(copied as usize);
            self.caret = String::from_utf16_lossy(&buf[..utf16_end]).chars().count();
        }
    }

    pub fn destroy(&mut self) {
        if let Some(eh) = self.edit_hwnd.take() {
            // SAFETY: Destroys our owned child EDIT window.
            unsafe {
                let _ = DestroyWindow(eh);
            }
        }
    }
}

pub struct WheelSlideNavigator {
    accum: i32,
    last_event: Option<Instant>,
    last_step: Option<Instant>,
    locked_dir: i32,
}

impl WheelSlideNavigator {
    pub const fn new() -> Self {
        Self {
            accum: 0,
            last_event: None,
            last_step: None,
            locked_dir: 0,
        }
    }

    /// Accumulates signed `i16` mouse/touchpad wheel deltas and emits at most one slide
    /// step (`-1` or `+1`) per gesture with direction-reversal reset and 240 ms cooldown.
    pub fn on_wheel(&mut self, delta: i32) -> i32 {
        self.on_wheel_at(delta, Instant::now())
    }

    pub fn on_wheel_at(&mut self, delta: i32, now: Instant) -> i32 {
        if delta == 0 {
            return 0;
        }
        let dir = delta.signum();

        // Reset accumulation if idle > 350ms or if the user reversed scroll direction
        if let Some(prev_ev) = self.last_event {
            if now.duration_since(prev_ev).as_millis() > 350 {
                self.accum = 0;
                self.locked_dir = 0;
            }
        }
        if self.accum != 0 && self.accum.signum() != dir {
            self.accum = 0;
        }
        if self.locked_dir != 0 && self.locked_dir != dir {
            // Reversing direction immediately unlocks the previous gesture lock
            self.locked_dir = 0;
            self.last_step = None;
        }
        self.last_event = Some(now);

        if let Some(last) = self.last_step {
            if now.duration_since(last).as_millis() < 240 && self.locked_dir == dir {
                return 0;
            }
        }

        self.accum += delta;
        if self.accum >= 120 {
            self.accum = 0;
            self.last_step = Some(now);
            self.locked_dir = dir;
            -1 // wheel up / left -> previous slide
        } else if self.accum <= -120 {
            self.accum = 0;
            self.last_step = Some(now);
            self.locked_dir = dir;
            1 // wheel down / right -> next slide
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WheelSlideNavigator;
    use std::time::{Duration, Instant};

    #[test]
    fn wheel_moves_one_slide_both_directions_and_locks_cooldown() {
        let mut nav = WheelSlideNavigator::new();
        let t0 = Instant::now();

        // Scroll forward (negative delta = down)
        assert_eq!(nav.on_wheel_at(-120, t0), 1);
        // Residual inertia within 240ms cooldown is ignored
        assert_eq!(nav.on_wheel_at(-120, t0 + Duration::from_millis(80)), 0);

        // Immediate reverse scroll (positive delta = up) unlocks and moves back
        assert_eq!(nav.on_wheel_at(120, t0 + Duration::from_millis(120)), -1);

        // Touchpad small deltas accumulate to one step
        let t1 = t0 + Duration::from_millis(600);
        assert_eq!(nav.on_wheel_at(40, t1), 0);
        assert_eq!(nav.on_wheel_at(50, t1 + Duration::from_millis(20)), 0);
        assert_eq!(nav.on_wheel_at(40, t1 + Duration::from_millis(40)), -1);
    }
}
