using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Text.Json.Serialization;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;

namespace Whallie.Models;

public sealed class TimeTooltipConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is double d ? MediaFormats.FormatTime(d) : "0:00";

    public object ConvertBack(object value, Type targetType, object parameter, string language) => 0.0;
}

public static class MediaFormats
{
    public static readonly HashSet<string> AudioExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".mp3", ".flac", ".wav", ".aac", ".m4a", ".ogg", ".opus", ".wma", ".aiff", ".aif", ".alac", ".ape", ".wv", ".mka"
    };

    public static readonly HashSet<string> VideoExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".mp4", ".mkv", ".avi", ".mov", ".wmv", ".webm", ".mpeg", ".mpg", ".flv", ".ts", ".m2ts", ".m4v", ".3gp", ".ogv", ".vob"
    };

    public static readonly HashSet<string> ImageExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".ico", ".tif", ".tiff"
    };

    public static readonly HashSet<string> DocumentExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".pdf", ".xlsx", ".xlsm", ".csv", ".tsv", ".docx", ".txt", ".md", ".json", ".xml", ".log", ".ini", ".yaml", ".yml", ".toml", ".cs", ".rs", ".py", ".js", ".html", ".css"
    };

    public static readonly string[] SubtitleExtensions = [".srt", ".ass", ".ssa", ".vtt"];
    public static readonly string[] PlaylistExtensions = [".m3u", ".m3u8", ".pls"];

    public static string? Classify(string path)
    {
        var ext = Path.GetExtension(path);
        if (AudioExtensions.Contains(ext)) return "audio";
        if (VideoExtensions.Contains(ext)) return "video";
        if (ImageExtensions.Contains(ext)) return "image";
        if (DocumentExtensions.Contains(ext)) return "document";
        return null;
    }

    public static bool IsStreamUrl(string url)
    {
        if (string.IsNullOrWhiteSpace(url)) return false;
        var u = url.Trim().ToLowerInvariant();
        return u.StartsWith("http://") || u.StartsWith("https://") ||
               u.StartsWith("rtsp://") || u.StartsWith("rtmp://") ||
               u.StartsWith("mms://") || u.StartsWith("udp://");
    }

    public static string FormatTime(double secs)
    {
        if (!double.IsFinite(secs) || secs < 0) return "0:00";
        var t = TimeSpan.FromSeconds(secs);
        return t.TotalHours >= 1
            ? $"{(int)t.TotalHours}:{t.Minutes:D2}:{t.Seconds:D2}"
            : $"{t.Minutes}:{t.Seconds:D2}";
    }

    public static Uri? SafeFileUri(string? path)
    {
        if (string.IsNullOrWhiteSpace(path)) return null;
        try
        {
            var full = System.IO.Path.GetFullPath(path);
            if (!File.Exists(full)) return null;
            return new Uri(full, UriKind.Absolute);
        }
        catch { return null; }
    }

    public static string FormatDate(long unixSecs)
    {
        if (unixSecs <= 0) return "";
        try { return DateTimeOffset.FromUnixTimeSeconds(unixSecs).ToLocalTime().ToString("dd MMM yyyy"); }
        catch { return ""; }
    }

    public static string FormatSize(long bytes)
    {
        if (bytes >= 1_073_741_824) return $"{bytes / 1_073_741_824.0:F2} GB";
        if (bytes >= 1_048_576) return $"{bytes / 1_048_576.0:F1} MB";
        if (bytes >= 1024) return $"{bytes / 1024.0:F0} KB";
        return $"{bytes} B";
    }
}

public sealed class MediaItem : INotifyPropertyChanged
{
    public long Id { get; set; }
    public string Path { get; set; } = "";
    public string FileName { get; set; } = "";
    public string MediaType { get; set; } = "video"; // "audio" | "video"
    public string Title { get; set; } = "";
    public string Artist { get; set; } = "";
    public string Album { get; set; } = "";
    public string Genre { get; set; } = "";
    public int? Year { get; set; }
    public double DurationSecs { get; set; }
    public long FileSize { get; set; }
    public int Width { get; set; }
    public int Height { get; set; }
    public string Codec { get; set; } = "";
    public string Format { get; set; } = "";
    public long ModifiedAt { get; set; }
    public long AddedAt { get; set; }
    public long? LastPlayedAt { get; set; }
    public long PlayCount { get; set; }
    public double ResumePos { get; set; }
    public string? ThumbnailPath { get; set; }
    public bool Unavailable { get; set; }
    public bool IsFavorite { get; set; }

