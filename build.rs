use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("rc.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    for root in [
        "C:\\Program Files (x86)\\Windows Kits\\10\\bin",
        "X:\\NaroLibSpace\\VSBuildTools\\SDK\\bin",
    ] {
        let r = Path::new(root);
        if let Ok(entries) = std::fs::read_dir(r) {
            let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            dirs.sort();
            dirs.reverse();
            for d in dirs {
                let cand = d.join("x64").join("rc.exe");
                if cand.exists() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/brand/whallie.ico");

    #[cfg(target_os = "windows")]
    {
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        let ico = Path::new("assets/brand/whallie.ico");
        if !ico.exists() {
            return;
        }
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let rc_path = format!("{}/whallie.rc", out_dir);
        let ico_abs = std::fs::canonicalize(ico)
            .unwrap_or_else(|_| ico.to_path_buf())
            .to_string_lossy()
            .replace('\\', "/");
        let ico_clean = ico_abs.strip_prefix("//?/").unwrap_or(&ico_abs);

        let rc_content = format!(
            r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION 1,0,0,0
PRODUCTVERSION 1,0,0,0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "NaroTech Studio\0"
      VALUE "FileDescription", "Whallie — Music & Video Player\0"
      VALUE "FileVersion", "1.0.0\0"
      VALUE "InternalName", "Whallie\0"
      VALUE "LegalCopyright", "Copyright (c) 2026 NaroTech Studio\0"
      VALUE "OriginalFilename", "Whallie.exe\0"
      VALUE "ProductName", "Whallie\0"
      VALUE "ProductVersion", "1.0.0\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#,
            ico = ico_clean
        );
        std::fs::write(&rc_path, rc_content).ok();

        if target_env == "msvc" {
            if let Some(rc_exe) = find_rc_exe() {
                let res_path = format!("{}/whallie.res", out_dir);
                if let Ok(st) = Command::new(rc_exe)
                    .args(["/nologo", &format!("/fo{}", res_path), &rc_path])
                    .status()
                {
                    if st.success() {
                        println!("cargo:rustc-link-arg={}", res_path);
                    }
                }
            }
        } else if target_env == "gnu" {
            let res_path = format!("{}/whallie_res.o", out_dir);
            let windres = if Path::new("X:/NaroLibSpace/w64devkit/bin/windres.exe").exists() {
                "X:/NaroLibSpace/w64devkit/bin/windres.exe"
            } else {
                "windres"
            };
            if let Ok(st) = Command::new(windres)
                .args(["-i", &rc_path, "-o", &res_path, "-O", "coff"])
                .status()
            {
                if st.success() {
                    println!("cargo:rustc-link-arg={}", res_path);
                }
            }
        }
    }
}
