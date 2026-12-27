#[cfg(test)]
mod tests {
    use crate::config::AppSettings;
    use crate::db::Database;
    use crate::dsp::{build_mpv_af, DspProcessor};
    use crate::models::{
        AmbienceConfig, AmbienceMode, AmbiencePresetKind, EqualizerConfig, FolderKind, MediaItem,
        MediaType,
    };
    use crate::mpv_ffi::MpvInstance;
    use crate::scanner::{export_m3u8, parse_playlist_file};
    use crate::shortcuts::{ShortcutAction, ShortcutConfig};
    use crate::visualizer::AudioAnalyzer;
    use std::f32::consts::TAU;
    use std::path::Path;

    #[test]
    fn dsp_limits_extreme_gain_without_nan_or_clipping() {
        let mut dsp = DspProcessor::new(48_000);
        let eq = EqualizerConfig {
            enabled: true,
            preset_name: "Extreme".into(),
            preamp_db: 12.0,
            bands_db: [12.0; 10],
        };
        let mut amb = AmbienceConfig::default();
        amb.mode = AmbienceMode::Both;
        amb.apply_preset(AmbiencePresetKind::DeepSpace);
        amb.bass_boost_db = 9.0;
        amb.stereo_width = 2.0;

        let mut buf = vec![0.0f32; 4800 * 2];
        for i in 0..4800 {
            let s = (i as f32 / 48_000.0 * 90.0 * TAU).sin() * 1.0;
            buf[i * 2] = s;
            buf[i * 2 + 1] = -s * 0.9;
        }
        dsp.process_block(&mut buf, &eq, &amb, 1.0, |_| {}, |_| {});
        for sample in buf {
            assert!(sample.is_finite(), "DSP produced non-finite sample");
            assert!(sample.abs() <= 1.01, "DSP limiter exceeded unity: {}", sample);
        }

        let af = build_mpv_af(&eq, &amb);
        assert!(af.contains("equalizer="));
        assert!(af.contains("alimiter="));
    }

    #[test]
    fn fft_analyzer_detects_440hz_tone_and_decays_on_pause() {
        let analyzer = AudioAnalyzer::new();
        analyzer.set_sample_rate(48_000);
        for i in 0..4096 {
            let s = (i as f32 / 48_000.0 * 440.0 * TAU).sin() * 0.8;
            analyzer.push_mono(s);
        }
        let snap = analyzer.compute_snapshot(0.5, 1.2, true);
        assert!(snap.is_live);
        assert!(snap.mid > snap.bass && snap.mid > snap.treble,
            "440Hz should peak in mid band: bass={} mid={} treble={}",
            snap.bass, snap.mid, snap.treble);
        assert!(snap.mid > 0.04, "Expected clear mid-band response, got {}", snap.mid);
        assert!(snap.energy > 0.01, "Expected non-zero energy, got {}", snap.energy);
        assert!(snap.peak > 0.15, "Expected real waveform peak, got {}", snap.peak);

        let decayed = analyzer.compute_snapshot(0.5, 1.2, false);
        assert!(!decayed.is_live);
        assert!(decayed.energy < snap.energy);
    }

    #[test]
    fn sqlite_schema_migrations_playlists_and_settings_persist() {
        let tmp = std::env::temp_dir().join(format!("whallie_test_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let db = Database::open(&tmp).expect("open db");

        let mut settings = AppSettings::default();
        settings.volume = 0.42;
        settings.ambience.mode = AmbienceMode::Both;
        db.save_settings(&settings).unwrap();
        let loaded = db.load_settings();
        assert!((loaded.volume - 0.42).abs() < 1e-4);
        assert_eq!(loaded.ambience.mode, AmbienceMode::Both);

        db.add_folder("C:\\Music", FolderKind::Music).unwrap();
        assert_eq!(db.list_folders().unwrap().len(), 1);

        let item = MediaItem {
            id: 0,
            path: "C:\\Music\\song.flac".into(),
            file_name: "song.flac".into(),
            media_type: MediaType::Audio,
            title: "Aurora Drift".into(),
            artist: "NaroTech".into(),
            album: "Midnight".into(),
            album_artist: String::new(),
            genre: "Ambient".into(),
            year: Some(2026),
            track_no: Some(1),
            duration_secs: 215.0,
            file_size: 42_000_000,
            width: 0,
            height: 0,
            codec: "FLAC".into(),
            bitrate: 1411,
            format: "FLAC".into(),
            modified_at: 1000,
            added_at: 1000,
            last_played_at: None,
            play_count: 0,
            resume_pos: 0.0,
            artwork_hash: None,
            accent_rgb: Some([45, 132, 255]),
            unavailable: false,
        };
        let id1 = db.upsert_media(&item).unwrap();
        let id2 = db.upsert_media(&item).unwrap();
        assert_eq!(id1, id2, "upsert must deduplicate identical paths");

        let pl_id = db.create_playlist("Chill").unwrap();
        db.add_to_playlist(pl_id, id1).unwrap();
        assert_eq!(db.playlist_items(pl_id).unwrap().len(), 1);
        db.rename_playlist(pl_id, "Late Night").unwrap();
        assert_eq!(db.list_playlists().unwrap()[0].name, "Late Night");

        db.save_custom_eq_preset("Warm Studio", -1.0, &[2.0; 10]).unwrap();
        assert!(db.list_eq_presets().unwrap().iter().any(|p| p.name == "Warm Studio"));

        drop(db);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn shortcuts_resolve_and_detect_conflicts() {
        let mut cfg = ShortcutConfig::default();
        assert_eq!(
            cfg.resolve_key(false, false, false, "Space"),
            Some(ShortcutAction::PlayPause)
        );
        assert_eq!(cfg.resolve_numpad("Num5"), Some(ShortcutAction::PlayPause));
        assert!(cfg.find_conflicts().is_empty());

        // Inject conflict
        if let Some(c) = cfg.bindings.get_mut(&ShortcutAction::Mute) {
            c.key = "F".into();
        }
        assert!(!cfg.find_conflicts().is_empty());
    }

    #[test]
    fn playlist_m3u8_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("whallie_pl_{}.m3u8", std::process::id()));
        let item = MediaItem::from_ad_hoc_path(Path::new("C:\\Music\\track1.mp3"));
        export_m3u8(&tmp, &[item]).unwrap();
        let parsed = parse_playlist_file(&tmp);
        assert_eq!(parsed.len(), 1);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn libmpv_dynamic_load_and_init() {
        let dll = Path::new("X:\\NaroLibSpace\\libmpv\\libmpv-2.dll");
        if !dll.exists() {
            return;
        }
        let mpv = MpvInstance::new(dll, "no").expect("libmpv should initialize cleanly");
        let ver = mpv.version_string();
        assert!(!ver.is_empty(), "mpv version string should be non-empty");
        println!("Verified live libmpv client API version: {}", ver);
    }
}