    private bool _isSelected;
    [JsonIgnore]
    public bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected == value) return;
            _isSelected = value;
            Notify();
        }
    }

    public bool IsVideo => MediaType == "video";
    public bool IsAudio => MediaType == "audio";
    public bool IsImage => MediaType == "image";
    public bool IsDocument => MediaType == "document";
    public bool IsPdf => Format.Equals("PDF", StringComparison.OrdinalIgnoreCase);
    public bool IsSpreadsheet => Format is "XLSX" or "XLSM" or "CSV" or "TSV";
    public bool IsDocx => Format.Equals("DOCX", StringComparison.OrdinalIgnoreCase);
    public string DisplayTitle => string.IsNullOrWhiteSpace(Title) ? System.IO.Path.GetFileNameWithoutExtension(FileName) : Title;
    public string DisplayArtist => string.IsNullOrWhiteSpace(Artist)
        ? (IsVideo ? "Local Video" : IsImage ? "Image" : IsDocument ? $"{Format} Document" : "Unknown Artist")
        : Artist;
    public string DisplayAlbum => string.IsNullOrWhiteSpace(Album) ? "Unknown Album" : Album;
    public string DurationText => DurationSecs > 0 ? MediaFormats.FormatTime(DurationSecs) : "";
    public string SizeText => FileSize > 0 ? MediaFormats.FormatSize(FileSize) : "";
    public string ResolutionText => (Width > 0 && Height > 0) ? $"{Width}×{Height}" : "";
    public string MetaLine => IsVideo
        ? string.Join(" · ", new[] { Format, ResolutionText, SizeText }.Where(s => !string.IsNullOrEmpty(s)))
        : (IsImage || IsDocument)
            ? string.Join(" · ", new[] { Format, ResolutionText, SizeText }.Where(s => !string.IsNullOrEmpty(s)))
            : string.Join(" · ", new[] { DisplayArtist, Format }.Where(s => !string.IsNullOrEmpty(s)));
    private bool? _cachedThumbExists;
    private string? _cachedThumbCheckPath;

    public bool HasThumbnail
    {
        get
        {
            var src = IsImage ? Path : ThumbnailPath;
            if (string.IsNullOrEmpty(src)) return false;
            if (_cachedThumbCheckPath == src && _cachedThumbExists.HasValue) return _cachedThumbExists.Value;
            _cachedThumbCheckPath = src;
            _cachedThumbExists = File.Exists(src);
            return _cachedThumbExists.Value;
        }
    }
    public bool NoThumbnail => !HasThumbnail;

    public void InvalidateThumbnailCache()
    {
        _cachedThumbExists = null;
        _cachedThumbCheckPath = null;
        _cachedThumbnail = null;
        _cachedThumbnailPath = null;
    }

    private BitmapImage? _cachedThumbnail;
    private string? _cachedThumbnailPath;

    [JsonIgnore]
    public ImageSource? ThumbnailImage
    {
        get
        {
            var src = IsImage ? Path : ThumbnailPath;
            if (string.IsNullOrEmpty(src)) return null;
            if (_cachedThumbnail != null && _cachedThumbnailPath == src) return _cachedThumbnail;
            var uri = MediaFormats.SafeFileUri(src);
            if (uri == null) return null;
            try
            {
                _cachedThumbnailPath = src;
                var bmp = new BitmapImage();
                bmp.DecodePixelWidth = 320;
                bmp.UriSource = uri;
                bmp.ImageFailed += (_, _) =>
                {
                    if (bmp.DecodePixelWidth > 0)
                    {
                        bmp.DecodePixelWidth = 0;
                        bmp.UriSource = uri;
                    }
                };
                _cachedThumbnail = bmp;
                return _cachedThumbnail;
            }
            catch
            {
                _cachedThumbnail = null;
                return null;
            }
        }
    }
    public string DateModifiedText => MediaFormats.FormatDate(ModifiedAt);
    public string DateAddedText => MediaFormats.FormatDate(AddedAt);
    public string FolderName => System.IO.Path.GetFileName(System.IO.Path.GetDirectoryName(Path) ?? "") is { Length: > 0 } n ? n : Path;
    public string FolderPath => System.IO.Path.GetDirectoryName(Path) ?? "";
    public bool HasDuration => DurationSecs > 0;
    public double ResumePercent => (DurationSecs > 5 && ResumePos > 1) ? Math.Clamp(ResumePos / DurationSecs * 100.0, 0, 100) : 0;
    public bool HasResume => ResumePercent > 1;
    public string MediaGlyph => MediaType switch
    {
        "video" => "\uE714",
        "image" => "\uE91B",
        "document" => IsPdf ? "\uEA90" : IsSpreadsheet ? "\uE9F9" : "\uE8A5",
        _ => "\uE8D6"
    };

    public event PropertyChangedEventHandler? PropertyChanged;
    public void Notify([CallerMemberName] string? name = null) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public sealed class FolderEntry
{
    public long Id { get; set; }
    public string Path { get; set; } = "";
    public string Kind { get; set; } = "mixed"; // "music" | "video" | "mixed"
    public long AddedAt { get; set; }
    public long? LastScanAt { get; set; }
    public string Name => System.IO.Path.GetFileName(Path.TrimEnd('\\', '/')) is { Length: > 0 } n ? n : Path;
    public string KindLabel => Kind switch { "music" => "Music", "video" => "Video", "images" => "Images", "documents" => "Documents", _ => "All Media & Docs" };
}

