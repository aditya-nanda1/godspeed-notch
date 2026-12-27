use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("godspeed_icon.ico");
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");

    let rc_content = format!(
        "1 ICON \"{}\"\n1 VERSIONINFO\nFILEVERSION 0,1,0,0\nPRODUCTVERSION 0,1,0,0\nFILEFLAGSMASK 0x3fL\nFILEFLAGS 0x0L\nFILEOS 0x40004L\nFILETYPE 0x1L\nFILESUBTYPE 0x0L\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904b0\"\n    BEGIN\n      VALUE \"CompanyName\", \"Godspeed\"\n      VALUE \"FileDescription\", \"Godspeed Notch\"\n      VALUE \"FileVersion\", \"0.1.0.0\"\n      VALUE \"InternalName\", \"godspeed-notch\"\n      VALUE \"OriginalFilename\", \"godspeed-notch.exe\"\n      VALUE \"ProductName\", \"Godspeed Notch\"\n      VALUE \"ProductVersion\", \"0.1.0.0\"\n    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n",
        ico_path.display().to_string().replace('\\', "\\\\")
    );
    let mut f = File::create(&rc_path).unwrap();
    f.write_all(rc_content.as_bytes()).unwrap();

    let rc_exe = r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe";
    if std::path::Path::new(rc_exe).exists() {
        let status = Command::new(rc_exe)
            .args([
                "/nologo",
                "/fo",
                res_path.to_str().unwrap(),
                rc_path.to_str().unwrap(),
            ])
            .status()
            .expect("failed to invoke rc.exe");
        if status.success() {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/godspeed_icon.ico");
}
