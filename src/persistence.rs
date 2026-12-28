use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::HSTRING;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY, REG_SZ,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub const SCHEMA_VERSION: u32 = 1;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const STARTUP_APPROVED_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const APP_VALUE_NAME: &str = "GodspeedNotch";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsData {
    pub water_goal_ml: u32,
    pub water_interval_mins: u32,
    pub break_interval_mins: u32,
    pub reduce_effects: bool,
    pub monitor_name: Option<String>,
    pub start_with_windows: bool,
    #[serde(default)]
    pub startup_initialized: bool,
    #[serde(default)]
    pub water_show_history: bool,
    #[serde(default)]
    pub theme_id: u8,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            water_goal_ml: 2000,
            water_interval_mins: 45,
            break_interval_mins: 60,
            reduce_effects: false,
            monitor_name: None,
            start_with_windows: true,
            startup_initialized: false,
            water_show_history: false,
            theme_id: 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterDay {
    pub date: String,
    pub consumed_ml: u32,
    pub goal_ml: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterData {
    pub date_key: String,
    pub consumed_ml: u32,
    pub undo_stack: Vec<u32>,
    pub history: Vec<WaterDay>,
}

impl WaterData {
    pub fn new(today: String) -> Self {
        Self {
            date_key: today,
            consumed_ml: 0,
            undo_stack: Vec::new(),
            history: Vec::new(),
        }
    }

    pub fn rollover_if_needed(&mut self, today: &str, goal_ml: u32) -> bool {
        if self.date_key == today {
            return false;
        }
        self.history.push(WaterDay {
            date: self.date_key.clone(),
            consumed_ml: self.consumed_ml,
            goal_ml,
        });
        if self.history.len() > 7 {
            let drain = self.history.len() - 7;
            self.history.drain(0..drain);
        }
        self.date_key = today.to_string();
        self.consumed_ml = 0;
        self.undo_stack.clear();
        true
    }

    pub fn add(&mut self, ml: u32) {
        self.consumed_ml = self.consumed_ml.saturating_add(ml);
        self.undo_stack.push(ml);
    }

    pub fn undo(&mut self) -> bool {
        if let Some(last) = self.undo_stack.pop() {
            self.consumed_ml = self.consumed_ml.saturating_sub(last);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FocusPhase {
    #[default]
    Work,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FocusPreset {
    #[default]
    Classic25,
    Deep50,
    Sprint15,
}

impl FocusPreset {
    pub fn work_mins(self) -> u32 {
        match self {
            FocusPreset::Classic25 => 25,
            FocusPreset::Deep50 => 50,
            FocusPreset::Sprint15 => 15,
        }
    }

    pub fn break_mins(self) -> u32 {
        match self {
            FocusPreset::Classic25 => 5,
            FocusPreset::Deep50 => 10,
            FocusPreset::Sprint15 => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FocusPreset::Classic25 => "25/5",
            FocusPreset::Deep50 => "50/10",
            FocusPreset::Sprint15 => "15/3",
        }
    }

    pub fn next(self) -> Self {
        match self {
            FocusPreset::Classic25 => FocusPreset::Deep50,
            FocusPreset::Deep50 => FocusPreset::Sprint15,
            FocusPreset::Sprint15 => FocusPreset::Classic25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusData {
    pub phase: FocusPhase,
    pub running: bool,
    pub end_epoch_ms: Option<u64>,
    pub remaining_secs: u32,
    pub completed_alert_pending: bool,
    #[serde(default)]
    pub preset: FocusPreset,
    #[serde(default)]
    pub sessions_today: u32,
    #[serde(default)]
    pub minutes_today: u32,
    #[serde(default)]
    pub date_key: String,
}

impl Default for FocusData {
    fn default() -> Self {
        Self {
            phase: FocusPhase::Work,
            running: false,
            end_epoch_ms: None,
            remaining_secs: 25 * 60,
            completed_alert_pending: false,
            preset: FocusPreset::Classic25,
            sessions_today: 0,
            minutes_today: 0,
            date_key: String::new(),
        }
    }
}

impl FocusData {
    pub fn phase_duration_secs_for(phase: FocusPhase, preset: FocusPreset) -> u32 {
        match phase {
            FocusPhase::Work => preset.work_mins() * 60,
            FocusPhase::Break => preset.break_mins() * 60,
        }
    }

    pub fn current_phase_duration_secs(&self) -> u32 {
        Self::phase_duration_secs_for(self.phase, self.preset)
    }

    pub fn cycle_preset(&mut self) {
        if self.running {
            return;
        }
        self.preset = self.preset.next();
        self.reset();
    }

    pub fn effective_remaining_secs(&self, now_ms: u64) -> u32 {
        if self.running {
            if let Some(end) = self.end_epoch_ms {
                return (end.saturating_sub(now_ms) / 1000) as u32;
            }
        }
        self.remaining_secs
    }

    pub fn start_or_resume(&mut self, now_ms: u64) {
        if self.running {
            return;
        }
        if self.remaining_secs == 0 {
            self.remaining_secs = self.current_phase_duration_secs();
        }
        self.running = true;
        self.completed_alert_pending = false;
        self.end_epoch_ms = Some(now_ms.saturating_add(u64::from(self.remaining_secs) * 1000));
    }

    pub fn pause(&mut self, now_ms: u64) {
        if !self.running {
            return;
        }
        self.remaining_secs = self.effective_remaining_secs(now_ms);
        self.running = false;
        self.end_epoch_ms = None;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.end_epoch_ms = None;
        self.remaining_secs = self.current_phase_duration_secs();
        self.completed_alert_pending = false;
    }

    pub fn skip(&mut self) {
        self.phase = match self.phase {
            FocusPhase::Work => FocusPhase::Break,
            FocusPhase::Break => FocusPhase::Work,
        };
        self.reset();
    }

    /// Checks whether a running timer has reached zero. Returns `true` once on completion.
    pub fn poll_completion(&mut self, now_ms: u64) -> bool {
        if !self.running {
            return false;
        }
        if let Some(end) = self.end_epoch_ms {
            if now_ms >= end {
                self.running = false;
                self.end_epoch_ms = None;
                self.remaining_secs = 0;
                self.completed_alert_pending = true;
                if self.phase == FocusPhase::Work {
                    self.sessions_today = self.sessions_today.saturating_add(1);
                    self.minutes_today = self.minutes_today.saturating_add(self.preset.work_mins());
                }
                return true;
            }
        }
        false
    }

    pub fn rollover_if_needed(&mut self, today: &str) -> bool {
        if self.date_key == today {
            return false;
        }
        if !self.date_key.is_empty() {
            self.sessions_today = 0;
            self.minutes_today = 0;
        }
        self.date_key = today.to_string();
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderKind {
    Water,
    Break,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderCard {
    pub id: u64,
    pub kind: ReminderKind,
    pub title: String,
    pub body: String,
    pub created_hhmm: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomReminderRule {
    pub id: u64,
    pub title: String,
    pub interval_mins: u32,
    pub next_fire_epoch_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: u64,
    pub text: String,
    pub completed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppData {
    pub version: u32,
    pub active_slide: usize,
    pub settings: SettingsData,
    pub water: WaterData,
    pub focus: FocusData,
    pub reminders: Vec<ReminderCard>,
    pub custom_rules: Vec<CustomReminderRule>,
    pub todos: Vec<TodoItem>,
    pub next_id: u64,
}

impl AppData {
    pub fn new_with_today(today: String) -> Self {
        Self {
            version: SCHEMA_VERSION,
            active_slide: 0,
            settings: SettingsData::default(),
            water: WaterData::new(today),
            focus: FocusData::default(),
            reminders: Vec::new(),
            custom_rules: Vec::new(),
            todos: Vec::new(),
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

pub fn data_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|p| PathBuf::from(p).join("GodspeedNotch"))
}

pub fn data_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("data.json"))
}

pub fn load_from_path(path: &Path, today: &str) -> AppData {
    match fs::read_to_string(path) {
        Ok(raw) => match serde_json::from_str::<AppData>(&raw) {
            Ok(mut data) => {
                data.version = SCHEMA_VERSION;
                data.active_slide = data.active_slide.min(5);
                data.settings.water_goal_ml = data.settings.water_goal_ml.clamp(500, 6000);
                data.settings.water_interval_mins = data.settings.water_interval_mins.clamp(5, 240);
                data.settings.break_interval_mins =
                    data.settings.break_interval_mins.clamp(10, 240);
                data.water
                    .rollover_if_needed(today, data.settings.water_goal_ml);
                data.focus.rollover_if_needed(today);
                data
            }
            Err(_) => {
                // Backup damaged file; never silently overwrite user data
                let stamp = now_epoch_ms() / 1000;
                let backup = path.with_file_name(format!("data.json.corrupt.{stamp}.bak"));
                let _ = fs::copy(path, backup);
                AppData::new_with_today(today.to_string())
            }
        },
        Err(_) => AppData::new_with_today(today.to_string()),
    }
}

pub fn save_to_path(path: &Path, data: &AppData) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name("data.json.tmp");
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    {
        let mut file = File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.flush()?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn installed_exe_path() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|p| {
        PathBuf::from(p)
            .join("Programs")
            .join("GodspeedNotch")
            .join("godspeed-notch.exe")
    })
}

pub fn load_app_data() -> AppData {
    let today = local_date_key();
    let mut data = match data_path() {
        Some(path) => load_from_path(&path, &today),
        None => AppData::new_with_today(today),
    };
    if !data.settings.startup_initialized {
        let target_exe = installed_exe_path()
            .filter(|p| p.exists())
            .or_else(|| env::current_exe().ok());
        let _ = set_startup_enabled_for(true, target_exe.as_deref());
        data.settings.startup_initialized = true;
        data.settings.start_with_windows = is_startup_enabled();
        save_app_data(&data);
    } else {
        data.settings.start_with_windows = is_startup_enabled();
    }
    data
}

pub fn save_app_data(data: &AppData) {
    if let Some(path) = data_path() {
        let _ = save_to_path(&path, data);
    }
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn local_date_key() -> String {
    // SAFETY: `GetLocalTime` writes to a stack `SYSTEMTIME`.
    let lt = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", lt.wYear, lt.wMonth, lt.wDay)
}

pub fn is_startup_enabled() -> bool {
    // SAFETY: Opens HKCU Run and StartupApproved\Run keys read-only and closes handles immediately.
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = HSTRING::from(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, Some(0), KEY_READ, &mut hkey) != ERROR_SUCCESS
        {
            return false;
        }
        let value_name = HSTRING::from(APP_VALUE_NAME);
        let run_exists =
            RegQueryValueExW(hkey, &value_name, None, None, None, None) == ERROR_SUCCESS;
        let _ = RegCloseKey(hkey);
        if !run_exists {
            return false;
        }

        // Respect Task Manager Startup tab disable state (StartupApproved\Run byte 0 != 0x02/0x06)
        let mut h_app = HKEY::default();
        let app_sub = HSTRING::from(STARTUP_APPROVED_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &app_sub, Some(0), KEY_READ, &mut h_app)
            == ERROR_SUCCESS
        {
            let mut buf = [0u8; 12];
            let mut sz = buf.len() as u32;
            let mut reg_ty = REG_BINARY;
            let st = RegQueryValueExW(
                h_app,
                &value_name,
                None,
                Some(&mut reg_ty),
                Some(buf.as_mut_ptr()),
                Some(&mut sz),
            );
            let _ = RegCloseKey(h_app);
            if st == ERROR_SUCCESS && sz >= 1 && (buf[0] & 0x01) != 0 {
                return false;
            }
        }
        true
    }
}

pub fn set_startup_enabled(enable: bool) -> bool {
    let target = installed_exe_path()
        .filter(|p| p.exists())
        .or_else(|| env::current_exe().ok());
    set_startup_enabled_for(enable, target.as_deref())
}

pub fn set_startup_enabled_for(enable: bool, exe_path: Option<&Path>) -> bool {
    // SAFETY: Opens HKCU Run key with write access, sets or deletes our app value, and closes handle.
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = HSTRING::from(RUN_KEY);
        if RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, Some(0), KEY_WRITE, &mut hkey) != ERROR_SUCCESS
        {
            return false;
        }
        let value_name = HSTRING::from(APP_VALUE_NAME);
        let ok = if enable {
            if let Some(exe_path) = exe_path {
                let quoted = format!("\"{}\"", exe_path.display());
                let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
                let set_ok = RegSetValueExW(hkey, &value_name, Some(0), REG_SZ, Some(bytes))
                    == ERROR_SUCCESS;
                if set_ok {
                    // Clear any Task Manager disabled state when explicitly re-enabled
                    let mut h_app = HKEY::default();
                    let app_sub = HSTRING::from(STARTUP_APPROVED_KEY);
                    if RegOpenKeyExW(HKEY_CURRENT_USER, &app_sub, Some(0), KEY_WRITE, &mut h_app)
                        == ERROR_SUCCESS
                    {
                        let _ = RegDeleteValueW(h_app, &value_name);
                        let _ = RegCloseKey(h_app);
                    }
                }
                set_ok
            } else {
                false
            }
        } else {
            let status = RegDeleteValueW(hkey, &value_name);
            status == ERROR_SUCCESS || status.0 == 2
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::{load_from_path, save_to_path, AppData, FocusData, FocusPhase, WaterData};
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("godspeed_test_{name}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn water_undo_never_goes_negative() {
        let mut w = WaterData::new("2026-12-27".into());
        assert!(!w.undo());
        assert_eq!(w.consumed_ml, 0);
        w.add(250);
        w.add(500);
        assert_eq!(w.consumed_ml, 750);
        assert!(w.undo());
        assert_eq!(w.consumed_ml, 250);
        assert!(w.undo());
        assert_eq!(w.consumed_ml, 0);
        assert!(!w.undo());
        assert_eq!(w.consumed_ml, 0);
    }

    #[test]
    fn water_rollover_keeps_seven_days_history() {
        let mut w = WaterData::new("2026-12-20".into());
        for day in 21..=29 {
            w.add(1000);
            let next = format!("2026-12-{day:02}");
            assert!(w.rollover_if_needed(&next, 2000));
            assert_eq!(w.consumed_ml, 0);
        }
        assert_eq!(w.history.len(), 7);
        assert_eq!(w.history.first().unwrap().date, "2026-12-22");
        assert_eq!(w.history.last().unwrap().date, "2026-12-28");
    }

    #[test]
    fn focus_timer_survives_sleep_via_end_epoch() {
        let mut f = FocusData::default();
        f.start_or_resume(1_000_000);
        assert!(f.running);
        assert_eq!(f.effective_remaining_secs(1_000_000 + 60_000), 24 * 60);
        assert!(!f.poll_completion(1_000_000 + 60_000));
        assert!(f.poll_completion(1_000_000 + 25 * 60 * 1000));
        assert!(!f.running);
        assert!(f.completed_alert_pending);
        assert_eq!(f.sessions_today, 1);
        assert_eq!(f.minutes_today, 25);
        assert!(f.rollover_if_needed("2026-12-27"));
        assert_eq!(f.sessions_today, 1);
        assert!(f.rollover_if_needed("2026-12-28"));
        assert_eq!(f.sessions_today, 0);
        assert_eq!(f.minutes_today, 0);
        f.skip();
        assert_eq!(f.phase, FocusPhase::Break);
        assert_eq!(f.remaining_secs, 5 * 60);
    }

    #[test]
    fn save_load_and_corrupt_backup() {
        let dir = temp_dir("persist");
        let path = dir.join("data.json");

        let mut data = AppData::new_with_today("2026-12-27".into());
        data.water.add(500);
        data.active_slide = 3;
        save_to_path(&path, &data).unwrap();

        let loaded = load_from_path(&path, "2026-12-27");
        assert_eq!(loaded.water.consumed_ml, 500);
        assert_eq!(loaded.active_slide, 3);

        // Write corrupt JSON and verify backup is created
        fs::write(&path, "{not valid json").unwrap();
        let recovered = load_from_path(&path, "2026-12-27");
        assert_eq!(recovered.water.consumed_ml, 0);
        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
        assert!(has_bak);

        let _ = fs::remove_dir_all(&dir);
    }
}
