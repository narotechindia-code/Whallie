use serde::{Deserialize, Serialize};
use std::path::Path;

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "aiff", "aif", "alac", "ape", "wv",
    "mka",
];

pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "webm", "mpeg", "mpg", "flv", "ts", "m2ts", "m4v", "3gp",
    "ogv", "vob",
];

pub const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt"];
pub const PLAYLIST_EXTENSIONS: &[&str] = &["m3u", "m3u8", "pls"];

pub fn classify_extension(path: &Path) -> Option<MediaType> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        Some(MediaType::Audio)
    } else if VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        Some(MediaType::Video)
    } else {
        None
    }
}

pub fn is_stream_url(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("rtsp://")
        || lower.starts_with("rtmp://")
        || lower.starts_with("mms://")
        || lower.starts_with("udp://")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaType {
    Audio,
    Video,
}

impl MediaType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
    pub fn from_db(s: &str) -> Self {
        if s.eq_ignore_ascii_case("video") {
            Self::Video
        } else {
            Self::Audio
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Audio => "Music",
            Self::Video => "Video",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: i64,
    pub path: String,
    pub file_name: String,
    pub media_type: MediaType,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: Option<i32>,
    pub track_no: Option<i32>,
    pub duration_secs: f64,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub bitrate: u32,
    pub format: String,
    pub modified_at: i64,
    pub added_at: i64,
    pub last_played_at: Option<i64>,
    pub play_count: i64,
    pub resume_pos: f64,
    pub artwork_hash: Option<String>,
    pub accent_rgb: Option<[u8; 3]>,
    pub unavailable: bool,
}

impl MediaItem {
    pub fn display_title(&self) -> &str {
        if !self.title.trim().is_empty() {
            &self.title
        } else {
            &self.file_name
        }
    }

    pub fn display_artist(&self) -> &str {
        if !self.artist.trim().is_empty() {
            &self.artist
        } else if self.media_type == MediaType::Video {
            if self.width > 0 && self.height > 0 {
                "Local Video"
            } else {
                "Video File"
            }
        } else {
            "Unknown Artist"
        }
    }

    pub fn display_album(&self) -> &str {
        if !self.album.trim().is_empty() {
            &self.album
        } else {
            "Unknown Album"
        }
    }

    pub fn resolution_label(&self) -> Option<String> {
        if self.width > 0 && self.height > 0 {
            Some(format!("{}×{}", self.width, self.height))
        } else {
            None
        }
    }

    pub fn synthetic_stream(url: &str) -> Self {
        let name = url
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Network Stream")
            .to_string();
        Self {
            id: -1,
            path: url.to_string(),
            file_name: name.clone(),
            media_type: MediaType::Video,
            title: name,
            artist: "Network Stream".to_string(),
            album: String::new(),
            album_artist: String::new(),
            genre: String::new(),
            year: None,
            track_no: None,
            duration_secs: 0.0,
            file_size: 0,
            width: 0,
            height: 0,
            codec: String::new(),
            bitrate: 0,
            format: "STREAM".to_string(),
            modified_at: 0,
            added_at: chrono::Utc::now().timestamp(),
            last_played_at: None,
            play_count: 0,
            resume_pos: 0.0,
            artwork_hash: None,
            accent_rgb: None,
            unavailable: false,
        }
    }

    pub fn from_ad_hoc_path(path: &Path) -> Self {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name.clone());
        let format = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_uppercase())
            .unwrap_or_default();
        let meta = std::fs::metadata(path).ok();
        let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_at = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let media_type = classify_extension(path).unwrap_or(MediaType::Video);
        Self {
            id: -1,
            path: path.to_string_lossy().to_string(),
            file_name,
            media_type,
            title: stem,
            artist: String::new(),
            album: String::new(),
            album_artist: String::new(),
            genre: String::new(),
            year: None,
            track_no: None,
            duration_secs: 0.0,
            file_size,
            width: 0,
            height: 0,
            codec: String::new(),
            bitrate: 0,
            format,
            modified_at,
            added_at: chrono::Utc::now().timestamp(),
            last_played_at: None,
            play_count: 0,
            resume_pos: 0.0,
            artwork_hash: None,
            accent_rgb: None,
            unavailable: !path.exists(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FolderKind {
    Music,
    Video,
    Mixed,
}

impl FolderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Video => "video",
            Self::Mixed => "mixed",
        }
    }
    pub fn from_db(s: &str) -> Self {
        match s {
            "music" => Self::Music,
            "video" => Self::Video,
            _ => Self::Mixed,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Video => "Video",
            Self::Mixed => "Music & Video",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderEntry {
    pub id: i64,
    pub path: String,
    pub kind: FolderKind,
    pub added_at: i64,
    pub last_scan_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub item_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppSection {
    Home,
    Music,
    Video,
    Playlists,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettingsTab {
    Appearance,
    Playback,
    Audio,
    Video,
    Visualizer,
    Ambience,
    Shortcuts,
    Library,
    Subtitles,
    Advanced,
    About,
}

impl SettingsTab {
    pub const ALL: &'static [SettingsTab] = &[
        SettingsTab::Appearance,
        SettingsTab::Playback,
        SettingsTab::Audio,
        SettingsTab::Video,
        SettingsTab::Visualizer,
        SettingsTab::Ambience,
        SettingsTab::Shortcuts,
        SettingsTab::Library,
        SettingsTab::Subtitles,
        SettingsTab::Advanced,
        SettingsTab::About,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Playback => "Playback",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Visualizer => "Visualizer",
            Self::Ambience => "Ambience",
            Self::Shortcuts => "Shortcuts",
            Self::Library => "Library",
            Self::Subtitles => "Subtitles",
            Self::Advanced => "Advanced",
            Self::About => "About",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(&self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::All => "Repeat All",
            Self::One => "Repeat One",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortBy {
    Name,
    DateAdded,
    ModifiedDate,
    Duration,
    FileType,
    Artist,
}

impl SortBy {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::DateAdded => "Date Added",
            Self::ModifiedDate => "Modified",
            Self::Duration => "Duration",
            Self::FileType => "Type",
            Self::Artist => "Artist",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Grid,
    List,
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentChoice {
    WhallieBlue,
    AuroraTeal,
    IrisViolet,
    RoseCoral,
    AmberGold,
    EmeraldMint,
}

impl AccentChoice {
    pub const ALL: &'static [AccentChoice] = &[
        AccentChoice::WhallieBlue,
        AccentChoice::AuroraTeal,
        AccentChoice::IrisViolet,
        AccentChoice::RoseCoral,
        AccentChoice::AmberGold,
        AccentChoice::EmeraldMint,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::WhallieBlue => "Sapphire",
            Self::AuroraTeal => "Aurora",
            Self::IrisViolet => "Iris",
            Self::RoseCoral => "Coral",
            Self::AmberGold => "Amber",
            Self::EmeraldMint => "Mint",
        }
    }

    pub fn rgb(&self) -> [u8; 3] {
        match self {
            Self::WhallieBlue => [45, 132, 255],
            Self::AuroraTeal => [48, 212, 200],
            Self::IrisViolet => [146, 118, 255],
            Self::RoseCoral => [255, 102, 128],
            Self::AmberGold => [246, 178, 66],
            Self::EmeraldMint => [56, 209, 140],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VisualizerStyle {
    AuroraWave,
    SpectrumBars,
    Circular,
    SoundWave,
}

impl VisualizerStyle {
    pub const ALL: &'static [VisualizerStyle] = &[
        VisualizerStyle::AuroraWave,
        VisualizerStyle::SpectrumBars,
        VisualizerStyle::Circular,
        VisualizerStyle::SoundWave,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::AuroraWave => "Aurora Wave",
            Self::SpectrumBars => "Spectrum Bars",
            Self::Circular => "Circular",
            Self::SoundWave => "Sound Wave",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuroraPalette {
    Boreal,
    MidnightOcean,
    SolarFlare,
    DeepSpace,
    SakuraGlass,
    ForestMist,
}

impl AuroraPalette {
    pub const ALL: &'static [AuroraPalette] = &[
        AuroraPalette::Boreal,
        AuroraPalette::MidnightOcean,
        AuroraPalette::SolarFlare,
        AuroraPalette::DeepSpace,
        AuroraPalette::SakuraGlass,
        AuroraPalette::ForestMist,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Boreal => "Boreal",
            Self::MidnightOcean => "Midnight Ocean",
            Self::SolarFlare => "Solar Flare",
            Self::DeepSpace => "Deep Space",
            Self::SakuraGlass => "Sakura Glass",
            Self::ForestMist => "Forest Mist",
        }
    }

    pub fn colors(&self) -> [[f32; 3]; 4] {
        match self {
            Self::Boreal => [
                [0.10, 0.72, 0.98],
                [0.22, 0.92, 0.70],
                [0.36, 0.42, 0.98],
                [0.62, 0.28, 0.95],
            ],
            Self::MidnightOcean => [
                [0.06, 0.36, 0.96],
                [0.12, 0.72, 0.96],
                [0.06, 0.88, 0.82],
                [0.18, 0.22, 0.72],
            ],
            Self::SolarFlare => [
                [1.00, 0.42, 0.28],
                [1.00, 0.68, 0.24],
                [0.95, 0.26, 0.56],
                [0.54, 0.20, 0.78],
            ],
            Self::DeepSpace => [
                [0.34, 0.24, 0.98],
                [0.14, 0.56, 0.98],
                [0.72, 0.22, 0.92],
                [0.08, 0.82, 0.90],
            ],
            Self::SakuraGlass => [
                [1.00, 0.52, 0.70],
                [0.74, 0.50, 0.98],
                [0.42, 0.76, 1.00],
                [1.00, 0.72, 0.82],
            ],
            Self::ForestMist => [
                [0.14, 0.82, 0.56],
                [0.42, 0.94, 0.68],
                [0.12, 0.60, 0.78],
                [0.20, 0.48, 0.42],
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AmbienceMode {
    Disabled,
    Both,
    VisualOnly,
    AudioOnly,
}

impl AmbienceMode {
    pub fn visual_active(&self) -> bool {
        matches!(self, Self::Both | Self::VisualOnly)
    }
    pub fn audio_active(&self) -> bool {
        matches!(self, Self::Both | Self::AudioOnly)
    }
    pub fn is_active(&self) -> bool {
        !matches!(self, Self::Disabled)
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Disabled => "Off",
            Self::Both => "Visual + Audio",
            Self::VisualOnly => "Visual Only",
            Self::AudioOnly => "Audio Only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AmbiencePresetKind {
    Aurora,
    Calm,
    DeepSpace,
    Atmospheric,
    Cinematic,
    Custom,
}

impl AmbiencePresetKind {
    pub const ALL: &'static [AmbiencePresetKind] = &[
        AmbiencePresetKind::Aurora,
        AmbiencePresetKind::Calm,
        AmbiencePresetKind::DeepSpace,
        AmbiencePresetKind::Atmospheric,
        AmbiencePresetKind::Cinematic,
        AmbiencePresetKind::Custom,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Aurora => "Aurora",
            Self::Calm => "Calm",
            Self::DeepSpace => "Deep Space",
            Self::Atmospheric => "Atmospheric",
            Self::Cinematic => "Cinematic",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FftTapPoint {
    PostDsp,
    PreDsp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualizerConfig {
    pub enabled: bool,
    pub style: VisualizerStyle,
    pub palette: AuroraPalette,
    pub intensity: f32,
    pub amplitude: f32,
    pub speed: f32,
    pub sensitivity: f32,
    pub brightness: f32,
    pub element_count: u32,
    pub background_opacity: f32,
    pub smoothing: f32,
    pub tap_point: FftTapPoint,
}

impl Default for VisualizerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style: VisualizerStyle::AuroraWave,
            palette: AuroraPalette::Boreal,
            intensity: 0.90,
            amplitude: 1.00,
            speed: 1.00,
            sensitivity: 1.15,
            brightness: 0.95,
            element_count: 48,
            background_opacity: 0.85,
            smoothing: 0.72,
            tap_point: FftTapPoint::PostDsp,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AmbienceConfig {
    pub mode: AmbienceMode,
    pub preset: AmbiencePresetKind,
    pub enable_for_video: bool,
    pub artwork_integration: bool,
    pub bypass_all_dsp: bool,
    // Audio ambience (stereo DSP)
    pub reverb_enabled: bool,
    pub reverb_mix: f32,
    pub reverb_room_size: f32,
    pub reverb_damping: f32,
    pub spatial_enabled: bool,
    pub spatial_amount: f32,
    pub stereo_width_enabled: bool,
    pub stereo_width: f32,
    pub bass_boost_enabled: bool,
    pub bass_boost_db: f32,
    pub sound_enhance_enabled: bool,
    pub sound_enhance_amount: f32,
    // Visual ambience overrides
    pub visual_style: VisualizerStyle,
    pub visual_palette: AuroraPalette,
    pub visual_brightness: f32,
    pub visual_intensity: f32,
    pub visual_speed: f32,
}

impl Default for AmbienceConfig {
    fn default() -> Self {
        Self {
            mode: AmbienceMode::Disabled,
            preset: AmbiencePresetKind::Aurora,
            enable_for_video: false,
            artwork_integration: true,
            bypass_all_dsp: false,
            reverb_enabled: true,
            reverb_mix: 0.24,
            reverb_room_size: 0.62,
            reverb_damping: 0.45,
            spatial_enabled: true,
            spatial_amount: 0.35,
            stereo_width_enabled: true,
            stereo_width: 1.25,
            bass_boost_enabled: true,
            bass_boost_db: 2.8,
            sound_enhance_enabled: true,
            sound_enhance_amount: 0.28,
            visual_style: VisualizerStyle::AuroraWave,
            visual_palette: AuroraPalette::Boreal,
            visual_brightness: 1.0,
            visual_intensity: 1.05,
            visual_speed: 0.95,
        }
    }
}

impl AmbienceConfig {
    pub fn apply_preset(&mut self, preset: AmbiencePresetKind) {
        self.preset = preset;
        match preset {
            AmbiencePresetKind::Aurora => {
                self.reverb_enabled = true;
                self.reverb_mix = 0.24;
                self.reverb_room_size = 0.62;
                self.reverb_damping = 0.45;
                self.spatial_enabled = true;
                self.spatial_amount = 0.35;
                self.stereo_width_enabled = true;
                self.stereo_width = 1.25;
                self.bass_boost_enabled = true;
                self.bass_boost_db = 2.8;
                self.sound_enhance_enabled = true;
                self.sound_enhance_amount = 0.28;
                self.visual_style = VisualizerStyle::AuroraWave;
                self.visual_palette = AuroraPalette::Boreal;
                self.visual_brightness = 1.0;
                self.visual_intensity = 1.05;
                self.visual_speed = 0.95;
            }
            AmbiencePresetKind::Calm => {
                self.reverb_enabled = true;
                self.reverb_mix = 0.30;
                self.reverb_room_size = 0.72;
                self.reverb_damping = 0.68;
                self.spatial_enabled = true;
                self.spatial_amount = 0.28;
                self.stereo_width_enabled = true;
                self.stereo_width = 1.12;
                self.bass_boost_enabled = false;
                self.bass_boost_db = 1.0;
                self.sound_enhance_enabled = false;
                self.sound_enhance_amount = 0.10;
                self.visual_style = VisualizerStyle::AuroraWave;
                self.visual_palette = AuroraPalette::ForestMist;
                self.visual_brightness = 0.78;
                self.visual_intensity = 0.68;
                self.visual_speed = 0.55;
            }
            AmbiencePresetKind::DeepSpace => {
                self.reverb_enabled = true;
                self.reverb_mix = 0.44;
                self.reverb_room_size = 0.88;
                self.reverb_damping = 0.35;
                self.spatial_enabled = true;
                self.spatial_amount = 0.62;
                self.stereo_width_enabled = true;
                self.stereo_width = 1.48;
                self.bass_boost_enabled = true;
                self.bass_boost_db = 4.0;
                self.sound_enhance_enabled = true;
                self.sound_enhance_amount = 0.35;
                self.visual_style = VisualizerStyle::Circular;
                self.visual_palette = AuroraPalette::DeepSpace;
                self.visual_brightness = 0.92;
                self.visual_intensity = 1.25;
                self.visual_speed = 0.68;
            }
            AmbiencePresetKind::Atmospheric => {
                self.reverb_enabled = true;
                self.reverb_mix = 0.34;
                self.reverb_room_size = 0.78;
                self.reverb_damping = 0.52;
                self.spatial_enabled = true;
                self.spatial_amount = 0.48;
                self.stereo_width_enabled = true;
                self.stereo_width = 1.36;
                self.bass_boost_enabled = true;
                self.bass_boost_db = 2.0;
                self.sound_enhance_enabled = true;
                self.sound_enhance_amount = 0.24;
                self.visual_style = VisualizerStyle::AuroraWave;
                self.visual_palette = AuroraPalette::MidnightOcean;
                self.visual_brightness = 0.88;
                self.visual_intensity = 0.95;
                self.visual_speed = 0.72;
            }
            AmbiencePresetKind::Cinematic => {
                self.reverb_enabled = true;
                self.reverb_mix = 0.20;
                self.reverb_room_size = 0.66;
                self.reverb_damping = 0.48;
                self.spatial_enabled = true;
                self.spatial_amount = 0.45;
                self.stereo_width_enabled = true;
                self.stereo_width = 1.38;
                self.bass_boost_enabled = true;
                self.bass_boost_db = 4.5;
                self.sound_enhance_enabled = true;
                self.sound_enhance_amount = 0.40;
                self.visual_style = VisualizerStyle::SoundWave;
                self.visual_palette = AuroraPalette::SolarFlare;
                self.visual_brightness = 1.02;
                self.visual_intensity = 1.15;
                self.visual_speed = 1.05;
            }
            AmbiencePresetKind::Custom => {}
        }
    }
}

pub const EQ_FREQUENCIES: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqualizerConfig {
    pub enabled: bool,
    pub preset_name: String,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

impl Default for EqualizerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset_name: "Flat".to_string(),
            preamp_db: 0.0,
            bands_db: [0.0; 10],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub is_builtin: bool,
    pub preamp_db: f32,
    pub bands_db: [f32; 10],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoAdjustments {
    pub enabled: bool,
    pub brightness: f32, // -100..100
    pub contrast: f32,   // -100..100
    pub saturation: f32, // -100..100
    pub hue: f32,        // -100..100
    pub gamma: f32,      // -100..100
}

impl Default for VideoAdjustments {
    fn default() -> Self {
        Self {
            enabled: true,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            hue: 0.0,
            gamma: 0.0,
        }
    }
}

impl VideoAdjustments {
    pub fn reset(&mut self) {
        self.brightness = 0.0;
        self.contrast = 0.0;
        self.saturation = 0.0;
        self.hue = 0.0;
        self.gamma = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VideoFitMode {
    Fit,
    Original,
    Fill,
}

impl VideoFitMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Fit => "Fit to Screen",
            Self::Original => "Original Size",
            Self::Fill => "Fill Screen",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AspectRatioMode {
    Auto,
    R16x9,
    R4x3,
    R21x9,
    R16x10,
    R1x1,
}

impl AspectRatioMode {
    pub const ALL: &'static [AspectRatioMode] = &[
        AspectRatioMode::Auto,
        AspectRatioMode::R16x9,
        AspectRatioMode::R4x3,
        AspectRatioMode::R21x9,
        AspectRatioMode::R16x10,
        AspectRatioMode::R1x1,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::R16x9 => "16:9",
            Self::R4x3 => "4:3",
            Self::R21x9 => "21:9",
            Self::R16x10 => "16:10",
            Self::R1x1 => "1:1",
        }
    }

    pub fn mpv_value(&self) -> &'static str {
        match self {
            Self::Auto => "-1",
            Self::R16x9 => "16:9",
            Self::R4x3 => "4:3",
            Self::R21x9 => "21:9",
            Self::R16x10 => "16:10",
            Self::R1x1 => "1:1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HwAccelMode {
    AutoSafe,
    D3D11VA,
    Disabled,
}

impl HwAccelMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::AutoSafe => "Auto (GPU + Fallback)",
            Self::D3D11VA => "Direct3D 11 (Copy)",
            Self::Disabled => "Software Only",
        }
    }
    pub fn mpv_value(&self) -> &'static str {
        match self {
            Self::AutoSafe => "auto-copy-safe",
            Self::D3D11VA => "d3d11va-copy",
            Self::Disabled => "no",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleConfig {
    pub enabled: bool,
    pub delay_secs: f64,
    pub font_size: u32,
    pub font_family: String,
    pub color_hex: String,
    pub position_percent: u32, // 0 top .. 100 bottom
    pub preferred_lang: String,
}

impl Default for SubtitleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_secs: 0.0,
            font_size: 46,
            font_family: "Poppins".to_string(),
            color_hex: "#FFFFFF".to_string(),
            position_percent: 96,
            preferred_lang: "eng".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackEntry {
    pub id: i64,
    pub title: String,
    pub lang: String,
    pub codec: String,
    pub selected: bool,
    pub is_external: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ActiveMediaProps {
    pub width: u32,
    pub height: u32,
    pub video_codec: String,
    pub audio_codec: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub bitrate_kbps: u32,
    pub fps: f64,
    pub hwdec_current: String,
    pub file_format: String,
    pub audio_tracks: Vec<TrackEntry>,
    pub sub_tracks: Vec<TrackEntry>,
    pub video_tracks: Vec<TrackEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveEngine {
    None,
    Audio,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatus {
    Stopped,
    Loading,
    Playing,
    Paused,
    Error,
}

pub fn format_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".to_string();
    }
    let total = secs as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}
