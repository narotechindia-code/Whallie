using System.Security.Cryptography;
using System.Text;
using Whallie.Models;
using Windows.Graphics.Imaging;
using Windows.Storage;
using Windows.Storage.FileProperties;
using Windows.Storage.Streams;

namespace Whallie.Services;

public sealed class LibraryScanner
{
    private readonly DatabaseService _db;
    private readonly AppPaths _paths;
    private CancellationTokenSource? _cts;

    public bool IsScanning { get; private set; }
    public event Action<int>? Progress;
    public event Action? ThumbnailReady;
    public event Action<int>? Finished;

    public LibraryScanner(DatabaseService db, AppPaths paths)
    {
        _db = db;
        _paths = paths;
    }

    public void Cancel() => _cts?.Cancel();

    public void StartScan()
    {
        if (IsScanning) return;
        IsScanning = true;
        _cts = new CancellationTokenSource();
        var ct = _cts.Token;

        Task.Run(async () =>
        {
            int added = 0;
            try
            {
                var folders = _db.GetFolders();
                var existing = _db.GetAllMedia().ToDictionary(m => m.Path, StringComparer.OrdinalIgnoreCase);

                var batch = new List<MediaItem>(200);
                var seenPaths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

                foreach (var folder in folders)
                {
                    if (ct.IsCancellationRequested) break;
                    if (!Directory.Exists(folder.Path)) continue;

                    IEnumerable<string> files;
                    try
                    {
                        files = Directory.EnumerateFiles(folder.Path, "*.*", new EnumerationOptions
                        {
                            RecurseSubdirectories = true,
                            IgnoreInaccessible = true,
                            AttributesToSkip = System.IO.FileAttributes.System | System.IO.FileAttributes.Hidden
                        });
                    }
                    catch { continue; }

                    foreach (var file in files)
                    {
                        if (ct.IsCancellationRequested) break;
                        if (!seenPaths.Add(file)) continue;
                        var mtype = MediaFormats.Classify(file);
                        if (mtype == null) continue;
                        if (file.Contains(@"\node_modules\", StringComparison.OrdinalIgnoreCase) || file.Contains(@"\.git\", StringComparison.OrdinalIgnoreCase) || file.Contains(@"\obj\", StringComparison.OrdinalIgnoreCase) || file.Contains(@"\bin\", StringComparison.OrdinalIgnoreCase)) continue;

                        FileInfo fi2;
                        long mtime;
                        try
                        {
                            fi2 = new FileInfo(file);
                            mtime = new DateTimeOffset(fi2.LastWriteTimeUtc).ToUnixTimeSeconds();
                        }
                        catch { continue; }

                        if (existing.TryGetValue(file, out var prev) && prev.ModifiedAt == mtime) continue;

                        batch.Add(new MediaItem
                        {
                            Path = file,
                            FileName = fi2.Name,
                            MediaType = mtype,
                            Title = Path.GetFileNameWithoutExtension(fi2.Name),
                            Format = fi2.Extension.TrimStart('.').ToUpperInvariant(),
                            FileSize = fi2.Length,
                            ModifiedAt = mtime,
                            AddedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                        });
                        added++;

                        if (batch.Count >= 200)
                        {
                            _db.UpsertMediaBatch(batch);
                            batch.Clear();
                            Progress?.Invoke(added);
                        }
                    }
                }

                if (batch.Count > 0)
                {
                    _db.UpsertMediaBatch(batch);
                    batch.Clear();
                    Progress?.Invoke(added);
                }

                // Extract real embedded album artwork for music files via Windows Shell Thumbnail API
                if (!ct.IsCancellationRequested)
                {
                    var pendingAudio = _db.GetAllMedia()
                        .Where(m => m.IsAudio && !m.HasThumbnail && File.Exists(m.Path))
                        .ToList();
                    if (pendingAudio.Count > 0)
                        await ExtractMusicArtAsync(pendingAudio, ct);
                }

                // Extract real video thumbnails + duration + dimensions via bundled libmpv-2.dll
                var mpvDll = _paths.FindLibMpv();
                if (!ct.IsCancellationRequested && mpvDll != null)
                {
                    var pending = _db.GetAllMedia()
                        .Where(m => m.IsVideo && (!m.HasThumbnail || m.DurationSecs <= 0) && File.Exists(m.Path))
                        .ToList();
                    if (pending.Count > 0)
                    {
                        await ExtractThumbnailsAsync(mpvDll, pending, ct);
                    }
                }
            }
            finally
            {
                IsScanning = false;
                Finished?.Invoke(added);
            }
        }, ct);
    }

    private async Task ExtractMusicArtAsync(List<MediaItem> audios, CancellationToken ct)
    {
        foreach (var item in audios)
        {
            if (ct.IsCancellationRequested) break;
            try
            {
                var file = await StorageFile.GetFileFromPathAsync(item.Path);
                using var thumb = await file.GetThumbnailAsync(ThumbnailMode.MusicView, 360, ThumbnailOptions.UseCurrentScale);
                if (thumb == null || thumb.Type != ThumbnailType.Image) continue;

                var hash = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(item.Path)))[..16].ToLowerInvariant();
                var ext = (thumb.ContentType?.Contains("jpeg", StringComparison.OrdinalIgnoreCase) ?? false) ? ".jpg" : ".png";
                var dest = Path.Combine(_paths.ArtworkDir, $"a_{hash}{ext}");
                using var outFs = File.Create(dest);
                using var inStream = thumb.AsStreamForRead();
                await inStream.CopyToAsync(outFs, ct);

                double dur = item.DurationSecs;
                try
                {
                    var props = await file.Properties.GetMusicPropertiesAsync();
                    if (props.Duration.TotalSeconds > 0.5) dur = props.Duration.TotalSeconds;
                }
                catch { }

                _db.UpdateMediaProbe(item.Id, dur, 0, 0, "", dest);
                ThumbnailReady?.Invoke();
            }
            catch { }
        }
    }