public sealed class PlaylistEntry
{
    public long Id { get; set; }
    public string Name { get; set; } = "";
    public long CreatedAt { get; set; }
    public long UpdatedAt { get; set; }
    public int ItemCount { get; set; }
    public string CountText => ItemCount == 1 ? "1 item" : $"{ItemCount} items";
}

public sealed class TrackInfo
{
    public long Id { get; set; }
    public string Type { get; set; } = ""; // audio, sub, video
    public string Title { get; set; } = "";
    public string Lang { get; set; } = "";
    public string Codec { get; set; } = "";
    public bool Selected { get; set; }
    public string DisplayName => string.IsNullOrWhiteSpace(Title)
        ? $"{(Type == "sub" ? "Subtitle" : "Track")} {Id}" + (string.IsNullOrWhiteSpace(Lang) ? "" : $" ({Lang})")
        : $"{Title}" + (string.IsNullOrWhiteSpace(Lang) ? "" : $" ({Lang})");
}

public sealed class EqualizerConfig
{
    public static readonly double[] Frequencies = [31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
    public static readonly string[] Labels = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

    public bool Enabled { get; set; }
    public string PresetName { get; set; } = "Flat";
    public double PreampDb { get; set; }
    public double[] BandsDb { get; set; } = new double[10];

    public static readonly Dictionary<string, (double Preamp, double[] Bands)> BuiltinPresets = new()
    {
        ["Flat"] = (0, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ["Rock"] = (-1.5, [4, 3, 1.5, 0, -1.5, -0.5, 1.5, 3, 3.5, 4]),
        ["Pop"] = (-1.0, [-1, 1.5, 3.5, 3.5, 1.5, 0, -1, -1, 1.5, 2.5]),
        ["Classical"] = (-0.5, [3, 2.5, 1.5, 1, 0, 0, -0.5, 1, 2.5, 3]),
        ["Jazz"] = (-0.5, [2.5, 2, 1, 1.5, -1, -1, 0, 1.5, 2.5, 3]),
        ["Electronic"] = (-2.0, [5, 4.5, 2, 0, -1.5, 1, 2, 3.5, 4.5, 4]),
        ["Bass Boost"] = (-2.5, [6, 5.5, 4, 2, 0.5, 0, 0, 0, 0, 0]),
        ["Vocal"] = (-1.0, [-2, -1.5, -0.5, 1.5, 3.5, 4, 3, 1, -0.5, -1]),
    };
}

public sealed class AmbienceConfig
{
    public string Mode { get; set; } = "Disabled"; // Disabled, Both, VisualOnly, AudioOnly
    public string Preset { get; set; } = "Aurora";
    public bool ReverbEnabled { get; set; } = true;
    public double ReverbMix { get; set; } = 0.24;
    public double ReverbRoomSize { get; set; } = 0.62;
    public bool SpatialEnabled { get; set; } = true;
    public bool StereoWidthEnabled { get; set; } = true;
    public double StereoWidth { get; set; } = 1.25;
    public bool BassBoostEnabled { get; set; } = true;
    public double BassBoostDb { get; set; } = 2.8;
    public bool SoundEnhanceEnabled { get; set; } = true;
    public double SoundEnhanceAmount { get; set; } = 0.28;

    [JsonIgnore] public bool AudioActive => Mode is "Both" or "AudioOnly";
    [JsonIgnore] public bool VisualActive => Mode is "Both" or "VisualOnly";
    [JsonIgnore] public bool IsActive => Mode != "Disabled";

    public void ApplyPreset(string preset)
    {
        Preset = preset;
        switch (preset)
        {
            case "Calm":
                ReverbEnabled = true; ReverbMix = 0.30; ReverbRoomSize = 0.72;
                StereoWidthEnabled = true; StereoWidth = 1.12;
                BassBoostEnabled = false; BassBoostDb = 1.0;
                SoundEnhanceEnabled = false; SoundEnhanceAmount = 0.10;
                break;
            case "Deep Space":
                ReverbEnabled = true; ReverbMix = 0.44; ReverbRoomSize = 0.88;
                StereoWidthEnabled = true; StereoWidth = 1.48;
                BassBoostEnabled = true; BassBoostDb = 4.0;
                SoundEnhanceEnabled = true; SoundEnhanceAmount = 0.35;
                break;
            case "Atmospheric":
                ReverbEnabled = true; ReverbMix = 0.34; ReverbRoomSize = 0.78;
                StereoWidthEnabled = true; StereoWidth = 1.36;
                BassBoostEnabled = true; BassBoostDb = 2.0;
                SoundEnhanceEnabled = true; SoundEnhanceAmount = 0.24;
                break;
            case "Cinematic":
                ReverbEnabled = true; ReverbMix = 0.20; ReverbRoomSize = 0.66;
                StereoWidthEnabled = true; StereoWidth = 1.38;
                BassBoostEnabled = true; BassBoostDb = 4.5;
                SoundEnhanceEnabled = true; SoundEnhanceAmount = 0.40;
                break;
            default:
                Preset = "Aurora";
                ReverbEnabled = true; ReverbMix = 0.24; ReverbRoomSize = 0.62;
                StereoWidthEnabled = true; StereoWidth = 1.25;
                BassBoostEnabled = true; BassBoostDb = 2.8;
                SoundEnhanceEnabled = true; SoundEnhanceAmount = 0.28;
                break;
        }
    }
}

public sealed class VideoAdjustments
{
    public bool Enabled { get; set; } = true;
    public double Brightness { get; set; }
    public double Contrast { get; set; }
    public double Saturation { get; set; }
    public double Hue { get; set; }
    public double Gamma { get; set; }
    public void Reset() { Brightness = 0; Contrast = 0; Saturation = 0; Hue = 0; Gamma = 0; }
}

public sealed class SubtitleConfig
{
    public bool Enabled { get; set; } = true;
    public double DelaySecs { get; set; }
    public int FontSize { get; set; } = 46;
    public int PositionPercent { get; set; } = 95;
    public string PreferredLang { get; set; } = "eng";
}

public sealed class SectionViewPrefs
{
    public string SortBy { get; set; } = "Name"; // Name | DateModified | DateAdded | Type | Size | Duration
    public bool SortAscending { get; set; } = true;
    public string GroupBy { get; set; } = "Folder"; // Folder | None | Type
    public string ViewMode { get; set; } = "LargeIcons"; // ExtraLargeIcons | LargeIcons | MediumIcons | SmallIcons | List | Details | Tiles | Content
    public string FilterTag { get; set; } = "ALL";
    public bool ShowDetailsPane { get; set; }
    public bool ShowPreviewPane { get; set; }
}

public sealed class ExplorerEntry : INotifyPropertyChanged
{
    public bool IsFolder { get; set; }
    public bool IsFile => !IsFolder;
    public string Name { get; set; } = "";
    public string FullPath { get; set; } = "";
    private int _itemCount;
    private bool _countLoaded = true;
    public bool CountLoaded
    {
        get => _countLoaded;
        set
        {
            if (_countLoaded == value) return;
            _countLoaded = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(CountOrMeta)));
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(DetailsLine)));
        }
    }
    public int ItemCount
    {
        get => _itemCount;
        set
        {
            if (_itemCount == value && _countLoaded) return;
            _itemCount = value;
            _countLoaded = true;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(ItemCount)));
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(CountOrMeta)));
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(DetailsLine)));
        }
    }
    public string Subtitle { get; set; } = "";
    public string TypeLabel { get; set; } = "";
    public string DateText { get; set; } = "";
    public string DateAddedText { get; set; } = "";
    public string SizeText { get; set; } = "";
    public string DurationText { get; set; } = "";
    public bool HasDuration => !string.IsNullOrEmpty(DurationText);
    public string Glyph { get; set; } = "\uE8B7";
    public MediaItem? Media { get; set; }

    private bool _isSelected;
    public bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected == value) return;
            _isSelected = value;
            PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(IsSelected)));
        }
    }

    public void NotifyThumbnailChanged()
    {
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(ThumbnailImage)));
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(HasThumbnail)));
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(nameof(NoThumbnail)));
    }

    public ImageSource? ThumbnailImage => IsFile ? Media?.ThumbnailImage : null;
    public bool HasThumbnail => IsFile && (Media?.HasThumbnail ?? false);
    public bool NoThumbnail => !HasThumbnail;
    public double ResumePercent => Media?.ResumePercent ?? 0;
    public bool HasResume => IsFile && (Media?.HasResume ?? false);
    public string CountOrMeta => IsFolder ? (!_countLoaded ? "Folder" : (_itemCount == 1 ? "1 item" : $"{_itemCount} items")) : Subtitle;
    public string DetailsLine => IsFolder ? CountOrMeta : string.Join(" · ", new[] { TypeLabel, SizeText, DurationText }.Where(s => !string.IsNullOrEmpty(s)));

    public event PropertyChangedEventHandler? PropertyChanged;
}

