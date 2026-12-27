use crate::persistence::{data_dir, set_startup_enabled, set_startup_enabled_for};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use windows::core::{w, Interface, HSTRING};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONQUESTION, MB_YESNO};

const UNINSTALL_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\GodspeedNotch";

pub fn install_dir() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Programs").join("GodspeedNotch"))
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Godspeed Notch.lnk")
    })
}

pub fn handle_cli_if_present() -> Option<i32> {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("--install")) {
        return Some(match perform_install() {
            Ok(()) => 0,
            Err(_) => 1,
        });
    }
    if args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall")) {
        return Some(match perform_uninstall() {
            Ok(()) => 0,
            Err(_) => 1,
        });
    }
    None
}

pub fn perform_install() -> Result<(), String> {
    // SAFETY: Standard STA COM init for IShellLinkW shortcut creation.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let src = env::current_exe().map_err(|e| e.to_string())?;
    let dir = install_dir().ok_or("LOCALAPPDATA not set")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dst = dir.join("godspeed-notch.exe");
    if src != dst {
        fs::copy(&src, &dst).map_err(|e| e.to_string())?;
    }

    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = create_shortcut(&dst, &lnk);
    }
    write_uninstall_entry(&dst);
    let _ = set_startup_enabled_for(true, Some(&dst));
    Ok(())
}

pub fn perform_uninstall() -> Result<(), String> {
    let _ = set_startup_enabled(false);
    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    delete_uninstall_entry();

    // Ask before deleting user data
    if let Some(ddir) = data_dir() {
        if ddir.exists() {
            // SAFETY: Displays a native Yes/No confirmation dialog before deleting user data.
            let resp = unsafe {
                MessageBoxW(
                    None,
                    w!("Remove Godspeed Notch saved data and settings from %APPDATA%\\GodspeedNotch?"),
                    w!("Uninstall Godspeed Notch"),
                    MB_YESNO | MB_ICONQUESTION,
                )
            };
            if resp == IDYES {
                let _ = fs::remove_dir_all(ddir);
            }
        }
    }

    if let Some(dir) = install_dir() {
        let _ = fs::remove_dir_all(dir);
    }
    Ok(())
}

fn create_shortcut(target: &Path, shortcut: &Path) -> windows::core::Result<()> {
    if let Some(parent) = shortcut.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // SAFETY: Creates ShellLink COM object, configures target/working dir, and saves via IPersistFile.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let tgt = HSTRING::from(target.as_os_str());
        link.SetPath(&tgt)?;
        if let Some(wd) = target.parent() {
            let wds = HSTRING::from(wd.as_os_str());
            link.SetWorkingDirectory(&wds)?;
        }
        link.SetDescription(w!("Godspeed Notch"))?;
        link.SetIconLocation(&tgt, 0)?;
        let pf: IPersistFile = link.cast()?;
        let lnk_h = HSTRING::from(shortcut.as_os_str());
        pf.Save(&lnk_h, true)?;
    }
    Ok(())
}

fn write_uninstall_entry(exe: &Path) {
    // SAFETY: Writes per-user Installed Apps entry under HKCU\...\Uninstall\GodspeedNotch.
    unsafe {
        let mut hkey = HKEY::default();
        let subkey = HSTRING::from(UNINSTALL_KEY);
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &subkey,
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        ) != ERROR_SUCCESS
        {
            return;
        }
        let set_sz = |name: &str, val: &str| {
            let n = HSTRING::from(name);
            let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
            let _ = RegSetValueExW(hkey, &n, Some(0), REG_SZ, Some(bytes));
        };
        let exe_str = exe.display().to_string();
        set_sz("DisplayName", "Godspeed Notch");
        set_sz("DisplayVersion", "0.1.0");
        set_sz("Publisher", "Godspeed");
        set_sz("DisplayIcon", &format!("{exe_str},0"));
        set_sz("UninstallString", &format!("\"{exe_str}\" --uninstall"));
        let one: u32 = 1;
        let bytes = std::slice::from_raw_parts((&one as *const u32).cast::<u8>(), 4);
        let _ = RegSetValueExW(hkey, w!("NoModify"), Some(0), REG_DWORD, Some(bytes));
        let _ = RegSetValueExW(hkey, w!("NoRepair"), Some(0), REG_DWORD, Some(bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn delete_uninstall_entry() {
    // SAFETY: Deletes our per-user Uninstall registry key.
    unsafe {
        let subkey = HSTRING::from(UNINSTALL_KEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &subkey);
    }
}
