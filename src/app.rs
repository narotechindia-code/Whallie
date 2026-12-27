//! Central Whallie application state & event controller.

use crate::audio_engine::{list_output_devices, AudioCmd, AudioEngine};
use crate::config::{AppPaths, AppSettings, APP_NAME};
use crate::db::Database;
use crate::diagnostics::Diagnostics;
use crate::dsp::build_mpv_af;
use crate::models::{
    ActiveEngine, ActiveMediaProps, AmbienceMode, AppSection, EqPreset, FolderEntry, FolderKind,
    MediaItem, MediaType, PlaybackStatus, Playlist, RepeatMode, SettingsTab, SortBy,
    AUDIO_EXTENSIONS, PLAYLIST_EXTENSIONS, SUBTITLE_EXTENSIONS, VIDEO_EXTENSIONS,
};
use crate::scanner::{export_m3u8, parse_playlist_file, spawn_library_scan, ScanEvent, ScannerHandle};
use crate::shortcuts::{egui_key_to_name, ShortcutAction};
use crate::theme::{install_poppins_fonts, WhallieTheme};
use crate::ui::aurora_shader::paint_ambient_backdrop;
use crate::video_engine::{VideoCmd, VideoEngine};
use crate::visualizer::{AudioAnalysisSnapshot, AudioAnalyzer};
use crate::win_integration::{default_media_folders, set_keep_awake, sync_window_theme_dwm};
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub enum MenuAction {
    OpenFile,
    OpenMultipleFiles,
    OpenFolder,
    OpenStream,
    PlayItem(i64),
    PlayPause,
    Stop,
    Prev,
    Next,
    SeekRel(f64),
    SetSpeed(f32),
    ToggleShuffle,
    CycleRepeat,
    ToggleMute,
    SetOutputDevice(String),
    SelectAudioTrack(i64),
    SelectSubTrack(Option<i64>),
    LoadExternalSub,
    ToggleFullscreen,
    RotateVideo,
    ZoomDelta(f32),
    ToggleFlipH,
    ToggleVideoAdjustPanel,
    ToggleSubPanel,
    Screenshot,
    Navigate(AppSection),
    ToggleVisualizer,
    ToggleAmbienceCombined,
    ToggleAmbienceOverlay,
    OpenEqualizer,
    OpenWaveAdjuster,
    OpenMediaInfo,
    OpenDiagnostics,
    OpenShortcuts,
    OpenAbout,
    ToggleTheme,
    Quit,
}

pub struct WhallieApp {
    pub paths: AppPaths,
    pub db: Database,
    pub diag: Diagnostics,
    pub settings: AppSettings,

    // Navigation & UI state
    pub section: AppSection,
    pub settings_tab: SettingsTab,
    pub fullscreen: bool,
    pub search_query: String,
    pub show_equalizer: bool,
    pub show_wave_adjuster: bool,
    pub show_ambience_overlay: bool,
    pub show_video_adjust: bool,
    pub show_sub_panel: bool,
    pub show_open_stream: bool,
    pub show_media_info: bool,
    pub show_diagnostics: bool,
    pub show_shortcuts_modal: bool,
    pub show_about: bool,
    pub stream_url_input: String,
    pub new_playlist_name: String,
    pub custom_eq_name: String,
    pub toast: Option<(String, Instant)>,
    pub last_pointer_time: f64,

    // Library & Playlists
    pub folders: Vec<FolderEntry>,
    pub library: Vec<MediaItem>,
    pub playlists: Vec<Playlist>,
    pub selected_playlist_id: Option<i64>,
    pub selected_playlist_items: Vec<MediaItem>,
    pub eq_presets: Vec<EqPreset>,
    pub audio_devices: Vec<String>,
    pub db_stats: (usize, usize, usize, usize),

    // Background Scanner
    scanner: Option<ScannerHandle>,
    pub scanning: bool,
    pub scan_count: usize,

    // Playback engines & live state
    pub analyzer: AudioAnalyzer,
    pub analysis: AudioAnalysisSnapshot,
    pub audio: AudioEngine,
    pub video: VideoEngine,
    pub active_engine: ActiveEngine,
    pub status: PlaybackStatus,
    pub current_media: Option<MediaItem>,
    pub queue: Vec<MediaItem>,
    pub queue_index: Option<usize>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub active_props: ActiveMediaProps,
    pub last_error: Option<String>,
    pub video_rotation: i32,
    pub video_zoom: f32,
    pub video_pan: (f32, f32),
    pub video_flip_h: bool,
    pub last_video_vp: (u32, u32),
    last_video_gen: u64,
    last_toast_seq: u64,
    last_resume_save: Instant,
    settings_dirty_at: Option<Instant>,
    last_dwm_dark: Option<bool>,

    // GPU textures
    pub video_tex: Option<TextureHandle>,
    pub logo_blue_tex: Option<TextureHandle>,
    pub logo_white_tex: Option<TextureHandle>,
    pub icon_tex: Option<TextureHandle>,
    artwork_cache: HashMap<String, TextureHandle>,
}

impl WhallieApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: AppPaths) -> Self {
        install_poppins_fonts(&cc.egui_ctx);

        let db = Database::open(&paths.db_path).expect("Failed to open SQLite database");
        let settings = db.load_settings();
        let diag = Diagnostics::new(Some(paths.logs_dir.clone()), settings.enable_file_logging);
        diag.info(
            "app",
            format!(
                "Starting {} ({} mode, data={})",
                APP_NAME,
                if paths.is_portable { "Portable" } else { "Installed" },
                paths.data_dir.display()
            ),
        );

        // Seed Windows Music/Videos folders on very first launch
        let mut folders = db.list_folders().unwrap_or_default();
        if folders.is_empty() {
            for (dir, kind) in default_media_folders() {
                let _ = db.add_folder(&dir.to_string_lossy(), kind);
            }
            folders = db.list_folders().unwrap_or_default();
        }

        let library = db.load_all_media().unwrap_or_default();
        let playlists = db.list_playlists().unwrap_or_default();
        let eq_presets = db.list_eq_presets().unwrap_or_default();
        let db_stats = db.stats();
        let audio_devices = list_output_devices();

