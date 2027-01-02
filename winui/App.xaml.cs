using Microsoft.UI.Xaml;
using Whallie.Models;
using Whallie.Services;

namespace Whallie;

public partial class App : Application
{
    public static AppPaths Paths { get; private set; } = null!;
    public static DatabaseService Db { get; private set; } = null!;
    public static AppSettings Settings { get; private set; } = null!;
    public static MpvPlayerService Player { get; private set; } = null!;
    public static LibraryScanner Scanner { get; private set; } = null!;
    public static MainWindow? MainWin { get; private set; }

    public App()
    {
        UnhandledException += (_, e) =>
        {
            WriteCrashLog("crash.log", e.Exception?.ToString() ?? e.Message);
            e.Handled = false;
        };
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            WriteCrashLog("crash_domain.log", e.ExceptionObject?.ToString() ?? "unknown");
        };
        InitializeComponent();
        Paths = new AppPaths();
        Db = new DatabaseService(Paths.DbPath);
        Settings = Db.LoadSettings();

        // Optional QA theme flag for automated verification screenshots
        var args = Environment.GetCommandLineArgs();
        for (int i = 0; i < args.Length - 1; i++)
        {
            if (args[i].Equals("--test-theme", StringComparison.OrdinalIgnoreCase))
            {
                var req = args[i + 1];
                if (req.Equals("light", StringComparison.OrdinalIgnoreCase)) Settings.ThemeMode = "Light";
                else if (req.Equals("dark", StringComparison.OrdinalIgnoreCase)) Settings.ThemeMode = "Dark";
                else if (req.Equals("system", StringComparison.OrdinalIgnoreCase)) Settings.ThemeMode = "System";
                else if (ThemeCatalog.Find(req) is { } tp) { Settings.ThemeMode = tp.Name; Settings.ActiveCustomTheme = ""; }
            }
            else if (args[i].Equals("--test-ambience", StringComparison.OrdinalIgnoreCase))
            {
                Settings.Ambience.Mode = args[i + 1];
            }
        }

        // Independently ensure all standard Windows library folders are seeded (works even on upgrades!)
        var existingPaths = Db.GetFolders().Select(f => f.Path.TrimEnd('\\', '/')).ToHashSet(StringComparer.OrdinalIgnoreCase);
        foreach (var (special, kind) in new[]
        {
            (Environment.SpecialFolder.MyMusic, "music"),
            (Environment.SpecialFolder.MyVideos, "video"),
            (Environment.SpecialFolder.MyPictures, "images"),
            (Environment.SpecialFolder.MyDocuments, "documents"),
        })
        {
            var dir = Environment.GetFolderPath(special);
            if (!string.IsNullOrEmpty(dir) && Directory.Exists(dir) && !existingPaths.Contains(dir.TrimEnd('\\', '/')))
                Db.AddFolder(dir, kind);
        }

        Player = new MpvPlayerService(Paths, Settings);
        Scanner = new LibraryScanner(Db, Paths);
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        MainWin = new MainWindow();
        MainWin.Activate();
    }

    public static void SaveSettings() => Db.SaveSettings(Settings);

    private static void WriteCrashLog(string fileName, string content)
    {
        try
        {
            var dir = Paths?.LogsDir ?? AppContext.BaseDirectory;
            Directory.CreateDirectory(dir);
            File.AppendAllText(Path.Combine(dir, fileName), $"[{DateTime.Now:O}]\n{content}\n\n");
        }
        catch { }
    }
}
