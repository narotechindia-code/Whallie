using System.Text.Json;
using Microsoft.Data.Sqlite;
using Whallie.Models;

namespace Whallie.Services;

public sealed class DatabaseService
{
    private readonly string _connStr;
    private readonly object _lock = new();

    public DatabaseService(string dbPath)
    {
        _connStr = new SqliteConnectionStringBuilder { DataSource = dbPath, Mode = SqliteOpenMode.ReadWriteCreate }.ToString();
        Migrate();
    }

    private SqliteConnection Open()
    {
        var conn = new SqliteConnection(_connStr);
        conn.Open();
        using var cmd = conn.CreateCommand();
        cmd.CommandText = "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;";
        cmd.ExecuteNonQuery();
        return conn;
    }

    private void Migrate()
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                CREATE TABLE IF NOT EXISTS folders (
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
                    genre TEXT NOT NULL DEFAULT '',
                    year INTEGER,
                    duration_secs REAL NOT NULL DEFAULT 0,
                    file_size INTEGER NOT NULL DEFAULT 0,
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    codec TEXT NOT NULL DEFAULT '',
                    format TEXT NOT NULL DEFAULT '',
                    modified_at INTEGER NOT NULL DEFAULT 0,
                    added_at INTEGER NOT NULL,
                    last_played_at INTEGER,
                    play_count INTEGER NOT NULL DEFAULT 0,
                    resume_pos REAL NOT NULL DEFAULT 0,
                    thumb_path TEXT,
                    unavailable INTEGER NOT NULL DEFAULT 0,
                    is_favorite INTEGER NOT NULL DEFAULT 0
                );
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
                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS eq_presets (
                    name TEXT PRIMARY KEY,
                    preamp_db REAL NOT NULL,
                    bands_json TEXT NOT NULL
                );
            """;
            cmd.ExecuteNonQuery();

            // Safe upgrade migration for existing databases missing is_favorite
            try
            {
                using var alt = conn.CreateCommand();
                alt.CommandText = "ALTER TABLE media_items ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0";
                alt.ExecuteNonQuery();
            }
            catch { }
        }
    }

    public AppSettings LoadSettings()
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "SELECT value FROM settings WHERE key='app_settings'";
            var json = cmd.ExecuteScalar() as string;
            if (!string.IsNullOrEmpty(json))
            {
                try { return JsonSerializer.Deserialize<AppSettings>(json) ?? new(); } catch { }
            }
            return new AppSettings();
        }
    }

    public void SaveSettings(AppSettings settings)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "INSERT OR REPLACE INTO settings (key, value) VALUES ('app_settings', $v)";
            cmd.Parameters.AddWithValue("$v", JsonSerializer.Serialize(settings));
            cmd.ExecuteNonQuery();
        }
    }

    public List<FolderEntry> GetFolders()
    {
        lock (_lock)
        {
            var list = new List<FolderEntry>();
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "SELECT id, path, kind, added_at, last_scan_at FROM folders ORDER BY added_at DESC";
            using var r = cmd.ExecuteReader();
            while (r.Read())
            {
                list.Add(new FolderEntry
                {
                    Id = r.GetInt64(0),
                    Path = r.GetString(1),
                    Kind = r.GetString(2),
                    AddedAt = r.GetInt64(3),
                    LastScanAt = r.IsDBNull(4) ? null : r.GetInt64(4)
                });
            }
            return list;
        }
    }

    public void AddFolder(string path, string kind = "mixed")
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "INSERT OR IGNORE INTO folders (path, kind, added_at) VALUES ($p, $k, $t)";
            cmd.Parameters.AddWithValue("$p", path);
            cmd.Parameters.AddWithValue("$k", kind);
            cmd.Parameters.AddWithValue("$t", DateTimeOffset.UtcNow.ToUnixTimeSeconds());
            cmd.ExecuteNonQuery();
        }
    }

    public void RemoveFolder(long id, string path)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "DELETE FROM folders WHERE id=$id; DELETE FROM media_items WHERE path LIKE $pref;";
            cmd.Parameters.AddWithValue("$id", id);
            cmd.Parameters.AddWithValue("$pref", path + "%");
            cmd.ExecuteNonQuery();
        }
    }

    public List<MediaItem> GetAllMedia()
    {
        lock (_lock)
        {
            var list = new List<MediaItem>();
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                SELECT id, path, file_name, media_type, title, artist, album, genre, year,
                       duration_secs, file_size, width, height, codec, format, modified_at,
                       added_at, last_played_at, play_count, resume_pos, thumb_path, unavailable, is_favorite
                FROM media_items ORDER BY added_at DESC
            """;
            using var r = cmd.ExecuteReader();
            while (r.Read()) list.Add(ReadMedia(r));
            return list;
        }
    }

    public long UpsertMedia(MediaItem item)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                INSERT INTO media_items (path, file_name, media_type, title, artist, album, genre, year,
                    duration_secs, file_size, width, height, codec, format, modified_at, added_at, thumb_path, unavailable)
                VALUES ($p, $fn, $mt, $t, $a, $al, $g, $y, $d, $fs, $w, $h, $c, $fmt, $m, $ad, $th, 0)
                ON CONFLICT(path) DO UPDATE SET
                    file_name=excluded.file_name,
                    file_size=excluded.file_size,
                    modified_at=excluded.modified_at,
                    unavailable=0;
                SELECT id FROM media_items WHERE path=$p;
            """;
            cmd.Parameters.AddWithValue("$p", item.Path);
            cmd.Parameters.AddWithValue("$fn", item.FileName);
            cmd.Parameters.AddWithValue("$mt", item.MediaType);
            cmd.Parameters.AddWithValue("$t", item.Title);
            cmd.Parameters.AddWithValue("$a", item.Artist);
            cmd.Parameters.AddWithValue("$al", item.Album);
            cmd.Parameters.AddWithValue("$g", item.Genre);
            cmd.Parameters.AddWithValue("$y", (object?)item.Year ?? DBNull.Value);
            cmd.Parameters.AddWithValue("$d", item.DurationSecs);
            cmd.Parameters.AddWithValue("$fs", item.FileSize);
            cmd.Parameters.AddWithValue("$w", item.Width);
            cmd.Parameters.AddWithValue("$h", item.Height);
            cmd.Parameters.AddWithValue("$c", item.Codec);
            cmd.Parameters.AddWithValue("$fmt", item.Format);
            cmd.Parameters.AddWithValue("$m", item.ModifiedAt);
            cmd.Parameters.AddWithValue("$ad", item.AddedAt);
            cmd.Parameters.AddWithValue("$th", (object?)item.ThumbnailPath ?? DBNull.Value);
            return Convert.ToInt64(cmd.ExecuteScalar());
        }
    }

    public void UpdateMediaProbe(long id, double duration, int w, int h, string codec, string? thumbPath)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                UPDATE media_items SET
                    duration_secs = CASE WHEN $d > 0 THEN $d ELSE duration_secs END,
                    width = CASE WHEN $w > 0 THEN $w ELSE width END,
                    height = CASE WHEN $h > 0 THEN $h ELSE height END,
                    codec = CASE WHEN $c != '' THEN $c ELSE codec END,
                    thumb_path = COALESCE($th, thumb_path)
                WHERE id = $id
            """;
            cmd.Parameters.AddWithValue("$d", duration);
            cmd.Parameters.AddWithValue("$w", w);
            cmd.Parameters.AddWithValue("$h", h);
            cmd.Parameters.AddWithValue("$c", codec);
            cmd.Parameters.AddWithValue("$th", (object?)thumbPath ?? DBNull.Value);
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public void UpdateMediaPath(long id, string newPath)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "UPDATE media_items SET path=$p, file_name=$fn WHERE id=$id";
            cmd.Parameters.AddWithValue("$p", newPath);
            cmd.Parameters.AddWithValue("$fn", Path.GetFileName(newPath));
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public void AppendToPlaylist(long playlistId, IEnumerable<long> mediaIds)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var tx = conn.BeginTransaction();
            long maxPos;
            using (var c0 = conn.CreateCommand())
            {
                c0.Transaction = tx;
                c0.CommandText = "SELECT COALESCE(MAX(position), -1) FROM playlist_items WHERE playlist_id=$pid";
                c0.Parameters.AddWithValue("$pid", playlistId);
                maxPos = Convert.ToInt64(c0.ExecuteScalar());
            }
            foreach (var mid in mediaIds.Where(id => id > 0))
            {
                using var c1 = conn.CreateCommand();
                c1.Transaction = tx;
                c1.CommandText = "INSERT INTO playlist_items (playlist_id, media_id, position) VALUES ($pid, $mid, $pos)";
                c1.Parameters.AddWithValue("$pid", playlistId);
                c1.Parameters.AddWithValue("$mid", mid);
                c1.Parameters.AddWithValue("$pos", ++maxPos);
                c1.ExecuteNonQuery();
            }
            using (var c2 = conn.CreateCommand())
            {
                c2.Transaction = tx;
                c2.CommandText = "UPDATE playlists SET updated_at=$u WHERE id=$pid";
                c2.Parameters.AddWithValue("$u", DateTimeOffset.UtcNow.ToUnixTimeSeconds());
                c2.Parameters.AddWithValue("$pid", playlistId);
                c2.ExecuteNonQuery();
            }
            tx.Commit();
        }
    }

    public void RecordPlay(long id, double pos)
    {
        if (id <= 0) return;
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "UPDATE media_items SET last_played_at=$now, play_count=play_count+1, resume_pos=$pos WHERE id=$id";
            cmd.Parameters.AddWithValue("$now", DateTimeOffset.UtcNow.ToUnixTimeSeconds());
            cmd.Parameters.AddWithValue("$pos", pos);
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public void UpdateResume(long id, double pos, double dur)
    {
        if (id <= 0) return;
        var cleanPos = (dur > 5 && pos > dur - 3) ? 0 : Math.Max(0, pos);
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "UPDATE media_items SET resume_pos=$pos, duration_secs=CASE WHEN duration_secs<=0 AND $dur>0 THEN $dur ELSE duration_secs END WHERE id=$id";
            cmd.Parameters.AddWithValue("$pos", cleanPos);
            cmd.Parameters.AddWithValue("$dur", dur);
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public List<PlaylistEntry> GetPlaylists()
    {
        lock (_lock)
        {
            var list = new List<PlaylistEntry>();
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                SELECT p.id, p.name, p.created_at, p.updated_at,
                       (SELECT COUNT(*) FROM playlist_items pi WHERE pi.playlist_id=p.id)
                FROM playlists p ORDER BY p.updated_at DESC
            """;
            using var r = cmd.ExecuteReader();
            while (r.Read())
            {
                list.Add(new PlaylistEntry
                {
                    Id = r.GetInt64(0),
                    Name = r.GetString(1),
                    CreatedAt = r.GetInt64(2),
                    UpdatedAt = r.GetInt64(3),
                    ItemCount = r.GetInt32(4)
                });
            }
            return list;
        }
    }

    public long CreatePlaylist(string name)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            var now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            cmd.CommandText = "INSERT INTO playlists (name, created_at, updated_at) VALUES ($n, $t, $t); SELECT last_insert_rowid();";
            cmd.Parameters.AddWithValue("$n", name.Trim());
            cmd.Parameters.AddWithValue("$t", now);
            return Convert.ToInt64(cmd.ExecuteScalar());
        }
    }

    public void DeletePlaylist(long id)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "DELETE FROM playlists WHERE id=$id";
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public void SetFavorites(IEnumerable<long> ids, bool fav)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var tx = conn.BeginTransaction();
            using var cmd = conn.CreateCommand();
            cmd.Transaction = tx;
            cmd.CommandText = "UPDATE media_items SET is_favorite=$f WHERE id=$id";
            cmd.Parameters.AddWithValue("$f", fav ? 1 : 0);
            var pId = cmd.Parameters.Add("$id", SqliteType.Integer);
            foreach (var id in ids.Where(i => i > 0))
            {
                pId.Value = id;
                cmd.ExecuteNonQuery();
            }
            tx.Commit();
        }
    }

    public List<MediaItem> GetPlaylistItems(long playlistId)
    {
        lock (_lock)
        {
            var list = new List<MediaItem>();
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = """
                SELECT m.id, m.path, m.file_name, m.media_type, m.title, m.artist, m.album, m.genre, m.year,
                       m.duration_secs, m.file_size, m.width, m.height, m.codec, m.format, m.modified_at,
                       m.added_at, m.last_played_at, m.play_count, m.resume_pos, m.thumb_path, m.unavailable, m.is_favorite
                FROM playlist_items pi JOIN media_items m ON m.id=pi.media_id
                WHERE pi.playlist_id=$pid ORDER BY pi.position ASC
            """;
            cmd.Parameters.AddWithValue("$pid", playlistId);
            using var r = cmd.ExecuteReader();
            while (r.Read()) list.Add(ReadMedia(r));
            return list;
        }
    }

    public void SetPlaylistItems(long playlistId, IEnumerable<long> mediaIds)
    {
        lock (_lock)
        {
            using var conn = Open();
            using var tx = conn.BeginTransaction();
            using (var del = conn.CreateCommand())
            {
                del.Transaction = tx;
                del.CommandText = "DELETE FROM playlist_items WHERE playlist_id=$pid";
                del.Parameters.AddWithValue("$pid", playlistId);
                del.ExecuteNonQuery();
            }
            int pos = 0;
            foreach (var mid in mediaIds.Where(x => x > 0))
            {
                using var ins = conn.CreateCommand();
                ins.Transaction = tx;
                ins.CommandText = "INSERT INTO playlist_items (playlist_id, media_id, position) VALUES ($pid, $mid, $pos)";
                ins.Parameters.AddWithValue("$pid", playlistId);
                ins.Parameters.AddWithValue("$mid", mid);
                ins.Parameters.AddWithValue("$pos", pos++);
                ins.ExecuteNonQuery();
            }
            using (var upd = conn.CreateCommand())
            {
                upd.Transaction = tx;
                upd.CommandText = "UPDATE playlists SET updated_at=$t WHERE id=$pid";
                upd.Parameters.AddWithValue("$t", DateTimeOffset.UtcNow.ToUnixTimeSeconds());
                upd.Parameters.AddWithValue("$pid", playlistId);
                upd.ExecuteNonQuery();
            }
            tx.Commit();
        }
    }

    public void AddToPlaylist(long playlistId, long mediaId)
    {
        if (mediaId <= 0) return;
        var cur = GetPlaylistItems(playlistId).Select(m => m.Id).ToList();
        cur.Add(mediaId);
        SetPlaylistItems(playlistId, cur);
    }

    public void Vacuum()
    {
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "VACUUM;";
            cmd.ExecuteNonQuery();
        }
    }

    public void RemoveMedia(long id)
    {
        if (id <= 0) return;
        lock (_lock)
        {
            using var conn = Open();
            using var cmd = conn.CreateCommand();
            cmd.CommandText = "DELETE FROM media_items WHERE id=$id";
            cmd.Parameters.AddWithValue("$id", id);
            cmd.ExecuteNonQuery();
        }
    }

    public int UpsertMediaBatch(IReadOnlyList<MediaItem> items)
    {
        if (items.Count == 0) return 0;
        lock (_lock)
        {
            using var conn = Open();
            using var tx = conn.BeginTransaction();
            using var cmd = conn.CreateCommand();
            cmd.Transaction = tx;
            cmd.CommandText = """
                INSERT INTO media_items (path, file_name, media_type, title, artist, album, genre, year,
                    duration_secs, file_size, width, height, codec, format, modified_at, added_at, thumb_path, unavailable)
                VALUES ($p, $fn, $mt, $t, $a, $al, $g, $y, $d, $fs, $w, $h, $c, $fmt, $m, $ad, $th, 0)
                ON CONFLICT(path) DO UPDATE SET
                    file_name=excluded.file_name,
                    media_type=excluded.media_type,
                    file_size=excluded.file_size,
                    modified_at=excluded.modified_at,
                    unavailable=0;
            """;
            var pPath = cmd.Parameters.Add("$p", SqliteType.Text);
            var pFn = cmd.Parameters.Add("$fn", SqliteType.Text);
            var pMt = cmd.Parameters.Add("$mt", SqliteType.Text);
            var pT = cmd.Parameters.Add("$t", SqliteType.Text);
            var pA = cmd.Parameters.Add("$a", SqliteType.Text);
            var pAl = cmd.Parameters.Add("$al", SqliteType.Text);
            var pG = cmd.Parameters.Add("$g", SqliteType.Text);
            var pY = cmd.Parameters.Add("$y", SqliteType.Integer);
            var pD = cmd.Parameters.Add("$d", SqliteType.Real);
            var pFs = cmd.Parameters.Add("$fs", SqliteType.Integer);
            var pW = cmd.Parameters.Add("$w", SqliteType.Integer);
            var pH = cmd.Parameters.Add("$h", SqliteType.Integer);
            var pC = cmd.Parameters.Add("$c", SqliteType.Text);
            var pFmt = cmd.Parameters.Add("$fmt", SqliteType.Text);
            var pM = cmd.Parameters.Add("$m", SqliteType.Integer);
            var pAd = cmd.Parameters.Add("$ad", SqliteType.Integer);
            var pTh = cmd.Parameters.Add("$th", SqliteType.Text);

            int count = 0;
            foreach (var item in items)
            {
                pPath.Value = item.Path;
                pFn.Value = item.FileName;
                pMt.Value = item.MediaType;
                pT.Value = item.Title;
                pA.Value = item.Artist;
                pAl.Value = item.Album;
                pG.Value = item.Genre;
                pY.Value = (object?)item.Year ?? DBNull.Value;
                pD.Value = item.DurationSecs;
                pFs.Value = item.FileSize;
                pW.Value = item.Width;
                pH.Value = item.Height;
                pC.Value = item.Codec;
                pFmt.Value = item.Format;
                pM.Value = item.ModifiedAt;
                pAd.Value = item.AddedAt;
                pTh.Value = (object?)item.ThumbnailPath ?? DBNull.Value;
                cmd.ExecuteNonQuery();
                count++;
            }
            tx.Commit();
            return count;
        }
    }

    public int PruneMissing()
    {
        lock (_lock)
        {
            using var conn = Open();
            var missingIds = new List<long>();
            using (var sel = conn.CreateCommand())
            {
                sel.CommandText = "SELECT id, path FROM media_items";
                using var r = sel.ExecuteReader();
                while (r.Read())
                {
                    if (!File.Exists(r.GetString(1)))
                        missingIds.Add(r.GetInt64(0));
                }
            }
            if (missingIds.Count == 0) return 0;
            using var tx = conn.BeginTransaction();
            using var del = conn.CreateCommand();
            del.Transaction = tx;
            del.CommandText = "DELETE FROM media_items WHERE id=$id";
            var pid = del.Parameters.Add("$id", SqliteType.Integer);
            int removed = 0;
            foreach (var id in missingIds)
            {
                pid.Value = id;
                removed += del.ExecuteNonQuery();
            }
            tx.Commit();
            return removed;
        }
    }

    private static MediaItem ReadMedia(SqliteDataReader r) => new()
    {
        Id = r.GetInt64(0),
        Path = r.GetString(1),
        FileName = r.GetString(2),
        MediaType = r.GetString(3),
        Title = r.GetString(4),
        Artist = r.GetString(5),
        Album = r.GetString(6),
        Genre = r.GetString(7),
        Year = r.IsDBNull(8) ? null : r.GetInt32(8),
        DurationSecs = r.GetDouble(9),
        FileSize = r.GetInt64(10),
        Width = r.GetInt32(11),
        Height = r.GetInt32(12),
        Codec = r.GetString(13),
        Format = r.GetString(14),
        ModifiedAt = r.GetInt64(15),
        AddedAt = r.GetInt64(16),
        LastPlayedAt = r.IsDBNull(17) ? null : r.GetInt64(17),
        PlayCount = r.GetInt64(18),
        ResumePos = r.GetDouble(19),
        ThumbnailPath = r.IsDBNull(20) ? null : r.GetString(20),
        Unavailable = r.GetInt64(21) != 0,
        IsFavorite = r.FieldCount > 22 && r.GetInt64(22) != 0
    };
}
