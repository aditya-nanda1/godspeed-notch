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
    last_step: Option<Instant>,
}

impl WheelSlideNavigator {
    pub const fn new() -> Self {
        Self {
            accum: 0,
            last_step: None,
        }
    }

    /// Accumulates mouse wheel deltas and emits at most one slide step (`-1` or `+1`)
    /// per gesture with a 220 ms cooldown.
    pub fn on_wheel(&mut self, delta: i32) -> i32 {
        let now = Instant::now();
        if let Some(last) = self.last_step {
            if now.duration_since(last).as_millis() < 220 {
                return 0;
            }
        }
        self.accum += delta;
        if self.accum >= 120 {
            self.accum = 0;
            self.last_step = Some(now);
            -1 // wheel up -> previous slide
        } else if self.accum <= -120 {
            self.accum = 0;
            self.last_step = Some(now);
            1 // wheel down -> next slide
        } else {
            0
        }
    }
}
