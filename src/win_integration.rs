use std::path::{Path, PathBuf};

/// Keeps the display awake during active video playback on Windows 11.
pub fn set_keep_awake(active: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        if active {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        } else {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = active;
}

/// Synchronizes the native Windows 11 DWM title bar (dark/light mode, caption color,
/// text color, and rounded corners) to match the active Whallie theme seamlessly.
pub fn sync_window_theme_dwm(window_title: &str, is_dark: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

        let wide: Vec<u16> = OsStr::new(window_title)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd.is_null() {
            return;
        }

        // 1. Immersive dark mode flag
        let dark_val: i32 = if is_dark { 1 } else { 0 };
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark_val as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        // 2. Rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
        let corner: i32 = 2;
        DwmSetWindowAttribute(
            hwnd,
            33,
            &corner as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        // 3. Caption color (DWMWA_CAPTION_COLOR = 35, COLORREF = 0x00BBGGRR)
        let caption_color: u32 = if is_dark { 0x00202020 } else { 0x00F3F3F3 };
        DwmSetWindowAttribute(
            hwnd,
            35,
            &caption_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // 4. Text color (DWMWA_TEXT_COLOR = 36)
        let text_color: u32 = if is_dark { 0x00FFFFFF } else { 0x001A1A1A };
        DwmSetWindowAttribute(
            hwnd,
            36,
            &text_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );

        // 5. Border color (DWMWA_BORDER_COLOR = 34)
        let border_color: u32 = if is_dark { 0x00383838 } else { 0x00DCDCDC };
        DwmSetWindowAttribute(
            hwnd,
            34,
            &border_color as *const u32 as *const _,
            std::mem::size_of::<u32>() as u32,
        );
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window_title, is_dark);
    }
}

/// Searches for `libmpv-2.dll` in deterministic, trusted locations.
pub fn find_libmpv_dll(exe_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        exe_dir.join("libmpv-2.dll"),
        exe_dir.join("runtime").join("libmpv-2.dll"),
        exe_dir.join("bin").join("libmpv-2.dll"),
        PathBuf::from("X:\\NaroLibSpace\\libmpv\\libmpv-2.dll"),
    ];
    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    None
}

/// Opens a folder (or selects a file) in Windows Explorer.
pub fn reveal_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        if path.is_file() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", path.to_string_lossy()))
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer.exe")
                .arg(path)
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = path;
}

/// Lists available Windows drive roots (e.g., C:\, D:\, X:\) for quick library browsing.
pub fn list_drives() -> Vec<PathBuf> {
    let mut drives = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for b in b'A'..=b'Z' {
            let s = format!("{}:\\", b as char);
            let p = PathBuf::from(s);
            if p.exists() {
                drives.push(p);
            }
        }
    }
    drives
}

/// Returns standard Windows user Music / Videos directories if they exist.
pub fn default_media_folders() -> Vec<(PathBuf, crate::models::FolderKind)> {
    let mut out = Vec::new();
    if let Some(ud) = directories::UserDirs::new() {
        if let Some(m) = ud.audio_dir() {
            if m.exists() {
                out.push((m.to_path_buf(), crate::models::FolderKind::Music));
            }
        }
        if let Some(v) = ud.video_dir() {
            if v.exists() {
                out.push((v.to_path_buf(), crate::models::FolderKind::Video));
            }
        }
    }
    out
}

/// Detects whether Windows prefers dark mode via registry query.
pub fn system_prefers_dark() -> bool {
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("reg")
            .args([
                "query",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.contains("0x1") {
                return false;
            }
        }
    }
    true
}
