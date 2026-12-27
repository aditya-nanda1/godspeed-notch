use std::mem::size_of;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug)]
pub struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn filetime_u64(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub fn sample_cpu_times() -> Option<CpuTimes> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: `GetSystemTimes` writes three `FILETIME` structs on the stack.
    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
    }
    Some(CpuTimes {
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

pub fn sample_memory() -> Option<(u64, u64, f32)> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `GlobalMemoryStatusEx` writes into initialized `MEMORYSTATUSEX` with `dwLength` set.
    unsafe {
        GlobalMemoryStatusEx(&mut mem).ok()?;
    }
    let total = mem.ullTotalPhys;
    let used = total.saturating_sub(mem.ullAvailPhys);
    let pct = if total > 0 {
        (used as f64 / total as f64 * 100.0) as f32
    } else {
        0.0
    };
    Some((used, total, pct.clamp(0.0, 100.0)))
}