public sealed class BreadcrumbPart
{
    public string Label { get; set; } = "";
    public string FolderPath { get; set; } = ""; // empty = section root
}

public sealed class CustomThemePreset
{
    public string Name { get; set; } = "Custom";
    public string BaseMode { get; set; } = "Dark"; // Dark | Light
    public string AccentHex { get; set; } = "#0078D4";
    public string BackgroundHex { get; set; } = "#1C1C1E";
    public string CardHex { get; set; } = "#262629";
    public string TextHex { get; set; } = "#FFFFFF";
    public string FontFamilyName { get; set; } = "Poppins";
}

public static class FontCatalog
{
    public static List<string> GetAvailableFonts()
    {
        var set = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { "Poppins" };
        try
        {
            using var key = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts");
            if (key != null)
            {
                foreach (var rawName in key.GetValueNames())
                {
                    var name = rawName;
                    int paren = name.IndexOf(" (", StringComparison.Ordinal);
                    if (paren > 0) name = name[..paren];
                    // Strip common style suffixes to get base font family name
                    foreach (var suf in new[] { " Regular", " Bold", " Italic", " Light", " Medium", " SemiBold", " Semibold", " ExtraBold", " Black", " Thin", " ExtraLight", " Oblique" })
                    {
                        if (name.EndsWith(suf, StringComparison.OrdinalIgnoreCase))
                            name = name[..^suf.Length];
                    }
                    name = name.Trim();
                    if (name.Length > 1 && !name.StartsWith("Segoe Fluent", StringComparison.OrdinalIgnoreCase) && !name.StartsWith("Segoe MDL2", StringComparison.OrdinalIgnoreCase))
                        set.Add(name);
                }
            }
        }
        catch { }
        var list = set.OrderBy(s => s, StringComparer.OrdinalIgnoreCase).ToList();
        list.RemoveAll(s => s.Equals("Poppins", StringComparison.OrdinalIgnoreCase));
        list.Insert(0, "Poppins");
        return list;
    }
}

