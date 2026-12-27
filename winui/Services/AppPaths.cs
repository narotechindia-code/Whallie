namespace Whallie.Services;

public sealed class AppPaths
{
    public bool IsPortable { get; }
    public string ExeDir { get; }
    public string DataDir { get; }
    public string DbPath { get; }
    public string ArtworkDir { get; }
    public string LogsDir { get; }
    public string ScreenshotsDir { get; }

    public AppPaths()
    {
        var exePath = Environment.ProcessPath ?? AppContext.BaseDirectory;
        ExeDir = Path.GetDirectoryName(exePath) ?? AppContext.BaseDirectory;
        var exeName = Path.GetFileName(exePath).ToLowerInvariant();
        var args = Environment.GetCommandLineArgs();

        IsPortable = args.Any(a => a.Equals("--portable", StringComparison.OrdinalIgnoreCase))
            || File.Exists(Path.Combine(ExeDir, "portable.flag"))
            || exeName.Contains("portable");

        DataDir = IsPortable
            ? Path.Combine(ExeDir, "data")
            : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "NaroTech Studio", "Whallie");

        DbPath = Path.Combine(DataDir, "whallie.db");
        ArtworkDir = Path.Combine(DataDir, "artwork_cache");
        LogsDir = Path.Combine(DataDir, "logs");
        ScreenshotsDir = Path.Combine(DataDir, "screenshots");

        Directory.CreateDirectory(DataDir);
        Directory.CreateDirectory(ArtworkDir);
        Directory.CreateDirectory(LogsDir);
        Directory.CreateDirectory(ScreenshotsDir);
    }

    public string? FindLibMpv()
    {
        string[] candidates =
        [
            Path.Combine(ExeDir, "libmpv-2.dll"),
            Path.Combine(ExeDir, "runtime", "libmpv-2.dll"),
            @"X:\NaroLibSpace\libmpv\libmpv-2.dll"
        ];
        return candidates.FirstOrDefault(File.Exists);
    }
}