        let analyzer = AudioAnalyzer::new();
        let audio = AudioEngine::spawn(
            analyzer.clone(),
            settings.equalizer.clone(),
            settings.ambience.clone(),
            settings.visualizer.tap_point,
            settings.output_device.clone(),
            diag.clone(),
        );
        let video = VideoEngine::spawn(paths.exe_dir.clone(), settings.hw_accel, diag.clone());
        video.send(VideoCmd::SetVolume(settings.volume));
        video.send(VideoCmd::SetMute(settings.muted));
        video.send(VideoCmd::SetSpeed(settings.speed));
        video.send(VideoCmd::SetAdjustments(settings.video_adjustments.clone()));
        video.send(VideoCmd::SetSubtitleConfig(settings.subtitles.clone()));
        video.send(VideoCmd::SetAspectRatio(settings.aspect_ratio));
        video.send(VideoCmd::SetAudioFilter(build_mpv_af(&settings.equalizer, &settings.ambience)));

        let logo_blue_tex = load_embedded_tex(&cc.egui_ctx, "whallie_blue", include_bytes!("../assets/brand/whallie_blue.png"));
        let logo_white_tex = load_embedded_tex(&cc.egui_ctx, "whallie_white", include_bytes!("../assets/brand/whallie_white.png"));
        let icon_tex = load_embedded_tex(&cc.egui_ctx, "whallie_icon", include_bytes!("../assets/brand/whallie_icon.png"));

        // Restore previous queue if enabled
        let mut queue = Vec::new();
        if settings.remember_queue && !settings.last_queue_ids.is_empty() {
            for id in &settings.last_queue_ids {
                if let Some(item) = library.iter().find(|m| m.id == *id) {
                    queue.push(item.clone());
                }
            }
        }

        let mut app = Self {
            paths,
            db,
            diag,
            settings,
            section: AppSection::Home,
            settings_tab: SettingsTab::Appearance,
            fullscreen: false,
            search_query: String::new(),
            show_equalizer: false,
            show_wave_adjuster: false,
            show_ambience_overlay: false,
            show_video_adjust: false,
            show_sub_panel: false,
            show_open_stream: false,
            show_media_info: false,
            show_diagnostics: false,
            show_shortcuts_modal: false,
            show_about: false,
            stream_url_input: String::new(),
            new_playlist_name: String::new(),
            custom_eq_name: String::new(),
            toast: None,
            last_pointer_time: 0.0,
            folders,
            library,
            playlists,
            selected_playlist_id: None,
            selected_playlist_items: Vec::new(),
            eq_presets,
            audio_devices,
            db_stats,
            scanner: None,
            scanning: false,
            scan_count: 0,
            analyzer,
            analysis: AudioAnalysisSnapshot::default(),
            audio,
            video,
            active_engine: ActiveEngine::None,
            status: PlaybackStatus::Stopped,
            current_media: None,
            queue,
            queue_index: None,
            position_secs: 0.0,
            duration_secs: 0.0,
            active_props: ActiveMediaProps::default(),
            last_error: None,
            video_rotation: 0,
            video_zoom: 1.0,
            video_pan: (0.0, 0.0),
            video_flip_h: false,
            last_video_vp: (1280, 720),
            last_video_gen: 0,
            last_toast_seq: 0,
            last_resume_save: Instant::now(),
            settings_dirty_at: None,
            last_dwm_dark: None,
            video_tex: None,
            logo_blue_tex,
            logo_white_tex,
            icon_tex,
            artwork_cache: HashMap::new(),
        };

