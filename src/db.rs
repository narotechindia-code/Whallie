use crate::config::{builtin_eq_presets, AppSettings};
use crate::models::{EqPreset, FolderEntry, FolderKind, MediaItem, MediaType, Playlist};
use rusqlite::{params, Connection, Result as SqlResult};
use std::path::Path;

const SCHEMA_VERSION: i64 = 1;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> SqlResult<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> SqlResult<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )?;

        let current: i64 = self
            .conn
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'version'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);

        if current < 1 {
            self.conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS folders (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    path TEXT NOT NULL UNIQUE,
                    kind TEXT NOT NULL DEFAULT 'mixed',
                    added_at INTEGER NOT NULL,
                    last_scan_at INTEGER
                );

                CREATE TABLE IF NOT EXISTS media_items (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    path TEXT NOT NULL UNIQUE,
                    file_name TEXT NOT NULL,
                    media_type TEXT NOT NULL,
                    title TEXT NOT NULL DEFAULT '',
                    artist TEXT NOT NULL DEFAULT '',
                    album TEXT NOT NULL DEFAULT '',
                    album_artist TEXT NOT NULL DEFAULT '',
                    genre TEXT NOT NULL DEFAULT '',
                    year INTEGER,
                    track_no INTEGER,
                    duration_secs REAL NOT NULL DEFAULT 0.0,
                    file_size INTEGER NOT NULL DEFAULT 0,
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    codec TEXT NOT NULL DEFAULT '',
                    bitrate INTEGER NOT NULL DEFAULT 0,
                    format TEXT NOT NULL DEFAULT '',
                    modified_at INTEGER NOT NULL DEFAULT 0,
                    added_at INTEGER NOT NULL,
                    last_played_at INTEGER,
                    play_count INTEGER NOT NULL DEFAULT 0,
                    resume_pos REAL NOT NULL DEFAULT 0.0,
                    artwork_hash TEXT,
                    accent_r INTEGER,
                    accent_g INTEGER,
                    accent_b INTEGER,
                    unavailable INTEGER NOT NULL DEFAULT 0
                );

                CREATE INDEX IF NOT EXISTS idx_media_type ON media_items(media_type);
                CREATE INDEX IF NOT EXISTS idx_media_last_played ON media_items(last_played_at);
                CREATE INDEX IF NOT EXISTS idx_media_added ON media_items(added_at);

                CREATE TABLE IF NOT EXISTS playlists (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    created_at INTEGER NOT NULL,
                    updated_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS playlist_items (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    playlist_id INTEGER NOT NULL,
                    media_id INTEGER NOT NULL,
                    position INTEGER NOT NULL,
                    FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
                    FOREIGN KEY (media_id) REFERENCES media_items(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS playback_history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    media_id INTEGER NOT NULL,
                    played_at INTEGER NOT NULL,
                    position_secs REAL NOT NULL DEFAULT 0.0,
                    FOREIGN KEY (media_id) REFERENCES media_items(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS eq_presets (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    is_builtin INTEGER NOT NULL DEFAULT 0,
                    preamp_db REAL NOT NULL DEFAULT 0.0,
                    bands_json TEXT NOT NULL
                );",
            )?;

            // Seed built-in EQ presets
            for p in builtin_eq_presets() {
                let bands = serde_json::to_string(&p.bands_db).unwrap_or_else(|_| "[]".into());
                let _ = self.conn.execute(
                    "INSERT OR IGNORE INTO eq_presets (name, is_builtin, preamp_db, bands_json)
                     VALUES (?1, 1, ?2, ?3)",
                    params![p.name, p.preamp_db, bands],
                );
            }

            self.conn.execute(
                "INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('version', ?1)",
                params![SCHEMA_VERSION.to_string()],
            )?;
        }

        Ok(())
    }

    // ---- Settings ----
    pub fn load_settings(&self) -> AppSettings {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|json| serde_json::from_str::<AppSettings>(&json).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> SqlResult<()> {
        let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".into());
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('app_settings', ?1)",
            params![json],
        )?;
        Ok(())
    }

    // ---- Folders ----
    pub fn list_folders(&self) -> SqlResult<Vec<FolderEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, kind, added_at, last_scan_at FROM folders ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(FolderEntry {
                id: r.get(0)?,
                path: r.get(1)?,
                kind: FolderKind::from_db(&r.get::<_, String>(2)?),
                added_at: r.get(3)?,
                last_scan_at: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn add_folder(&self, path: &str, kind: FolderKind) -> SqlResult<()> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT OR IGNORE INTO folders (path, kind, added_at) VALUES (?1, ?2, ?3)",
            params![path, kind.as_str(), now],
        )?;
        Ok(())
    }

    pub fn remove_folder(&self, folder_id: i64, folder_path: &str) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM folders WHERE id = ?1", params![folder_id])?;
        let prefix = format!("{}%", folder_path);
        self.conn
            .execute("DELETE FROM media_items WHERE path LIKE ?1", params![prefix])?;
        Ok(())
    }

    pub fn touch_folder_scanned(&self, folder_id: i64) -> SqlResult<()> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE folders SET last_scan_at = ?1 WHERE id = ?2",
            params![now, folder_id],
        )?;
        Ok(())
    }

    // ---- Media Items ----
    pub fn upsert_media(&self, item: &MediaItem) -> SqlResult<i64> {
        let (ar, ag, ab) = match item.accent_rgb {
            Some([r, g, b]) => (Some(r as i64), Some(g as i64), Some(b as i64)),
            None => (None, None, None),
        };
        self.conn.execute(
            "INSERT INTO media_items (
                path, file_name, media_type, title, artist, album, album_artist, genre,
                year, track_no, duration_secs, file_size, width, height, codec, bitrate,
                format, modified_at, added_at, artwork_hash, accent_r, accent_g, accent_b, unavailable
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                ?17, ?18, ?19, ?20, ?21, ?22, ?23, 0
            )
            ON CONFLICT(path) DO UPDATE SET
                file_name = excluded.file_name,
                media_type = excluded.media_type,
                title = CASE WHEN excluded.title != '' THEN excluded.title ELSE media_items.title END,
                artist = CASE WHEN excluded.artist != '' THEN excluded.artist ELSE media_items.artist END,
                album = CASE WHEN excluded.album != '' THEN excluded.album ELSE media_items.album END,
                album_artist = CASE WHEN excluded.album_artist != '' THEN excluded.album_artist ELSE media_items.album_artist END,
                genre = CASE WHEN excluded.genre != '' THEN excluded.genre ELSE media_items.genre END,
                year = COALESCE(excluded.year, media_items.year),
                track_no = COALESCE(excluded.track_no, media_items.track_no),
                duration_secs = CASE WHEN excluded.duration_secs > 0 THEN excluded.duration_secs ELSE media_items.duration_secs END,
                file_size = excluded.file_size,
                width = CASE WHEN excluded.width > 0 THEN excluded.width ELSE media_items.width END,
                height = CASE WHEN excluded.height > 0 THEN excluded.height ELSE media_items.height END,
                codec = CASE WHEN excluded.codec != '' THEN excluded.codec ELSE media_items.codec END,
                bitrate = CASE WHEN excluded.bitrate > 0 THEN excluded.bitrate ELSE media_items.bitrate END,
                format = excluded.format,
                modified_at = excluded.modified_at,
                artwork_hash = COALESCE(excluded.artwork_hash, media_items.artwork_hash),
                accent_r = COALESCE(excluded.accent_r, media_items.accent_r),
                accent_g = COALESCE(excluded.accent_g, media_items.accent_g),
                accent_b = COALESCE(excluded.accent_b, media_items.accent_b),
                unavailable = 0",
            params![
                item.path,
                item.file_name,
                item.media_type.as_str(),
                item.title,
                item.artist,
                item.album,
                item.album_artist,
                item.genre,
                item.year,
                item.track_no,
                item.duration_secs,
                item.file_size as i64,
                item.width,
                item.height,
                item.codec,
                item.bitrate,
                item.format,
                item.modified_at,
                item.added_at,
                item.artwork_hash,
                ar,
                ag,
                ab,
            ],
        )?;
        self.conn
            .query_row("SELECT id FROM media_items WHERE path = ?1", params![item.path], |r| r.get(0))
    }

    pub fn load_all_media(&self) -> SqlResult<Vec<MediaItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, file_name, media_type, title, artist, album, album_artist,
                    genre, year, track_no, duration_secs, file_size, width, height,
                    codec, bitrate, format, modified_at, added_at, last_played_at,
                    play_count, resume_pos, artwork_hash, accent_r, accent_g, accent_b, unavailable
             FROM media_items
             ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map([], Self::row_to_media)?;
        rows.collect()
    }

    pub fn existing_modified_map(&self) -> SqlResult<std::collections::HashMap<String, i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, modified_at FROM media_items")?;
        let mut map = std::collections::HashMap::new();
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        for r in rows.flatten() {
            map.insert(r.0, r.1);
        }
        Ok(map)
    }

    pub fn mark_unavailable(&self, path: &str, unavailable: bool) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE media_items SET unavailable = ?1 WHERE path = ?2",
            params![if unavailable { 1 } else { 0 }, path],
        )?;
        Ok(())
    }

    pub fn record_play(&self, media_id: i64, position_secs: f64) -> SqlResult<()> {
        if media_id <= 0 {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE media_items SET last_played_at = ?1, play_count = play_count + 1, resume_pos = ?2 WHERE id = ?3",
            params![now, position_secs, media_id],
        )?;
        self.conn.execute(
            "INSERT INTO playback_history (media_id, played_at, position_secs) VALUES (?1, ?2, ?3)",
            params![media_id, now, position_secs],
        )?;
        Ok(())
    }

    pub fn update_resume_pos(&self, media_id: i64, position_secs: f64, duration_secs: f64) -> SqlResult<()> {
        if media_id <= 0 {
            return Ok(());
        }
        let pos = if duration_secs > 5.0 && position_secs > duration_secs - 3.0 {
            0.0
        } else {
            position_secs.max(0.0)
        };
        if duration_secs > 0.0 {
            self.conn.execute(
                "UPDATE media_items SET resume_pos = ?1, duration_secs = CASE WHEN duration_secs <= 0 THEN ?2 ELSE duration_secs END WHERE id = ?3",
                params![pos, duration_secs, media_id],
            )?;
        } else {
            self.conn.execute(
                "UPDATE media_items SET resume_pos = ?1 WHERE id = ?2",
                params![pos, media_id],
            )?;
        }
        Ok(())
    }

    pub fn update_video_info(&self, media_id: i64, width: u32, height: u32, duration: f64, codec: &str) -> SqlResult<()> {
        if media_id <= 0 {
            return Ok(());
        }
        self.conn.execute(
            "UPDATE media_items SET
                width = CASE WHEN ?1 > 0 THEN ?1 ELSE width END,
                height = CASE WHEN ?2 > 0 THEN ?2 ELSE height END,
                duration_secs = CASE WHEN ?3 > 0 THEN ?3 ELSE duration_secs END,
                codec = CASE WHEN ?4 != '' THEN ?4 ELSE codec END
             WHERE id = ?5",
            params![width, height, duration, codec, media_id],
        )?;
        Ok(())
    }

    pub fn update_media_thumbnail(&self, media_id: i64, artwork_hash: &str, accent: Option<[u8; 3]>) -> SqlResult<()> {
        if media_id <= 0 {
            return Ok(());
        }
        let (ar, ag, ab) = match accent {
            Some([r, g, b]) => (Some(r as i64), Some(g as i64), Some(b as i64)),
            None => (None, None, None),
        };
        self.conn.execute(
            "UPDATE media_items SET artwork_hash = ?1, accent_r = ?2, accent_g = ?3, accent_b = ?4 WHERE id = ?5",
            params![artwork_hash, ar, ag, ab, media_id],
        )?;
        Ok(())
    }

    pub fn videos_missing_thumbnails(&self) -> SqlResult<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path FROM media_items
             WHERE media_type = 'video' AND unavailable = 0
               AND (artwork_hash IS NULL OR artwork_hash = '' OR duration_secs <= 0)",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        rows.collect()
    }

    // ---- Playlists ----
    pub fn list_playlists(&self) -> SqlResult<Vec<Playlist>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, p.created_at, p.updated_at,
                    (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id = p.id)
             FROM playlists p
             ORDER BY p.updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
                item_count: r.get::<_, i64>(4)? as usize,
            })
        })?;
        rows.collect()
    }

    pub fn create_playlist(&self, name: &str) -> SqlResult<i64> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT INTO playlists (name, created_at, updated_at) VALUES (?1, ?2, ?3)",
            params![name.trim(), now, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, new_name: &str) -> SqlResult<()> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![new_name.trim(), now, id],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn playlist_items(&self, playlist_id: i64) -> SqlResult<Vec<MediaItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.path, m.file_name, m.media_type, m.title, m.artist, m.album, m.album_artist,
                    m.genre, m.year, m.track_no, m.duration_secs, m.file_size, m.width, m.height,
                    m.codec, m.bitrate, m.format, m.modified_at, m.added_at, m.last_played_at,
                    m.play_count, m.resume_pos, m.artwork_hash, m.accent_r, m.accent_g, m.accent_b, m.unavailable
             FROM playlist_items pi
             JOIN media_items m ON m.id = pi.media_id
             WHERE pi.playlist_id = ?1
             ORDER BY pi.position ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], Self::row_to_media)?;
        rows.collect()
    }

    pub fn set_playlist_items(&self, playlist_id: i64, media_ids: &[i64]) -> SqlResult<()> {
        self.conn.execute(
            "DELETE FROM playlist_items WHERE playlist_id = ?1",
            params![playlist_id],
        )?;
        for (idx, mid) in media_ids.iter().enumerate() {
            if *mid > 0 {
                self.conn.execute(
                    "INSERT INTO playlist_items (playlist_id, media_id, position) VALUES (?1, ?2, ?3)",
                    params![playlist_id, mid, idx as i64],
                )?;
            }
        }
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        Ok(())
    }

    pub fn add_to_playlist(&self, playlist_id: i64, media_id: i64) -> SqlResult<()> {
        if media_id <= 0 {
            return Ok(());
        }
        let next_pos: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_items WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        self.conn.execute(
            "INSERT INTO playlist_items (playlist_id, media_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, media_id, next_pos],
        )?;
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        Ok(())
    }

    // ---- EQ Presets ----
    pub fn list_eq_presets(&self) -> SqlResult<Vec<EqPreset>> {
        let mut stmt = self.conn.prepare(
            "SELECT name, is_builtin, preamp_db, bands_json FROM eq_presets ORDER BY is_builtin DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let json: String = r.get(3)?;
            let bands: [f32; 10] = serde_json::from_str(&json).unwrap_or([0.0; 10]);
            Ok(EqPreset {
                name: r.get(0)?,
                is_builtin: r.get::<_, i64>(1)? != 0,
                preamp_db: r.get(2)?,
                bands_db: bands,
            })
        })?;
        rows.collect()
    }

    pub fn save_custom_eq_preset(&self, name: &str, preamp_db: f32, bands: &[f32; 10]) -> SqlResult<()> {
        let json = serde_json::to_string(bands).unwrap_or_else(|_| "[]".into());
        self.conn.execute(
            "INSERT OR REPLACE INTO eq_presets (name, is_builtin, preamp_db, bands_json)
             VALUES (?1, 0, ?2, ?3)",
            params![name.trim(), preamp_db, json],
        )?;
        Ok(())
    }

    pub fn delete_custom_eq_preset(&self, name: &str) -> SqlResult<()> {
        self.conn.execute(
            "DELETE FROM eq_presets WHERE name = ?1 AND is_builtin = 0",
            params![name],
        )?;
        Ok(())
    }

    // ---- Maintenance ----
    pub fn vacuum(&self) -> SqlResult<()> {
        self.conn.execute_batch("VACUUM;")
    }

    pub fn clear_missing_media(&self) -> SqlResult<usize> {
        self.conn.execute("DELETE FROM media_items WHERE unavailable = 1", [])
    }

    pub fn stats(&self) -> (usize, usize, usize, usize) {
        let audio = self
            .conn
            .query_row("SELECT COUNT(*) FROM media_items WHERE media_type = 'audio'", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        let video = self
            .conn
            .query_row("SELECT COUNT(*) FROM media_items WHERE media_type = 'video'", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        let playlists = self
            .conn
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        let history = self
            .conn
            .query_row("SELECT COUNT(*) FROM playback_history", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize;
        (audio, video, playlists, history)
    }

    fn row_to_media(r: &rusqlite::Row<'_>) -> SqlResult<MediaItem> {
        let ar: Option<i64> = r.get(24)?;
        let ag: Option<i64> = r.get(25)?;
        let ab: Option<i64> = r.get(26)?;
        let accent_rgb = match (ar, ag, ab) {
            (Some(rr), Some(gg), Some(bb)) => Some([rr as u8, gg as u8, bb as u8]),
            _ => None,
        };
        Ok(MediaItem {
            id: r.get(0)?,
            path: r.get(1)?,
            file_name: r.get(2)?,
            media_type: MediaType::from_db(&r.get::<_, String>(3)?),
            title: r.get(4)?,
            artist: r.get(5)?,
            album: r.get(6)?,
            album_artist: r.get(7)?,
            genre: r.get(8)?,
            year: r.get(9)?,
            track_no: r.get(10)?,
            duration_secs: r.get(11)?,
            file_size: r.get::<_, i64>(12)?.max(0) as u64,
            width: r.get::<_, i64>(13)?.max(0) as u32,
            height: r.get::<_, i64>(14)?.max(0) as u32,
            codec: r.get(15)?,
            bitrate: r.get::<_, i64>(16)?.max(0) as u32,
            format: r.get(17)?,
            modified_at: r.get(18)?,
            added_at: r.get(19)?,
            last_played_at: r.get(20)?,
            play_count: r.get(21)?,
            resume_pos: r.get(22)?,
            artwork_hash: r.get(23)?,
            accent_rgb,
            unavailable: r.get::<_, i64>(27)? != 0,
        })
    }
}