public sealed class ThemePalette
{
    public string Name { get; init; } = "";
    public string BaseMode { get; init; } = "Dark"; // Dark | Light
    public string BackgroundHex { get; init; } = "#1C1C1E";
    public string SurfaceHex { get; init; } = "#161618";
    public string CardHex { get; init; } = "#262629";
    public string ElevatedHex { get; init; } = "#2E2E32";
    public string BorderHex { get; init; } = "#3A3A3E";
    public string AccentHex { get; init; } = "#0078D4";
    public string TextHex { get; init; } = "#FFFFFF";
    public string SecondaryTextHex { get; init; } = "#B0B0B8";
    public string TertiaryTextHex { get; init; } = "#808088";
}

public static class ThemeCatalog
{
    public static readonly IReadOnlyList<ThemePalette> BuiltIn =
    [
        // Dark themes
        new ThemePalette
        {
            Name = "Dracula Dark", BaseMode = "Dark",
            BackgroundHex = "#282A36", SurfaceHex = "#21222C", CardHex = "#313442", ElevatedHex = "#3A3E4F",
            BorderHex = "#44475A", AccentHex = "#BD93F9",
            TextHex = "#F8F8F2", SecondaryTextHex = "#C2C6D8", TertiaryTextHex = "#8E94AC"
        },
        new ThemePalette
        {
            Name = "GitHub Dark", BaseMode = "Dark",
            BackgroundHex = "#0D1117", SurfaceHex = "#010409", CardHex = "#161B22", ElevatedHex = "#1F2630",
            BorderHex = "#30363D", AccentHex = "#58A6FF",
            TextHex = "#E6EDF3", SecondaryTextHex = "#9DA7B3", TertiaryTextHex = "#6E7681"
        },
        new ThemePalette
        {
            Name = "Grey Dark", BaseMode = "Dark",
            BackgroundHex = "#242629", SurfaceHex = "#1D1F22", CardHex = "#2E3136", ElevatedHex = "#383C42",
            BorderHex = "#43474E", AccentHex = "#60A5FA",
            TextHex = "#ECEEF0", SecondaryTextHex = "#AAB1BC", TertiaryTextHex = "#7E8691"
        },
        new ThemePalette
        {
            Name = "Jet Dark", BaseMode = "Dark",
            BackgroundHex = "#121212", SurfaceHex = "#0B0B0C", CardHex = "#1B1B1E", ElevatedHex = "#252529",
            BorderHex = "#303036", AccentHex = "#3B82F6",
            TextHex = "#F4F4F5", SecondaryTextHex = "#A1A1AA", TertiaryTextHex = "#71717A"
        },
        new ThemePalette
        {
            Name = "Pure Dark", BaseMode = "Dark",
            BackgroundHex = "#000000", SurfaceHex = "#050506", CardHex = "#0F0F11", ElevatedHex = "#19191C",
            BorderHex = "#26262A", AccentHex = "#60CDFF",
            TextHex = "#FFFFFF", SecondaryTextHex = "#B3B3BC", TertiaryTextHex = "#7E7E88"
        },
        // White / Light themes
        new ThemePalette
        {
            Name = "Wild White", BaseMode = "Light",
            BackgroundHex = "#F8FAFC", SurfaceHex = "#EFF4F9", CardHex = "#FFFFFF", ElevatedHex = "#EEF3F8",
            BorderHex = "#CBD5E1", AccentHex = "#0284C7",
            TextHex = "#0F172A", SecondaryTextHex = "#475569", TertiaryTextHex = "#64748B"
        },
        new ThemePalette
        {
            Name = "Winter White", BaseMode = "Light",
            BackgroundHex = "#F0F5FA", SurfaceHex = "#E4EDF6", CardHex = "#F9FCFF", ElevatedHex = "#E8F0F8",
            BorderHex = "#C6D6E6", AccentHex = "#2563EB",
            TextHex = "#102033", SecondaryTextHex = "#445A72", TertiaryTextHex = "#667D96"
        },
        new ThemePalette
        {
            Name = "Pure White", BaseMode = "Light",
            BackgroundHex = "#FFFFFF", SurfaceHex = "#F6F6F6", CardHex = "#FFFFFF", ElevatedHex = "#F1F1F1",
            BorderHex = "#E0E0E0", AccentHex = "#0067C0",
            TextHex = "#111111", SecondaryTextHex = "#505050", TertiaryTextHex = "#737373"
        },
        new ThemePalette
        {
            Name = "Snow White", BaseMode = "Light",
            BackgroundHex = "#F7F9FB", SurfaceHex = "#EDF1F5", CardHex = "#FFFFFF", ElevatedHex = "#F0F4F8",
            BorderHex = "#D8E0E8", AccentHex = "#0F766E",
            TextHex = "#1A202C", SecondaryTextHex = "#4A5568", TertiaryTextHex = "#718096"
        },
        new ThemePalette
        {
            Name = "Warm White", BaseMode = "Light",
            BackgroundHex = "#FAF6F0", SurfaceHex = "#F1EAE0", CardHex = "#FFFDF9", ElevatedHex = "#F4EDE3",
            BorderHex = "#DDD2C3", AccentHex = "#C26D2D",
            TextHex = "#2B241D", SecondaryTextHex = "#625446", TertiaryTextHex = "#877664"
        }
    ];

