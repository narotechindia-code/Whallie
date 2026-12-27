use crate::models::{
    AccentChoice, AmbienceConfig, AspectRatioMode, EqPreset, EqualizerConfig, HwAccelMode,
    RepeatMode, SortBy, SubtitleConfig, ThemeMode, VideoAdjustments, VideoFitMode, ViewMode,
    VisualizerConfig,
};
use crate::shortcuts::ShortcutConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_NAME: &str = "Whallie";
pub const APP_VERSION: &str = "1.0.0";
pub const APP_DEVELOPER: &str = "NaroTech Studio";

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub is_portable: bool,
    pub exe_dir: PathBuf,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub artwork_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub screenshots_dir: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
        let exe_dir = exe_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let exe_name = exe_path
            .file_name()
            .map(|s| s.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        let cli_portable = std::env::args().any(|a| a.eq_ignore_ascii_case("--portable"));
        let flag_file = exe_dir.join("portable.flag").exists();
        let name_portable = exe_name.contains("portable");
        let is_portable = cli_portable || flag_file || name_portable;

        let data_dir = if is_portable {
            exe_dir.join("data")
        } else if let Some(proj) = directories::ProjectDirs::from("com", "NaroTech Studio", "Whallie")
        {
            proj.data_dir().to_path_buf()
        } else {
            exe_dir.join("data")
        };

        let artwork_dir = data_dir.join("artwork_cache");
        let logs_dir = data_dir.join("logs");
        let screenshots_dir = data_dir.join("screenshots");
        let db_path = data_dir.join("whallie.db");

        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&artwork_dir);
        let _ = std::fs::create_dir_all(&logs_dir);
        let _ = std::fs::create_dir_all(&screenshots_dir);

        Self {
            is_portable,
            exe_dir,
            data_dir,
            db_path,
            artwork_dir,
            logs_dir,
            screenshots_dir,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    // Appearance
    pub theme_mode: ThemeMode,
    pub accent: AccentChoice,
    pub glass_intensity: f32,
    pub transparency: f32,
    pub blur_strength: f32,
    pub animations_enabled: bool,
    pub artwork_tint_enabled: bool,
    pub ui_scale: f32,
    // Playback
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub resume_playback: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub autoplay_next: bool,
    pub output_device: String, // empty = system default
    // Library
    pub auto_scan_on_startup: bool,
    pub music_view_mode: ViewMode,
    pub video_view_mode: ViewMode,
    pub sort_by: SortBy,
    pub sort_desc: bool,
    // Video
    pub video_fit: VideoFitMode,
    pub aspect_ratio: AspectRatioMode,
    pub hw_accel: HwAccelMode,
    pub video_adjustments: VideoAdjustments,
    pub subtitles: SubtitleConfig,
    // Audio & Effects
    pub equalizer: EqualizerConfig,
    pub visualizer: VisualizerConfig,
    pub ambience: AmbienceConfig,
    // Shortcuts
    pub shortcuts: ShortcutConfig,
    // Advanced
    pub enable_file_logging: bool,
    pub remember_queue: bool,
    pub last_queue_ids: Vec<i64>,
    pub last_media_id: Option<i64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            accent: AccentChoice::WhallieBlue,
            glass_intensity: 0.78,
            transparency: 0.74,
            blur_strength: 0.72,
            animations_enabled: true,
            artwork_tint_enabled: true,
            ui_scale: 1.0,
            volume: 0.85,
            muted: false,
            speed: 1.0,
            resume_playback: true,
            shuffle: false,
            repeat: RepeatMode::Off,
            autoplay_next: true,
            output_device: String::new(),
            auto_scan_on_startup: true,
            music_view_mode: ViewMode::List,
            video_view_mode: ViewMode::Grid,
            sort_by: SortBy::DateAdded,
            sort_desc: true,
            video_fit: VideoFitMode::Fit,
            aspect_ratio: AspectRatioMode::Auto,
            hw_accel: HwAccelMode::AutoSafe,
            video_adjustments: VideoAdjustments::default(),
            subtitles: SubtitleConfig::default(),
            equalizer: EqualizerConfig::default(),
            visualizer: VisualizerConfig::default(),
            ambience: AmbienceConfig::default(),
            shortcuts: ShortcutConfig::default(),
            enable_file_logging: true,
            remember_queue: true,
            last_queue_ids: Vec::new(),
            last_media_id: None,
        }
    }
}

pub fn builtin_eq_presets() -> Vec<EqPreset> {
    vec![
        EqPreset {
            name: "Flat".into(),
            is_builtin: true,
            preamp_db: 0.0,
            bands_db: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        },
        EqPreset {
            name: "Rock".into(),
            is_builtin: true,
            preamp_db: -1.5,
            bands_db: [4.0, 3.0, 1.5, 0.0, -1.5, -0.5, 1.5, 3.0, 3.5, 4.0],
        },
        EqPreset {
            name: "Pop".into(),
            is_builtin: true,
            preamp_db: -1.0,
            bands_db: [-1.0, 1.5, 3.5, 3.5, 1.5, 0.0, -1.0, -1.0, 1.5, 2.5],
        },
        EqPreset {
            name: "Classical".into(),
            is_builtin: true,
            preamp_db: -0.5,
            bands_db: [3.0, 2.5, 1.5, 1.0, 0.0, 0.0, -0.5, 1.0, 2.5, 3.0],
        },
        EqPreset {
            name: "Jazz".into(),
            is_builtin: true,
            preamp_db: -0.5,
            bands_db: [2.5, 2.0, 1.0, 1.5, -1.0, -1.0, 0.0, 1.5, 2.5, 3.0],
        },
        EqPreset {
            name: "Electronic".into(),
            is_builtin: true,
            preamp_db: -2.0,
            bands_db: [5.0, 4.5, 2.0, 0.0, -1.5, 1.0, 2.0, 3.5, 4.5, 4.0],
        },
        EqPreset {
            name: "Bass Boost".into(),
            is_builtin: true,
            preamp_db: -2.5,
            bands_db: [6.0, 5.5, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
        },
        EqPreset {
            name: "Vocal".into(),
            is_builtin: true,
            preamp_db: -1.0,
            bands_db: [-2.0, -1.5, -0.5, 1.5, 3.5, 4.0, 3.0, 1.0, -0.5, -1.0],
        },
    ]
}
