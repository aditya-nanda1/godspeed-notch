use std::mem::size_of;
use windows::core::w;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug)]
pub struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

#[derive(Clone, Debug)]
pub struct SystemSnapshot {
    pub cpu_pct: Result<f32, String>,
    pub ram: Result<(u64, u64, f32), String>,
    pub disk_free_bytes: Result<u64, String>,
    pub uptime_secs: u64,
    pub battery: Result<BatteryInfo, String>,
}

impl Default for SystemSnapshot {
    fn default() -> Self {
        Self {
            cpu_pct: Err("Sampling CPU…".into()),
            ram: Err("Sampling RAM…".into()),
            disk_free_bytes: Err("Unavailable".into()),
            uptime_secs: 0,
            battery: Err("Unavailable".into()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BatteryInfo {
    pub present: bool,
    pub percent: Option<u8>,
    pub charging: bool,
    pub ac_online: bool,
}

fn filetime_u64(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub fn sample_cpu_times() -> Result<CpuTimes, String> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: `GetSystemTimes` writes three `FILETIME` structs on the stack.
    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user))
            .map_err(|e| format!("GetSystemTimes failed: {e}"))?;
    }
    Ok(CpuTimes {
        idle: filetime_u64(idle),
        kernel: filetime_u64(kernel),
        user: filetime_u64(user),
    })
}

pub fn cpu_delta(prev: CpuTimes, curr: CpuTimes) -> f32 {
    let total = curr
        .kernel
        .saturating_sub(prev.kernel)
        .saturating_add(curr.user.saturating_sub(prev.user));
    if total == 0 {
        return 0.0;
    }
    let idle = curr.idle.saturating_sub(prev.idle);
    ((100.0 * (total.saturating_sub(idle) as f64 / total as f64)) as f32).clamp(0.0, 100.0)
}

pub fn sample_memory() -> Result<(u64, u64, f32), String> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `GlobalMemoryStatusEx` writes into initialized `MEMORYSTATUSEX` with `dwLength` set.
    unsafe {
        GlobalMemoryStatusEx(&mut mem).map_err(|e| format!("GlobalMemoryStatusEx failed: {e}"))?;
    }
    let total = mem.ullTotalPhys;
    let used = total.saturating_sub(mem.ullAvailPhys);
    let pct = if total > 0 {
        (used as f64 / total as f64 * 100.0) as f32
    } else {
        0.0
    };
    Ok((used, total, pct.clamp(0.0, 100.0)))
}

pub fn sample_disk_free() -> Result<u64, String> {
    let mut free_avail = 0u64;
    // SAFETY: `GetDiskFreeSpaceExW` writes free bytes available for `C:\` into `free_avail`.
    unsafe {
        GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free_avail), None, None)
            .map_err(|e| format!("GetDiskFreeSpaceExW failed: {e}"))?;
    }
    Ok(free_avail)
}

pub fn sample_uptime_secs() -> u64 {
    // SAFETY: `GetTickCount64` returns milliseconds since system boot.
    unsafe { GetTickCount64() / 1000 }
}

pub fn sample_battery() -> Result<BatteryInfo, String> {
    let mut sps = SYSTEM_POWER_STATUS::default();
    // SAFETY: `GetSystemPowerStatus` writes power status into stack `SYSTEM_POWER_STATUS`.
    unsafe {
        GetSystemPowerStatus(&mut sps).map_err(|e| format!("GetSystemPowerStatus failed: {e}"))?;
    }
    let no_battery = (sps.BatteryFlag & 128) != 0;
    let unknown = sps.BatteryFlag == 255 || sps.BatteryLifePercent == 255;
    Ok(BatteryInfo {
        present: !no_battery && !unknown,
        percent: if !no_battery && sps.BatteryLifePercent <= 100 {
            Some(sps.BatteryLifePercent)
        } else {
            None
        },
        charging: (sps.BatteryFlag & 8) != 0,
        ac_online: sps.ACLineStatus == 1,
    })
}

pub fn fmt_gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1_073_741_824.0)
}

pub fn fmt_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}