    public static ThemePalette? Find(string? name) =>
        string.IsNullOrWhiteSpace(name) ? null : BuiltIn.FirstOrDefault(t => t.Name.Equals(name, StringComparison.OrdinalIgnoreCase));
}

public sealed class AppSettings
{
    public string ThemeMode { get; set; } = "System"; // System | Dark | Light | built-in ThemeCatalog name
    public string LaunchMode { get; set; } = "Windowed"; // Windowed | Maximized | Fullscreen
    public string VideoLaunchMode { get; set; } = "SameAsApp"; // SameAsApp | Windowed | Maximized | Fullscreen | MiniPlayer
    public string FontFamilyName { get; set; } = "Poppins";
    public string AccentHex { get; set; } = "#0078D4";
    public string ActiveCustomTheme { get; set; } = "";
    public List<CustomThemePreset> CustomThemes { get; set; } = [];
    public double Volume { get; set; } = 0.85;
    public bool Muted { get; set; }
    public double Speed { get; set; } = 1.0;
    public bool ResumePlayback { get; set; } = true;
    public bool Shuffle { get; set; }
    public string RepeatMode { get; set; } = "Off"; // Off | All | One
    public bool AutoplayNext { get; set; } = true;
    public string OutputDevice { get; set; } = "auto";
    public string HwAccel { get; set; } = "auto-copy-safe";
    public string AspectRatio { get; set; } = "-1";
    public bool AutoScanOnStartup { get; set; } = true;
    public bool AutoHideMusic { get; set; }
    public bool AutoHideVideo { get; set; }
    public bool AutoHideImage { get; set; }
    public bool HoverShowBottomBar { get; set; } = true;
    public int TargetFps { get; set; } = 0; // 0 = Auto (Source FPS), or 24..144
    public bool FrameGenEnabled { get; set; } = false;
    public string FrameGenMode { get; set; } = "MotionAdaptive"; // Smooth | MotionAdaptive
    public bool FsrEnabled { get; set; } = false;
    public int FsrTargetHeight { get; set; } = 0; // 0 = Auto/Window, 720, 1080, 1440, 2160
    public double FsrSharpness { get; set; } = 0.65; // 0..1 RCAS sharpness
    public bool HideContinue { get; set; }
    public bool HideRecentAdded { get; set; }
    public bool HideMostPlayed { get; set; }
    public bool HideSidebarLibrary { get; set; }
    public string SortBy { get; set; } = "DateAdded";
    public string MusicView { get; set; } = "List";
    public string VideoView { get; set; } = "Grid";
    public Dictionary<string, SectionViewPrefs> SectionViews { get; set; } = new()
    {
        ["Music"] = new SectionViewPrefs { ViewMode = "Details", GroupBy = "Folder" },
        ["Video"] = new SectionViewPrefs { ViewMode = "LargeIcons", GroupBy = "Folder" },
        ["Images"] = new SectionViewPrefs { ViewMode = "LargeIcons", GroupBy = "Folder" },
        ["Documents"] = new SectionViewPrefs { ViewMode = "Details", GroupBy = "Folder" },
    };
    public EqualizerConfig Equalizer { get; set; } = new();
    public AmbienceConfig Ambience { get; set; } = new();
    public VideoAdjustments VideoAdjust { get; set; } = new();
    public SubtitleConfig Subtitles { get; set; } = new();

    public SectionViewPrefs GetViewPrefs(string section)
    {
        if (!SectionViews.TryGetValue(section, out var p))
        {
            p = new SectionViewPrefs
            {
                ViewMode = section is "Music" or "Documents" ? "Details" : "LargeIcons",
                GroupBy = "Folder"
            };
            SectionViews[section] = p;
        }
        return p;
    }
}