    private async Task ExtractThumbnailsAsync(string mpvDll, List<MediaItem> videos, CancellationToken ct)
    {
        MpvNative? mpv = null;
        try
        {
            mpv = new MpvNative(mpvDll, "no", audioNull: true);
            mpv.SetProperty("mute", "yes");
            mpv.SetPropertyFlag("pause", true);
            mpv.InitSwRender();

            const int maxW = 480, maxH = 270;
            var bgra = new byte[maxW * maxH * 4];

            foreach (var item in videos)
            {
                if (ct.IsCancellationRequested) break;
                var hash = Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(item.Path)))[..16].ToLowerInvariant();
                var dest = Path.Combine(_paths.ArtworkDir, $"v_{hash}.png");

                mpv.SetProperty("start", "none");
                mpv.SetPropertyFlag("pause", true);
                if (mpv.Command("loadfile", item.Path, "replace") < 0) continue;

                var loaded = false;
                var startWait = Environment.TickCount64;
                while (Environment.TickCount64 - startWait < 4000 && !ct.IsCancellationRequested)
                {
                    var (eid, _, _) = mpv.PollEvent();
                    if (eid == MpvNative.MPV_EVENT_FILE_LOADED) { loaded = true; break; }
                    if (eid == MpvNative.MPV_EVENT_END_FILE) break;
                    Thread.Sleep(12);
                }
                if (!loaded) continue;

                var dur = mpv.GetDouble("duration") ?? 0;
                var w = (int)(mpv.GetInt("width") ?? 0);
                var h = (int)(mpv.GetInt("height") ?? 0);
                var codec = mpv.GetString("video-codec") ?? "";

                if (dur > 1.2)
                {
                    var seekAt = Math.Clamp(dur * 0.25, 0.8, Math.Min(25.0, dur * 0.55));
                    mpv.Command("seek", seekAt.ToString("F2", System.Globalization.CultureInfo.InvariantCulture), "absolute+keyframes");
                    var sw = Environment.TickCount64;
                    while (Environment.TickCount64 - sw < 800)
                    {
                        var (eid, _, _) = mpv.PollEvent();
                        if (eid == MpvNative.MPV_EVENT_NONE && mpv.NeedsRender()) break;
                        Thread.Sleep(15);
                    }
                }

                int rw = maxW, rh = maxH;
                if (w > 0 && h > 0)
                {
                    double ar = (double)w / h;
                    if (ar >= 16.0 / 9.0) { rw = maxW; rh = Math.Clamp((int)Math.Round(maxW / ar), 90, maxH); }
                    else { rh = maxH; rw = Math.Clamp((int)Math.Round(maxH * ar), 90, maxW); }
                }

                string? savedThumb = null;
                if (mpv.RenderBgra(rw, rh, bgra))
                {
                    int len = rw * rh * 4;
                    for (int i = 3; i < len; i += 4) bgra[i] = 255;

                    try
                    {
                        using var stream = new InMemoryRandomAccessStream();
                        var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
                        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, (uint)rw, (uint)rh, 96, 96, bgra[..len]);
                        await encoder.FlushAsync();

                        stream.Seek(0);
                        using var outFs = File.Create(dest);
                        using var netStream = stream.AsStreamForRead();
                        await netStream.CopyToAsync(outFs, ct);
                        savedThumb = dest;
                    }
                    catch { }
                }

                _db.UpdateMediaProbe(item.Id, dur, w, h, codec, savedThumb);
                if (savedThumb != null) ThumbnailReady?.Invoke();
            }
        }
        catch { }
        finally
        {
            mpv?.Dispose();
        }
    }

    public static List<string> ParsePlaylist(string filePath)
    {
        var list = new List<string>();
        var baseDir = Path.GetDirectoryName(filePath) ?? ".";
        var isPls = Path.GetExtension(filePath).Equals(".pls", StringComparison.OrdinalIgnoreCase);
        foreach (var raw in File.ReadAllLines(filePath))
        {
            var line = raw.Trim();
            if (string.IsNullOrEmpty(line) || line.StartsWith('#')) continue;
            if (isPls)
            {
                if (line.StartsWith("File", StringComparison.OrdinalIgnoreCase) && line.Contains('='))
                {
                    var val = line[(line.IndexOf('=') + 1)..].Trim();
                    list.Add(Path.IsPathRooted(val) ? val : Path.Combine(baseDir, val));
                }
            }
            else
            {
                list.Add(Path.IsPathRooted(line) ? line : Path.Combine(baseDir, line));
            }
        }
        return list;
    }

    public static void ExportM3U8(string filePath, IEnumerable<MediaItem> items)
    {
        var sb = new StringBuilder("#EXTM3U\n");
        foreach (var it in items)
        {
            sb.AppendLine($"#EXTINF:{(int)Math.Round(it.DurationSecs)},{it.DisplayArtist} - {it.DisplayTitle}");
            sb.AppendLine(it.Path);
        }
        File.WriteAllText(filePath, sb.ToString());
    }
}