        // Handle CLI file arg if user double-clicked a media file via Windows association
        if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with('-') && Path::new(a).exists()) {
            app.open_path(Path::new(&arg));
        }

        // Optional non-invasive QA view/theme selector flags for automated screenshot verification
        let args: Vec<String> = std::env::args().collect();
        if let Some(idx) = args.iter().position(|a| a == "--test-theme") {
            if let Some(val) = args.get(idx + 1) {
                app.settings.theme_mode = match val.to_ascii_lowercase().as_str() {
                    "light" => crate::models::ThemeMode::Light,
                    "dark" => crate::models::ThemeMode::Dark,
                    _ => app.settings.theme_mode,
                };
            }
        }
        if let Some(idx) = args.iter().position(|a| a == "--test-view") {
            if let Some(val) = args.get(idx + 1) {
                match val.to_ascii_lowercase().as_str() {
                    "home" => app.section = AppSection::Home,
                    "music" => { app.section = AppSection::Music; app.settings.visualizer.enabled = true; }
                    "video" => app.section = AppSection::Video,
                    "playlists" => app.section = AppSection::Playlists,
                    "settings" => app.section = AppSection::Settings,
                    "equalizer" => app.show_equalizer = true,
                    "ambience" => app.show_ambience_overlay = true,
                    _ => {}
                }
            }
        }

        if app.settings.auto_scan_on_startup && !app.folders.is_empty() {
            app.start_library_scan();
        }
        app
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn save_settings_async(&mut self) {
        self.settings_dirty_at = Some(Instant::now());
    }

    pub fn flush_settings_now(&mut self) {
        if self.settings.remember_queue {
            self.settings.last_queue_ids = self.queue.iter().filter(|m| m.id > 0).map(|m| m.id).collect();
        }
        self.settings.last_media_id = self.current_media.as_ref().map(|m| m.id);
        let _ = self.db.save_settings(&self.settings);
        self.settings_dirty_at = None;
    }

    pub fn sync_dsp_params(&self) {
        *self.audio.params.eq.lock() = self.settings.equalizer.clone();
        *self.audio.params.ambience.lock() = self.settings.ambience.clone();
        *self.audio.params.tap_point.lock() = self.settings.visualizer.tap_point;
        self.video.send(VideoCmd::SetAudioFilter(build_mpv_af(
            &self.settings.equalizer,
            &self.settings.ambience,
        )));
    }

    pub fn get_artwork_tex(&mut self, item: &MediaItem, ctx: &egui::Context) -> Option<TextureHandle> {
        let hash = item.artwork_hash.as_ref()?;
        if let Some(t) = self.artwork_cache.get(hash) {
            return Some(t.clone());
        }
        let path = self.paths.artwork_dir.join(format!("{}.jpg", hash));
        let img = image::open(path).ok()?;
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let ci = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let handle = ctx.load_texture(format!("art_{}", hash), ci, TextureOptions::LINEAR);
        self.artwork_cache.insert(hash.clone(), handle.clone());
        Some(handle)
    }

    // ---- Library & Scanning ----
    pub fn start_library_scan(&mut self) {
        if self.scanning || self.folders.is_empty() {
            return;
        }
        let handle = spawn_library_scan(
            self.paths.db_path.clone(),
            self.paths.artwork_dir.clone(),
            self.paths.exe_dir.clone(),
            self.folders.clone(),
        );
        self.scanner = Some(handle);
        self.scanning = true;
        self.scan_count = 0;
    }

    pub fn cancel_scan(&mut self) {
        if let Some(ref s) = self.scanner {
            s.cancel();
        }
    }

    pub fn add_library_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Add Media Folder").pick_folder() {
            let p = dir.to_string_lossy().to_string();
            if self.db.add_folder(&p, FolderKind::Mixed).is_ok() {
                self.folders = self.db.list_folders().unwrap_or_default();
                self.notify(format!("Added folder: {}", dir.file_name().unwrap_or_default().to_string_lossy()));
                self.start_library_scan();
            }
        }
    }

    pub fn remove_library_folder(&mut self, id: i64, path: &str) {
        let _ = self.db.remove_folder(id, path);
        self.folders = self.db.list_folders().unwrap_or_default();
        self.library = self.db.load_all_media().unwrap_or_default();
        self.refresh_db_stats();
        self.notify("Folder removed from library");
    }

    pub fn filtered_media(&self, kind: MediaType) -> Vec<MediaItem> {
        let q = self.search_query.trim().to_ascii_lowercase();
        let mut out: Vec<MediaItem> = self
            .library
            .iter()
            .filter(|m| m.media_type == kind)
            .filter(|m| {
                if q.is_empty() {
                    return true;
                }
                m.display_title().to_ascii_lowercase().contains(&q)
                    || m.display_artist().to_ascii_lowercase().contains(&q)
                    || m.display_album().to_ascii_lowercase().contains(&q)
                    || m.file_name.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        out.sort_by(|a, b| {
            let ord = match self.settings.sort_by {
                SortBy::Name => a.display_title().to_ascii_lowercase().cmp(&b.display_title().to_ascii_lowercase()),
                SortBy::Artist => a.display_artist().to_ascii_lowercase().cmp(&b.display_artist().to_ascii_lowercase()),
                SortBy::DateAdded => a.added_at.cmp(&b.added_at),
                SortBy::ModifiedDate => a.modified_at.cmp(&b.modified_at),
                SortBy::Duration => a.duration_secs.partial_cmp(&b.duration_secs).unwrap_or(std::cmp::Ordering::Equal),
                SortBy::FileType => a.format.cmp(&b.format),
            };
            if self.settings.sort_desc { ord.reverse() } else { ord }
        });
        out
    }

    pub fn recent_media(&self, limit: usize) -> Vec<MediaItem> {
        let mut v: Vec<MediaItem> = self.library.iter().filter(|m| m.last_played_at.is_some()).cloned().collect();
        v.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));
        v.truncate(limit);
        v
    }

    pub fn refresh_db_stats(&mut self) {
        self.db_stats = self.db.stats();
    }

    pub fn optimize_database(&mut self) {
        match self.db.vacuum() {
            Ok(_) => self.notify("Database optimized"),
            Err(e) => self.diag.error("db", format!("Vacuum failed: {}", e)),
        }
    }

    pub fn prune_missing_media(&mut self) {
        if let Ok(n) = self.db.clear_missing_media() {
            self.library = self.db.load_all_media().unwrap_or_default();
            self.refresh_db_stats();
            self.notify(format!("Removed {} unavailable entries", n));
        }
    }

    // ---- File dialogs ----
    pub fn open_file_dialog(&mut self) {
        let mut exts: Vec<&str> = Vec::new();
        exts.extend_from_slice(AUDIO_EXTENSIONS);
        exts.extend_from_slice(VIDEO_EXTENSIONS);
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Open Media File")
            .add_filter("Media Files", &exts)
            .pick_file()
        {
            self.open_path(&p);
        }
    }

    pub fn open_multiple_files_dialog(&mut self) {
        let mut exts: Vec<&str> = Vec::new();
        exts.extend_from_slice(AUDIO_EXTENSIONS);
        exts.extend_from_slice(VIDEO_EXTENSIONS);
        if let Some(files) = rfd::FileDialog::new()
            .set_title("Open Multiple Media Files")
            .add_filter("Media Files", &exts)
            .pick_files()
        {
            let mut items = Vec::new();
            for p in files {
                if let Some(item) = crate::metadata::extract_metadata(&p, &self.paths.artwork_dir) {
                    let id = self.db.upsert_media(&item).unwrap_or(-1);
                    let mut saved = item;
                    saved.id = id;
                    items.push(saved);
                }
            }
            if !items.is_empty() {
                self.library = self.db.load_all_media().unwrap_or_default();
                self.queue = items;
                self.play_queue_index(0);
            }
        }
    }

    pub fn open_path(&mut self, path: &Path) {
        if let Some(mut item) = crate::metadata::extract_metadata(path, &self.paths.artwork_dir) {
            if let Ok(id) = self.db.upsert_media(&item) {
                item.id = id;
                self.library = self.db.load_all_media().unwrap_or_default();
            }
            self.enqueue_and_play(item);
        } else {
            let item = MediaItem::from_ad_hoc_path(path);
            self.enqueue_and_play(item);
        }
    }

    pub fn open_stream_url(&mut self, url: &str) {
        let item = MediaItem::synthetic_stream(url);
        self.enqueue_and_play(item);
    }

    pub fn load_external_subtitle_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Load Subtitle File")
            .add_filter("Subtitles", SUBTITLE_EXTENSIONS)
            .pick_file()
        {
            self.video.send(VideoCmd::LoadExternalSub(p.to_string_lossy().to_string()));
        }
    }

    // ---- Playback control ----
    pub fn play_media_by_id(&mut self, id: i64) {
        if let Some(item) = self.library.iter().find(|m| m.id == id).cloned() {
            // If clicking inside current library section, build queue from filtered list
            if self.queue.is_empty() || !self.queue.iter().any(|q| q.id == id) {
                let peers = self.filtered_media(item.media_type);
                if !peers.is_empty() {
                    self.queue = peers;
                } else {
                    self.queue = vec![item.clone()];
                }
            }
            if let Some(idx) = self.queue.iter().position(|q| q.id == id) {
                self.play_queue_index(idx);
            } else {
                self.start_playback(item);
            }
        }
    }

    pub fn enqueue_item(&mut self, item: MediaItem) {
        self.queue.push(item);
        self.notify("Added to queue");
    }

    pub fn enqueue_and_play(&mut self, item: MediaItem) {
        self.queue.push(item);
        let idx = self.queue.len() - 1;
        self.play_queue_index(idx);
    }

    pub fn play_queue_index(&mut self, idx: usize) {
        if let Some(item) = self.queue.get(idx).cloned() {
            self.queue_index = Some(idx);
            self.start_playback(item);
        }
    }

    pub fn start_playback(&mut self, item: MediaItem) {
        // Persist resume position of previous item
        if let Some(prev) = self.current_media.take() {
            if prev.id > 0 && self.position_secs > 1.0 {
                let _ = self.db.update_resume_pos(prev.id, self.position_secs, self.duration_secs);
            }
        }

        if item.unavailable || (item.format != "STREAM" && !Path::new(&item.path).exists()) {
            self.last_error = Some(format!("File unavailable: {}", item.file_name));
            self.notify("File is unavailable or moved");
            return;
        }

        let start_pos = if self.settings.resume_playback && item.resume_pos > 3.0 && (item.duration_secs <= 0.0 || item.resume_pos < item.duration_secs - 5.0) {
            item.resume_pos
        } else {
            0.0
        };

        self.last_error = None;
        self.position_secs = start_pos;
        self.duration_secs = item.duration_secs;
        self.active_props = ActiveMediaProps::default();
        self.status = PlaybackStatus::Loading;

        let _ = self.db.record_play(item.id, start_pos);

        if item.media_type == MediaType::Video || item.format == "STREAM" {
            self.audio.send(AudioCmd::Stop);
            self.active_engine = ActiveEngine::Video;
            self.video.send(VideoCmd::SetVolume(self.settings.volume));
            self.video.send(VideoCmd::SetMute(self.settings.muted));
            self.video.send(VideoCmd::SetSpeed(self.settings.speed));
            self.video.send(VideoCmd::SetAudioDevice(self.settings.output_device.clone()));
            self.video.send(VideoCmd::Load {
                path: item.path.clone(),
                start_pos,
                paused: false,
            });
            self.section = AppSection::Video;
            set_keep_awake(true);
        } else {
            self.video.send(VideoCmd::Stop);
            self.video_tex = None;
            self.active_engine = ActiveEngine::Audio;
            self.audio.params.set_volume(self.settings.volume);
            self.audio.params.set_muted(self.settings.muted);
            self.audio.params.set_speed(self.settings.speed);
            self.audio.send(AudioCmd::Load {
                path: item.path.clone(),
                start_pos,
                paused: false,
            });
            set_keep_awake(false);
        }

        self.current_media = Some(item);
        self.save_settings_async();
    }

    pub fn toggle_play_pause(&mut self) {
        match self.active_engine {
            ActiveEngine::Audio => self.audio.send(AudioCmd::TogglePause),
            ActiveEngine::Video => self.video.send(VideoCmd::TogglePause),
            ActiveEngine::None => {
                if !self.queue.is_empty() {
                    self.play_queue_index(self.queue_index.unwrap_or(0));
                } else if let Some(first) = self.library.first().cloned() {
                    self.enqueue_and_play(first);
                }
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(ref cur) = self.current_media {
            let _ = self.db.update_resume_pos(cur.id, self.position_secs, self.duration_secs);
        }
        self.audio.send(AudioCmd::Stop);
        self.video.send(VideoCmd::Stop);
        self.video_tex = None;
        self.active_engine = ActiveEngine::None;
        self.status = PlaybackStatus::Stopped;
        self.position_secs = 0.0;
        set_keep_awake(false);
    }

    pub fn seek_abs(&mut self, secs: f64) {
        let target = secs.clamp(0.0, self.duration_secs.max(secs));
        self.position_secs = target;
        match self.active_engine {
            ActiveEngine::Audio => self.audio.send(AudioCmd::SeekAbs(target)),
            ActiveEngine::Video => self.video.send(VideoCmd::SeekAbs(target)),
            ActiveEngine::None => {}
        }
    }

    pub fn seek_rel(&mut self, delta: f64) {
        self.seek_abs(self.position_secs + delta);
    }

    pub fn next_track(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let next_idx = if self.settings.shuffle && self.queue.len() > 1 {
            let cur = self.queue_index.unwrap_or(0);
            let now_ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(1);
            let mut n = now_ns % self.queue.len();
            if n == cur { n = (n + 1) % self.queue.len(); }
            n
        } else {
            match self.queue_index {
                Some(i) if i + 1 < self.queue.len() => i + 1,
                _ if self.settings.repeat == RepeatMode::All => 0,
                _ => return,
            }
        };
        self.play_queue_index(next_idx);
    }

    pub fn prev_track(&mut self) {
        if self.position_secs > 4.0 {
            self.seek_abs(0.0);
            return;
        }
        if self.queue.is_empty() {
            return;
        }
        let prev = match self.queue_index {
            Some(i) if i > 0 => i - 1,
            _ if self.settings.repeat == RepeatMode::All => self.queue.len() - 1,
            _ => 0,
        };
        self.play_queue_index(prev);
    }

    pub fn set_volume(&mut self, vol: f32) {
        let v = vol.clamp(0.0, 1.5);
        self.settings.volume = v;
        if v > 0.01 && self.settings.muted {
            self.settings.muted = false;
            self.audio.params.set_muted(false);
            self.video.send(VideoCmd::SetMute(false));
        }
        self.audio.params.set_volume(v);
        self.video.send(VideoCmd::SetVolume(v));
        self.save_settings_async();
    }

    pub fn toggle_mute(&mut self) {
        self.settings.muted = !self.settings.muted;
        self.audio.params.set_muted(self.settings.muted);
        self.video.send(VideoCmd::SetMute(self.settings.muted));
        self.save_settings_async();
    }

    pub fn set_speed(&mut self, spd: f32) {
        let s = spd.clamp(0.25, 4.0);
        self.settings.speed = s;
        self.audio.send(AudioCmd::SetSpeed(s));
        self.video.send(VideoCmd::SetSpeed(s));
        self.save_settings_async();
    }

    pub fn set_output_device(&mut self, dev: String) {
        self.settings.output_device = dev.clone();
        self.audio.send(AudioCmd::SetDevice(dev.clone()));
        self.video.send(VideoCmd::SetAudioDevice(dev));
        self.save_settings_async();
        self.notify("Audio output updated");
    }

    pub fn toggle_shuffle(&mut self) {
        self.settings.shuffle = !self.settings.shuffle;
        self.save_settings_async();
    }

    pub fn cycle_repeat(&mut self) {
        self.settings.repeat = self.settings.repeat.next();
        self.save_settings_async();
    }

    pub fn toggle_ambience_combined(&mut self) {
        self.settings.ambience.mode = if self.settings.ambience.mode.is_active() {
            AmbienceMode::Disabled
        } else {
            AmbienceMode::Both
        };
        if self.settings.ambience.mode.visual_active() {
            self.settings.visualizer.enabled = true;
        }
        self.sync_dsp_params();
        self.save_settings_async();
        self.notify(format!("Ambience Mode: {}", self.settings.ambience.mode.label()));
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    pub fn rotate_video(&mut self) {
        self.video_rotation = (self.video_rotation + 90) % 360;
        self.video.send(VideoCmd::SetRotation(self.video_rotation));
        self.notify(format!("Rotation: {}°", self.video_rotation));
    }

    pub fn zoom_delta(&mut self, delta: f32) {
        self.video_zoom = (self.video_zoom + delta).clamp(0.5, 3.0);
        self.video.send(VideoCmd::SetZoom(self.video_zoom));
        self.notify(format!("Zoom: {:.0}%", self.video_zoom * 100.0));
    }

    pub fn toggle_flip_h(&mut self) {
        self.video_flip_h = !self.video_flip_h;
        self.video.send(VideoCmd::SetFlip(self.video_flip_h, false));
    }

    pub fn capture_screenshot(&mut self) {
        let name = format!("Whallie_{}.png", chrono::Local::now().format("%Y%m%d_%H%M%S"));
        let dest = self.paths.screenshots_dir.join(name);
        self.video.send(VideoCmd::Screenshot(dest.to_string_lossy().to_string()));
    }

    // ---- Playlists & Queue ----
    pub fn create_playlist_from_input(&mut self) {
        let name = self.new_playlist_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if let Ok(id) = self.db.create_playlist(&name) {
            self.new_playlist_name.clear();
            self.playlists = self.db.list_playlists().unwrap_or_default();
            self.select_playlist(id);
            self.notify(format!("Created playlist \"{}\"", name));
        }
    }

    pub fn select_playlist(&mut self, id: i64) {
        self.selected_playlist_id = Some(id);
        self.selected_playlist_items = self.db.playlist_items(id).unwrap_or_default();
    }

    pub fn persist_selected_playlist(&mut self) {
        if let Some(pl_id) = self.selected_playlist_id {
            let ids: Vec<i64> = self.selected_playlist_items.iter().map(|m| m.id).collect();
            let _ = self.db.set_playlist_items(pl_id, &ids);
            self.playlists = self.db.list_playlists().unwrap_or_default();
        }
    }

    pub fn delete_playlist(&mut self, id: i64) {
        let _ = self.db.delete_playlist(id);
        if self.selected_playlist_id == Some(id) {
            self.selected_playlist_id = None;
            self.selected_playlist_items.clear();
        }
        self.playlists = self.db.list_playlists().unwrap_or_default();
        self.notify("Playlist deleted");
    }

    pub fn add_media_to_playlist(&mut self, pl_id: i64, media_id: i64) {
        let _ = self.db.add_to_playlist(pl_id, media_id);
        self.playlists = self.db.list_playlists().unwrap_or_default();
        if self.selected_playlist_id == Some(pl_id) {
            self.selected_playlist_items = self.db.playlist_items(pl_id).unwrap_or_default();
        }
        self.notify("Added to playlist");
    }

    pub fn play_selected_playlist(&mut self, shuffle: bool) {
        if self.selected_playlist_items.is_empty() {
            return;
        }
        self.settings.shuffle = shuffle;
        self.queue = self.selected_playlist_items.clone();
        self.play_queue_index(0);
    }

    pub fn save_queue_as_playlist(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let name = format!("Queue {}", chrono::Local::now().format("%b %d %H:%M"));
        if let Ok(id) = self.db.create_playlist(&name) {
            let ids: Vec<i64> = self.queue.iter().filter(|m| m.id > 0).map(|m| m.id).collect();
            let _ = self.db.set_playlist_items(id, &ids);
            self.playlists = self.db.list_playlists().unwrap_or_default();
            self.select_playlist(id);
            self.notify(format!("Saved queue as \"{}\"", name));
        }
    }

    pub fn clear_queue(&mut self) {
        self.queue.clear();
        self.queue_index = None;
        self.save_settings_async();
    }

    pub fn remove_from_queue(&mut self, idx: usize) {
        if idx < self.queue.len() {
            self.queue.remove(idx);
            if let Some(cur) = self.queue_index {
                if cur == idx {
                    self.queue_index = None;
                } else if cur > idx {
                    self.queue_index = Some(cur - 1);
                }
            }
            self.save_settings_async();
        }
    }

    pub fn swap_queue_items(&mut self, a: usize, b: usize) {
        if a < self.queue.len() && b < self.queue.len() {
            self.queue.swap(a, b);
            if self.queue_index == Some(a) {
                self.queue_index = Some(b);
            } else if self.queue_index == Some(b) {
                self.queue_index = Some(a);
            }
        }
    }

    pub fn import_playlist_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Import Playlist")
            .add_filter("Playlists", PLAYLIST_EXTENSIONS)
            .pick_file()
        {
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Imported".into());
            let entries = parse_playlist_file(&p);
            let mut ids = Vec::new();
            for ep in entries {
                if ep.exists() {
                    if let Some(item) = crate::metadata::extract_metadata(&ep, &self.paths.artwork_dir) {
                        if let Ok(id) = self.db.upsert_media(&item) {
                            ids.push(id);
                        }
                    }
                }
            }
            if let Ok(pl_id) = self.db.create_playlist(&name) {
                let _ = self.db.set_playlist_items(pl_id, &ids);
                self.library = self.db.load_all_media().unwrap_or_default();
                self.playlists = self.db.list_playlists().unwrap_or_default();
                self.select_playlist(pl_id);
                self.notify(format!("Imported {} items", ids.len()));
            }
        }
    }

    pub fn export_playlist_dialog(&mut self, pl_id: i64) {
        let items = self.db.playlist_items(pl_id).unwrap_or_default();
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Export Playlist (M3U8)")
            .add_filter("M3U8 Playlist", &["m3u8"])
            .save_file()
        {
            match export_m3u8(&p, &items) {
                Ok(_) => self.notify("Playlist exported"),
                Err(e) => self.diag.error("playlist", format!("Export failed: {}", e)),
            }
        }
    }

    // ---- EQ custom presets ----
    pub fn save_custom_eq_preset(&mut self) {
        let name = self.custom_eq_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        if self.db.save_custom_eq_preset(&name, self.settings.equalizer.preamp_db, &self.settings.equalizer.bands_db).is_ok() {
            self.settings.equalizer.preset_name = name.clone();
            self.custom_eq_name.clear();
            self.eq_presets = self.db.list_eq_presets().unwrap_or_default();
            self.save_settings_async();
            self.notify(format!("Saved EQ preset \"{}\"", name));
        }
    }

    pub fn delete_custom_eq_preset(&mut self, name: &str) {
        let _ = self.db.delete_custom_eq_preset(name);
        self.eq_presets = self.db.list_eq_presets().unwrap_or_default();
        self.settings.equalizer.preset_name = "Flat".into();
        self.save_settings_async();
    }

    // ---- Menus & Shortcuts ----
    pub fn dispatch_menu_action(&mut self, action: MenuAction, ctx: &egui::Context) {
        match action {
            MenuAction::OpenFile => self.open_file_dialog(),
            MenuAction::OpenMultipleFiles => self.open_multiple_files_dialog(),
            MenuAction::OpenFolder => self.add_library_folder_dialog(),
            MenuAction::OpenStream => self.show_open_stream = true,
            MenuAction::PlayItem(id) => self.play_media_by_id(id),
            MenuAction::PlayPause => self.toggle_play_pause(),
            MenuAction::Stop => self.stop(),
            MenuAction::Prev => self.prev_track(),
            MenuAction::Next => self.next_track(),
            MenuAction::SeekRel(d) => self.seek_rel(d),
            MenuAction::SetSpeed(s) => self.set_speed(s),
            MenuAction::ToggleShuffle => self.toggle_shuffle(),
            MenuAction::CycleRepeat => self.cycle_repeat(),
            MenuAction::ToggleMute => self.toggle_mute(),
            MenuAction::SetOutputDevice(d) => self.set_output_device(d),
            MenuAction::SelectAudioTrack(id) => self.video.send(VideoCmd::SetAudioTrack(id)),
            MenuAction::SelectSubTrack(id) => self.video.send(VideoCmd::SetSubTrack(id)),
            MenuAction::LoadExternalSub => self.load_external_subtitle_dialog(),
            MenuAction::ToggleFullscreen => self.toggle_fullscreen(ctx),
            MenuAction::RotateVideo => self.rotate_video(),
            MenuAction::ZoomDelta(d) => self.zoom_delta(d),
            MenuAction::ToggleFlipH => self.toggle_flip_h(),
            MenuAction::ToggleVideoAdjustPanel => {
                self.section = AppSection::Video;
                self.show_video_adjust = !self.show_video_adjust;
            }
            MenuAction::ToggleSubPanel => {
                self.section = AppSection::Video;
                self.show_sub_panel = !self.show_sub_panel;
            }
            MenuAction::Screenshot => self.capture_screenshot(),
            MenuAction::Navigate(sec) => self.section = sec,
            MenuAction::ToggleVisualizer => {
                self.settings.visualizer.enabled = !self.settings.visualizer.enabled;
                self.save_settings_async();
            }
            MenuAction::ToggleAmbienceCombined => self.toggle_ambience_combined(),
            MenuAction::ToggleAmbienceOverlay => self.show_ambience_overlay = !self.show_ambience_overlay,
            MenuAction::OpenEqualizer => self.show_equalizer = true,
            MenuAction::OpenWaveAdjuster => self.show_wave_adjuster = true,
            MenuAction::OpenMediaInfo => self.show_media_info = true,
            MenuAction::OpenDiagnostics => self.show_diagnostics = true,
            MenuAction::OpenShortcuts => self.show_shortcuts_modal = true,
            MenuAction::OpenAbout => self.show_about = true,
            MenuAction::ToggleTheme => {
                self.settings.theme_mode = match self.settings.theme_mode {
                    crate::models::ThemeMode::Dark => crate::models::ThemeMode::Light,
                    _ => crate::models::ThemeMode::Dark,
                };
                self.save_settings_async();
            }
            MenuAction::Quit => {
                self.flush_settings_now();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn execute_shortcut(&mut self, action: ShortcutAction, ctx: &egui::Context) {
        match action {
            ShortcutAction::PlayPause => self.toggle_play_pause(),
            ShortcutAction::Stop => self.stop(),
            ShortcutAction::SeekBackward10 => self.seek_rel(-10.0),
            ShortcutAction::SeekForward10 => self.seek_rel(10.0),
            ShortcutAction::PreviousTrack => self.prev_track(),
            ShortcutAction::NextTrack => self.next_track(),
            ShortcutAction::VolumeUp => self.set_volume(self.settings.volume + 0.05),
            ShortcutAction::VolumeDown => self.set_volume(self.settings.volume - 0.05),
            ShortcutAction::Mute => self.toggle_mute(),
            ShortcutAction::ZoomIn => self.zoom_delta(0.15),
            ShortcutAction::ZoomOut => self.zoom_delta(-0.15),
            ShortcutAction::RotateVideo => self.rotate_video(),
            ShortcutAction::Fullscreen => self.toggle_fullscreen(ctx),
            ShortcutAction::ToggleVisualizer => {
                self.settings.visualizer.enabled = !self.settings.visualizer.enabled;
                self.save_settings_async();
            }
            ShortcutAction::ToggleAmbience => self.toggle_ambience_combined(),
            ShortcutAction::OpenFile => self.open_file_dialog(),
            ShortcutAction::OpenFolder => self.add_library_folder_dialog(),
            ShortcutAction::OpenStream => self.show_open_stream = true,
            ShortcutAction::ToggleEqualizer => self.show_equalizer = !self.show_equalizer,
            ShortcutAction::MediaInfo => self.show_media_info = !self.show_media_info,
            ShortcutAction::Screenshot => self.capture_screenshot(),
            ShortcutAction::Quit => {
                self.flush_settings_now();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ShortcutAction::EscapeOverlay => {
                if self.show_ambience_overlay {
                    self.show_ambience_overlay = false;
                } else if self.show_video_adjust || self.show_sub_panel {
                    self.show_video_adjust = false;
                    self.show_sub_panel = false;
                } else if self.fullscreen {
                    self.toggle_fullscreen(ctx);
                }
            }
            ShortcutAction::VideoPosLeft => {
                self.video_pan.0 = (self.video_pan.0 - 0.05).clamp(-0.6, 0.6);
                self.video.send(VideoCmd::SetPan(self.video_pan.0, self.video_pan.1));
            }
            ShortcutAction::VideoPosRight => {
                self.video_pan.0 = (self.video_pan.0 + 0.05).clamp(-0.6, 0.6);
                self.video.send(VideoCmd::SetPan(self.video_pan.0, self.video_pan.1));
            }
            ShortcutAction::VideoPosUp => {
                self.video_pan.1 = (self.video_pan.1 - 0.05).clamp(-0.6, 0.6);
                self.video.send(VideoCmd::SetPan(self.video_pan.0, self.video_pan.1));
            }
            ShortcutAction::VideoPosDown => {
                self.video_pan.1 = (self.video_pan.1 + 0.05).clamp(-0.6, 0.6);
                self.video.send(VideoCmd::SetPan(self.video_pan.0, self.video_pan.1));
            }
            ShortcutAction::VideoPosReset => {
                self.video_pan = (0.0, 0.0);
                self.video_zoom = 1.0;
                self.video.send(VideoCmd::SetPan(0.0, 0.0));
                self.video.send(VideoCmd::SetZoom(1.0));
            }
        }
    }

    fn poll_background_state(&mut self, ctx: &egui::Context) {
        // 1. Poll scanner events
        let mut scan_events = Vec::new();
        if let Some(ref sc) = self.scanner {
            while let Ok(ev) = sc.rx.try_recv() {
                scan_events.push(ev);
            }
        }
        let mut finished = false;
        for ev in scan_events {
            match ev {
                ScanEvent::Progress { scanned, .. } => {
                    self.scan_count = scanned;
                }
                ScanEvent::ThumbnailReady => {
                    self.library = self.db.load_all_media().unwrap_or_default();
                }
                ScanEvent::Finished { scanned, added, cancelled } => {
                    self.scanning = false;
                    finished = true;
                    self.library = self.db.load_all_media().unwrap_or_default();
                    self.refresh_db_stats();
                    if !cancelled && added > 0 {
                        self.notify(format!("Indexed {} new media item(s) ({} total)", added, scanned));
                    }
                }
            }
        }
        if finished {
            self.scanner = None;
        }

        // 2. Poll active playback engine
        let mut eof_advance = false;
        match self.active_engine {
            ActiveEngine::Audio => {
                let st = self.audio.state.lock().clone();
                if let Some(fb_path) = st.fallback_needed {
                    // Seamless fallback to libmpv for Opus/WMA/exotic codecs
                    self.active_engine = ActiveEngine::Video;
                    self.video.send(VideoCmd::SetVolume(self.settings.volume));
                    self.video.send(VideoCmd::SetMute(self.settings.muted));
                    self.video.send(VideoCmd::Load { path: fb_path, start_pos: 0.0, paused: false });
                } else {
                    if let Some(s) = st.status { self.status = s; }
                    self.position_secs = st.position;
                    if st.duration > 0.0 { self.duration_secs = st.duration; }
                    self.active_props = st.props;
                    if st.finished_eof {
                        self.audio.state.lock().finished_eof = false;
                        eof_advance = true;
                    }
                }
            }
            ActiveEngine::Video => {
                let st = self.video.state.lock().clone();
                if let Some(s) = st.status { self.status = s; }
                self.position_secs = st.position;
                if st.duration > 0.0 { self.duration_secs = st.duration; }
                self.active_props = st.props;
                if let Some(e) = st.error { self.last_error = Some(e); }
                if let Some((seq, msg)) = st.toast {
                    if seq != self.last_toast_seq {
                        self.last_toast_seq = seq;
                        self.notify(msg);
                    }
                }
                if st.finished_eof {
                    self.video.state.lock().finished_eof = false;
                    eof_advance = true;
                }

                // Persist video dimensions back to DB once discovered
                if self.active_props.width > 0 {
                    if let Some(ref mut cur) = self.current_media {
                        if cur.width == 0 && cur.id > 0 {
                            cur.width = self.active_props.width;
                            cur.height = self.active_props.height;
                            let _ = self.db.update_video_info(
                                cur.id,
                                self.active_props.width,
                                self.active_props.height,
                                self.duration_secs,
                                &self.active_props.video_codec,
                            );
                        }
                    }
                }

                // Upload new video frame to GPU texture if generation advanced
                let maybe_frame = self.video.frame.lock().clone();
                if let Some(fb) = maybe_frame {
                    if fb.generation != self.last_video_gen && fb.width > 0 && fb.height > 0 {
                        self.last_video_gen = fb.generation;
                        let img = ColorImage::from_rgba_unmultiplied(
                            [fb.width as usize, fb.height as usize],
                            &fb.pixels,
                        );
                        if let Some(ref mut tex) = self.video_tex {
                            tex.set(img, TextureOptions::LINEAR);
                        } else {
                            self.video_tex = Some(ctx.load_texture("whallie_video_frame", img, TextureOptions::LINEAR));
                        }
                    }
                }
            }
            ActiveEngine::None => {}
        }

        if eof_advance {
            if let Some(ref cur) = self.current_media {
                let _ = self.db.update_resume_pos(cur.id, 0.0, self.duration_secs);
            }
            if self.settings.repeat == RepeatMode::One {
                if let Some(cur) = self.current_media.clone() {
                    let mut restart = cur;
                    restart.resume_pos = 0.0;
                    self.start_playback(restart);
                }
            } else if self.settings.autoplay_next {
                self.next_track();
            }
        }

        // 3. Real-time FFT snapshot (only actively runs when playing or decaying)
        let playing = self.status == PlaybackStatus::Playing;
        self.analysis = self.analyzer.compute_snapshot(
            self.settings.visualizer.smoothing,
            self.settings.visualizer.sensitivity,
            playing,
        );

        // 4. Periodic resume save every 5s
        if playing && self.last_resume_save.elapsed() >= Duration::from_secs(5) {
            self.last_resume_save = Instant::now();
            if let Some(ref cur) = self.current_media {
                if cur.id > 0 && self.position_secs > 1.0 {
                    let _ = self.db.update_resume_pos(cur.id, self.position_secs, self.duration_secs);
                }
            }
        }

        // 5. Debounced settings save
        if let Some(at) = self.settings_dirty_at {
            if at.elapsed() >= Duration::from_millis(350) {
                self.flush_settings_now();
            }
        }

        // 6. Drag-and-drop files onto window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        for p in dropped {
            self.open_path(&p);
        }

        // 7. Adaptive repaint cadence (save GPU/CPU when idle!)
        if playing || self.scanning || self.analysis.energy > 0.01 {
            let interval = if self.active_engine == ActiveEngine::Video { 16 } else { 20 };
            ctx.request_repaint_after(Duration::from_millis(interval));
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut to_run: Option<ShortcutAction> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = ev {
                    if let Some(name) = egui_key_to_name(*key) {
                        if let Some(act) = self.settings.shortcuts.resolve_key(
                            modifiers.ctrl,
                            modifiers.shift,
                            modifiers.alt,
                            name,
                        ) {
                            to_run = Some(act);
                            break;
                        }
                    }
                }
            }
        });
        if let Some(act) = to_run {
            self.execute_shortcut(act, ctx);
        }
    }
}

impl eframe::App for WhallieApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_state(ctx);
        self.handle_keyboard(ctx);

        let artwork_rgb = self.current_media.as_ref().and_then(|m| m.accent_rgb);
        let theme = WhallieTheme::from_settings(&self.settings, artwork_rgb);
        theme.apply_to_egui(ctx);
        if self.last_dwm_dark != Some(theme.is_dark) {
            sync_window_theme_dwm(APP_NAME, theme.is_dark);
            self.last_dwm_dark = Some(theme.is_dark);
        }

        let screen = ctx.screen_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        paint_ambient_backdrop(
            &bg_painter,
            screen,
            theme.is_dark,
            None,
            theme.accent,
            0.0,
            0.0,
        );

        if self.fullscreen {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    crate::ui::video::draw_video(self, ui, &theme, true);
                });
        } else {
            // Clean Windows 11 Notepad-style menu bar
            egui::TopBottomPanel::top("whallie_top_bar")
                .exact_height(38.0)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    crate::ui::chrome::draw_top_bar(self, ui, &theme);
                });

            // Mathematically centered Windows 11 Media Player bottom bar
            egui::TopBottomPanel::bottom("whallie_bottom_bar")
                .exact_height(90.0)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    crate::ui::chrome::draw_bottom_player_bar(self, ui, &theme);
                });

            // Windows 11 NavigationView sidebar
            egui::SidePanel::left("whallie_sidebar")
                .exact_width(210.0)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    crate::ui::chrome::draw_sidebar(self, ui, &theme);
                });

            // Main Windows 11 content surface
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(theme.bg_canvas).inner_margin(egui::Margin::symmetric(24, 18)))
                .show(ctx, |ui| match self.section {
                    AppSection::Home => crate::ui::home::draw_home(self, ui, &theme),
                    AppSection::Music => crate::ui::music::draw_music(self, ui, &theme),
                    AppSection::Video => crate::ui::video::draw_video(self, ui, &theme, false),
                    AppSection::Playlists => crate::ui::playlists::draw_playlists(self, ui, &theme),
                    AppSection::Settings => crate::ui::settings::draw_settings(self, ui, &theme),
                });
        }

        // Fullscreen Ambience Mode overlay
        if self.show_ambience_overlay {
            crate::ui::ambience::draw_ambience_overlay(self, ctx, &theme);
        }

        // Floating utility dialogs
        crate::ui::dialogs::draw_dialogs(self, ctx, &theme);

        // Subtle glossy toast notification
        if let Some((ref msg, at)) = self.toast {
            if at.elapsed() < Duration::from_secs(3) {
                egui::Area::new(egui::Id::new("whallie_toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -104.0))
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        crate::ui::glass_frame(&theme, 16.0, 10.0, true).show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(msg)
                                    .font(crate::theme::poppins_medium(12.2))
                                    .color(theme.text_primary),
                            );
                        });
                    });
            } else {
                self.toast = None;
            }
        }
    }

    fn on_exit(&mut self) {
        if let Some(ref cur) = self.current_media {
            let _ = self.db.update_resume_pos(cur.id, self.position_secs, self.duration_secs);
        }
        self.flush_settings_now();
        self.cancel_scan();
        self.audio.shutdown();
        self.video.shutdown();
        set_keep_awake(false);
    }
}

fn load_embedded_tex(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let ci = ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    Some(ctx.load_texture(name, ci, TextureOptions::LINEAR))
}
