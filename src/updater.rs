use serde::Deserialize;
use std::env;
use std::ffi::c_void;
use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_FLAG_SECURE,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_APP_UPDATE_STATUS: u32 = WM_APP + 21;
const DEFAULT_REPO: &str = "godspeed-notch/godspeed-notch";

#[derive(Clone, Debug, Default)]
pub struct UpdateStatus {
    pub checking: bool,
    pub message: String,
    pub download_url: Option<String>,
    pub latest_tag: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn check_for_updates_async(hwnd: HWND, state: Arc<Mutex<UpdateStatus>>) {
    {
        let mut g = state.lock().unwrap();
        if g.checking {
            return;
        }
        g.checking = true;
        g.message = "Checking GitHub releases...".into();
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let res = fetch_latest_release(DEFAULT_REPO);
        {
            let mut g = state.lock().unwrap();
            g.checking = false;
            match res {
                Ok(rel) => {
                    let cur = env!("CARGO_PKG_VERSION");
                    let tag = rel.tag_name.trim_start_matches('v');
                    if is_newer_version(tag, cur) {
                        let url = rel
                            .assets
                            .iter()
                            .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
                            .map(|a| a.browser_download_url.clone());
                        g.latest_tag = Some(rel.tag_name.clone());
                        g.download_url = url;
                        g.message = format!("Update {} available", rel.tag_name);
                    } else {
                        g.latest_tag = Some(rel.tag_name);
                        g.download_url = None;
                        g.message = format!("Up to date (v{cur})");
                    }
                }
                Err(e) => {
                    g.message = e;
                }
            }
        }
        // SAFETY: Posts update-status notification to our main window handle.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_APP_UPDATE_STATUS,
                Default::default(),
                Default::default(),
            );
        }
    });
}

pub fn download_and_apply_async(hwnd: HWND, state: Arc<Mutex<UpdateStatus>>, url: String) {
    {
        let mut g = state.lock().unwrap();
        if g.checking {
            return;
        }
        g.checking = true;
        g.message = "Downloading update...".into();
    }
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let res = download_and_stage(&url);
        {
            let mut g = state.lock().unwrap();
            g.checking = false;
            match res {
                Ok(()) => g.message = "Update staged — restarting...".into(),
                Err(e) => g.message = e,
            }
        }
        // SAFETY: Posts update-status notification to our main window handle.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_APP_UPDATE_STATUS,
                Default::default(),
                Default::default(),
            );
        }
    });
}

fn fetch_latest_release(repo: &str) -> Result<GhRelease, String> {
    let path = format!("/repos/{repo}/releases/latest");
    let body = http_get_bytes("api.github.com", &path)?;
    serde_json::from_slice::<GhRelease>(&body).map_err(|e| format!("Release JSON error: {e}"))
}

fn download_and_stage(url: &str) -> Result<(), String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| "Unsupported update URL".to_string())?;
    let (host, path) = rest
        .split_once('/')
        .ok_or_else(|| "Malformed update URL".to_string())?;
    let bytes = http_get_bytes(host, &format!("/{path}"))?;
    if bytes.len() < 32_768 {
        return Err("Downloaded update too small".into());
    }
    let cur_exe = env::current_exe().map_err(|e| e.to_string())?;
    let new_exe = cur_exe.with_extension("exe.new");
    fs::write(&new_exe, &bytes).map_err(|e| e.to_string())?;

    let script = env::temp_dir().join("godspeed_update.cmd");
    let cmd_body = format!(
        "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmove /y \"{}\" \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
        new_exe.display(),
        cur_exe.display(),
        cur_exe.display()
    );
    fs::write(&script, cmd_body).map_err(|e| e.to_string())?;
    Command::new("cmd")
        .args(["/C", script.to_str().unwrap_or("")])
        .spawn()
        .map_err(|e| e.to_string())?;
    std::process::exit(0);
}

fn http_get_bytes(host: &str, path: &str) -> Result<Vec<u8>, String> {
    // SAFETY: Uses WinHTTP session/connect/request handles and closes every handle before returning.
    unsafe {
        let session = WinHttpOpen(
            w!("GodspeedNotch/0.1.0"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            None,
            None,
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let host_w = HSTRING::from(host);
        let connect = WinHttpConnect(session, &host_w, 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpConnect failed".into());
        }
        let path_w = HSTRING::from(path);
        let request = WinHttpOpenRequest(
            connect,
            w!("GET"),
            &path_w,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("WinHttpOpenRequest failed".into());
        }

        let headers = w!("Accept: application/vnd.github+json\r\n");
        let send_ok = WinHttpSendRequest(request, Some(headers.as_wide()), None, 0, 0, 0);
        let recv_ok =
            send_ok.is_ok() && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();
        let mut out = Vec::new();
        if recv_ok {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut buf = vec![0u8; avail as usize];
                let mut read = 0u32;
                if WinHttpReadData(request, buf.as_mut_ptr().cast::<c_void>(), avail, &mut read)
                    .is_err()
                    || read == 0
                {
                    break;
                }
                out.extend_from_slice(&buf[..read as usize]);
                if out.len() > 32 * 1024 * 1024 {
                    break;
                }
            }
        }
        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        if !recv_ok || out.is_empty() {
            return Err("GitHub release check failed".into());
        }
        Ok(out)
    }
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut p = s.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
        (
            p.next().unwrap_or(0),
            p.next().unwrap_or(0),
            p.next().unwrap_or(0),
        )
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.0.9", "0.1.0"));
    }
}
