use std::mem::size_of;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetActiveProcessorCount, GetProcessTimes, GetSystemTimes, OpenProcess, ALL_PROCESSOR_GROUPS,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub cpu: Option<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub processes: Vec<Process>,
}

#[derive(Clone)]
pub struct Process {
    pub id: u32,
    pub name: String,
    pub memory: u64,
    pub cpu_usage: Option<f32>,
    pub cpu_time_100ns: u64,
}

#[derive(Clone, Copy)]
pub struct CpuTimes {
    idle: u64,
    kernel: u64,
    user: u64,
}

fn u64_filetime(t: windows::Win32::Foundation::FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub fn cpu_times() -> Option<CpuTimes> {
    let (mut idle, mut kernel, mut user) =
        (Default::default(), Default::default(), Default::default());
    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
    }
    Some(CpuTimes {
        idle: u64_filetime(idle),
        kernel: u64_filetime(kernel),
        user: u64_filetime(user),
    })
}

pub fn cpu_delta(previous: CpuTimes, current: CpuTimes) -> f32 {
    let total = current
        .kernel
        .saturating_sub(previous.kernel)
        .saturating_add(current.user.saturating_sub(previous.user));
    if total == 0 {
        return 0.0;
    }
    let idle = current.idle.saturating_sub(previous.idle);
    (100.0 * (total.saturating_sub(idle) as f64 / total as f64)) as f32
}

pub fn snapshot(previous: &[(u32, u64)], elapsed: Option<Duration>) -> Snapshot {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let (ram_used, ram_total) = unsafe {
        if GlobalMemoryStatusEx(&mut memory).is_ok() {
            (
                memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys),
                memory.ullTotalPhys,
            )
        } else {
            (0, 0)
        }
    };
    let mut processes = Vec::new();
    unsafe {
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                    let handle: Result<HANDLE, _> = OpenProcess(
                        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                        false,
                        entry.th32ProcessID,
                    );
                    if let Ok(handle) = handle {
                        let mut counters = PROCESS_MEMORY_COUNTERS {
                            cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                            ..Default::default()
                        };
                        if GetProcessMemoryInfo(
                            handle,
                            &mut counters,
                            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                        )
                        .is_ok()
                        {
                            let (mut created, mut exited, mut kernel, mut user) = (
                                Default::default(),
                                Default::default(),
                                Default::default(),
                                Default::default(),
                            );
                            let cpu_time_100ns = if GetProcessTimes(
                                handle,
                                &mut created,
                                &mut exited,
                                &mut kernel,
                                &mut user,
                            )
                            .is_ok()
                            {
                                u64_filetime(kernel).saturating_add(u64_filetime(user))
                            } else {
                                0
                            };
                            let old = previous
                                .iter()
                                .find(|(id, _)| *id == entry.th32ProcessID)
                                .map(|(_, t)| *t);
                            let cpu_usage = elapsed.and_then(|duration| {
                                let old = old?;
                                let wall_100ns = (duration.as_nanos() / 100) as f64;
                                let processors =
                                    GetActiveProcessorCount(ALL_PROCESSOR_GROUPS).max(1) as f64;
                                if wall_100ns <= 0.0 {
                                    return None;
                                }
                                Some(
                                    (cpu_time_100ns.saturating_sub(old) as f64
                                        / wall_100ns
                                        / processors
                                        * 100.0) as f32,
                                )
                            });
                            processes.push(Process {
                                id: entry.th32ProcessID,
                                name,
                                memory: counters.WorkingSetSize as u64,
                                cpu_usage,
                                cpu_time_100ns,
                            });
                        }
                        let _ = CloseHandle(handle);
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
        }
    }
    processes.sort_by_key(|p| std::cmp::Reverse(p.memory));
    processes.truncate(5);
    Snapshot {
        cpu: None,
        ram_used,
        ram_total,
        processes,
    }
}

pub fn fmt_bytes(n: u64) -> String {
    if n >= 1_073_741_824 {
        format!("{:.1} GB", n as f64 / 1_073_741_824.0)
    } else {
        format!("{} MB", n / 1_048_576)
    }
}

#[cfg(test)]
mod tests {
    use super::{cpu_delta, CpuTimes};

    #[test]
    fn cpu_usage_subtracts_idle_time() {
        let before = CpuTimes {
            idle: 10,
            kernel: 100,
            user: 100,
        };
        let after = CpuTimes {
            idle: 30,
            kernel: 140,
            user: 120,
        };
        assert!((cpu_delta(before, after) - 66.666_67).abs() < 0.01);
    }

    #[test]
    fn cpu_usage_is_zero_when_counters_do_not_advance() {
        let sample = CpuTimes {
            idle: 1,
            kernel: 2,
            user: 3,
        };
        assert_eq!(cpu_delta(sample, sample), 0.0);
    }
}
