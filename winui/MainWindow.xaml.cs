using System.Collections.ObjectModel;
using System.Diagnostics;
using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Whallie.Models;
using Whallie.Services;
using Windows.ApplicationModel.DataTransfer;
using Windows.Data.Pdf;
using Windows.System;
using WinRT.Interop;

namespace Whallie;

public sealed partial class MainWindow : Window
{
    private readonly ObservableCollection<MediaItem> _continueItems = [];
    private readonly ObservableCollection<MediaItem> _recentItems = [];
    private readonly ObservableCollection<MediaItem> _mostPlayedItems = [];
    private readonly ObservableCollection<FolderEntry> _folders = [];
    private readonly ObservableCollection<ExplorerEntry> _explorerItems = [];
    private readonly ObservableCollection<PlaylistEntry> _playlists = [];
    private readonly ObservableCollection<MediaItem> _queue = [];

    private List<MediaItem> _allMedia = [];
    private MediaItem? _currentMedia;
    private MediaItem? _currentImage;
    private MediaItem? _currentDoc;
    private ExplorerEntry? _selectedEntry;
    private string _activeSection = "Home";
    private string _activeDriveRoot = "";
    private string _activeDrivePath = "";
    private string _homeFilter = "ALL";
    private readonly Dictionary<string, string> _sectionFolder = new()
    {
        ["Music"] = "",
        ["Video"] = "",
        ["Images"] = "",
        ["Documents"] = "",
        ["Favourites"] = ""
    };

    private int _queueIndex = -1;
    private int _rotation;
    private double _zoom = 1.0;
    private bool _flipH;

    // Image viewer state
    private int _imgRotation;
    private bool _imgFlipH;
    private double _imgZoom = 1.0;

    // Document viewer state
    private PdfDocument? _pdfDoc;
    private uint _pdfPageIdx;
    private double _pdfZoom = 1.0;
    private List<SpreadsheetSheet> _sheets = [];

    private bool _isDraggingSeek;
    private bool _updatingUi = true;
    private bool _isFullscreen;
    private bool _isMiniPlayer;
    private bool _inNowPlayingVideo;
    private bool _inNowPlayingMusic;
    private bool _inImageViewer;
    private bool _inDocViewer;
    private bool _updatingSelection;
    private bool _dialogOpen;
    private bool _internalDragActive;
    private bool _suppressNavChange;
    private bool _playerDismissed;
    private long _dismissedAtTick;
    private Microsoft.UI.Xaml.Media.Animation.Storyboard? _barAnimSb;
    private Microsoft.UI.Xaml.Media.Animation.Storyboard? _fsTopBarSb;
    private bool _fsTopBarVisible;
    private bool _fsTopBarHovered;
    private DispatcherTimer? _fsTopBarHideTimer;

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool ShowWindow(nint hWnd, int nCmdShow);
    private CancellationTokenSource? _driveProbeCts;
    private DispatcherTimer? _springHoverTimer;
    private Action? _springHoverAction;
    private string _springHoverKey = "";
    private WriteableBitmap? _videoBmp;
    private WriteableBitmap? _ambientBmp;
    private D3D11FsrPresenter? _gpuPresenter;
    private string _lastGridTplKey = "";
    private string _lastListTplKey = "";
    private string _lastMenuSig = "";
    private DispatcherTimer _frameTimer;
    private DispatcherTimer _osdTimer;
    private DispatcherTimer _videoTapTimer;
    private DispatcherTimer _libReloadTimer;
    private DispatcherTimer _thumbPatchTimer;
    private bool _pendingFullReload;
    private string _lastUiPosText = "";
    private string _lastUiDurText = "";
    private string _lastUiTitle = "";
    private bool _lastUiPlaying;
    private bool _lastUiShuffle;
    private bool _lastUiMuted;
    private string _lastUiRepeat = "";
    private string _appliedThemeKey = "";
    private Microsoft.UI.Xaml.Media.MicaBackdrop? _micaBackdrop;
    private bool _hasActiveVideoOverlayMode;
    private int _presentedFramesWin;
    private long _presentedWinStart = Stopwatch.GetTimestamp();
    private double _presentedFps;
    private long _lastFpsUiTick;
    private double _auroraPhase;
    private long _lastProgressReload;
    private long _lastResumeSave;
    private long _lastPointerMoveTick;
    private bool _controlsDimmed;
    private readonly Random _rng = new();
    private AppWindow _appWin;
    private nint _hwnd;

    public MainWindow()
    {
        InitializeComponent();

        // Dedicated drag area beside Back button so hover/click always work
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(TitleBarDragArea);
        _hwnd = WindowNative.GetWindowHandle(this);
        var winId = Win32Interop.GetWindowIdFromWindow(_hwnd);
        _appWin = AppWindow.GetFromWindowId(winId);
        _appWin.Resize(new Windows.Graphics.SizeInt32(1280, 820));
        var icoPath = Path.Combine(App.Paths.ExeDir, "Assets", "Brand", "whallie.ico");
        if (File.Exists(icoPath)) _appWin.SetIcon(icoPath);

        // Bind collections
        ContinueGrid.ItemsSource = _continueItems;
        RecentGrid.ItemsSource = _recentItems;
        MostPlayedGrid.ItemsSource = _mostPlayedItems;
        FoldersGrid.ItemsSource = _folders;
        ExplorerGrid.ItemsSource = _explorerItems;
        ExplorerList.ItemsSource = _explorerItems;
        PlaylistsList.ItemsSource = _playlists;
        QueueList.ItemsSource = _queue;
        MusicNowQueueList.ItemsSource = _queue;

        // Populate Windows drives in Sidebar under "Drives" heading
        PopulateSidebarDrives();

        // Restore settings
        ApplyTheme(App.Settings.ThemeMode);
        VolumeSlider.Value = Math.Clamp(App.Settings.Volume * 100, 0, 100);
        VolumePercentText.Text = $"{(int)Math.Round(VolumeSlider.Value)}";
        ResumeToggle.IsOn = App.Settings.ResumePlayback;
        AutoHideMusicToggle.IsOn = App.Settings.AutoHideMusic;
        AutoHideVideoToggle.IsOn = App.Settings.AutoHideVideo;
        AutoHideImageToggle.IsOn = App.Settings.AutoHideImage;
        HoverShowBottomBarToggle.IsOn = App.Settings.HoverShowBottomBar;
        FrameGenToggle.IsOn = App.Settings.FrameGenEnabled;
        FpsTargetSlider.Value = App.Settings.TargetFps > 0 ? Math.Clamp(App.Settings.TargetFps, 24, 144) : 60;
        FpsTargetLabel.Text = App.Settings.TargetFps > 0 ? $"{App.Settings.TargetFps} FPS" : "Auto";
        SelectComboByTag(FrameGenModeCombo, App.Settings.FrameGenMode);
        FsrToggle.IsOn = App.Settings.FsrEnabled;
        FsrOptionsPanel.Visibility = App.Settings.FsrEnabled ? Visibility.Visible : Visibility.Collapsed;
        SelectComboByTag(FsrResCombo, App.Settings.FsrTargetHeight.ToString());
        FsrSharpSlider.Value = Math.Round(Math.Clamp(App.Settings.FsrSharpness, 0, 1) * 100);
        FsrSharpLabel.Text = $"{(int)Math.Round(FsrSharpSlider.Value)}%";
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.Player.SetFsrConfig(App.Settings.FsrEnabled, App.Settings.FsrTargetHeight, App.Settings.FsrSharpness);
        UpdateFsrFrameGenButtonText();
        HideContinueToggle.IsOn = App.Settings.HideContinue;
        HideRecentAddedToggle.IsOn = App.Settings.HideRecentAdded;
        HideMostPlayedToggle.IsOn = App.Settings.HideMostPlayed;
        UpdateSidebarLibraryVisibility();
        MenuShuffle.IsChecked = App.Settings.Shuffle;
        MenuMute.IsChecked = App.Settings.Muted;
        MenuRepeat.Text = $"Repeat: {App.Settings.RepeatMode}";
        SelectComboByTag(ThemeCombo, App.Settings.ThemeMode);
        SelectComboByTag(HwDecCombo, App.Settings.HwAccel);
        SelectComboByTag(LaunchModeCombo, App.Settings.LaunchMode);
        SelectComboByTag(VideoLaunchModeCombo, App.Settings.VideoLaunchMode);
        PopulateFontsAndThemes();
        AccentHexBox.Text = App.Settings.AccentHex;
        AboutSubtitle.Text = $"Version {UpdateService.CurrentVersion} · {(App.Paths.IsPortable ? "Portable Edition" : "Installed Edition")} · libmpv API {App.Player.ApiVersion}";
        _updatingUi = false;
        if (!string.IsNullOrEmpty(App.Settings.ActiveCustomTheme))
        {
            var ct = App.Settings.CustomThemes.FirstOrDefault(t => t.Name == App.Settings.ActiveCustomTheme);
            if (ct != null) ApplyCustomTheme(ct);
        }
        else if (ThemeCatalog.Find(App.Settings.ThemeMode) == null)
        {
            ApplyAccentColor(App.Settings.AccentHex);
            if (!App.Settings.FontFamilyName.Equals("Poppins", StringComparison.OrdinalIgnoreCase))
                ApplyFontFamily(App.Settings.FontFamilyName);
        }
        else if (!App.Settings.FontFamilyName.Equals("Poppins", StringComparison.OrdinalIgnoreCase))
        {
            ApplyFontFamily(App.Settings.FontFamilyName);
        }
        UpdateShuffleRepeatVisuals();
        UpdateVolumeIcons();
        UpdateAmbienceVisuals();

        // Check for CLI media arg (e.g., video clicked in File Explorer) before deciding window launch mode
        var args = Environment.GetCommandLineArgs();
        var fileArg = args.Skip(1).FirstOrDefault(a => !a.StartsWith('-') && MediaFormats.Classify(a) != null && File.Exists(a));
        bool isVideoArg = fileArg != null && MediaFormats.Classify(fileArg) == "video";

        // Apply launch mode once (zero maximize->unmaximize flicker!)
        if (isVideoArg && !string.Equals(App.Settings.VideoLaunchMode, "SameAsApp", StringComparison.OrdinalIgnoreCase))
        {
            ApplyVideoLaunchMode(fromExternalLaunch: true);
        }
        else if (App.Settings.LaunchMode == "Maximized")
        {
            (_appWin.Presenter as OverlappedPresenter)?.Maximize();
        }
        else if (App.Settings.LaunchMode == "Fullscreen")
        {
            ToggleFullscreen(false);
        }

        // Default view
        string initialView = "Home";
        for (int i = 0; i < args.Length - 1; i++)
            if (args[i].Equals("--test-view", StringComparison.OrdinalIgnoreCase)) initialView = args[i + 1];
        NavigateTo(initialView);

        // Background services (debounced so scanning/thumbnails NEVER blink the UI!)
        _libReloadTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(900) };
        _libReloadTimer.Tick += (_, _) =>
        {
            _libReloadTimer.Stop();
            if (_pendingFullReload)
            {
                _pendingFullReload = false;
                ReloadLibrary();
            }
        };
        _thumbPatchTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(650) };
        _thumbPatchTimer.Tick += (_, _) =>
        {
            _thumbPatchTimer.Stop();
            PatchThumbnailsInPlace();
        };

        App.Player.StateChanged += () => DispatcherQueue.TryEnqueue(SyncPlayerUi);
        App.Player.EndOfFile += () => DispatcherQueue.TryEnqueue(HandleEndOfFile);
        App.Player.Notification += msg => DispatcherQueue.TryEnqueue(() => ShowOsd("\uE946", msg));
        App.Scanner.ThumbnailReady += () => DispatcherQueue.TryEnqueue(() =>
        {
            if (!_thumbPatchTimer.IsEnabled) _thumbPatchTimer.Start();
        });
        App.Scanner.Progress += _ => DispatcherQueue.TryEnqueue(() =>
        {
            var now = Environment.TickCount64;
            if (now - _lastProgressReload > 1200)
            {
                _lastProgressReload = now;
                _pendingFullReload = true;
                if (!_libReloadTimer.IsEnabled) _libReloadTimer.Start();
            }
        });
        App.Scanner.Finished += added => DispatcherQueue.TryEnqueue(() =>
        {
            _libReloadTimer.Stop();
            _thumbPatchTimer.Stop();
            _pendingFullReload = false;
            if (added > 0)
            {
                ReloadLibrary();
                ShowOsd("\uE73E", $"Indexed {added} new item(s)");
            }
            else
            {
                PatchThumbnailsInPlace();
            }
        });

        _osdTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(1600) };
        _osdTimer.Tick += (_, _) => { _osdTimer.Stop(); OsdPill.Opacity = 0; };

        _videoTapTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(220) };
        _videoTapTimer.Tick += (_, _) =>
        {
            _videoTapTimer.Stop();
            if (_inNowPlayingVideo)
                SetPlayerDismissed(!_playerDismissed);
        };

        _fsTopBarHideTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(240) };
        _fsTopBarHideTimer.Tick += (_, _) =>
        {
            _fsTopBarHideTimer.Stop();
            if (_isFullscreen && !_fsTopBarHovered)
                SetFullscreenTopBarVisible(false);
        };

        // VSync-locked DWM frame presentation (zero DispatcherTimer 15.6ms judder!)
        Microsoft.UI.Xaml.Media.CompositionTarget.Rendering += OnCompositionRendering;

        _frameTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(120) };
        _frameTimer.Tick += FrameTimer_Tick;
        _frameTimer.Start();

        NowPlayingCanvas.SizeChanged += (_, _) =>
        {
            if (NowPlayingCanvas.ActualWidth > 100 && NowPlayingCanvas.ActualHeight > 100)
            {
                int cw = (int)NowPlayingCanvas.ActualWidth;
                int ch = (int)NowPlayingCanvas.ActualHeight;
                double sx = GpuVideoPanel.CompositionScaleX > 0 ? GpuVideoPanel.CompositionScaleX : 1.0;
                double sy = GpuVideoPanel.CompositionScaleY > 0 ? GpuVideoPanel.CompositionScaleY : 1.0;
                int pw = Math.Max(64, (int)Math.Round(cw * sx));
                int ph = Math.Max(64, (int)Math.Round(ch * sy));
                App.Player.SetViewport(cw, ch);
                if (_gpuPresenter == null)
                {
                    var p = new D3D11FsrPresenter();
                    if (p.Initialize(GpuVideoPanel, pw, ph))
                    {
                        _gpuPresenter = p;
                        App.Player.AttachGpuPresenter(p);
                        GpuVideoPanel.Visibility = Visibility.Visible;
                        VideoImage.Visibility = Visibility.Collapsed;
                        LogGpu($"D3D11 initialized ({(p.UsingHardwareGpu ? "Hardware GPU" : "WARP")}) {pw}x{ph}");
                    }
                    else
                    {
                        LogGpu($"D3D11 fallback to CPU: {p.LastError}");
                        p.Dispose();
                    }
                }
                else
                {
                    _gpuPresenter.Resize(pw, ph);
                }
                ApplyVideoTransform();
            }
        };

        SeekSlider.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler(SeekSlider_PointerPressed), true);
        SeekSlider.AddHandler(UIElement.PointerReleasedEvent, new PointerEventHandler(SeekSlider_PointerReleased), true);
        ImageScroll.SizeChanged += (_, _) => { if (_inImageViewer) ApplyImageTransform(); };
        RootGrid.ActualThemeChanged += (_, _) => { UpdateTitleBarColors(); UpdateShuffleRepeatVisuals(); };
        MainMenuBar.PointerEntered += (_, _) => RebuildDynamicMenus();
        MainMenuBar.GotFocus += (_, _) => RebuildDynamicMenus();
        RebuildDynamicMenus();

        ReloadLibrary();
        if (App.Settings.AutoScanOnStartup) App.Scanner.StartScan();

        // Silent background update check shortly after launch (skipped during automated --test-* runs)
        if (!args.Any(a => a.StartsWith("--test-", StringComparison.OrdinalIgnoreCase)))
        {
            _ = Task.Run(async () =>
            {
                await Task.Delay(3500);
                var (ok, release, hasUpdate, _) = await UpdateService.CheckLatestAsync();
                if (ok && hasUpdate && release != null)
                    DispatcherQueue.TryEnqueue(() => _ = PromptUpdateDialogAsync(release));
            });
        }

        // Handle double-clicked media/image/doc CLI arg
        if (fileArg != null) OpenFilePath(fileArg, fromExternalLaunch: true);

        Closed += (_, _) =>
        {
            Microsoft.UI.Xaml.Media.CompositionTarget.Rendering -= OnCompositionRendering;
            _videoTapTimer.Stop();
            _libReloadTimer.Stop();
            _thumbPatchTimer.Stop();
            _frameTimer.Stop();
            SaveResumeNow();
            App.SaveSettings();
            App.Scanner.Cancel();
            App.Player.AttachGpuPresenter(null);
            App.Player.Dispose();
            _gpuPresenter?.Dispose();
            _gpuPresenter = null;
        };
    }

    private static FontIcon Icon(string glyph) => new() { Glyph = glyph };

    private MenuFlyoutItem MakeMenuItem(string text, string glyph, Action onClick)
    {
        var mi = new MenuFlyoutItem { Text = text, Icon = Icon(glyph) };
        mi.Click += (_, _) => onClick();
        return mi;
    }

    private void QueueDialog(Action show) => DispatcherQueue.TryEnqueue(() => show());

    private void ApplyTheme(string mode)
    {
        var palette = ThemeCatalog.Find(mode);
        if (palette != null)
        {
            ApplyStaticPalette(palette.Name, palette.BaseMode, palette.BackgroundHex, palette.SurfaceHex,
                palette.CardHex, palette.ElevatedHex, palette.BorderHex, palette.AccentHex,
                palette.TextHex, palette.SecondaryTextHex, palette.TertiaryTextHex);
            return;
        }

        // Standard System / Dark / Light mode
        if (_micaBackdrop == null) _micaBackdrop = new Microsoft.UI.Xaml.Media.MicaBackdrop { Kind = Microsoft.UI.Composition.SystemBackdrops.MicaKind.Base };
        if (SystemBackdrop == null) SystemBackdrop = _micaBackdrop;

        var targetTheme = mode switch
        {
            "Light" => ElementTheme.Light,
            "Dark" => ElementTheme.Dark,
            _ => ElementTheme.Default
        };

        if (_appliedThemeKey != mode)
        {
            _appliedThemeKey = mode;
            ClearPaletteOverrides();
        }
        if (RootGrid.RequestedTheme != targetTheme)
            RootGrid.RequestedTheme = targetTheme;

        UpdateTitleBarColors();
        UpdateShuffleRepeatVisuals();
    }

    private readonly Dictionary<string, SolidColorBrush> _ownedThemeBrushes = new();

    private void SetBrushResource(string key, Windows.UI.Color color)
    {
        if (_ownedThemeBrushes.TryGetValue(key, out var owned))
        {
            if (owned.Color != color) owned.Color = color;
            RootGrid.Resources[key] = owned;
            Application.Current.Resources[key] = owned;
            return;
        }
        var fresh = new SolidColorBrush(color);
        _ownedThemeBrushes[key] = fresh;
        RootGrid.Resources[key] = fresh;
        Application.Current.Resources[key] = fresh;
    }

    private static readonly string[] ThemeBrushKeys =
    [
        "CardBackgroundFillColorDefaultBrush",
        "CardBackgroundFillColorSecondaryBrush",
        "CardStrokeColorDefaultBrush",
        "LayerFillColorDefaultBrush",
        "SolidBackgroundFillColorBaseBrush",
        "SolidBackgroundFillColorSecondaryBrush",
        "SolidBackgroundFillColorTertiaryBrush",
        "SubtleFillColorSecondaryBrush",
        "SubtleFillColorTertiaryBrush",
        "DividerStrokeColorDefaultBrush",
        "TextFillColorPrimaryBrush",
        "TextFillColorSecondaryBrush",
        "TextFillColorTertiaryBrush",
        "NavigationViewDefaultPaneBackground",
        "NavigationViewExpandedPaneBackground",
        "NavigationViewContentBackground",
        "ControlFillColorDefaultBrush",
        "ControlFillColorSecondaryBrush"
    ];

    private void ClearPaletteOverrides()
    {
        RootGrid.ClearValue(Panel.BackgroundProperty);
        NavView.ClearValue(Control.BackgroundProperty);
        MainMenuBarBorder.ClearValue(Border.BackgroundProperty);
        MainMenuBarBorder.ClearValue(Border.BorderBrushProperty);
        TransportBar.ClearValue(Border.BackgroundProperty);
        TransportBar.ClearValue(Border.BorderBrushProperty);
        AppTitleBar.ClearValue(Panel.BackgroundProperty);
        TitleBarLabel.ClearValue(TextBlock.ForegroundProperty);
        ExplorerStatusBar.ClearValue(Border.BackgroundProperty);
        ExplorerStatusBar.ClearValue(Border.BorderBrushProperty);
        FpsSidebar.ClearValue(Border.BackgroundProperty);
        FpsSidebar.ClearValue(Border.BorderBrushProperty);
        MusicBanner.ClearValue(Border.BackgroundProperty);
        MusicBanner.ClearValue(Border.BorderBrushProperty);
        foreach (var k in ThemeBrushKeys)
        {
            RootGrid.Resources.Remove(k);
            Application.Current.Resources.Remove(k);
        }
    }

    private void ApplyStaticPalette(string key, string baseMode, string bgHex, string surfaceHex, string cardHex,
        string elevatedHex, string borderHex, string accentHex, string textHex, string secTextHex, string tertTextHex)
    {
        // Disable Mica backdrop for solid curated themes so OS wallpaper/focus shifts NEVER blink or bleed through!
        if (SystemBackdrop != null) SystemBackdrop = null;

        var targetTheme = baseMode.Equals("Light", StringComparison.OrdinalIgnoreCase) ? ElementTheme.Light : ElementTheme.Dark;
        if (RootGrid.RequestedTheme != targetTheme)
            RootGrid.RequestedTheme = targetTheme;

        var bg = ParseHexColor(bgHex) ?? (targetTheme == ElementTheme.Light ? Colors.White : ColorHelper.FromArgb(255, 24, 24, 26));
        var surface = ParseHexColor(surfaceHex) ?? bg;
        var card = ParseHexColor(cardHex) ?? bg;
        var elevated = ParseHexColor(elevatedHex) ?? card;
        var border = ParseHexColor(borderHex) ?? (targetTheme == ElementTheme.Light ? ColorHelper.FromArgb(255, 220, 220, 224) : ColorHelper.FromArgb(255, 58, 58, 66));
        var fg = ParseHexColor(textHex) ?? (targetTheme == ElementTheme.Light ? Colors.Black : Colors.White);
        var fg2 = ParseHexColor(secTextHex) ?? fg;
        var fg3 = ParseHexColor(tertTextHex) ?? fg2;
        var subtleHover = targetTheme == ElementTheme.Light
            ? ColorHelper.FromArgb(20, fg.R, fg.G, fg.B)
            : ColorHelper.FromArgb(26, 255, 255, 255);
        var subtlePress = targetTheme == ElementTheme.Light
            ? ColorHelper.FromArgb(34, fg.R, fg.G, fg.B)
            : ColorHelper.FromArgb(42, 255, 255, 255);

        SetBrushResource("SolidBackgroundFillColorBaseBrush", bg);
        SetBrushResource("SolidBackgroundFillColorSecondaryBrush", surface);
        SetBrushResource("SolidBackgroundFillColorTertiaryBrush", elevated);
        SetBrushResource("LayerFillColorDefaultBrush", surface);
        SetBrushResource("CardBackgroundFillColorDefaultBrush", card);
        SetBrushResource("CardBackgroundFillColorSecondaryBrush", elevated);
        SetBrushResource("CardStrokeColorDefaultBrush", border);
        SetBrushResource("DividerStrokeColorDefaultBrush", border);
        SetBrushResource("SubtleFillColorSecondaryBrush", subtleHover);
        SetBrushResource("SubtleFillColorTertiaryBrush", subtlePress);
        SetBrushResource("ControlFillColorDefaultBrush", elevated);
        SetBrushResource("ControlFillColorSecondaryBrush", card);
        SetBrushResource("TextFillColorPrimaryBrush", fg);
        SetBrushResource("TextFillColorSecondaryBrush", fg2);
        SetBrushResource("TextFillColorTertiaryBrush", fg3);
        SetBrushResource("NavigationViewDefaultPaneBackground", surface);
        SetBrushResource("NavigationViewExpandedPaneBackground", surface);
        SetBrushResource("NavigationViewContentBackground", bg);

        RootGrid.Background = new SolidColorBrush(bg);
        NavView.Background = new SolidColorBrush(bg);
        AppTitleBar.Background = new SolidColorBrush(surface);
        TitleBarLabel.Foreground = new SolidColorBrush(fg);
        MainMenuBarBorder.Background = new SolidColorBrush(surface);
        MainMenuBarBorder.BorderBrush = new SolidColorBrush(border);
        TransportBar.Background = new SolidColorBrush(surface);
        TransportBar.BorderBrush = new SolidColorBrush(border);
        ExplorerStatusBar.Background = new SolidColorBrush(card);
        ExplorerStatusBar.BorderBrush = new SolidColorBrush(border);
        FpsSidebar.Background = new SolidColorBrush(surface);
        FpsSidebar.BorderBrush = new SolidColorBrush(border);
        MusicBanner.Background = new SolidColorBrush(card);
        MusicBanner.BorderBrush = new SolidColorBrush(border);

        ApplyAccentColor(accentHex);
        _appliedThemeKey = key;
        UpdateTitleBarColors();
        UpdateShuffleRepeatVisuals();
    }

    private void ApplyVideoLaunchMode(bool fromExternalLaunch)
    {
        var mode = App.Settings.VideoLaunchMode;
        if (string.Equals(mode, "SameAsApp", StringComparison.OrdinalIgnoreCase))
        {
            if (fromExternalLaunch)
            {
                if (App.Settings.LaunchMode == "Maximized")
                    (_appWin.Presenter as OverlappedPresenter)?.Maximize();
                else if (App.Settings.LaunchMode == "Fullscreen")
                    ToggleFullscreen(false);
            }
            return;
        }

        switch (mode)
        {
            case "Windowed":
                if (fromExternalLaunch)
                {
                    if (_isFullscreen) ToggleFullscreen(false);
                    if (_isMiniPlayer) ToggleMiniPlayer();
                    (_appWin.Presenter as OverlappedPresenter)?.Restore();
                }
                break;
            case "Maximized":
                if (_isFullscreen) ToggleFullscreen(false);
                if (_isMiniPlayer) ToggleMiniPlayer();
                (_appWin.Presenter as OverlappedPresenter)?.Maximize();
                break;
            case "Fullscreen":
                if (!_isFullscreen) ToggleFullscreen(false);
                break;
            case "MiniPlayer":
                if (!_isMiniPlayer) ToggleMiniPlayer();
                break;
        }
    }

    private void UpdateTitleBarColors()
    {
        if (!AppWindowTitleBar.IsCustomizationSupported()) return;

        bool darkChrome = _inNowPlayingVideo || _inNowPlayingMusic || _inImageViewer ||
                          RootGrid.RequestedTheme == ElementTheme.Dark ||
                          (RootGrid.RequestedTheme == ElementTheme.Default && RootGrid.ActualTheme == ElementTheme.Dark);

        var tb = _appWin.TitleBar;
        tb.BackgroundColor = Colors.Transparent;
        tb.InactiveBackgroundColor = Colors.Transparent;
        tb.ButtonBackgroundColor = Colors.Transparent;
        tb.ButtonInactiveBackgroundColor = Colors.Transparent;

        if (!darkChrome)
        {
            tb.ButtonForegroundColor = ColorHelper.FromArgb(255, 26, 26, 26);
            tb.ButtonInactiveForegroundColor = ColorHelper.FromArgb(255, 110, 110, 110);
            tb.ButtonHoverForegroundColor = Colors.Black;
            tb.ButtonHoverBackgroundColor = ColorHelper.FromArgb(22, 0, 0, 0);
            tb.ButtonPressedBackgroundColor = ColorHelper.FromArgb(36, 0, 0, 0);
        }
        else
        {
            tb.ButtonForegroundColor = Colors.White;
            tb.ButtonInactiveForegroundColor = ColorHelper.FromArgb(255, 160, 160, 160);
            tb.ButtonHoverForegroundColor = Colors.White;
            tb.ButtonHoverBackgroundColor = ColorHelper.FromArgb(28, 255, 255, 255);
            tb.ButtonPressedBackgroundColor = ColorHelper.FromArgb(46, 255, 255, 255);
        }
    }

    private static void SelectComboByTag(ComboBox cb, string tag)
    {
        for (int i = 0; i < cb.Items.Count; i++)
        {
            if (cb.Items[i] is ComboBoxItem ci && ci.Tag?.ToString() == tag)
            {
                cb.SelectedIndex = i;
                return;
            }
        }
        if (cb.Items.Count > 0) cb.SelectedIndex = 0;
    }

    private void SyncSettingsCombos()
    {
        bool prev = _updatingUi;
        _updatingUi = true;
        if (string.IsNullOrEmpty(App.Settings.ActiveCustomTheme))
            SelectComboByTag(ThemeCombo, App.Settings.ThemeMode);
        SelectComboByTag(HwDecCombo, App.Settings.HwAccel);
        SelectComboByTag(LaunchModeCombo, App.Settings.LaunchMode);
        SelectComboByTag(VideoLaunchModeCombo, App.Settings.VideoLaunchMode);
        if (FontCombo.Items.Contains(App.Settings.FontFamilyName))
            FontCombo.SelectedItem = App.Settings.FontFamilyName;
        _updatingUi = prev;
    }

    private void ShowOsd(string glyph, string text)
    {
        if (OsdIcon == null || OsdText == null || OsdPill == null || _osdTimer == null) return;
        OsdIcon.Glyph = glyph;
        OsdText.Text = text;
        OsdPill.Opacity = 1;
        _osdTimer.Stop();
        _osdTimer.Start();
    }

    private void ShowToast(string message) => ShowOsd("\uE946", message);

    private async Task<ContentDialogResult> ShowSafeDialogAsync(ContentDialog dlg)
    {
        if (_dialogOpen || RootGrid.XamlRoot == null) return ContentDialogResult.None;
        _dialogOpen = true;
        try
        {
            dlg.XamlRoot = RootGrid.XamlRoot;
            return await dlg.ShowAsync();
        }
        catch (Exception ex)
        {
            ShowOsd("\uE783", $"Dialog unavailable: {ex.Message}");
            return ContentDialogResult.None;
        }
        finally
        {
            _dialogOpen = false;
        }
    }

    // ---- Visual Aurora Ambience ----
    private (Windows.UI.Color C1, Windows.UI.Color C2, Windows.UI.Color C3, Windows.UI.Color Edge) GetPresetColors(string preset) => preset switch
    {
        "Calm" => (ColorHelper.FromArgb(140, 26, 115, 178), ColorHelper.FromArgb(120, 42, 157, 143), ColorHelper.FromArgb(130, 38, 70, 83), ColorHelper.FromArgb(110, 86, 204, 242)),
        "Deep Space" => (ColorHelper.FromArgb(165, 58, 12, 163), ColorHelper.FromArgb(140, 114, 9, 183), ColorHelper.FromArgb(150, 16, 24, 68), ColorHelper.FromArgb(130, 157, 78, 221)),
        "Atmospheric" => (ColorHelper.FromArgb(145, 0, 119, 182), ColorHelper.FromArgb(125, 0, 180, 216), ColorHelper.FromArgb(125, 72, 149, 239), ColorHelper.FromArgb(115, 144, 224, 239)),
        "Cinematic" => (ColorHelper.FromArgb(150, 231, 111, 81), ColorHelper.FromArgb(130, 42, 75, 124), ColorHelper.FromArgb(145, 29, 53, 87), ColorHelper.FromArgb(125, 244, 162, 97)),
        _ => (ColorHelper.FromArgb(160, 0, 212, 255), ColorHelper.FromArgb(135, 123, 47, 247), ColorHelper.FromArgb(150, 0, 255, 163), ColorHelper.FromArgb(135, 0, 229, 255))
    };

    private void UpdateAmbienceVisuals()
    {
        var amb = App.Settings.Ambience;
        bool vis = amb.VisualActive;
        var (c1, c2, c3, _) = GetPresetColors(amb.Preset);

        // Video: real-time YouTube-style blurred live video background!
        VideoAmbientImage.Visibility = vis ? Visibility.Visible : Visibility.Collapsed;
        VideoAmbientScrim.Visibility = vis ? Visibility.Visible : Visibility.Collapsed;
        VideoImage.Margin = vis ? new Thickness(32) : new Thickness(0);

        // Music: Aurora gradient preset glow (no video frames to blur)
        MusicAuroraGlow.Opacity = vis ? 0.65 : 0.0;
        MusicStageAuroraGlow.Opacity = vis ? 0.55 : 0.25;
        if (MusicAuroraGlow.Background is LinearGradientBrush mg && mg.GradientStops.Count >= 3)
        {
            mg.GradientStops[0].Color = ColorHelper.FromArgb(90, c1.R, c1.G, c1.B);
            mg.GradientStops[1].Color = ColorHelper.FromArgb(70, c2.R, c2.G, c2.B);
            mg.GradientStops[2].Color = ColorHelper.FromArgb(80, c3.R, c3.G, c3.B);
        }
        if (MusicStageAuroraGlow.Background is LinearGradientBrush sg && sg.GradientStops.Count >= 3)
        {
            sg.GradientStops[0].Color = ColorHelper.FromArgb(145, c1.R, c1.G, c1.B);
            sg.GradientStops[1].Color = ColorHelper.FromArgb(120, c2.R, c2.G, c2.B);
            sg.GradientStops[2].Color = ColorHelper.FromArgb(130, c3.R, c3.G, c3.B);
        }
    }

    // ---- Instant Video Transform (Rotate / Flip / Zoom — 0ms latency, works even paused/EOF!) ----
    private void ApplyVideoTransform()
    {
        VideoTransform.ScaleX = (_flipH ? -1 : 1) * _zoom;
        VideoTransform.ScaleY = _zoom;
        VideoTransform.Rotation = _rotation;

        bool swapped = _rotation % 180 != 0;
        double pad = App.Settings.Ambience.VisualActive ? 56 : 0;
        double vw = Math.Max(320, NowPlayingCanvas.ActualWidth - pad);
        double vh = Math.Max(180, NowPlayingCanvas.ActualHeight - pad);
        if (swapped)
        {
            VideoImage.MaxWidth = vh;
            VideoImage.MaxHeight = vw;
        }
        else
        {
            VideoImage.MaxWidth = double.PositiveInfinity;
            VideoImage.MaxHeight = double.PositiveInfinity;
        }
    }

    // ---- Overlay Mode Transitions ----
    private void HideAllOverlays()
    {
        _inNowPlayingVideo = false;
        _inNowPlayingMusic = false;
        _inImageViewer = false;
        _inDocViewer = false;
        NowPlayingCanvas.Visibility = Visibility.Collapsed;
        NowPlayingMusicCanvas.Visibility = Visibility.Collapsed;
        ImageViewerCanvas.Visibility = Visibility.Collapsed;
        DocViewerCanvas.Visibility = Visibility.Collapsed;
        TransportBar.Visibility = Visibility.Visible;
        NavView.Visibility = Visibility.Visible;
        MainMenuBarBorder.Visibility = Visibility.Visible;
        BtnTitleBack.Visibility = Visibility.Collapsed;
        TitleBarLabel.Text = "Whallie";
        AppTitleBar.Background = new SolidColorBrush(Colors.Transparent);
        TransportBar.ClearValue(Border.BackgroundProperty);
        TransportBar.BorderThickness = new Thickness(0, 1, 0, 0);
        BarArtBox.Visibility = Visibility.Visible;
        BarArtist.Visibility = Visibility.Visible;
        BarTitle.FontSize = 14.0;
        SetControlsVisibility(true);
        var ctName = App.Settings.ActiveCustomTheme;
        if (!string.IsNullOrEmpty(ctName))
        {
            var ct = App.Settings.CustomThemes.FirstOrDefault(t => t.Name == ctName);
            if (ct != null) { ApplyCustomTheme(ct); return; }
        }
        ApplyTheme(App.Settings.ThemeMode);
    }

    private void EnterNowPlayingMusic()
    {
        if (_currentMedia == null || !_currentMedia.IsAudio) return;
        HideAllOverlays();
        _inNowPlayingMusic = true;
        NavView.Visibility = Visibility.Collapsed;
        MainMenuBarBorder.Visibility = Visibility.Collapsed;
        NowPlayingMusicCanvas.Visibility = Visibility.Visible;
        BtnTitleBack.Visibility = Visibility.Visible;
        TitleBarLabel.Text = _currentMedia.DisplayTitle;

        RootGrid.RequestedTheme = ElementTheme.Dark;
        AppTitleBar.Background = new SolidColorBrush(ColorHelper.FromArgb(255, 12, 12, 16));
        TransportBar.Background = new SolidColorBrush(ColorHelper.FromArgb(228, 16, 16, 20));
        TransportBar.BorderThickness = new Thickness(0);

        UpdateMusicStage();
        UpdateTitleBarColors();
        UpdateShuffleRepeatVisuals();
        UpdateAmbienceVisuals();
    }

    private void PopulateSidebarDrives()
    {
        try
        {
            foreach (var d in DriveInfo.GetDrives().Where(x => x.IsReady))
            {
                var root = d.RootDirectory.FullName;
                var label = "";
                try { label = d.VolumeLabel; } catch { }
                var letter = root.TrimEnd('\\');
                var name = string.IsNullOrWhiteSpace(label) ? $"Local Disk ({letter})" : $"{label} ({letter})";
                var nvi = new NavigationViewItem
                {
                    Content = name,
                    Tag = $"DRIVE:{root}",
                    AllowDrop = true,
                    Icon = new FontIcon { Glyph = d.DriveType == DriveType.Removable ? "\uE88E" : "\uEDA2" }
                };
                var driveRoot = root;
                var driveName = name;
                nvi.DragOver += (_, args) =>
                {
                    if (!args.DataView.Contains(StandardDataFormats.StorageItems)) return;
                    bool move = args.Modifiers.HasFlag(Windows.ApplicationModel.DataTransfer.DragDrop.DragDropModifiers.Shift) || IsShiftDown();
                    args.AcceptedOperation = move ? DataPackageOperation.Move : DataPackageOperation.Copy;
                    if (args.DragUIOverride != null)
                    {
                        args.DragUIOverride.Caption = move ? $"Move to {driveName}" : $"Copy to {driveName}";
                        args.DragUIOverride.IsCaptionVisible = true;
                        args.DragUIOverride.IsGlyphVisible = true;
                    }
                    ScheduleSpringOpen($"DRIVE:{driveRoot}", () =>
                    {
                        _activeSection = "Drive";
                        _activeDriveRoot = driveRoot;
                        _activeDrivePath = driveRoot;
                        HomePage.Visibility = Visibility.Collapsed;
                        PlaylistsPage.Visibility = Visibility.Collapsed;
                        SettingsPage.Visibility = Visibility.Collapsed;
                        ExplorerPage.Visibility = Visibility.Visible;
                        RefreshDriveExplorer();
                    });
                };
                nvi.DragLeave += (_, _) => CancelSpringOpen($"DRIVE:{driveRoot}");
                nvi.Drop += async (_, args) =>
                {
                    CancelSpringOpen($"DRIVE:{driveRoot}");
                    _internalDragActive = false;
                    if (!args.DataView.Contains(StandardDataFormats.StorageItems)) return;
                    try
                    {
                        var items = await args.DataView.GetStorageItemsAsync();
                        var files = items.Select(i => i.Path).Where(File.Exists).ToList();
                        if (files.Count == 0) return;
                        bool move = args.Modifiers.HasFlag(Windows.ApplicationModel.DataTransfer.DragDrop.DragDropModifiers.Shift) || IsShiftDown();
                        if (move)
                        {
                            var moved = ShellTransferService.MoveToFolder(files, driveRoot);
                            foreach (var (src, dst) in moved) UpdateDbMovedPath(src, dst);
                            ReloadLibrary();
                            ShowOsd("\uE8DE", $"Moved {moved.Count} file(s) to {driveName}");
                        }
                        else
                        {
                            var copied = ShellTransferService.CopyToFolder(files, driveRoot);
                            ShowOsd("\uE8C8", $"Copied {copied.Count} file(s) to {driveName}");
                        }
                    }
                    catch (Exception ex) { ShowOsd("\uE783", $"Drop failed: {ex.Message}"); }
                };
                try
                {
                    var free = MediaFormats.FormatSize(d.AvailableFreeSpace);
                    var total = MediaFormats.FormatSize(d.TotalSize);
                    ToolTipService.SetToolTip(nvi, $"{name} — {free} free of {total}");
                }
                catch { }
                NavView.MenuItems.Add(nvi);
            }
        }
        catch { }
    }

    private void UpdateFavIcons()
    {
        if (_currentMedia != null)
            MusicStageFavIcon.Glyph = _currentMedia.IsFavorite ? "\uE735" : "\uE734";
        if (_currentImage != null)
            ImgFavIcon.Glyph = _currentImage.IsFavorite ? "\uE735" : "\uE734";
        if (_currentDoc != null)
            DocFavIcon.Glyph = _currentDoc.IsFavorite ? "\uE735" : "\uE734";
    }

    private void ToggleItemFavorite(MediaItem item)
    {
        if (item.Id <= 0)
            item.Id = App.Db.UpsertMedia(item);
        item.IsFavorite = !item.IsFavorite;
        App.Db.SetFavorites([item.Id], item.IsFavorite);
        var mem = _allMedia.FirstOrDefault(x => x.Id == item.Id);
        if (mem != null) mem.IsFavorite = item.IsFavorite;
        UpdateFavIcons();
        if (_activeSection == "Favourites") RefreshExplorer();
        ShowOsd(item.IsFavorite ? "\uE735" : "\uE734", item.IsFavorite ? "Added to Favourites" : "Removed from Favourites");
    }

    private void MusicStageFav_Click(object sender, RoutedEventArgs e) { if (_currentMedia != null) ToggleItemFavorite(_currentMedia); }
    private void ImgFav_Click(object sender, RoutedEventArgs e) { if (_currentImage != null) ToggleItemFavorite(_currentImage); }
    private void DocFav_Click(object sender, RoutedEventArgs e) { if (_currentDoc != null) ToggleItemFavorite(_currentDoc); }

    private void SelFav_Click(object sender, RoutedEventArgs e)
    {
        var items = GetCheckedMedia();
        if (items.Count == 0) return;
        foreach (var m in items.Where(x => x.Id <= 0)) m.Id = App.Db.UpsertMedia(m);
        bool targetFav = items.Any(x => !x.IsFavorite);
        App.Db.SetFavorites(items.Select(x => x.Id), targetFav);
        foreach (var m in items)
        {
            m.IsFavorite = targetFav;
            var mem = _allMedia.FirstOrDefault(x => x.Id == m.Id);
            if (mem != null) mem.IsFavorite = targetFav;
        }
        UpdateFavIcons();
        if (_activeSection == "Favourites") RefreshExplorer();
        ShowOsd(targetFav ? "\uE735" : "\uE734", targetFav ? $"Added {items.Count} item(s) to Favourites" : $"Removed {items.Count} item(s) from Favourites");
    }

    private static bool IsShiftDown() =>
        Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);

    private void ScheduleSpringOpen(string key, Action action)
    {
        if (_springHoverKey == key) return;
        _springHoverKey = key;
        _springHoverAction = action;
        if (_springHoverTimer == null)
        {
            _springHoverTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(650) };
            _springHoverTimer.Tick += (_, _) =>
            {
                _springHoverTimer.Stop();
                var act = _springHoverAction;
                _springHoverKey = "";
                _springHoverAction = null;
                act?.Invoke();
            };
        }
        _springHoverTimer.Stop();
        _springHoverTimer.Start();
    }

    private void CancelSpringOpen(string key)
    {
        if (_springHoverKey != key) return;
        _springHoverTimer?.Stop();
        _springHoverKey = "";
        _springHoverAction = null;
    }

    private void UpdateDbMovedPath(string src, string dst)
    {
        var existing = _allMedia.FirstOrDefault(m => m.Path.Equals(src, StringComparison.OrdinalIgnoreCase));
        if (existing != null && existing.Id > 0)
        {
            App.Db.UpdateMediaPath(existing.Id, dst);
            existing.Path = dst;
            existing.FileName = Path.GetFileName(dst);
            existing.InvalidateThumbnailCache();
        }
        else
        {
            App.Db.UpsertMedia(MakeAdHoc(dst));
        }
    }

    private void NavPlaylists_DragOver(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        if (e.DragUIOverride != null)
        {
            e.DragUIOverride.Caption = "Create new playlist";
            e.DragUIOverride.IsCaptionVisible = true;
            e.DragUIOverride.IsGlyphVisible = true;
        }
        ScheduleSpringOpen("NAV:Playlists", () => NavigateTo("Playlists"));
    }

    private async void NavPlaylists_Drop(object sender, DragEventArgs e)
    {
        CancelSpringOpen("NAV:Playlists");
        _internalDragActive = false;
        try
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            var items = await e.DataView.GetStorageItemsAsync();
            var ids = new List<long>();
            foreach (var it in items)
            {
                if (File.Exists(it.Path) && MediaFormats.Classify(it.Path) is "audio" or "video")
                {
                    var m = MakeAdHoc(it.Path);
                    ids.Add(App.Db.UpsertMedia(m));
                }
            }
            if (ids.Count == 0) { ShowOsd("\uE783", "Drop audio or video files to create a playlist"); return; }
            var plName = $"Playlist {DateTime.Now:MMM dd HH:mm}";
            var pid = App.Db.CreatePlaylist(plName);
            App.Db.SetPlaylistItems(pid, ids);
            ReloadLibrary();
            NavigateTo("Playlists");
            ShowOsd("\uE90B", $"Created '{plName}' with {ids.Count} item(s)");
        }
        catch (Exception ex) { ShowOsd("\uE783", $"Playlist drop failed: {ex.Message}"); }
    }

    // ---- Fluid Morph Dismiss / Restore Bottom Player Bar ----
    private void DismissPlayer_Click(object sender, RoutedEventArgs e) => SetPlayerDismissed(true);
    private void RestorePlayer_Click(object sender, RoutedEventArgs e) => SetPlayerDismissed(false);

    private void BottomHoverZone_PointerEntered(object sender, PointerRoutedEventArgs e)
    {
        if (!App.Settings.HoverShowBottomBar) return;
        // Ignore mouse hovering off the Dismiss button for 1000ms so bottom bar stays closed cleanly!
        if (_playerDismissed && Environment.TickCount64 - _dismissedAtTick < 1000) return;
        _lastPointerMoveTick = Environment.TickCount64;
        if (_playerDismissed)
            SetPlayerDismissed(false);
        else if (_controlsDimmed)
            SetControlsVisibility(true);
    }

    private static void LogGpu(string line)
    {
        try { File.AppendAllText(Path.Combine(App.Paths.LogsDir, "gpu.log"), $"[{DateTime.Now:O}] {line}\n"); } catch { }
    }

    private void SetPlayerDismissed(bool dismiss)
    {
        if (_playerDismissed == dismiss) return;
        _playerDismissed = dismiss;
        _barAnimSb?.Stop();
        var ease = new Microsoft.UI.Xaml.Media.Animation.CubicEase { EasingMode = Microsoft.UI.Xaml.Media.Animation.EasingMode.EaseInOut };
        var sb = new Microsoft.UI.Xaml.Media.Animation.Storyboard();
        _barAnimSb = sb;

        if (dismiss)
        {
            _dismissedAtTick = Environment.TickCount64;
            FpsSidebar.Visibility = Visibility.Collapsed;
            RestoreArtImage.Source = BarArtImage.Source;
            RestoreArtIcon.Visibility = BarArtImage.Source != null ? Visibility.Collapsed : Visibility.Visible;

            var sx = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 0.08, Duration = TimeSpan.FromMilliseconds(180), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(sx, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(sx, "ScaleX");
            var sy = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 0.08, Duration = TimeSpan.FromMilliseconds(180), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(sy, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(sy, "ScaleY");
            var ty = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 22, Duration = TimeSpan.FromMilliseconds(180), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(ty, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(ty, "TranslateY");
            sb.Children.Add(sx); sb.Children.Add(sy); sb.Children.Add(ty);
            TransportBar.Opacity = 0;
            TransportBar.IsHitTestVisible = false;
            BottomHoverZone.IsHitTestVisible = false;
            sb.Completed += (_, _) =>
            {
                if (!_playerDismissed) return;
                TransportBar.Visibility = Visibility.Collapsed;
                BtnRestorePlayer.Visibility = Visibility.Visible;
                BottomHoverZone.IsHitTestVisible = App.Settings.HoverShowBottomBar && (_inNowPlayingVideo || _inNowPlayingMusic);
                var pop = new Microsoft.UI.Xaml.Media.Animation.Storyboard();
                var px = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { From = 0.45, To = 1.0, Duration = TimeSpan.FromMilliseconds(180), EasingFunction = new Microsoft.UI.Xaml.Media.Animation.BackEase { Amplitude = 0.35, EasingMode = Microsoft.UI.Xaml.Media.Animation.EasingMode.EaseOut } };
                Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(px, RestoreTransform);
                Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(px, "ScaleX");
                var py = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { From = 0.45, To = 1.0, Duration = TimeSpan.FromMilliseconds(180), EasingFunction = new Microsoft.UI.Xaml.Media.Animation.BackEase { Amplitude = 0.35, EasingMode = Microsoft.UI.Xaml.Media.Animation.EasingMode.EaseOut } };
                Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(py, RestoreTransform);
                Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(py, "ScaleY");
                pop.Children.Add(px); pop.Children.Add(py);
                pop.Begin();
            };
            sb.Begin();
            DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, async () =>
            {
                await Task.Delay(230);
                if (_playerDismissed && TransportBar.Visibility == Visibility.Visible)
                {
                    TransportBar.Visibility = Visibility.Collapsed;
                    BtnRestorePlayer.Visibility = Visibility.Visible;
                    RestoreTransform.ScaleX = 1.0;
                    RestoreTransform.ScaleY = 1.0;
                    BottomHoverZone.IsHitTestVisible = App.Settings.HoverShowBottomBar && (_inNowPlayingVideo || _inNowPlayingMusic);
                }
            });
            ShowOsd("\uE70D", "Player minimized (Ctrl+H)");
        }
        else
        {
            BtnRestorePlayer.Visibility = Visibility.Collapsed;
            BottomHoverZone.IsHitTestVisible = false;
            TransportBar.Visibility = Visibility.Visible;
            TransportBar.IsHitTestVisible = true;
            TransportTransform.ScaleX = 0.1;
            TransportTransform.ScaleY = 0.1;
            TransportTransform.TranslateY = 22;
            TransportBar.Opacity = 1;

            var sx = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { From = 0.1, To = 1.0, Duration = TimeSpan.FromMilliseconds(220), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(sx, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(sx, "ScaleX");
            var sy = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { From = 0.1, To = 1.0, Duration = TimeSpan.FromMilliseconds(220), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(sy, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(sy, "ScaleY");
            var ty = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { From = 22, To = 0, Duration = TimeSpan.FromMilliseconds(220), EasingFunction = ease };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(ty, TransportTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(ty, "TranslateY");
            sb.Children.Add(sx); sb.Children.Add(sy); sb.Children.Add(ty);
            sb.Begin();
        }
    }

    // ---- Mouse Wheel Shortcuts (Video, Music, Images) ----
    private void AdjustVolumeStep(double delta)
    {
        _updatingUi = false;
        var nv = Math.Clamp(Math.Round(VolumeSlider.Value) + delta, 0, 100);
        if (Math.Abs(nv - VolumeSlider.Value) < 0.01) ShowOsd(nv == 0 ? "\uE74F" : "\uE767", $"Volume {(int)nv}%");
        else VolumeSlider.Value = nv;
    }

    private void VideoCanvas_PointerWheelChanged(object sender, PointerRoutedEventArgs e)
    {
        var delta = e.GetCurrentPoint(NowPlayingCanvas).Properties.MouseWheelDelta;
        if (delta == 0) return;
        e.Handled = true;
        bool ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (IsShiftDown())
        {
            if (delta > 0) ZoomIn_Click(sender, e); else ZoomOut_Click(sender, e);
        }
        else if (ctrl)
        {
            App.Player.SeekRel(delta > 0 ? 5 : -5);
            ShowOsd(delta > 0 ? "\uED3D" : "\uED3C", delta > 0 ? "+5s" : "−5s");
        }
        else
        {
            AdjustVolumeStep(delta > 0 ? 5 : -5);
        }
    }

    private void MusicCanvas_PointerWheelChanged(object sender, PointerRoutedEventArgs e)
    {
        var delta = e.GetCurrentPoint(NowPlayingMusicCanvas).Properties.MouseWheelDelta;
        if (delta == 0) return;
        e.Handled = true;
        bool ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (ctrl)
        {
            App.Player.SeekRel(delta > 0 ? 5 : -5);
            ShowOsd(delta > 0 ? "\uED3D" : "\uED3C", delta > 0 ? "+5s" : "−5s");
        }
        else
        {
            AdjustVolumeStep(delta > 0 ? 5 : -5);
        }
    }

    private void ImageCanvas_PointerWheelChanged(object sender, PointerRoutedEventArgs e)
    {
        var delta = e.GetCurrentPoint(ImageViewerCanvas).Properties.MouseWheelDelta;
        if (delta == 0) return;
        e.Handled = true;
        bool ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        if (ctrl)
        {
            if (delta > 0) ImgZoomIn_Click(sender, e); else ImgZoomOut_Click(sender, e);
        }
        else
        {
            if (delta > 0) ImgPrev_Click(sender, e); else ImgNext_Click(sender, e);
        }
    }

    private void ExplorerGrid_SizeChanged(object sender, SizeChangedEventArgs e) => UpdateGridItemWidth();

    private void UpdateGridItemWidth()
    {
        if (ExplorerGrid.Visibility != Visibility.Visible) return;
        if (ExplorerGrid.ItemsPanelRoot is not ItemsWrapGrid panel) return;
        var avail = ExplorerGrid.ActualWidth;
        if (avail < 120) return;
        var mode = App.Settings.GetViewPrefs(_activeSection).ViewMode;
        double baseW = mode switch
        {
            "ExtraLargeIcons" => 280,
            "MediumIcons" => 176,
            "SmallIcons" => 126,
            "Tiles" => 280,
            _ => 220
        };
        const double gap = 10.0;
        int cols = Math.Max(1, (int)Math.Floor((avail + gap) / (baseW + gap)));
        double cellW = Math.Floor((avail - cols * gap) / cols);
        if (cellW >= 96 && (double.IsNaN(panel.ItemWidth) || Math.Abs(panel.ItemWidth - cellW) > 0.5))
            panel.ItemWidth = cellW;
    }

    private void UpdateMusicStage()
    {
        if (_currentMedia == null || !_currentMedia.IsAudio) return;
        TitleBarLabel.Text = _currentMedia.DisplayTitle;
        MusicStageTitle.Text = _currentMedia.DisplayTitle;
        MusicStageArtist.Text = _currentMedia.DisplayArtist;
        MusicStageAlbum.Text = string.Join(" · ", new[] { _currentMedia.Album, _currentMedia.Format, _currentMedia.DurationText }.Where(s => !string.IsNullOrWhiteSpace(s)));
        MusicQueueCountText.Text = _queue.Count == 1 ? "1 track" : $"{_queue.Count} tracks";
        MusicStageArtImage.Source = _currentMedia.ThumbnailImage;
        MusicStageArtIcon.Visibility = _currentMedia.HasThumbnail ? Visibility.Collapsed : Visibility.Visible;
        UpdateFavIcons();

        if (_currentMedia.HasThumbnail && !string.IsNullOrEmpty(_currentMedia.ThumbnailPath))
            _ = LoadBlurredMusicBackgroundAsync(_currentMedia.ThumbnailPath);
        else
            MusicStageBgImage.Source = null;
    }

    private async Task LoadBlurredMusicBackgroundAsync(string imgPath)
    {
        try
        {
            if (!File.Exists(imgPath)) { MusicStageBgImage.Source = null; return; }
            using var fs = File.OpenRead(imgPath);
            var ras = fs.AsRandomAccessStream();
            var dec = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(ras);
            var tr = new Windows.Graphics.Imaging.BitmapTransform { ScaledWidth = 48, ScaledHeight = 48, InterpolationMode = Windows.Graphics.Imaging.BitmapInterpolationMode.Linear };
            var px = await dec.GetPixelDataAsync(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Ignore, tr, Windows.Graphics.Imaging.ExifOrientationMode.RespectExifOrientation, Windows.Graphics.Imaging.ColorManagementMode.DoNotColorManage);
            var data = px.DetachPixelData();
            const int W = 48, H = 48, R = 3;
            var tmp = new byte[data.Length];
            for (int y = 0; y < H; y++)
            {
                for (int x = 0; x < W; x++)
                {
                    int b = 0, g = 0, r = 0, c = 0;
                    for (int xx = Math.Max(0, x - R); xx <= Math.Min(W - 1, x + R); xx++)
                    {
                        int si = (y * W + xx) * 4;
                        b += data[si]; g += data[si + 1]; r += data[si + 2]; c++;
                    }
                    int di = (y * W + x) * 4;
                    tmp[di] = (byte)(b / c); tmp[di + 1] = (byte)(g / c); tmp[di + 2] = (byte)(r / c); tmp[di + 3] = 255;
                }
            }
            for (int y = 0; y < H; y++)
            {
                for (int x = 0; x < W; x++)
                {
                    int b = 0, g = 0, r = 0, c = 0;
                    for (int yy = Math.Max(0, y - R); yy <= Math.Min(H - 1, y + R); yy++)
                    {
                        int si = (yy * W + x) * 4;
                        b += tmp[si]; g += tmp[si + 1]; r += tmp[si + 2]; c++;
                    }
                    int di = (y * W + x) * 4;
                    data[di] = (byte)(b / c); data[di + 1] = (byte)(g / c); data[di + 2] = (byte)(r / c); data[di + 3] = 255;
                }
            }
            var wb = new WriteableBitmap(W, H);
            using (var s = wb.PixelBuffer.AsStream()) s.Write(data, 0, data.Length);
            wb.Invalidate();
            MusicStageBgImage.Source = wb;
        }
        catch { MusicStageBgImage.Source = null; }
    }

    private void OpenMusicPlayer_Click(object sender, RoutedEventArgs e) => EnterNowPlayingMusic();
    private void MusicBanner_Tapped(object sender, TappedRoutedEventArgs e) => EnterNowPlayingMusic();
    private void MusicStageShare_Click(object sender, RoutedEventArgs e)
    {
        if (_currentMedia == null || !File.Exists(_currentMedia.Path)) return;
        if (!ShellTransferService.ShareFiles(_hwnd, _currentMedia.DisplayTitle, [_currentMedia.Path]))
            ShowOsd("\uE783", "Unable to open Windows Share");
    }
    private async void MusicStageCopy_Click(object sender, RoutedEventArgs e)
    {
        if (_currentMedia == null || !File.Exists(_currentMedia.Path)) return;
        var n = await ShellTransferService.CopyToClipboardAsync([_currentMedia.Path], _hwnd);
        ShowOsd(n > 0 ? "\uE8C8" : "\uE783", n > 0 ? "Copied audio file — paste anywhere" : "Clipboard busy — try again");
    }
    private void MusicStageReveal_Click(object sender, RoutedEventArgs e)
    {
        if (_currentMedia != null) RevealInExplorer(_currentMedia.Path);
    }

    private void EnterNowPlayingVideo()
    {
        HideAllOverlays();
        _inNowPlayingVideo = true;
        _lastPointerMoveTick = Environment.TickCount64;

        NavView.Visibility = Visibility.Collapsed;
        NowPlayingCanvas.Visibility = Visibility.Visible;
        MainMenuBarBorder.Visibility = Visibility.Collapsed;
        BtnTitleBack.Visibility = _isMiniPlayer ? Visibility.Collapsed : Visibility.Visible;
        TitleBarLabel.Text = _currentMedia?.DisplayTitle ?? "Whallie";

        RootGrid.RequestedTheme = ElementTheme.Dark;
        AppTitleBar.Background = new SolidColorBrush(ColorHelper.FromArgb(255, 12, 12, 14));
        TransportBar.Background = new SolidColorBrush(ColorHelper.FromArgb(228, 16, 16, 20));
        TransportBar.BorderThickness = new Thickness(0);

        BarArtBox.Visibility = Visibility.Collapsed;
        BarArtist.Visibility = Visibility.Collapsed;
        BarTitle.FontSize = 15.5;
        UpdateTitleBarColors();
        UpdateShuffleRepeatVisuals();
        UpdateAmbienceVisuals();
        ApplyVideoTransform();
        NowPlayingCanvas.Focus(FocusState.Programmatic);
    }

    private void ExitNowPlayingVideo()
    {
        _hasActiveVideoOverlayMode = false;
        if (_isMiniPlayer) ToggleMiniPlayer();
        if (_isFullscreen) ToggleFullscreen();
        HideAllOverlays();
    }

    private void BackToLibrary_Click(object sender, RoutedEventArgs e)
    {
        if (_inNowPlayingVideo) ExitNowPlayingVideo();
        else HideAllOverlays();
    }

    private void EnterNowPlaying_Click(object sender, RoutedEventArgs e)
    {
        if (_currentMedia != null && _currentMedia.IsVideo) EnterNowPlayingVideo();
        else if (_currentMedia != null && _currentMedia.IsAudio) EnterNowPlayingMusic();
        else ShowOsd("\uE714", "No media loaded");
    }

    private void NowPlayingMeta_Click(object sender, RoutedEventArgs e)
    {
        if (!_inNowPlayingVideo && _currentMedia != null && _currentMedia.IsVideo && App.Player.HasFile)
            EnterNowPlayingVideo();
        else if (_currentMedia != null && _currentMedia.IsAudio)
            EnterNowPlayingMusic();
    }

    private void SetControlsVisibility(bool show)
    {
        _controlsDimmed = !show;
        double op = show ? 1.0 : 0.0;

        if (_inImageViewer)
        {
            bool autoImg = App.Settings.AutoHideImage || _isFullscreen;
            ImageViewerBottomBar.Opacity = autoImg ? op : 1.0;
            ImageViewerBottomBar.IsHitTestVisible = !autoImg || show;
            AppTitleBar.Opacity = autoImg ? op : 1.0;
            return;
        }

        if (_playerDismissed && !_inImageViewer)
        {
            AppTitleBar.Opacity = 1.0;
            return;
        }
        bool shouldAuto = _isFullscreen || _isMiniPlayer ||
                          (_inNowPlayingVideo && App.Settings.AutoHideVideo) ||
                          (_inNowPlayingMusic && App.Settings.AutoHideMusic);
        if (_inNowPlayingVideo || _inNowPlayingMusic)
        {
            // Keep video/music clear above the floating semi-transparent player overlay
            TransportBar.Background = new SolidColorBrush(ColorHelper.FromArgb(228, 16, 16, 20));
        }
        if (shouldAuto)
        {
            TransportBar.Opacity = op;
            TransportBar.IsHitTestVisible = show;
            BottomHoverZone.IsHitTestVisible = !show && App.Settings.HoverShowBottomBar;
            AppTitleBar.Opacity = op;
        }
        else
        {
            TransportBar.Opacity = 1.0;
            TransportBar.IsHitTestVisible = true;
            BottomHoverZone.IsHitTestVisible = false;
            AppTitleBar.Opacity = 1.0;
        }
    }

    private void RootGrid_PointerMoved(object sender, PointerRoutedEventArgs e)
    {
        if (_internalDragActive && !e.GetCurrentPoint(null).Properties.IsLeftButtonPressed)
            _internalDragActive = false;
        _lastPointerMoveTick = Environment.TickCount64;
        if (_controlsDimmed) SetControlsVisibility(true);

        if (_isFullscreen)
        {
            var pt = e.GetCurrentPoint(RootGrid).Position;
            if (pt.Y <= 22)
            {
                _fsTopBarHovered = true;
                _fsTopBarHideTimer?.Stop();
                SetFullscreenTopBarVisible(true);
            }
            else if (_fsTopBarVisible && pt.Y > 56)
            {
                _fsTopBarHovered = false;
                _fsTopBarHideTimer?.Stop();
                _fsTopBarHideTimer?.Start();
            }
        }
    }

    private void TopHoverZone_PointerEntered(object sender, PointerRoutedEventArgs e)
    {
        if (!_isFullscreen) return;
        _fsTopBarHovered = true;
        _fsTopBarHideTimer?.Stop();
        SetFullscreenTopBarVisible(true);
    }

    private void FullscreenTopBar_PointerEntered(object sender, PointerRoutedEventArgs e)
    {
        _fsTopBarHovered = true;
        _fsTopBarHideTimer?.Stop();
    }

    private void FullscreenTopBar_PointerExited(object sender, PointerRoutedEventArgs e)
    {
        _fsTopBarHovered = false;
        _fsTopBarHideTimer?.Stop();
        _fsTopBarHideTimer?.Start();
    }

    private void BtnFsClose_PointerEntered(object sender, PointerRoutedEventArgs e)
        => BtnFsClose.Background = new SolidColorBrush(ColorHelper.FromArgb(255, 196, 43, 28));

    private void BtnFsClose_PointerExited(object sender, PointerRoutedEventArgs e)
        => BtnFsClose.Background = new SolidColorBrush(Colors.Transparent);

    private void FsMinimize_Click(object sender, RoutedEventArgs e)
    {
        if (_hwnd != 0) ShowWindow(_hwnd, 6 /* SW_MINIMIZE */);
    }

    private void SetFullscreenTopBarVisible(bool show, bool immediate = false)
    {
        if (FullscreenTopBar == null || FsTopBarTransform == null) return;
        if (_fsTopBarVisible == show && !immediate) return;
        _fsTopBarVisible = show;
        _fsTopBarSb?.Stop();

        if (show)
        {
            FsTitleLabel.Text = _currentMedia?.DisplayTitle ?? TitleBarLabel.Text;
            FullscreenTopBar.Visibility = Visibility.Visible;
            FullscreenTopBar.IsHitTestVisible = true;
            if (immediate)
            {
                FullscreenTopBar.Opacity = 1;
                FsTopBarTransform.Y = 0;
                return;
            }
            var easeOut = new Microsoft.UI.Xaml.Media.Animation.CubicEase { EasingMode = Microsoft.UI.Xaml.Media.Animation.EasingMode.EaseOut };
            var sb = new Microsoft.UI.Xaml.Media.Animation.Storyboard();
            var op = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 1.0, Duration = TimeSpan.FromMilliseconds(200), EasingFunction = easeOut };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(op, FullscreenTopBar);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(op, "Opacity");
            var ty = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 0.0, Duration = TimeSpan.FromMilliseconds(220), EasingFunction = easeOut };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(ty, FsTopBarTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(ty, "Y");
            sb.Children.Add(op);
            sb.Children.Add(ty);
            _fsTopBarSb = sb;
            sb.Begin();
        }
        else
        {
            FullscreenTopBar.IsHitTestVisible = false;
            if (immediate)
            {
                FullscreenTopBar.Opacity = 0;
                FsTopBarTransform.Y = -46;
                FullscreenTopBar.Visibility = Visibility.Collapsed;
                return;
            }
            var easeIn = new Microsoft.UI.Xaml.Media.Animation.CubicEase { EasingMode = Microsoft.UI.Xaml.Media.Animation.EasingMode.EaseIn };
            var sb = new Microsoft.UI.Xaml.Media.Animation.Storyboard();
            var op = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = 0.0, Duration = TimeSpan.FromMilliseconds(190), EasingFunction = easeIn };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(op, FullscreenTopBar);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(op, "Opacity");
            var ty = new Microsoft.UI.Xaml.Media.Animation.DoubleAnimation { To = -46.0, Duration = TimeSpan.FromMilliseconds(200), EasingFunction = easeIn };
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTarget(ty, FsTopBarTransform);
            Microsoft.UI.Xaml.Media.Animation.Storyboard.SetTargetProperty(ty, "Y");
            sb.Children.Add(op);
            sb.Children.Add(ty);
            sb.Completed += (_, _) =>
            {
                if (!_fsTopBarVisible)
                    FullscreenTopBar.Visibility = Visibility.Collapsed;
            };
            _fsTopBarSb = sb;
            sb.Begin();
        }
    }

    // ---- Library & Folder-Grouped Windows 11 Explorer ----
    private void PatchThumbnailsInPlace()
    {
        var fresh = App.Db.GetAllMedia();
        var byId = new Dictionary<long, MediaItem>(fresh.Count);
        foreach (var f in fresh) byId[f.Id] = f;

        bool changedAny = false;
        foreach (var m in _allMedia)
        {
            if (byId.TryGetValue(m.Id, out var fm) && !string.IsNullOrEmpty(fm.ThumbnailPath) && fm.ThumbnailPath != m.ThumbnailPath)
            {
                m.ThumbnailPath = fm.ThumbnailPath;
                m.DurationSecs = fm.DurationSecs > 0 ? fm.DurationSecs : m.DurationSecs;
                m.Width = fm.Width > 0 ? fm.Width : m.Width;
                m.Height = fm.Height > 0 ? fm.Height : m.Height;
                m.InvalidateThumbnailCache();
                m.Notify(nameof(MediaItem.ThumbnailImage));
                m.Notify(nameof(MediaItem.HasThumbnail));
                m.Notify(nameof(MediaItem.NoThumbnail));
                m.Notify(nameof(MediaItem.DurationText));
                m.Notify(nameof(MediaItem.MetaLine));
                changedAny = true;
            }
        }

        if (!changedAny) return;

        foreach (var entry in _explorerItems)
        {
            if (entry.IsFile && entry.Media != null && byId.TryGetValue(entry.Media.Id, out var fm))
            {
                if (entry.Media.ThumbnailPath != fm.ThumbnailPath)
                {
                    entry.Media.ThumbnailPath = fm.ThumbnailPath;
                    entry.Media.InvalidateThumbnailCache();
                }
                entry.NotifyThumbnailChanged();
            }
        }

        if (_currentMedia != null && byId.TryGetValue(_currentMedia.Id, out var cf) && cf.HasThumbnail && !_currentMedia.HasThumbnail)
        {
            _currentMedia.ThumbnailPath = cf.ThumbnailPath;
            _currentMedia.InvalidateThumbnailCache();
            BarArtImage.Source = _currentMedia.ThumbnailImage;
            if (_currentMedia.IsAudio)
            {
                MusicNowArtImage.Source = _currentMedia.ThumbnailImage;
                MusicNowArtIcon.Visibility = Visibility.Collapsed;
                if (_inNowPlayingMusic) UpdateMusicStage();
            }
        }
    }

    private void ReloadLibrary()
    {
        _allMedia = App.Db.GetAllMedia();
        _folders.Clear();
        foreach (var f in App.Db.GetFolders()) _folders.Add(f);
        _playlists.Clear();
        foreach (var p in App.Db.GetPlaylists()) _playlists.Add(p);

        _continueItems.Clear();
        foreach (var m in _allMedia.Where(m => (m.IsVideo || m.IsAudio) && (m.LastPlayedAt != null || m.ResumePos > 1)).OrderByDescending(m => m.LastPlayedAt ?? 0).Take(8))
            _continueItems.Add(m);

        _mostPlayedItems.Clear();
        foreach (var m in _allMedia.Where(m => m.PlayCount > 0).OrderByDescending(m => m.PlayCount).ThenByDescending(m => m.LastPlayedAt ?? 0).Take(12))
            _mostPlayedItems.Add(m);

        RefreshHomeRecent();
        RefreshHomeSectionsVisibility();
        if (_activeSection is "Music" or "Video" or "Images" or "Documents" or "Favourites" or "Drive")
            RefreshExplorer();

        // Refresh active audio track artwork if background MusicArt extraction just completed
        if (_currentMedia != null)
        {
            var fresh = _allMedia.FirstOrDefault(x => x.Id == _currentMedia.Id);
            if (fresh != null && fresh.HasThumbnail && !_currentMedia.HasThumbnail)
            {
                _currentMedia.ThumbnailPath = fresh.ThumbnailPath;
                _currentMedia.InvalidateThumbnailCache();
                BarArtImage.Source = _currentMedia.ThumbnailImage;
                if (_currentMedia.IsAudio)
                {
                    MusicNowArtImage.Source = _currentMedia.ThumbnailImage;
                    MusicNowArtIcon.Visibility = Visibility.Collapsed;
                    if (_inNowPlayingMusic) UpdateMusicStage();
                }
            }
        }
        UpdateSelectionBar();
    }

    private void RefreshHomeSectionsVisibility()
    {
        ContinueSection.Visibility = (!App.Settings.HideContinue && _continueItems.Count > 0) ? Visibility.Visible : Visibility.Collapsed;
        RecentAddedSection.Visibility = !App.Settings.HideRecentAdded ? Visibility.Visible : Visibility.Collapsed;
        MostPlayedSection.Visibility = (!App.Settings.HideMostPlayed && _mostPlayedItems.Count > 0) ? Visibility.Visible : Visibility.Collapsed;
    }

    private void RefreshHomeRecent()
    {
        _recentItems.Clear();
        IEnumerable<MediaItem> src = _homeFilter switch
        {
            "VIDEO" => _allMedia.Where(m => m.IsVideo),
            "AUDIO" => _allMedia.Where(m => m.IsAudio),
            "IMAGE" => _allMedia.Where(m => m.IsImage),
            "DOC" => _allMedia.Where(m => m.IsDocument),
            _ => _allMedia.OrderBy(m => m.IsVideo ? 0 : m.IsAudio ? 1 : m.IsImage ? 2 : 3).ThenByDescending(m => m.AddedAt)
        };
        foreach (var m in src.Take(16)) _recentItems.Add(m);
        HomeEmptyText.Visibility = _recentItems.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void OpenHomeFilterFlyout_Click(object sender, RoutedEventArgs e)
    {
        HomeFilterFlyout.Items.Clear();
        foreach (var (label, tag) in new[] { ("All", "ALL"), ("Videos", "VIDEO"), ("Music", "AUDIO"), ("Images", "IMAGE"), ("Documents", "DOC") })
        {
            HomeFilterFlyout.Items.Add(MakeMenuItem(label, _homeFilter == tag ? "\uE73E" : "\uE71C", () =>
            {
                _homeFilter = tag;
                HomeFilterLabel.Text = label;
                RefreshHomeRecent();
            }));
        }
    }

    private IEnumerable<MediaItem> GetSectionMedia(string section) => section switch
    {
        "Music" => _allMedia.Where(m => m.IsAudio),
        "Video" => _allMedia.Where(m => m.IsVideo),
        "Images" => _allMedia.Where(m => m.IsImage),
        "Documents" => _allMedia.Where(m => m.IsDocument),
        "Favourites" => _allMedia.Where(m => m.IsFavorite),
        _ => _allMedia
    };

    private IEnumerable<MediaItem> ApplySectionFilter(string section, IEnumerable<MediaItem> items, string tag)
    {
        if (tag == "ALL") return items;
        return section switch
        {
            "Music" => tag switch
            {
                "MP3" => items.Where(m => m.Format == "MP3"),
                "LOSSLESS" => items.Where(m => m.Format is "FLAC" or "WAV" or "AIFF" or "AIF" or "ALAC"),
                "AAC" => items.Where(m => m.Format is "AAC" or "M4A"),
                "OGG" => items.Where(m => m.Format is "OGG" or "OPUS"),
                _ => items
            },
            "Video" => tag switch
            {
                "MP4" => items.Where(m => m.Format == "MP4"),
                "MKV" => items.Where(m => m.Format == "MKV"),
                "AVI_MOV" => items.Where(m => m.Format is "AVI" or "MOV" or "WMV" or "WEBM"),
                "HD" => items.Where(m => m.Height >= 1080),
                _ => items
            },
            "Images" => tag switch
            {
                "PNG" => items.Where(m => m.Format == "PNG"),
                "JPG" => items.Where(m => m.Format is "JPG" or "JPEG"),
                "WEBP" => items.Where(m => m.Format == "WEBP"),
                "GIF" => items.Where(m => m.Format == "GIF"),
                _ => items
            },
            "Documents" => tag switch
            {
                "PDF" => items.Where(m => m.IsPdf),
                "SHEET" => items.Where(m => m.IsSpreadsheet),
                "WORD" => items.Where(m => m.IsDocx),
                "TEXT" => items.Where(m => !m.IsPdf && !m.IsSpreadsheet && !m.IsDocx),
                _ => items
            },
            _ => items
        };
    }

    private IEnumerable<MediaItem> ApplySort(IEnumerable<MediaItem> items, SectionViewPrefs prefs)
    {
        Func<MediaItem, object> key = prefs.SortBy switch
        {
            "DateModified" => m => m.ModifiedAt,
            "DateAdded" => m => m.AddedAt,
            "Type" => m => m.Format,
            "Size" => m => m.FileSize,
            "Duration" => m => m.DurationSecs,
            _ => m => m.DisplayTitle
        };
        return prefs.SortAscending ? items.OrderBy(key) : items.OrderByDescending(key);
    }

    private void RefreshExplorer()
    {
        if (_activeSection == "Drive") { RefreshDriveExplorer(); return; }
        if (_activeSection is not ("Music" or "Video" or "Images" or "Documents" or "Favourites")) return;
        var keepSelected = _explorerItems.Where(x => x.IsSelected).Select(x => x.FullPath).ToHashSet(StringComparer.OrdinalIgnoreCase);
        var prefs = App.Settings.GetViewPrefs(_activeSection);
        var q = ExplorerSearchBox.Text?.Trim() ?? "";
        var curFolder = _sectionFolder.GetValueOrDefault(_activeSection, "");

        ExplorerTitle.Text = _activeSection;
        BtnSectionEq.Visibility = _activeSection == "Music" ? Visibility.Visible : Visibility.Collapsed;
        BtnSectionAmb.Visibility = _activeSection == "Music" ? Visibility.Visible : Visibility.Collapsed;
        MusicBanner.Visibility = (_activeSection == "Music" && _currentMedia != null && _currentMedia.IsAudio) ? Visibility.Visible : Visibility.Collapsed;
        ExplorerFilterText.Text = prefs.FilterTag == "ALL" ? "Filter" : prefs.FilterTag;

        var raw = GetSectionMedia(_activeSection);
        var filtered = ApplySectionFilter(_activeSection, raw, prefs.FilterTag).ToList();

        // Update Breadcrumbs & Up button
        BtnFolderUp.IsEnabled = !string.IsNullOrEmpty(curFolder);
        RebuildBreadcrumbs(curFolder);

        _explorerItems.Clear();

        if (_activeSection == "Favourites" && q.Length == 0)
        {
            if (string.IsNullOrEmpty(curFolder))
            {
                // Category folders inside Favourites: All, Music, Video, Images, Documents
                _explorerItems.Add(new ExplorerEntry { IsFolder = true, Name = "All", FullPath = "ALL:", ItemCount = filtered.Count, TypeLabel = "Favourites", Glyph = "\uE735" });
                _explorerItems.Add(new ExplorerEntry { IsFolder = true, Name = "Music", FullPath = "FAV:audio", ItemCount = filtered.Count(m => m.IsAudio), TypeLabel = "Favourites", Glyph = "\uE8D6" });
                _explorerItems.Add(new ExplorerEntry { IsFolder = true, Name = "Videos", FullPath = "FAV:video", ItemCount = filtered.Count(m => m.IsVideo), TypeLabel = "Favourites", Glyph = "\uE714" });
                _explorerItems.Add(new ExplorerEntry { IsFolder = true, Name = "Images", FullPath = "FAV:image", ItemCount = filtered.Count(m => m.IsImage), TypeLabel = "Favourites", Glyph = "\uE91B" });
                _explorerItems.Add(new ExplorerEntry { IsFolder = true, Name = "Documents", FullPath = "FAV:document", ItemCount = filtered.Count(m => m.IsDocument), TypeLabel = "Favourites", Glyph = "\uE8A5" });
            }
            else if (curFolder == "ALL:")
            {
                foreach (var m in ApplySort(filtered, prefs).Take(600)) _explorerItems.Add(ToEntry(m));
            }
            else if (curFolder.StartsWith("FAV:"))
            {
                var mt = curFolder[4..];
                foreach (var m in ApplySort(filtered.Where(m => m.MediaType == mt), prefs).Take(600)) _explorerItems.Add(ToEntry(m));
            }
        }
        else if (q.Length > 0)
        {
            // Recursive search across entire section
            var hits = ApplySort(filtered.Where(m =>
                m.FileName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                m.DisplayTitle.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                m.DisplayArtist.Contains(q, StringComparison.OrdinalIgnoreCase)), prefs);
            foreach (var m in hits.Take(400)) _explorerItems.Add(ToEntry(m));
        }
        else if (curFolder == "ALL:")
        {
            foreach (var m in ApplySort(filtered, prefs).Take(600)) _explorerItems.Add(ToEntry(m));
        }
        else if (prefs.GroupBy == "Folder")
        {
            if (string.IsNullOrEmpty(curFolder))
            {
                // Always include an "All" folder card at the top showing every file in this section
                if (filtered.Count > 0)
                {
                    _explorerItems.Add(new ExplorerEntry
                    {
                        IsFolder = true,
                        Name = "All",
                        FullPath = "ALL:",
                        ItemCount = filtered.Count,
                        TypeLabel = "All items",
                        Glyph = "\uE8A9"
                    });
                }
                // Root of section: show CONTAINING FOLDERS cleanly
                var groups = filtered
                    .GroupBy(m => m.FolderPath, StringComparer.OrdinalIgnoreCase)
                    .Select(g => new ExplorerEntry
                    {
                        IsFolder = true,
                        Name = Path.GetFileName(g.Key.TrimEnd('\\', '/')) is { Length: > 0 } n ? n : g.Key,
                        FullPath = g.Key,
                        ItemCount = g.Count(),
                        TypeLabel = "Folder",
                        DateText = MediaFormats.FormatDate(g.Max(x => x.ModifiedAt)),
                        Glyph = "\uE8B7"
                    });
                groups = prefs.SortBy == "Size"
                    ? (prefs.SortAscending ? groups.OrderBy(x => x.ItemCount) : groups.OrderByDescending(x => x.ItemCount))
                    : (prefs.SortAscending ? groups.OrderBy(x => x.Name, StringComparer.OrdinalIgnoreCase) : groups.OrderByDescending(x => x.Name, StringComparer.OrdinalIgnoreCase));
                foreach (var g in groups) _explorerItems.Add(g);
            }
            else
            {
                // Inside a selected folder: show files inside that folder
                var inFolder = ApplySort(filtered.Where(m => m.FolderPath.Equals(curFolder, StringComparison.OrdinalIgnoreCase)), prefs);
                foreach (var m in inFolder.Take(500)) _explorerItems.Add(ToEntry(m));
            }
        }
        else if (prefs.GroupBy == "Type")
        {
            if (string.IsNullOrEmpty(curFolder))
            {
                var groups = filtered
                    .GroupBy(m => string.IsNullOrEmpty(m.Format) ? "FILE" : m.Format)
                    .Select(g => new ExplorerEntry
                    {
                        IsFolder = true,
                        Name = $"{g.Key} Files",
                        FullPath = $"TYPE:{g.Key}",
                        ItemCount = g.Count(),
                        TypeLabel = $"{g.Key} Group",
                        Glyph = "\uE8B7"
                    })
                    .OrderBy(x => x.Name);
                foreach (var g in groups) _explorerItems.Add(g);
            }
            else if (curFolder.StartsWith("TYPE:"))
            {
                var fmt = curFolder[5..];
                foreach (var m in ApplySort(filtered.Where(m => m.Format == fmt), prefs).Take(500)) _explorerItems.Add(ToEntry(m));
            }
        }
        else
        {
            // Flat / All files
            foreach (var m in ApplySort(filtered, prefs).Take(500)) _explorerItems.Add(ToEntry(m));
        }

        if (keepSelected.Count > 0)
        {
            _updatingSelection = true;
            foreach (var entry in _explorerItems)
                if (keepSelected.Contains(entry.FullPath)) entry.IsSelected = true;
            _updatingSelection = false;
        }
        ApplyExplorerViewMode(prefs);
        DispatcherQueue.TryEnqueue(UpdateGridItemWidth);
        UpdateSelectionBar();
        ExplorerCountText.Text = _explorerItems.Count == 1 ? "1 item" : $"{_explorerItems.Count} items";
        UpdateExplorerStatusBar(null);
        UpdateSidebarLibraryVisibility();
        ExplorerEmptyText.Visibility = _explorerItems.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        ExplorerEmptyText.Text = _activeSection switch
        {
            "Music" => "No music tracks found. Click Add Folder or Open File to add MP3, FLAC, WAV, AAC, M4A, OGG, or Opus files.",
            "Video" => "No videos found. Click Add Folder or Open File to begin.",
            "Images" => "No images found. Click Add Folder or Open File to browse PNG, JPG, WebP, GIF, or BMP files.",
            "Favourites" => "No favourites yet. Star any music, video, image, or document to see it here.",
            _ => "No documents found. Supports PDF, XLSX, CSV, DOCX, TXT, MD, JSON, and code files."
        };
    }

    private void RefreshDriveExplorer()
    {
        if (string.IsNullOrEmpty(_activeDrivePath) || !Directory.Exists(_activeDrivePath)) return;
        var keepSelected = _explorerItems.Where(x => x.IsSelected).Select(x => x.FullPath).ToHashSet(StringComparer.OrdinalIgnoreCase);
        var prefs = App.Settings.GetViewPrefs("Drive");
        var q = ExplorerSearchBox.Text?.Trim() ?? "";

        ExplorerTitle.Text = _activeDriveRoot.TrimEnd('\\');
        BtnSectionEq.Visibility = Visibility.Collapsed;
        BtnSectionAmb.Visibility = Visibility.Collapsed;
        MusicBanner.Visibility = Visibility.Collapsed;
        ExplorerFilterText.Text = "Drive";

        var atRoot = _activeDrivePath.TrimEnd('\\').Equals(_activeDriveRoot.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
        BtnFolderUp.IsEnabled = !atRoot;
        RebuildDriveBreadcrumbs();

        _explorerItems.Clear();
        _driveProbeCts?.Cancel();
        _driveProbeCts = new CancellationTokenSource();
        var ct = _driveProbeCts.Token;
        var folderEntriesToCount = new List<ExplorerEntry>();
        var filesNeedingThumbs = new List<ExplorerEntry>();
        try
        {
            var opts = new EnumerationOptions { IgnoreInaccessible = true, AttributesToSkip = System.IO.FileAttributes.System | System.IO.FileAttributes.Hidden };
            foreach (var dir in Directory.EnumerateDirectories(_activeDrivePath, "*", opts).OrderBy(Path.GetFileName, StringComparer.OrdinalIgnoreCase))
            {
                var name = Path.GetFileName(dir);
                if (q.Length > 0 && !name.Contains(q, StringComparison.OrdinalIgnoreCase)) continue;
                var di = new DirectoryInfo(dir);
                var fe = new ExplorerEntry
                {
                    IsFolder = true,
                    Name = name,
                    FullPath = dir,
                    TypeLabel = "Folder",
                    CountLoaded = false,
                    DateText = MediaFormats.FormatDate(new DateTimeOffset(di.LastWriteTimeUtc).ToUnixTimeSeconds()),
                    Glyph = "\uE8B7"
                };
                _explorerItems.Add(fe);
                folderEntriesToCount.Add(fe);
            }
            foreach (var file in Directory.EnumerateFiles(_activeDrivePath, "*", opts).OrderBy(Path.GetFileName, StringComparer.OrdinalIgnoreCase))
            {
                var mt = MediaFormats.Classify(file);
                if (mt == null) continue;
                var name = Path.GetFileName(file);
                if (q.Length > 0 && !name.Contains(q, StringComparison.OrdinalIgnoreCase)) continue;
                var existing = _allMedia.FirstOrDefault(m => m.Path.Equals(file, StringComparison.OrdinalIgnoreCase));
                var media = existing ?? MakeAdHoc(file);
                var ent = ToEntry(media);
                _explorerItems.Add(ent);
                if (!media.IsImage && !media.HasThumbnail) filesNeedingThumbs.Add(ent);
                if (_explorerItems.Count >= 600) break;
            }
        }
        catch { }

        // Background: populate REAL folder item counts & real Windows Shell thumbnails on ANY drive!
        if (folderEntriesToCount.Count > 0 || filesNeedingThumbs.Count > 0)
            _ = LoadDriveMetadataAsync(folderEntriesToCount, filesNeedingThumbs, ct);

        if (keepSelected.Count > 0)
        {
            _updatingSelection = true;
            foreach (var entry in _explorerItems)
                if (keepSelected.Contains(entry.FullPath)) entry.IsSelected = true;
            _updatingSelection = false;
        }
        ApplyExplorerViewMode(prefs);
        DispatcherQueue.TryEnqueue(UpdateGridItemWidth);
        UpdateSelectionBar();
        ExplorerCountText.Text = _explorerItems.Count == 1 ? "1 item" : $"{_explorerItems.Count} items";
        UpdateExplorerStatusBar(null);
        UpdateSidebarLibraryVisibility();
        ExplorerEmptyText.Visibility = _explorerItems.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        ExplorerEmptyText.Text = "No subfolders or supported media/documents in this folder.";
    }

    private async Task LoadDriveMetadataAsync(List<ExplorerEntry> folders, List<ExplorerEntry> files, CancellationToken ct)
    {
        var opts = new EnumerationOptions { IgnoreInaccessible = true, AttributesToSkip = System.IO.FileAttributes.System | System.IO.FileAttributes.Hidden };

        // 1. Real direct item counts per folder in parallel (never stuck behind a huge folder!)
        var countTasks = folders.Select(async fe =>
        {
            if (ct.IsCancellationRequested) return;
            int cnt = 0;
            try
            {
                cnt = await Task.Run(() =>
                {
                    try { return Directory.EnumerateFileSystemEntries(fe.FullPath, "*", opts).Take(10000).Count(); }
                    catch { return -1; }
                }, ct);
            }
            catch { return; }
            if (cnt >= 0 && !ct.IsCancellationRequested)
                DispatcherQueue.TryEnqueue(() => fe.ItemCount = cnt);
        });
        await Task.WhenAll(countTasks);

        // 2. Real thumbnails for videos (Shell + libmpv frame-grab fallback!), music covers, and PDFs in Drive view
        var fallbackVideos = new List<(ExplorerEntry Entry, string Path, string Dest)>();
        foreach (var ent in files.Take(100))
        {
            if (ct.IsCancellationRequested || ent.Media == null) return;
            var path = ent.FullPath;
            try
            {
                var hash = Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(path)))[..16].ToLowerInvariant();
                var cachedJpg = Path.Combine(App.Paths.ArtworkDir, $"d_{hash}.jpg");
                var cachedPng = Path.Combine(App.Paths.ArtworkDir, $"d_{hash}.png");
                var cachedVid = Path.Combine(App.Paths.ArtworkDir, $"v_{hash}.png");
                string? saved = File.Exists(cachedVid) ? cachedVid : (File.Exists(cachedPng) ? cachedPng : (File.Exists(cachedJpg) ? cachedJpg : null));

                if (saved == null)
                {
                    // Try Windows Shell first (instant for MP4/MP3/PDF)
                    try
                    {
                        var sf = await Windows.Storage.StorageFile.GetFileFromPathAsync(path);
                        var mode = ent.Media.IsAudio
                            ? Windows.Storage.FileProperties.ThumbnailMode.MusicView
                            : Windows.Storage.FileProperties.ThumbnailMode.SingleItem;
                        using var thumb = await sf.GetThumbnailAsync(mode, 360, Windows.Storage.FileProperties.ThumbnailOptions.UseCurrentScale);
                        if (thumb != null && thumb.Type == Windows.Storage.FileProperties.ThumbnailType.Image)
                        {
                            var ext = (thumb.ContentType?.Contains("jpeg", StringComparison.OrdinalIgnoreCase) ?? false) ? ".jpg" : ".png";
                            saved = Path.Combine(App.Paths.ArtworkDir, $"d_{hash}{ext}");
                            using var outFs = File.Create(saved);
                            using var inStream = thumb.AsStreamForRead();
                            await inStream.CopyToAsync(outFs, ct);
                        }
                    }
                    catch { }
                }

                if (saved != null && !ct.IsCancellationRequested)
                {
                    var finalPath = saved;
                    DispatcherQueue.TryEnqueue(() =>
                    {
                        ent.Media.ThumbnailPath = finalPath;
                        ent.Media.InvalidateThumbnailCache();
                        ent.NotifyThumbnailChanged();
                    });
                }
                else if (ent.Media.IsVideo && !ct.IsCancellationRequested)
                {
                    fallbackVideos.Add((ent, path, cachedVid));
                }
            }
            catch { }
        }

        // 3. Guaranteed libmpv real video frame capture fallback for MKV / WebM / AVI / HEVC / AV1 / unindexed videos!
        var mpvDll = App.Paths.FindLibMpv();
        if (fallbackVideos.Count > 0 && mpvDll != null && !ct.IsCancellationRequested)
        {
            await Task.Run(async () =>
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

                    foreach (var (ent, path, dest) in fallbackVideos)
                    {
                        if (ct.IsCancellationRequested) break;
                        try
                        {
                            mpv.SetProperty("start", "none");
                            mpv.SetPropertyFlag("pause", true);
                            if (mpv.Command("loadfile", path, "replace") < 0) continue;

                            bool loaded = false;
                            var sw = Environment.TickCount64;
                            while (Environment.TickCount64 - sw < 4000 && !ct.IsCancellationRequested)
                            {
                                var (eid, _, _) = mpv.PollEvent();
                                if (eid == MpvNative.MPV_EVENT_FILE_LOADED) { loaded = true; break; }
                                if (eid == MpvNative.MPV_EVENT_END_FILE) break;
                                Thread.Sleep(12);
                            }
                            if (!loaded) continue;

                            var dur = mpv.GetDouble("duration") ?? 0;
                            var vw = (int)(mpv.GetInt("width") ?? 0);
                            var vh = (int)(mpv.GetInt("height") ?? 0);
                            if (dur > 1.2)
                            {
                                var seekAt = Math.Clamp(dur * 0.25, 0.8, Math.Min(25.0, dur * 0.55));
                                mpv.Command("seek", seekAt.ToString("F2", System.Globalization.CultureInfo.InvariantCulture), "absolute+keyframes");
                                var sw2 = Environment.TickCount64;
                                while (Environment.TickCount64 - sw2 < 900)
                                {
                                    var (eid, _, _) = mpv.PollEvent();
                                    if (eid == MpvNative.MPV_EVENT_NONE && mpv.NeedsRender()) break;
                                    Thread.Sleep(15);
                                }
                            }

                            int rw = maxW, rh = maxH;
                            if (vw > 0 && vh > 0)
                            {
                                double ar = (double)vw / vh;
                                if (ar >= 16.0 / 9.0) { rw = maxW; rh = Math.Clamp((int)Math.Round(maxW / ar), 90, maxH); }
                                else { rh = maxH; rw = Math.Clamp((int)Math.Round(maxH * ar), 90, maxW); }
                            }

                            if (!mpv.RenderBgra(rw, rh, bgra)) continue;
                            int len = rw * rh * 4;
                            for (int i = 3; i < len; i += 4) bgra[i] = 255;

                            using var stream = new Windows.Storage.Streams.InMemoryRandomAccessStream();
                            var encoder = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId, stream);
                            encoder.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Ignore, (uint)rw, (uint)rh, 96, 96, bgra[..len]);
                            await encoder.FlushAsync();

                            stream.Seek(0);
                            using (var outFs = File.Create(dest))
                            using (var netStream = stream.AsStreamForRead())
                                await netStream.CopyToAsync(outFs, ct);

                            if (!ct.IsCancellationRequested && ent.Media != null)
                            {
                                DispatcherQueue.TryEnqueue(() =>
                                {
                                    ent.Media.ThumbnailPath = dest;
                                    if (dur > 0) ent.Media.DurationSecs = dur;
                                    ent.DurationText = dur > 0 ? MediaFormats.FormatTime(dur) : ent.DurationText;
                                    ent.Media.InvalidateThumbnailCache();
                                    ent.NotifyThumbnailChanged();
                                });
                            }
                        }
                        catch { }
                    }
                }
                catch { }
                finally { mpv?.Dispose(); }
            }, ct);
        }
    }

    private void RebuildDriveBreadcrumbs()
    {
        BreadcrumbPanel.Children.Clear();
        var root = _activeDriveRoot.TrimEnd('\\');
        var cur = _activeDrivePath.TrimEnd('\\');
        var parts = new List<(string Label, string Full)> { (root, _activeDriveRoot) };
        if (cur.Length > root.Length)
        {
            var rel = cur[root.Length..].TrimStart('\\');
            var acc = _activeDriveRoot;
            foreach (var seg in rel.Split('\\', StringSplitOptions.RemoveEmptyEntries))
            {
                acc = Path.Combine(acc, seg);
                parts.Add((seg, acc));
            }
        }
        for (int i = 0; i < parts.Count; i++)
        {
            bool isLast = i == parts.Count - 1;
            var target = parts[i].Full;
            var btn = new Button
            {
                Content = parts[i].Label,
                Padding = new Thickness(8, 3, 8, 3),
                Background = new SolidColorBrush(Colors.Transparent),
                BorderThickness = new Thickness(0),
                CornerRadius = new CornerRadius(4),
                FontSize = 13,
                FontWeight = isLast ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal
            };
            btn.Click += (_, _) => { _activeDrivePath = target; RefreshDriveExplorer(); };
            BreadcrumbPanel.Children.Add(btn);
            if (!isLast)
                BreadcrumbPanel.Children.Add(new FontIcon { Glyph = "\uE76C", FontSize = 10, Opacity = 0.55, VerticalAlignment = VerticalAlignment.Center });
        }
    }

    private static ExplorerEntry ToEntry(MediaItem m) => new()
    {
        IsFolder = false,
        Name = m.IsDocument ? m.FileName : m.DisplayTitle,
        FullPath = m.Path,
        Subtitle = m.MetaLine,
        TypeLabel = m.Format,
        DateText = m.DateModifiedText,
        DateAddedText = m.DateAddedText,
        SizeText = m.SizeText,
        DurationText = m.DurationText,
        Glyph = m.MediaGlyph,
        Media = m
    };

    private void RebuildBreadcrumbs(string curFolder)
    {
        BreadcrumbPanel.Children.Clear();

        void AddCrumb(string label, string target, bool isLast)
        {
            var btn = new Button
            {
                Content = label,
                Padding = new Thickness(8, 3, 8, 3),
                Background = new SolidColorBrush(Colors.Transparent),
                BorderThickness = new Thickness(0),
                CornerRadius = new CornerRadius(4),
                FontSize = 13,
                FontWeight = isLast ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal
            };
            btn.Click += (_, _) => { _sectionFolder[_activeSection] = target; RefreshExplorer(); };
            BreadcrumbPanel.Children.Add(btn);
            if (!isLast)
                BreadcrumbPanel.Children.Add(new FontIcon { Glyph = "\uE76C", FontSize = 10, Opacity = 0.55, VerticalAlignment = VerticalAlignment.Center });
        }

        if (string.IsNullOrEmpty(curFolder))
        {
            AddCrumb(_activeSection, "", true);
        }
        else if (curFolder == "ALL:")
        {
            AddCrumb(_activeSection, "", false);
            AddCrumb("All", "ALL:", true);
        }
        else if (curFolder.StartsWith("FAV:"))
        {
            AddCrumb(_activeSection, "", false);
            var lbl = curFolder[4..] switch { "audio" => "Music", "video" => "Videos", "image" => "Images", _ => "Documents" };
            AddCrumb(lbl, curFolder, true);
        }
        else if (curFolder.StartsWith("TYPE:"))
        {
            AddCrumb(_activeSection, "", false);
            AddCrumb($"{curFolder[5..]} Files", curFolder, true);
        }
        else
        {
            AddCrumb(_activeSection, "", false);
            var folderName = Path.GetFileName(curFolder.TrimEnd('\\', '/'));
            AddCrumb(string.IsNullOrEmpty(folderName) ? curFolder : folderName, curFolder, true);
        }
    }

    private void ApplyExplorerViewMode(SectionViewPrefs prefs)
    {
        bool useList = prefs.ViewMode is "List" or "Details" or "Content";
        ExplorerGrid.Visibility = useList ? Visibility.Collapsed : Visibility.Visible;
        ExplorerList.Visibility = useList ? Visibility.Visible : Visibility.Collapsed;
        DetailsHeaderRow.Visibility = prefs.ViewMode == "Details" ? Visibility.Visible : Visibility.Collapsed;

        if (useList)
        {
            var key = prefs.ViewMode switch { "List" => "TplList", "Content" => "TplContent", _ => "TplDetails" };
            if (_lastListTplKey != key)
            {
                _lastListTplKey = key;
                ExplorerList.ItemTemplate = (DataTemplate)RootGrid.Resources[key];
            }
        }
        else
        {
            var key = prefs.ViewMode switch
            {
                "ExtraLargeIcons" => "TplExtraLarge",
                "MediumIcons" => "TplMedium",
                "SmallIcons" => "TplSmall",
                "Tiles" => "TplTiles",
                _ => "TplLarge"
            };
            if (_lastGridTplKey != key)
            {
                _lastGridTplKey = key;
                ExplorerGrid.ItemTemplate = (DataTemplate)RootGrid.Resources[key];
            }
        }

        bool showPane = prefs.ShowDetailsPane || prefs.ShowPreviewPane;
        InspectorPane.Visibility = showPane ? Visibility.Visible : Visibility.Collapsed;
        InspectorCol.Width = showPane ? new GridLength(300) : new GridLength(0);
    }

    // ---- Sort / Filter / View Flyouts (Exact Windows 11 File Explorer menus!) ----
    private void SortFlyout_Opening(object? sender, object e)
    {
        var prefs = App.Settings.GetViewPrefs(_activeSection);
        SortFlyout.Items.Clear();

        void AddSort(string label, string key, string glyph)
        {
            SortFlyout.Items.Add(MakeMenuItem(label, prefs.SortBy == key ? "\uE73E" : glyph, () =>
            {
                prefs.SortBy = key;
                App.SaveSettings();
                RefreshExplorer();
                ShowOsd("\uE8CB", $"Sorted by {label}");
            }));
        }

        AddSort("Name", "Name", "\uE8CB");
        AddSort("Date modified", "DateModified", "\uE787");
        AddSort("Date added", "DateAdded", "\uE823");
        AddSort("Type", "Type", "\uE8A5");
        AddSort("Size", "Size", "\uE9F9");
        if (_activeSection is "Music" or "Video") AddSort("Duration", "Duration", "\uE916");

        SortFlyout.Items.Add(new MenuFlyoutSeparator());
        SortFlyout.Items.Add(MakeMenuItem("Ascending", prefs.SortAscending ? "\uE73E" : "\uE74A", () => { prefs.SortAscending = true; App.SaveSettings(); RefreshExplorer(); }));
        SortFlyout.Items.Add(MakeMenuItem("Descending", !prefs.SortAscending ? "\uE73E" : "\uE74B", () => { prefs.SortAscending = false; App.SaveSettings(); RefreshExplorer(); }));

        SortFlyout.Items.Add(new MenuFlyoutSeparator());
        var grp = new MenuFlyoutSubItem { Text = "Group by", Icon = Icon("\uE8FD") };
        foreach (var (lbl, gk) in new[] { ("Folder (Default)", "Folder"), ("None (All files)", "None"), ("Type", "Type") })
        {
            grp.Items.Add(MakeMenuItem(lbl, prefs.GroupBy == gk ? "\uE73E" : "\uE8B7", () =>
            {
                prefs.GroupBy = gk;
                _sectionFolder[_activeSection] = "";
                App.SaveSettings();
                RefreshExplorer();
                ShowOsd("\uE8FD", $"Group by: {lbl}");
            }));
        }
        SortFlyout.Items.Add(grp);
    }

    private void FilterFlyout_Opening(object? sender, object e)
    {
        var prefs = App.Settings.GetViewPrefs(_activeSection);
        FilterFlyout.Items.Clear();

        (string Label, string Tag)[] opts = _activeSection switch
        {
            "Music" => [("All audio", "ALL"), ("MP3", "MP3"), ("Lossless (FLAC/WAV)", "LOSSLESS"), ("AAC / M4A", "AAC"), ("OGG / Opus", "OGG")],
            "Video" => [("All videos", "ALL"), ("MP4", "MP4"), ("MKV", "MKV"), ("AVI / MOV / WebM", "AVI_MOV"), ("1080p & 4K", "HD")],
            "Images" => [("All images", "ALL"), ("PNG", "PNG"), ("JPG / JPEG", "JPG"), ("WebP", "WEBP"), ("GIF", "GIF")],
            _ => [("All documents", "ALL"), ("PDF", "PDF"), ("Excel / CSV", "SHEET"), ("Word (.docx)", "WORD"), ("Text / Code", "TEXT")]
        };

        foreach (var (label, tag) in opts)
        {
            FilterFlyout.Items.Add(MakeMenuItem(label, prefs.FilterTag == tag ? "\uE73E" : "\uE71C", () =>
            {
                prefs.FilterTag = tag;
                App.SaveSettings();
                RefreshExplorer();
                ShowOsd("\uE71C", $"Filter: {label}");
            }));
        }
    }

    private void ViewFlyout_Opening(object? sender, object e)
    {
        var prefs = App.Settings.GetViewPrefs(_activeSection);
        ViewFlyout.Items.Clear();

        void AddView(string label, string mode, string glyph)
        {
            ViewFlyout.Items.Add(MakeMenuItem(label, prefs.ViewMode == mode ? "\uE73E" : glyph, () =>
            {
                prefs.ViewMode = mode;
                App.SaveSettings();
                RefreshExplorer();
                ShowOsd("\uE8FD", label);
            }));
        }

        AddView("Extra large icons", "ExtraLargeIcons", "\uE7F4");
        AddView("Large icons", "LargeIcons", "\uE7F4");
        AddView("Medium icons", "MediumIcons", "\uE80A");
        AddView("Small icons", "SmallIcons", "\uF0E2");
        AddView("List", "List", "\uE8FD");
        AddView("Details", "Details", "\uE8EF");
        AddView("Tiles", "Tiles", "\uECA5");
        AddView("Content", "Content", "\uE8A4");

        ViewFlyout.Items.Add(new MenuFlyoutSeparator());
        ViewFlyout.Items.Add(MakeMenuItem("Details pane", prefs.ShowDetailsPane ? "\uE73E" : "\uE946", () =>
        {
            prefs.ShowDetailsPane = !prefs.ShowDetailsPane;
            if (prefs.ShowDetailsPane) prefs.ShowPreviewPane = false;
            App.SaveSettings();
            RefreshExplorer();
            ShowOsd("\uE946", prefs.ShowDetailsPane ? "Details pane On" : "Details pane Off");
        }));
        ViewFlyout.Items.Add(MakeMenuItem("Preview pane", prefs.ShowPreviewPane ? "\uE73E" : "\uE890", () =>
        {
            prefs.ShowPreviewPane = !prefs.ShowPreviewPane;
            if (prefs.ShowPreviewPane) prefs.ShowDetailsPane = false;
            App.SaveSettings();
            RefreshExplorer();
            ShowOsd("\uE890", prefs.ShowPreviewPane ? "Preview pane On" : "Preview pane Off");
        }));
    }

    private void FolderUp_Click(object sender, RoutedEventArgs e)
    {
        if (_activeSection == "Drive")
        {
            var atRoot = _activeDrivePath.TrimEnd('\\').Equals(_activeDriveRoot.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase);
            if (!atRoot)
            {
                var parent = Directory.GetParent(_activeDrivePath)?.FullName;
                if (!string.IsNullOrEmpty(parent)) { _activeDrivePath = parent; RefreshDriveExplorer(); }
            }
            return;
        }
        if (!string.IsNullOrEmpty(_sectionFolder.GetValueOrDefault(_activeSection, "")))
        {
            _sectionFolder[_activeSection] = "";
            RefreshExplorer();
        }
    }

    private void ExplorerSearch_Changed(AutoSuggestBox sender, AutoSuggestBoxTextChangedEventArgs args) => RefreshExplorer();

    private void OpenExplorerEntry(ExplorerEntry entry)
    {
        UpdateInspector(entry);
        if (entry.IsFolder)
        {
            if (_activeSection == "Drive") { _activeDrivePath = entry.FullPath; RefreshDriveExplorer(); }
            else { _sectionFolder[_activeSection] = entry.FullPath; RefreshExplorer(); }
        }
        else if (entry.Media != null)
        {
            OpenItem(entry.Media);
        }
    }

    private void Explorer_DoubleTapped(object sender, DoubleTappedRoutedEventArgs e)
    {
        var entry = (e.OriginalSource as FrameworkElement)?.DataContext as ExplorerEntry
                 ?? (sender as ListViewBase)?.SelectedItem as ExplorerEntry;
        if (entry != null) OpenExplorerEntry(entry);
    }

    private void Explorer_KeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter && (sender as ListViewBase)?.SelectedItem is ExplorerEntry entry)
        {
            OpenExplorerEntry(entry);
            e.Handled = true;
        }
    }

    private void ExplorerItem_Click(object sender, ItemClickEventArgs e)
    {
        if (e.ClickedItem is ExplorerEntry entry) OpenExplorerEntry(entry);
    }

    private void ExplorerSelection_Changed(object sender, SelectionChangedEventArgs e)
    {
        var item = (sender as ListViewBase)?.SelectedItem as ExplorerEntry;
        UpdateExplorerStatusBar(item);
        if (item != null) UpdateInspector(item);
    }

    private void UpdateExplorerStatusBar(ExplorerEntry? entry)
    {
        if (StatusItemCountText == null) return;
        StatusItemCountText.Text = _explorerItems.Count == 1 ? "1 item" : $"{_explorerItems.Count} items";
        if (entry == null)
        {
            StatusSelectedNameText.Text = "Single-click to select · Double-click to open";
            StatusFileSizeText.Text = "";
            StatusAddedDateText.Text = "";
            return;
        }
        StatusSelectedNameText.Text = entry.Name;
        if (entry.IsFolder)
        {
            StatusFileSizeText.Text = entry.CountOrMeta;
            StatusAddedDateText.Text = !string.IsNullOrEmpty(entry.DateText) ? $"Modified: {entry.DateText}" : "";
        }
        else
        {
            StatusFileSizeText.Text = !string.IsNullOrEmpty(entry.SizeText) ? $"Size: {entry.SizeText}" : "";
            var added = !string.IsNullOrEmpty(entry.DateAddedText) ? entry.DateAddedText : entry.DateText;
            StatusAddedDateText.Text = !string.IsNullOrEmpty(added) ? $"Added: {added}" : "";
        }
    }

    private async void UpdateInspector(ExplorerEntry entry)
    {
        _selectedEntry = entry;
        InspectorName.Text = entry.Name;
        InspectorGlyph.Glyph = entry.Glyph;
        InspectorPreviewImg.Source = entry.ThumbnailImage;
        InspectorGlyph.Visibility = entry.HasThumbnail ? Visibility.Collapsed : Visibility.Visible;
        InspectorActions.Visibility = Visibility.Visible;
        InspectorTextPreviewBox.Visibility = Visibility.Collapsed;

        if (entry.IsFolder)
        {
            InspectorMeta.Text = $"Type: Folder\nContains: {entry.CountOrMeta}\nLocation: {entry.FullPath}";
        }
        else if (entry.Media != null)
        {
            var m = entry.Media;
            InspectorMeta.Text =
                $"Type: {m.Format}\n" +
                $"Size: {m.SizeText}\n" +
                (!string.IsNullOrEmpty(m.DateModifiedText) ? $"Modified: {m.DateModifiedText}\n" : "") +
                (!string.IsNullOrEmpty(m.ResolutionText) ? $"Dimensions: {m.ResolutionText}\n" : "") +
                (!string.IsNullOrEmpty(m.DurationText) ? $"Duration: {m.DurationText}\n" : "") +
                $"Folder: {m.FolderName}";

            // Live Preview pane content for PDF / Text!
            var prefs = App.Settings.GetViewPrefs(_activeSection);
            if (prefs.ShowPreviewPane && m.IsPdf && File.Exists(m.Path))
            {
                try
                {
                    var pdf = await DocumentViewerService.OpenPdfAsync(m.Path);
                    if (pdf != null && pdf.PageCount > 0)
                    {
                        InspectorPreviewImg.Source = await DocumentViewerService.RenderPdfPageAsync(pdf, 0, 0.7);
                        InspectorGlyph.Visibility = Visibility.Collapsed;
                    }
                }
                catch { }
            }
            else if (prefs.ShowPreviewPane && m.IsDocument && !m.IsPdf && !m.IsSpreadsheet && File.Exists(m.Path))
            {
                try
                {
                    var txt = m.IsDocx ? DocumentViewerService.ExtractDocxText(m.Path) : DocumentViewerService.ReadTextFile(m.Path);
                    InspectorTextPreview.Text = txt.Length > 500 ? txt[..500] : txt;
                    InspectorTextPreviewBox.Visibility = Visibility.Visible;
                }
                catch { }
            }
        }
    }

    private void InspectorOpen_Click(object sender, RoutedEventArgs e)
    {
        if (_selectedEntry == null) return;
        if (_selectedEntry.IsFolder) { _sectionFolder[_activeSection] = _selectedEntry.FullPath; RefreshExplorer(); }
        else if (_selectedEntry.Media != null) OpenItem(_selectedEntry.Media);
    }

    private void InspectorReveal_Click(object sender, RoutedEventArgs e)
    {
        if (_selectedEntry != null) RevealInExplorer(_selectedEntry.FullPath);
    }

    // ---- Windows 11 Media Player Multi-Select Checkboxes & Contextual Action Bar ----
    private void EntryCheck_Tapped(object sender, TappedRoutedEventArgs e)
    {
        e.Handled = true;
        // If user clicked the padding border around the CheckBox, toggle it smoothly
        if (sender is Border b && b.Child is CheckBox cb && ReferenceEquals(e.OriginalSource, b))
            cb.IsChecked = !(cb.IsChecked == true);
    }

    private void EntryCheck_Changed(object sender, RoutedEventArgs e)
    {
        if (_updatingSelection) return;
        if (sender is CheckBox cb && cb.DataContext is ExplorerEntry ent)
            ent.IsSelected = cb.IsChecked == true;
        UpdateSelectionBar();
    }

    // ---- Visual Drag-and-Drop into any Folder card/row (Normal = COPY ONLY, Shift = MOVE, Hover 650ms = Auto-Open!) ----
    private void ExplorerEntry_DragOver(object sender, DragEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not ExplorerEntry entry) return;
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.Handled = true;

        if (!entry.IsFolder || entry.FullPath.StartsWith("TYPE:") || entry.FullPath.StartsWith("ALL:") || entry.FullPath.StartsWith("FAV:") || !Directory.Exists(entry.FullPath))
        {
            e.AcceptedOperation = DataPackageOperation.None;
            return;
        }

        bool move = e.Modifiers.HasFlag(Windows.ApplicationModel.DataTransfer.DragDrop.DragDropModifiers.Shift) || IsShiftDown();
        e.AcceptedOperation = move ? DataPackageOperation.Move : DataPackageOperation.Copy;
        if (e.DragUIOverride != null)
        {
            e.DragUIOverride.Caption = move ? $"Move to {entry.Name}" : $"Copy to {entry.Name}";
            e.DragUIOverride.IsCaptionVisible = true;
            e.DragUIOverride.IsGlyphVisible = true;
            e.DragUIOverride.IsContentVisible = true;
        }
        var targetPath = entry.FullPath;
        ScheduleSpringOpen($"FOLDER:{targetPath}", () =>
        {
            if (_activeSection == "Drive") { _activeDrivePath = targetPath; RefreshDriveExplorer(); }
            else { _sectionFolder[_activeSection] = targetPath; RefreshExplorer(); }
        });
    }

    private async void ExplorerEntry_Drop(object sender, DragEventArgs e)
    {
        _internalDragActive = false;
        if (sender is not FrameworkElement fe || fe.DataContext is not ExplorerEntry entry) return;
        CancelSpringOpen($"FOLDER:{entry.FullPath}");
        if (!entry.IsFolder || entry.FullPath.StartsWith("TYPE:") || entry.FullPath.StartsWith("ALL:") || entry.FullPath.StartsWith("FAV:") || !Directory.Exists(entry.FullPath)) return;
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;

        e.Handled = true;
        try
        {
            var items = await e.DataView.GetStorageItemsAsync();
            var filePaths = items.Select(i => i.Path).Where(File.Exists).ToList();
            if (filePaths.Count == 0) return;

            bool move = e.Modifiers.HasFlag(Windows.ApplicationModel.DataTransfer.DragDrop.DragDropModifiers.Shift) || IsShiftDown();
            if (move)
            {
                var moved = ShellTransferService.MoveToFolder(filePaths, entry.FullPath);
                foreach (var (src, dst) in moved) UpdateDbMovedPath(src, dst);
                ReloadLibrary();
                ShowOsd("\uE8DE", $"Moved {moved.Count} file(s) to {entry.Name}");
            }
            else
            {
                var copied = ShellTransferService.CopyToFolder(filePaths, entry.FullPath);
                ReloadLibrary();
                ShowOsd("\uE8C8", $"Copied {copied.Count} file(s) to {entry.Name}");
            }
        }
        catch (Exception ex)
        {
            ShowOsd("\uE783", $"Drop failed: {ex.Message}");
        }
    }

    private List<ExplorerEntry> GetCheckedEntries() => _explorerItems.Where(x => x.IsSelected).ToList();

    private List<string> GetCheckedPaths()
    {
        var paths = new List<string>();
        foreach (var entry in GetCheckedEntries())
        {
            if (entry.IsFile && File.Exists(entry.FullPath))
                paths.Add(entry.FullPath);
            else if (entry.IsFolder && entry.FullPath.StartsWith("TYPE:"))
            {
                var fmt = entry.FullPath[5..];
                paths.AddRange(GetSectionMedia(_activeSection).Where(m => m.Format == fmt && File.Exists(m.Path)).Select(m => m.Path));
            }
            else if (entry.IsFolder && Directory.Exists(entry.FullPath))
                paths.Add(entry.FullPath);
        }
        return paths.Distinct(StringComparer.OrdinalIgnoreCase).ToList();
    }

    private List<MediaItem> GetCheckedMedia()
    {
        var list = new List<MediaItem>();
        foreach (var entry in GetCheckedEntries())
        {
            if (entry.Media != null) list.Add(entry.Media);
            else if (entry.IsFolder && entry.FullPath.StartsWith("TYPE:"))
            {
                var fmt = entry.FullPath[5..];
                list.AddRange(GetSectionMedia(_activeSection).Where(m => m.Format == fmt));
            }
            else if (entry.IsFolder)
                list.AddRange(GetSectionMedia(_activeSection).Where(m => m.FolderPath.Equals(entry.FullPath, StringComparison.OrdinalIgnoreCase)));
        }
        return list.DistinctBy(m => m.Path).ToList();
    }

    private void UpdateSelectionBar()
    {
        var sel = GetCheckedEntries();
        SelectionCommandBar.Visibility = sel.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        SelectionCountText.Text = sel.Count == 1 ? "1 selected" : $"{sel.Count} selected";
        bool hasPlayable = _activeSection is "Music" or "Video";
        BtnSelPlay.Visibility = hasPlayable ? Visibility.Visible : Visibility.Collapsed;
        BtnSelPlayNext.Visibility = hasPlayable ? Visibility.Visible : Visibility.Collapsed;
        BtnSelAddQueue.Visibility = hasPlayable ? Visibility.Visible : Visibility.Collapsed;
        BtnSelAddPlaylist.Visibility = hasPlayable ? Visibility.Visible : Visibility.Collapsed;

        _updatingSelection = true;
        SelectAllHeaderCheck.IsChecked = _explorerItems.Count > 0 && sel.Count == _explorerItems.Count;
        _updatingSelection = false;
    }

    private void SelectAllBtn_Click(object sender, RoutedEventArgs e)
    {
        bool allSelected = _explorerItems.Count > 0 && _explorerItems.All(x => x.IsSelected);
        _updatingSelection = true;
        foreach (var x in _explorerItems) x.IsSelected = !allSelected;
        _updatingSelection = false;
        UpdateSelectionBar();
        ShowOsd("\uE762", !allSelected ? $"Selected {_explorerItems.Count} items" : "Selection cleared");
    }

    private void SelectAllHeaderCheck_Click(object sender, RoutedEventArgs e)
    {
        bool check = SelectAllHeaderCheck.IsChecked == true;
        _updatingSelection = true;
        foreach (var x in _explorerItems) x.IsSelected = check;
        _updatingSelection = false;
        UpdateSelectionBar();
    }

    private void ClearSelection_Click(object sender, RoutedEventArgs e)
    {
        _updatingSelection = true;
        foreach (var x in _explorerItems) x.IsSelected = false;
        _updatingSelection = false;
        UpdateSelectionBar();
    }

    private void SelPlay_Click(object sender, RoutedEventArgs e)
    {
        var items = GetCheckedMedia().Where(m => m.IsAudio || m.IsVideo).ToList();
        if (items.Count == 0) return;
        _queue.Clear();
        foreach (var m in items) _queue.Add(m);
        _queueIndex = 0;
        ClearSelection_Click(sender, e);
        PlayMedia(_queue[0], false);
    }

    private void SelPlayNext_Click(object sender, RoutedEventArgs e)
    {
        var items = GetCheckedMedia().Where(m => m.IsAudio || m.IsVideo).ToList();
        if (items.Count == 0) return;
        int insertAt = Math.Clamp(_queueIndex + 1, 0, _queue.Count);
        for (int i = 0; i < items.Count; i++) _queue.Insert(insertAt + i, items[i]);
        ShowOsd("\uE893", $"Playing next: {items.Count} item(s)");
    }

    private void SelAddQueue_Click(object sender, RoutedEventArgs e)
    {
        var items = GetCheckedMedia().Where(m => m.IsAudio || m.IsVideo).ToList();
        if (items.Count == 0) return;
        foreach (var m in items) _queue.Add(m);
        ShowOsd("\uE90B", $"Added {items.Count} item(s) to queue");
    }

    private void SelPlaylistFlyout_Opening(object? sender, object e)
    {
        SelPlaylistFlyout.Items.Clear();
        var items = GetCheckedMedia().Where(m => m.Id > 0).ToList();
        SelPlaylistFlyout.Items.Add(MakeMenuItem("New playlist...", "\uE710", () => QueueDialog(async () =>
        {
            var tb = new TextBox { PlaceholderText = "Playlist name..." };
            var dlg = new ContentDialog { Title = "Add to New Playlist", Content = tb, PrimaryButtonText = "Create & Add", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
            if (await ShowSafeDialogAsync(dlg) == ContentDialogResult.Primary && !string.IsNullOrWhiteSpace(tb.Text))
            {
                var pid = App.Db.CreatePlaylist(tb.Text.Trim());
                App.Db.AppendToPlaylist(pid, items.Select(x => x.Id));
                ReloadLibrary();
                ShowOsd("\uE90B", $"Added {items.Count} item(s) to {tb.Text.Trim()}");
            }
        })));
        if (_playlists.Count > 0) SelPlaylistFlyout.Items.Add(new MenuFlyoutSeparator());
        foreach (var pl in _playlists)
        {
            var target = pl;
            SelPlaylistFlyout.Items.Add(MakeMenuItem(target.Name, "\uE90B", () =>
            {
                App.Db.AppendToPlaylist(target.Id, items.Select(x => x.Id));
                ReloadLibrary();
                ShowOsd("\uE90B", $"Added {items.Count} item(s) to {target.Name}");
            }));
        }
    }

    private async void SelCopyClipboard_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            var paths = GetCheckedPaths();
            if (paths.Count == 0) return;
            var n = await ShellTransferService.CopyToClipboardAsync(paths, _hwnd);
            ShowOsd(n > 0 ? "\uE8C8" : "\uE783", n > 0 ? $"Copied {n} item(s) — paste anywhere" : "Clipboard busy — try again");
        }
        catch (Exception ex) { ShowOsd("\uE783", $"Copy failed: {ex.Message}"); }
    }

    private void SelCopyToFolder_Click(object sender, RoutedEventArgs e)
    {
        var paths = GetCheckedPaths().Where(File.Exists).ToList();
        if (paths.Count == 0) { ShowOsd("\uE783", "Select files to copy"); return; }
        CopyPathsToPickedFolder(paths);
    }

    private void SelMoveToFolder_Click(object sender, RoutedEventArgs e)
    {
        var media = GetCheckedMedia().Where(m => File.Exists(m.Path)).ToList();
        if (media.Count == 0) { ShowOsd("\uE783", "Select files to move"); return; }
        MoveMediaToPickedFolder(media);
    }

    private void SelShare_Click(object sender, RoutedEventArgs e)
    {
        var paths = GetCheckedPaths().Where(File.Exists).ToList();
        if (paths.Count == 0) { ShowOsd("\uE783", "Select files to share"); return; }
        if (!ShellTransferService.ShareFiles(_hwnd, "Share from Whallie", paths))
            ShowOsd("\uE783", "Unable to open Windows Share");
    }

    private async void SelRemove_Click(object sender, RoutedEventArgs e)
    {
        var media = GetCheckedMedia();
        if (media.Count == 0) return;
        var dlg = new ContentDialog
        {
            Title = $"Remove {media.Count} item(s)?",
            Content = "Choose whether to remove them only from Whallie's library or delete the actual files from disk.",
            PrimaryButtonText = "Remove from library",
            SecondaryButtonText = "Delete from disk",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary
        };
        var res = await ShowSafeDialogAsync(dlg);
        if (res == ContentDialogResult.None) return;
        foreach (var m in media)
        {
            if (res == ContentDialogResult.Secondary && File.Exists(m.Path))
                try { File.Delete(m.Path); } catch { }
            if (m.Id > 0) App.Db.RemoveMedia(m.Id);
        }
        ReloadLibrary();
        ShowOsd("\uE74D", res == ContentDialogResult.Secondary ? $"Deleted {media.Count} file(s)" : $"Removed {media.Count} item(s)");
    }

    private void CopyPathsToPickedFolder(List<string> paths)
    {
        var dest = NativeDialogs.PickFolder(_hwnd, "Copy Selected Files To...");
        if (string.IsNullOrEmpty(dest)) return;
        var done = ShellTransferService.CopyToFolder(paths, dest);
        var label = Path.GetFileName(dest.TrimEnd('\\', '/')) is { Length: > 0 } n ? n : dest;
        ShowOsd("\uE8F4", $"Copied {done.Count} file(s) to {label}");
    }

    private void MoveMediaToPickedFolder(List<MediaItem> media)
    {
        var dest = NativeDialogs.PickFolder(_hwnd, "Move Selected Files To...");
        if (string.IsNullOrEmpty(dest)) return;
        var moved = ShellTransferService.MoveToFolder(media.Select(m => m.Path), dest);
        var map = media.ToDictionary(m => m.Path, m => m, StringComparer.OrdinalIgnoreCase);
        foreach (var (src, dst) in moved)
        {
            if (map.TryGetValue(src, out var m) && m.Id > 0)
            {
                App.Db.UpdateMediaPath(m.Id, dst);
                m.Path = dst;
                m.FileName = Path.GetFileName(dst);
                m.InvalidateThumbnailCache();
            }
        }
        ReloadLibrary();
        var label = Path.GetFileName(dest.TrimEnd('\\', '/')) is { Length: > 0 } n ? n : dest;
        ShowOsd("\uE8DE", $"Moved {moved.Count} file(s) to {label}");
    }

    // ---- Universal Drag-OUT from Whallie (paste/drop ANY file type into Explorer, WhatsApp, Discord, Email, etc.!) ----
    private void Explorer_DragItemsStarting(object sender, DragItemsStartingEventArgs e)
    {
        try
        {
            var paths = new List<string>();
            var dragged = e.Items.OfType<ExplorerEntry>().ToList();
            var checkedEntries = GetCheckedEntries();
            var source = (checkedEntries.Count > 0 && dragged.Any(d => d.IsSelected)) ? checkedEntries : dragged;

            foreach (var entry in source)
            {
                if (entry.IsFile && File.Exists(entry.FullPath)) paths.Add(entry.FullPath);
                else if (entry.IsFolder && !entry.FullPath.StartsWith("TYPE:") && Directory.Exists(entry.FullPath)) paths.Add(entry.FullPath);
                else if (entry.IsFolder && entry.FullPath.StartsWith("TYPE:"))
                {
                    var fmt = entry.FullPath[5..];
                    paths.AddRange(GetSectionMedia(_activeSection).Where(m => m.Format == fmt && File.Exists(m.Path)).Select(m => m.Path));
                }
            }

            if (paths.Count == 0) { e.Cancel = true; return; }
            _internalDragActive = true;
            bool move = IsShiftDown();
            e.Data.RequestedOperation = move ? DataPackageOperation.Move : DataPackageOperation.Copy;
            e.Data.Properties.Title = paths.Count == 1 ? Path.GetFileName(paths[0]) : $"{paths.Count} items";
            var items = ShellTransferService.ResolveStorageItems(paths);
            if (items.Count > 0)
                e.Data.SetStorageItems(items, readOnly: !move);
            else
                e.Data.SetText(string.Join("\r\n", paths));
        }
        catch
        {
            _internalDragActive = false;
            e.Cancel = true;
        }
    }

    private void MediaGrid_DragItemsStarting(object sender, DragItemsStartingEventArgs e)
    {
        try
        {
            var paths = e.Items.OfType<MediaItem>().Where(m => File.Exists(m.Path)).Select(m => m.Path).ToList();
            if (paths.Count == 0) { e.Cancel = true; return; }
            _internalDragActive = true;
            bool move = IsShiftDown();
            e.Data.RequestedOperation = move ? DataPackageOperation.Move : DataPackageOperation.Copy;
            e.Data.Properties.Title = paths.Count == 1 ? Path.GetFileName(paths[0]) : $"{paths.Count} items";
            var items = ShellTransferService.ResolveStorageItems(paths);
            if (items.Count > 0)
                e.Data.SetStorageItems(items, readOnly: !move);
            else
                e.Data.SetText(string.Join("\r\n", paths));
        }
        catch
        {
            _internalDragActive = false;
            e.Cancel = true;
        }
    }

    private void Drag_DropCompleted(UIElement sender, DropCompletedEventArgs args) => _internalDragActive = false;

    private void Queue_DragOver(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
        e.AcceptedOperation = DataPackageOperation.Copy;
        if (e.DragUIOverride != null)
        {
            e.DragUIOverride.Caption = "Add to queue";
            e.DragUIOverride.IsCaptionVisible = true;
            e.DragUIOverride.IsGlyphVisible = true;
        }
    }

    private async void Queue_Drop(object sender, DragEventArgs e)
    {
        _internalDragActive = false;
        try
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            var items = await e.DataView.GetStorageItemsAsync();
            int added = 0;
            foreach (var it in items)
            {
                if (File.Exists(it.Path) && MediaFormats.Classify(it.Path) is "audio" or "video")
                {
                    var m = MakeAdHoc(it.Path);
                    m.Id = App.Db.UpsertMedia(m);
                    _queue.Add(m);
                    added++;
                }
            }
            if (added > 0) { ReloadLibrary(); ShowOsd("\uE90B", $"Added {added} item(s) to queue"); }
        }
        catch (Exception ex) { ShowOsd("\uE783", $"Drop failed: {ex.Message}"); }
    }

    private void ExplorerItem_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not ExplorerEntry entry) return;
        e.Handled = true;
        var fly = new MenuFlyout();
        if (entry.IsFolder)
        {
            fly.Items.Add(MakeMenuItem("Open folder", "\uE8B7", () =>
            {
                if (_activeSection == "Drive") { _activeDrivePath = entry.FullPath; RefreshDriveExplorer(); }
                else { _sectionFolder[_activeSection] = entry.FullPath; RefreshExplorer(); }
            }));
            fly.Items.Add(MakeMenuItem(entry.IsSelected ? "Uncheck" : "Select", "\uE762", () => { entry.IsSelected = !entry.IsSelected; UpdateSelectionBar(); }));
            if (!entry.FullPath.StartsWith("TYPE:") && !entry.FullPath.StartsWith("ALL:") && !entry.FullPath.StartsWith("FAV:"))
            {
                fly.Items.Add(MakeMenuItem("Show in File Explorer", "\uE8DA", () => RevealInExplorer(entry.FullPath)));
                fly.Items.Add(MakeMenuItem("Copy folder", "\uE8C8", async () => { var n = await ShellTransferService.CopyToClipboardAsync([entry.FullPath], _hwnd); ShowOsd(n > 0 ? "\uE8C8" : "\uE783", n > 0 ? "Copied folder — paste anywhere" : "Clipboard busy"); }));
            }
            fly.Items.Add(MakeMenuItem("Rescan library", "\uE72C", () => App.Scanner.StartScan()));
        }
        else if (entry.Media != null)
        {
            var m = entry.Media;
            fly.Items.Add(MakeMenuItem(m.IsImage ? "View image" : m.IsDocument ? "Open document" : "Play", m.IsImage ? "\uE91B" : m.IsDocument ? "\uE8A5" : "\uE768", () => OpenItem(m)));
            fly.Items.Add(MakeMenuItem(entry.IsSelected ? "Uncheck" : "Select", "\uE762", () => { entry.IsSelected = !entry.IsSelected; UpdateSelectionBar(); }));
            fly.Items.Add(MakeMenuItem(m.IsFavorite ? "Remove from Favourites" : "Add to Favourites", m.IsFavorite ? "\uE735" : "\uE734", () => ToggleItemFavorite(m)));
            if (m.IsVideo || m.IsAudio)
            {
                fly.Items.Add(MakeMenuItem("Add to play queue", "\uE90B", () => { _queue.Add(m); ShowOsd("\uE90B", $"Queued: {m.DisplayTitle}"); }));
                var plSub = new MenuFlyoutSubItem { Text = "Add to playlist", Icon = Icon("\uE90B") };
                foreach (var pl in _playlists)
                {
                    var target = pl;
                    plSub.Items.Add(MakeMenuItem(target.Name, "\uE90B", () => { App.Db.AppendToPlaylist(target.Id, [m.Id]); ReloadLibrary(); ShowOsd("\uE90B", $"Added to {target.Name}"); }));
                }
                if (_playlists.Count > 0) fly.Items.Add(plSub);
            }
            fly.Items.Add(new MenuFlyoutSeparator());
            fly.Items.Add(MakeMenuItem("Copy file (paste anywhere)", "\uE8C8", async () => { var n = await ShellTransferService.CopyToClipboardAsync([m.Path], _hwnd); ShowOsd(n > 0 ? "\uE8C8" : "\uE783", n > 0 ? "Copied file — paste anywhere" : "Clipboard busy"); }));
            fly.Items.Add(MakeMenuItem("Copy to folder...", "\uE8F4", () => CopyPathsToPickedFolder([m.Path])));
            fly.Items.Add(MakeMenuItem("Move to folder...", "\uE8DE", () => MoveMediaToPickedFolder([m])));
            fly.Items.Add(MakeMenuItem("Share...", "\uE72D", () => { if (!ShellTransferService.ShareFiles(_hwnd, m.DisplayTitle, [m.Path])) ShowOsd("\uE783", "Unable to open Windows Share"); }));
            fly.Items.Add(new MenuFlyoutSeparator());
            fly.Items.Add(MakeMenuItem("Show in File Explorer", "\uE8B7", () => RevealInExplorer(m.Path)));
            fly.Items.Add(MakeMenuItem("Properties", "\uE946", () => QueueDialog(() => ShowItemProperties(m))));
            fly.Items.Add(new MenuFlyoutSeparator());
            fly.Items.Add(MakeMenuItem("Remove from library", "\uE74D", () => { App.Db.RemoveMedia(m.Id); ReloadLibrary(); ShowOsd("\uE74D", "Removed from library"); }));
        }
        fly.ShowAt(fe, e.GetPosition(fe));
    }

    // ---- Navigation ----
    private void NavigateTo(string tag)
    {
        if (_inNowPlayingVideo || _inNowPlayingMusic || _inImageViewer || _inDocViewer) HideAllOverlays();

        HomePage.Visibility = Visibility.Collapsed;
        ExplorerPage.Visibility = Visibility.Collapsed;
        PlaylistsPage.Visibility = Visibility.Collapsed;
        SettingsPage.Visibility = Visibility.Collapsed;

        if (tag.StartsWith("DRIVE:", StringComparison.OrdinalIgnoreCase))
        {
            if (_inNowPlayingVideo || _inNowPlayingMusic || _inImageViewer || _inDocViewer) HideAllOverlays();
            HomePage.Visibility = Visibility.Collapsed;
            PlaylistsPage.Visibility = Visibility.Collapsed;
            SettingsPage.Visibility = Visibility.Collapsed;
            ExplorerPage.Visibility = Visibility.Visible;
            _activeSection = "Drive";
            _activeDriveRoot = tag[6..];
            _activeDrivePath = _activeDriveRoot;
            RefreshDriveExplorer();
            UpdateSidebarLibraryVisibility();
            return;
        }

        _activeSection = tag switch
        {
            var s when s.Equals("music", StringComparison.OrdinalIgnoreCase) => "Music",
            var s when s.Equals("video", StringComparison.OrdinalIgnoreCase) => "Video",
            var s when s.Equals("images", StringComparison.OrdinalIgnoreCase) => "Images",
            var s when s.Equals("documents", StringComparison.OrdinalIgnoreCase) => "Documents",
            var s when s.Equals("playlists", StringComparison.OrdinalIgnoreCase) => "Playlists",
            var s when s.Equals("favourites", StringComparison.OrdinalIgnoreCase) => "Favourites",
            var s when s.Equals("settings", StringComparison.OrdinalIgnoreCase) => "Settings",
            _ => "Home"
        };

        switch (_activeSection)
        {
            case "Music": ExplorerPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavMusicItem; RefreshExplorer(); break;
            case "Video": ExplorerPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavVideoItem; RefreshExplorer(); break;
            case "Images": ExplorerPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavImagesItem; RefreshExplorer(); break;
            case "Documents": ExplorerPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavDocsItem; RefreshExplorer(); break;
            case "Playlists": PlaylistsPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavPlaylistsItem; break;
            case "Favourites": ExplorerPage.Visibility = Visibility.Visible; NavView.SelectedItem = NavFavItem; RefreshExplorer(); break;
            case "Settings":
                SettingsPage.Visibility = Visibility.Visible;
                NavView.SelectedItem = NavView.SettingsItem;
                DispatcherQueue.TryEnqueue(SyncSettingsCombos);
                break;
            default: HomePage.Visibility = Visibility.Visible; NavView.SelectedItem = NavHomeItem; break;
        }
        UpdateSidebarLibraryVisibility();
    }

    private void UpdateSidebarLibraryVisibility()
    {
        if (NavHideLibraryItem == null || NavHomeItem == null) return;
        bool inFolder = _activeSection == "Drive"
            || (_activeSection is "Music" or "Video" or "Images" or "Documents" or "Favourites"
                && !string.IsNullOrEmpty(_sectionFolder.GetValueOrDefault(_activeSection, "")));

        bool hideLib = App.Settings.HideSidebarLibrary;
        var libVis = hideLib ? Visibility.Collapsed : Visibility.Visible;
        NavHomeItem.Visibility = libVis;
        NavMusicItem.Visibility = libVis;
        NavVideoItem.Visibility = libVis;
        NavImagesItem.Visibility = libVis;
        NavDocsItem.Visibility = libVis;
        NavPlaylistsItem.Visibility = libVis;
        NavFavItem.Visibility = libVis;

        // Show toggle inside the sidebar whenever a folder is clicked/open, or while Library is hidden so user can restore it
        NavHideLibraryItem.Visibility = (inFolder || hideLib) ? Visibility.Visible : Visibility.Collapsed;
        NavHideLibraryItem.Content = hideLib ? "Show Library" : "Hide Library";
        NavHideLibraryIcon.Glyph = hideLib ? "\uE890" : "\uED1A";
        ToolTipService.SetToolTip(NavHideLibraryItem, hideLib ? "Show Library items in sidebar" : "Hide Library items in sidebar");
    }

    private void OpenFolderInApp(string folderPath)
    {
        if (string.IsNullOrWhiteSpace(folderPath) || !Directory.Exists(folderPath))
        {
            ShowOsd("\uE783", "Folder not found");
            return;
        }

        if (_inNowPlayingVideo || _inNowPlayingMusic || _inImageViewer || _inDocViewer) HideAllOverlays();

        var root = Path.GetPathRoot(folderPath);
        if (string.IsNullOrEmpty(root)) root = folderPath;

        HomePage.Visibility = Visibility.Collapsed;
        PlaylistsPage.Visibility = Visibility.Collapsed;
        SettingsPage.Visibility = Visibility.Collapsed;
        ExplorerPage.Visibility = Visibility.Visible;

        _activeSection = "Drive";
        _activeDriveRoot = root;
        _activeDrivePath = folderPath;
        ExplorerSearchBox.Text = "";

        // Highlight matching Drive item in sidebar without triggering NavigateTo("DRIVE:...") reset to root
        _suppressNavChange = true;
        try
        {
            var match = NavView.MenuItems
                .OfType<NavigationViewItem>()
                .FirstOrDefault(nvi => nvi.Tag is string t && t.Equals($"DRIVE:{root}", StringComparison.OrdinalIgnoreCase));
            if (match != null) NavView.SelectedItem = match;
        }
        finally
        {
            _suppressNavChange = false;
        }

        RefreshDriveExplorer();
        UpdateSidebarLibraryVisibility();
    }

    private void NavView_ItemInvoked(NavigationView sender, NavigationViewItemInvokedEventArgs args)
    {
        if (ReferenceEquals(args.InvokedItemContainer, NavHideLibraryItem))
        {
            App.Settings.HideSidebarLibrary = !App.Settings.HideSidebarLibrary;
            App.SaveSettings();
            UpdateSidebarLibraryVisibility();
            ShowOsd(App.Settings.HideSidebarLibrary ? "\uED1A" : "\uE890",
                    App.Settings.HideSidebarLibrary ? "Library hidden" : "Library shown");
        }
    }

    private void NavView_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (_suppressNavChange) return;
        if (ReferenceEquals(args.SelectedItem, NavHideLibraryItem)) return;
        if (args.IsSettingsSelected) NavigateTo("Settings");
        else if (args.SelectedItem is NavigationViewItem nvi && nvi.Tag is string tag) NavigateTo(tag);
    }

    private void NavMenuShortcut_Click(object sender, RoutedEventArgs e)
    {
        if (sender is MenuFlyoutItem m && m.Tag is string tag) NavigateTo(tag);
    }

    // ---- Unified Item Dispatch ----
    private void OpenItem(MediaItem item, bool buildQueue = true)
    {
        if (item.IsImage) { OpenImageViewer(item); return; }
        if (item.IsDocument) { _ = OpenDocViewerAsync(item); return; }
        PlayMedia(item, buildQueue);
    }

    private void PlayMedia(MediaItem item, bool buildQueue = true, bool fromExternalLaunch = false)
    {
        SaveResumeNow();
        if (item.Format != "STREAM" && !File.Exists(item.Path))
        {
            ShowOsd("\uE783", $"File unavailable: {item.FileName}");
            return;
        }

        if (buildQueue)
        {
            var peers = _allMedia.Where(m => m.MediaType == item.MediaType).ToList();
            if (!peers.Any(x => x.Id == item.Id)) peers.Insert(0, item);
            _queue.Clear();
            foreach (var p in peers) _queue.Add(p);
            _queueIndex = _queue.ToList().FindIndex(x => x.Id == item.Id);
            if (_queueIndex < 0) _queueIndex = 0;
        }
        else
        {
            var idx = _queue.ToList().FindIndex(x => x.Path.Equals(item.Path, StringComparison.OrdinalIgnoreCase));
            if (idx >= 0) _queueIndex = idx;
        }

        _currentMedia = item;
        _rotation = 0; _flipH = false; _zoom = 1.0;
        var startPos = (App.Settings.ResumePlayback && item.ResumePos > 3 && (item.DurationSecs <= 0 || item.ResumePos < item.DurationSecs - 5))
            ? item.ResumePos : 0;

        App.Db.RecordPlay(item.Id, startPos);
        App.Player.SetVolume(App.Settings.Volume);
        App.Player.SetMute(App.Settings.Muted);
        App.Player.SetSpeed(App.Settings.Speed);
        App.Player.ApplyAudioDsp(App.Settings.Equalizer, App.Settings.Ambience);
        App.Player.Load(item.Path, startPos);

        BarTitle.Text = item.DisplayTitle;
        BarArtist.Text = item.DisplayArtist;
        BarArtIcon.Glyph = item.MediaGlyph;
        BarArtImage.Source = item.ThumbnailImage;
        RestoreArtImage.Source = item.ThumbnailImage;
        RestoreArtIcon.Visibility = item.HasThumbnail ? Visibility.Collapsed : Visibility.Visible;

        _updatingUi = true;
        SeekSlider.Maximum = Math.Max(1.0, item.DurationSecs > 0 ? item.DurationSecs : 1.0);
        SeekSlider.Value = Math.Clamp(startPos, 0, SeekSlider.Maximum);
        BarPosText.Text = MediaFormats.FormatTime(startPos);
        BarDurText.Text = MediaFormats.FormatTime(item.DurationSecs);
        BarPlayIcon.Glyph = "\uE769";
        _updatingUi = false;

        if (item.IsVideo)
        {
            MusicBanner.Visibility = Visibility.Collapsed;
            if (!fromExternalLaunch && !_hasActiveVideoOverlayMode)
            {
                _hasActiveVideoOverlayMode = true;
                ApplyVideoLaunchMode(fromExternalLaunch: false);
            }
            EnterNowPlayingVideo();
        }
        else
        {
            MusicBanner.Visibility = Visibility.Visible;
            MusicNowTitle.Text = item.DisplayTitle;
            MusicNowArtist.Text = item.DisplayArtist;
            MusicNowArtImage.Source = item.ThumbnailImage;
            MusicNowArtIcon.Visibility = item.HasThumbnail ? Visibility.Collapsed : Visibility.Visible;
            if (buildQueue) EnterNowPlayingMusic();
            else if (_inNowPlayingMusic) UpdateMusicStage();
            else UpdateAmbienceVisuals();
        }
    }

    // ---- Built-In Image Viewer ----
    private void OpenImageViewer(MediaItem item)
    {
        var uri = MediaFormats.SafeFileUri(item.Path);
        if (uri == null) { ShowOsd("\uE783", $"Image not found: {item.FileName}"); return; }
        HideAllOverlays();
        _inImageViewer = true;
        _currentImage = item;
        _imgRotation = 0; _imgFlipH = false; _imgZoom = 1.0;

        NavView.Visibility = Visibility.Collapsed;
        MainMenuBarBorder.Visibility = Visibility.Collapsed;
        TransportBar.Visibility = Visibility.Collapsed;
        ImageViewerCanvas.Visibility = Visibility.Visible;
        BtnTitleBack.Visibility = Visibility.Visible;
        TitleBarLabel.Text = item.FileName;

        RootGrid.RequestedTheme = ElementTheme.Dark;
        AppTitleBar.Background = new SolidColorBrush(ColorHelper.FromArgb(255, 14, 14, 16));
        UpdateTitleBarColors();

        try
        {
            FullImageView.Source = new BitmapImage(uri);
            ImgViewerTitle.Text = item.DisplayTitle;
            ImgViewerMeta.Text = $"{item.Format} · {item.SizeText}";
            UpdateFavIcons();
            ApplyImageTransform();
        }
        catch (Exception ex) { ShowOsd("\uE783", $"Image error: {ex.Message}"); }
    }

    private void ApplyImageTransform()
    {
        ImgZoomText.Text = $"{(int)Math.Round(_imgZoom * 100)}%";
        FullImageTransform.ScaleX = _imgFlipH ? -1 : 1;
        FullImageTransform.ScaleY = 1;
        FullImageTransform.Rotation = _imgRotation;

        double vw = Math.Max(320, ImageScroll.ActualWidth - 48);
        double vh = Math.Max(200, ImageScroll.ActualHeight - 48);
        FullImageView.MaxWidth = vw * _imgZoom;
        FullImageView.MaxHeight = vh * _imgZoom;
        ImageScroll.ChangeView(null, null, 1.0f, true);
    }

    private void ImgZoomIn_Click(object sender, RoutedEventArgs e) { _imgZoom = Math.Min(4.0, _imgZoom + 0.25); ApplyImageTransform(); ShowOsd("\uE8A3", $"Zoom {(int)Math.Round(_imgZoom * 100)}%"); }
    private void ImgZoomOut_Click(object sender, RoutedEventArgs e) { _imgZoom = Math.Max(0.25, _imgZoom - 0.25); ApplyImageTransform(); ShowOsd("\uE71F", $"Zoom {(int)Math.Round(_imgZoom * 100)}%"); }
    private void ImgZoomReset_Click(object sender, RoutedEventArgs e) { _imgZoom = 1.0; _imgRotation = 0; _imgFlipH = false; ApplyImageTransform(); ShowOsd("\uE8A2", "Fit to Window"); }
    private void ImgRotate_Click(object sender, RoutedEventArgs e) { _imgRotation = (_imgRotation + 90) % 360; ApplyImageTransform(); ShowOsd("\uE7AD", $"Rotated {_imgRotation}°"); }
    private void ImgFlip_Click(object sender, RoutedEventArgs e) { _imgFlipH = !_imgFlipH; ApplyImageTransform(); ShowOsd("\uE8AB", _imgFlipH ? "Flipped Horizontal" : "Normal"); }
    private void ImgReveal_Click(object sender, RoutedEventArgs e) { if (_currentImage != null) RevealInExplorer(_currentImage.Path); }

    private void ImgPrev_Click(object sender, RoutedEventArgs e)
    {
        var imgs = _allMedia.Where(m => m.IsImage).ToList();
        if (imgs.Count == 0 || _currentImage == null) return;
        int i = imgs.FindIndex(x => x.Path.Equals(_currentImage.Path, StringComparison.OrdinalIgnoreCase));
        OpenImageViewer(imgs[i > 0 ? i - 1 : imgs.Count - 1]);
    }

    private void ImgNext_Click(object sender, RoutedEventArgs e)
    {
        var imgs = _allMedia.Where(m => m.IsImage).ToList();
        if (imgs.Count == 0 || _currentImage == null) return;
        int i = imgs.FindIndex(x => x.Path.Equals(_currentImage.Path, StringComparison.OrdinalIgnoreCase));
        OpenImageViewer(imgs[(i + 1) % imgs.Count]);
    }

    // ---- Built-In Document Viewer ----
    private async Task OpenDocViewerAsync(MediaItem item)
    {
        if (!File.Exists(item.Path)) { ShowOsd("\uE783", $"File not found: {item.FileName}"); return; }
        HideAllOverlays();
        _inDocViewer = true;
        _currentDoc = item;

        NavView.Visibility = Visibility.Collapsed;
        MainMenuBarBorder.Visibility = Visibility.Collapsed;
        TransportBar.Visibility = Visibility.Collapsed;
        DocViewerCanvas.Visibility = Visibility.Visible;
        BtnTitleBack.Visibility = Visibility.Visible;
        TitleBarLabel.Text = item.FileName;
        DocViewerTitle.Text = item.FileName;
        DocViewerIcon.Glyph = item.MediaGlyph;
        UpdateFavIcons();

        PdfControlsBar.Visibility = Visibility.Collapsed;
        SheetControlsBar.Visibility = Visibility.Collapsed;
        BtnDocCopy.Visibility = Visibility.Collapsed;
        PdfScroll.Visibility = Visibility.Collapsed;
        SheetScroll.Visibility = Visibility.Collapsed;
        TextDocScroll.Visibility = Visibility.Collapsed;

        try
        {
            if (item.IsPdf)
            {
                _pdfDoc = await DocumentViewerService.OpenPdfAsync(item.Path);
                _pdfPageIdx = 0; _pdfZoom = 1.0;
                PdfControlsBar.Visibility = Visibility.Visible;
                PdfScroll.Visibility = Visibility.Visible;
                await RenderCurrentPdfPageAsync();
            }
            else if (item.IsSpreadsheet)
            {
                _sheets = item.Format is "CSV" or "TSV"
                    ? [DocumentViewerService.ParseDelimited(item.Path, item.Format == "TSV" ? '\t' : ',')]
                    : DocumentViewerService.ParseXlsx(item.Path);
                SheetCombo.Items.Clear();
                foreach (var s in _sheets) SheetCombo.Items.Add(s.Name);
                SheetControlsBar.Visibility = Visibility.Visible;
                SheetScroll.Visibility = Visibility.Visible;
                if (SheetCombo.Items.Count > 0) SheetCombo.SelectedIndex = 0;
            }
            else
            {
                DocTextBlock.Text = item.IsDocx
                    ? DocumentViewerService.ExtractDocxText(item.Path)
                    : DocumentViewerService.ReadTextFile(item.Path);
                DocTextBlock.FontFamily = item.IsDocx || item.Format is "TXT" or "MD"
                    ? (FontFamily)Application.Current.Resources["PoppinsFont"]
                    : new FontFamily("Cascadia Mono, Consolas, Courier New");
                BtnDocCopy.Visibility = Visibility.Visible;
                TextDocScroll.Visibility = Visibility.Visible;
            }
        }
        catch (Exception ex)
        {
            DocTextBlock.Text = $"Unable to open file:\n{ex.Message}";
            TextDocScroll.Visibility = Visibility.Visible;
        }
    }

    private async Task RenderCurrentPdfPageAsync()
    {
        if (_pdfDoc == null) return;
        PdfPageText.Text = $"{_pdfPageIdx + 1} / {_pdfDoc.PageCount}";
        PdfPageImage.Source = await DocumentViewerService.RenderPdfPageAsync(_pdfDoc, _pdfPageIdx, _pdfZoom);
    }

    private async void PdfPrev_Click(object sender, RoutedEventArgs e) { try { if (_pdfDoc != null && _pdfPageIdx > 0) { _pdfPageIdx--; await RenderCurrentPdfPageAsync(); } } catch { } }
    private async void PdfNext_Click(object sender, RoutedEventArgs e) { try { if (_pdfDoc != null && _pdfPageIdx + 1 < _pdfDoc.PageCount) { _pdfPageIdx++; await RenderCurrentPdfPageAsync(); } } catch { } }
    private async void PdfZoomIn_Click(object sender, RoutedEventArgs e) { try { if (_pdfDoc != null) { _pdfZoom = Math.Min(3.0, _pdfZoom + 0.25); await RenderCurrentPdfPageAsync(); ShowOsd("\uE8A3", $"Zoom {(int)Math.Round(_pdfZoom * 100)}%"); } } catch { } }
    private async void PdfZoomOut_Click(object sender, RoutedEventArgs e) { try { if (_pdfDoc != null) { _pdfZoom = Math.Max(0.5, _pdfZoom - 0.25); await RenderCurrentPdfPageAsync(); ShowOsd("\uE71F", $"Zoom {(int)Math.Round(_pdfZoom * 100)}%"); } } catch { } }

    private void SheetCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        int idx = SheetCombo.SelectedIndex;
        if (idx < 0 || idx >= _sheets.Count) return;
        var sh = _sheets[idx];
        SheetTableGrid.Children.Clear();
        SheetTableGrid.RowDefinitions.Clear();
        SheetTableGrid.ColumnDefinitions.Clear();

        SheetTableGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(48) });
        foreach (var _ in sh.Columns) SheetTableGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(140) });
        SheetTableGrid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

        var hdrBg = new SolidColorBrush(RootGrid.ActualTheme == ElementTheme.Light ? ColorHelper.FromArgb(255, 238, 240, 244) : ColorHelper.FromArgb(255, 42, 44, 48));
        var altBg = new SolidColorBrush(RootGrid.ActualTheme == ElementTheme.Light ? ColorHelper.FromArgb(255, 247, 248, 250) : ColorHelper.FromArgb(255, 32, 33, 36));
        var borderBr = new SolidColorBrush(RootGrid.ActualTheme == ElementTheme.Light ? ColorHelper.FromArgb(40, 0, 0, 0) : ColorHelper.FromArgb(40, 255, 255, 255));

        void PutCell(int r, int c, string txt, bool isHdr, Brush? bg)
        {
            var b = new Border { Background = bg, BorderBrush = borderBr, BorderThickness = new Thickness(0, 0, 1, 1), Padding = new Thickness(8, 5, 8, 5) };
            b.Child = new TextBlock { Text = txt, FontSize = isHdr ? 12 : 12.5, FontWeight = isHdr ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal, TextTrimming = TextTrimming.CharacterEllipsis, IsTextSelectionEnabled = !isHdr };
            Grid.SetRow(b, r); Grid.SetColumn(b, c);
            SheetTableGrid.Children.Add(b);
        }

        PutCell(0, 0, "#", true, hdrBg);
        for (int c = 0; c < sh.Columns.Count; c++) PutCell(0, c + 1, sh.Columns[c], true, hdrBg);

        int maxRows = Math.Min(sh.Rows.Count, 300);
        for (int r = 0; r < maxRows; r++)
        {
            SheetTableGrid.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var bg = (r % 2 == 1) ? altBg : null;
            PutCell(r + 1, 0, (r + 1).ToString(), true, hdrBg);
            var row = sh.Rows[r];
            for (int c = 0; c < sh.Columns.Count; c++)
                PutCell(r + 1, c + 1, c < row.Length ? row[c] : "", false, bg);
        }
    }

    private void DocCopy_Click(object sender, RoutedEventArgs e)
    {
        var ok = ShellTransferService.CopyTextWin32(DocTextBlock.Text, _hwnd);
        ShowOsd(ok ? "\uE8C8" : "\uE783", ok ? "Copied text to clipboard" : "Clipboard busy — try again");
    }

    private void DocReveal_Click(object sender, RoutedEventArgs e) { if (_currentDoc != null) RevealInExplorer(_currentDoc.Path); }

    private static void RevealInExplorer(string path)
    {
        try
        {
            if (File.Exists(path))
                Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{path}\"") { UseShellExecute = true });
            else if (Directory.Exists(path))
                Process.Start(new ProcessStartInfo("explorer.exe", $"\"{path}\"") { UseShellExecute = true });
        }
        catch { }
    }

    // ---- Sync UI & Zero-GC Video Rendering ----
    private void SyncPlayerUi()
    {
        var playing = App.Player.IsPlaying;
        if (playing != _lastUiPlaying)
        {
            _lastUiPlaying = playing;
            BarPlayIcon.Glyph = playing ? "\uE769" : "\uE768";
        }
        if (_currentMedia != null)
        {
            var title = _currentMedia.DisplayTitle;
            if (title != _lastUiTitle)
            {
                _lastUiTitle = title;
                BarTitle.Text = title;
            }
        }

        var dur = App.Player.DurationSecs > 0 ? App.Player.DurationSecs : (_currentMedia?.DurationSecs ?? 0);
        var pos = App.Player.EofReached && dur > 0 ? dur : App.Player.PositionSecs;
        var posTxt = MediaFormats.FormatTime(pos);
        var durTxt = MediaFormats.FormatTime(dur);
        if (posTxt != _lastUiPosText) { _lastUiPosText = posTxt; BarPosText.Text = posTxt; }
        if (durTxt != _lastUiDurText) { _lastUiDurText = durTxt; BarDurText.Text = durTxt; }

        if (!_isDraggingSeek && dur > 0.1)
        {
            _updatingUi = true;
            if (Math.Abs(SeekSlider.Maximum - dur) > 0.2) SeekSlider.Maximum = dur;
            var clamped = Math.Clamp(pos, 0, dur);
            if (Math.Abs(SeekSlider.Value - clamped) > 0.08) SeekSlider.Value = clamped;
            _updatingUi = false;
        }

        var now = Environment.TickCount64;
        if (playing && _currentMedia != null && now - _lastResumeSave > 5000)
        {
            _lastResumeSave = now;
            App.Db.UpdateResume(_currentMedia.Id, pos, dur);
        }

        // Keep MenuBar toggles & dynamic Audio/Subtitle submenus in sync only when changed
        if (_lastUiShuffle != App.Settings.Shuffle) { _lastUiShuffle = App.Settings.Shuffle; MenuShuffle.IsChecked = App.Settings.Shuffle; }
        if (_lastUiMuted != App.Settings.Muted) { _lastUiMuted = App.Settings.Muted; MenuMute.IsChecked = App.Settings.Muted; }
        if (_lastUiRepeat != App.Settings.RepeatMode) { _lastUiRepeat = App.Settings.RepeatMode; MenuRepeat.Text = $"Repeat: {App.Settings.RepeatMode}"; }
        var sig = string.Join("|",
            App.Settings.OutputDevice,
            string.Join(",", App.Player.OutputDevices.Select(d => d.Name)),
            string.Join(",", App.Player.AudioTracks.Select(t => $"{t.Id}:{t.Selected}")),
            string.Join(",", App.Player.SubTracks.Select(t => $"{t.Id}:{t.Selected}")));
        if (sig != _lastMenuSig)
        {
            _lastMenuSig = sig;
            RebuildDynamicMenus();
        }
    }

    private void OnCompositionRendering(object? sender, object e)
    {
        // Zero work on VSync when no video player is active!
        if (!_inNowPlayingVideo) return;

        bool ambOn = App.Settings.Ambience.VisualActive;
        bool gpuActive = _gpuPresenter?.IsInitialized == true;

        // When D3D11 SwapChainPanel GPU presenter is active, skip CPU WriteableBitmap upload entirely!
        if (gpuActive)
        {
            _presentedFps = App.Player.OutputFps;
            if (!ambOn) return;
        }
        else if (App.Player.HasFile)
        {
            bool presented = false;
            if (_videoBmp != null)
            {
                int curW = _videoBmp.PixelWidth, curH = _videoBmp.PixelHeight;
                bool got;
                int nw, nh;
                using (var s = _videoBmp.PixelBuffer.AsStream())
                {
                    got = App.Player.CopyFrameTo(s, curW, curH, out nw, out nh);
                }
                if (got)
                {
                    if (nw != curW || nh != curH)
                    {
                        _videoBmp = new WriteableBitmap(nw, nh);
                        VideoImage.Source = _videoBmp;
                        using var s2 = _videoBmp.PixelBuffer.AsStream();
                        App.Player.CopyFrameTo(s2, nw, nh, out _, out _);
                    }
                    _videoBmp.Invalidate();
                    presented = true;
                }
            }
            else if (App.Player.TryTakeFrame(out var bgra, out int w, out int h))
            {
                _videoBmp = new WriteableBitmap(w, h);
                VideoImage.Source = _videoBmp;
                using var s = _videoBmp.PixelBuffer.AsStream();
                s.Seek(0, SeekOrigin.Begin);
                int bytesToWrite = Math.Min(w * h * 4, Math.Min(bgra.Length, (int)s.Length));
                s.Write(bgra, 0, bytesToWrite);
                _videoBmp.Invalidate();
                presented = true;
            }

            if (presented) _presentedFramesWin++;

            long nowStamp = Stopwatch.GetTimestamp();
            double elapsed = (nowStamp - _presentedWinStart) / (double)Stopwatch.Frequency;
            if (elapsed >= 0.45)
            {
                _presentedFps = _presentedFramesWin / elapsed;
                _presentedFramesWin = 0;
                _presentedWinStart = nowStamp;
            }
        }

        // Real-time YouTube-style blurred live video ambient glow!
        App.Player.SetAmbientVisualActive(ambOn);
        if (ambOn)
        {
            if (_ambientBmp == null)
            {
                _ambientBmp = new WriteableBitmap(MpvPlayerService.AmbientW, MpvPlayerService.AmbientH);
                VideoAmbientImage.Source = _ambientBmp;
            }
            bool ambUpdated;
            using (var sa = _ambientBmp.PixelBuffer.AsStream())
            {
                ambUpdated = App.Player.CopyAmbientTo(sa);
            }
            if (ambUpdated) _ambientBmp.Invalidate();
        }
    }

    private void FrameTimer_Tick(object? sender, object e)
    {
        App.Player.SetAmbientVisualActive(App.Settings.Ambience.VisualActive && _inNowPlayingVideo);

        // Subtle static-friendly Aurora shift only when Music Ambience is explicitly active & playing
        if (App.Settings.Ambience.VisualActive && App.Player.IsPlaying && (MusicBanner.Visibility == Visibility.Visible || _inNowPlayingMusic))
        {
            _auroraPhase += 0.06;
            double op = 0.52 + 0.14 * Math.Sin(_auroraPhase);
            MusicAuroraGlow.Opacity = op;
            MusicStageAuroraGlow.Opacity = op;
        }

        // Update live FPS readout only while video player or FPS sidebar is visible
        var nowTick = Environment.TickCount64;
        if ((_inNowPlayingVideo || FpsSidebar.Visibility == Visibility.Visible) && nowTick - _lastFpsUiTick >= 350)
        {
            _lastFpsUiTick = nowTick;
            UpdateFpsTelemetryUi();
        }

        bool autoHideNow = (_inNowPlayingVideo && (App.Settings.AutoHideVideo || _isFullscreen || _isMiniPlayer)) ||
                           (_inNowPlayingMusic && (App.Settings.AutoHideMusic || _isFullscreen)) ||
                           (_inImageViewer && (App.Settings.AutoHideImage || _isFullscreen));
        if (autoHideNow && !_controlsDimmed)
        {
            if (nowTick - _lastPointerMoveTick > 2500)
                SetControlsVisibility(false);
        }
    }

    private void UpdateFpsTelemetryUi()
    {
        double shownFps = App.Player.IsPlaying ? Math.Max(_presentedFps, App.Player.OutputFps) : _presentedFps;
        BarFpsBadgeText.Text = App.Player.HasFile && shownFps > 0.5 ? $"{shownFps:F0}" : "FPS";
        if (FpsSidebar.Visibility != Visibility.Visible) return;

        double srcFps = App.Player.SourceFps;
        double genFps = App.Player.GeneratedFps;
        FpsPresentedText.Text = shownFps > 0.1 ? $"{shownFps:F1}" : "0.0";
        FpsSourceText.Text = srcFps > 0.5 ? $"{srcFps:F2} fps" : "—";
        FpsGeneratedText.Text = $"{genFps:F1} fps";
        FpsDroppedText.Text = App.Player.DroppedFrames.ToString();
        FpsDecoderText.Text = string.IsNullOrWhiteSpace(App.Player.HwDecActive) ? "Software" : App.Player.HwDecActive;
        if (App.Player.IsGpuPresenterActive && App.Settings.FsrEnabled && App.Player.FsrRenderH > 0)
            FpsResText.Text = $"{App.Player.VideoWidth}×{App.Player.VideoHeight} → {App.Player.FsrRenderW}×{App.Player.FsrRenderH} FSR 1";
        else
            FpsResText.Text = App.Player.VideoWidth > 0 ? $"{App.Player.VideoWidth}×{App.Player.VideoHeight}" : "";

        string pipe = App.Player.IsGpuPresenterActive ? (App.Player.UsingHardwareGpu ? "D3D11 GPU" : "D3D11 WARP") : "CPU";
        if (App.Settings.FsrEnabled && App.Settings.FrameGenEnabled)
            FpsStatusText.Text = $"{pipe} · FSR 1 + Frame Gen → {(App.Settings.TargetFps > 0 ? App.Settings.TargetFps : 60)} FPS";
        else if (App.Settings.FsrEnabled)
            FpsStatusText.Text = $"{pipe} · AMD FSR 1 (EASU + RCAS)";
        else if (App.Settings.FrameGenEnabled)
        {
            int tgt = App.Settings.TargetFps > 0 ? App.Settings.TargetFps : 60;
            FpsStatusText.Text = $"{pipe} · Interpolating ({App.Settings.FrameGenMode}) → {tgt} FPS";
        }
        else if (App.Settings.TargetFps > 0)
            FpsStatusText.Text = $"{pipe} · Target cap: {App.Settings.TargetFps} FPS";
        else
            FpsStatusText.Text = $"{pipe} · Native playback";
        UpdateFsrFrameGenButtonText();
    }

    private void FpsSidebarToggle_Click(object sender, RoutedEventArgs e)
    {
        bool open = FpsSidebar.Visibility != Visibility.Visible;
        FpsSidebar.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
        if (open) UpdateFpsTelemetryUi();
    }

    private void FpsSidebarClose_Click(object sender, RoutedEventArgs e) => FpsSidebar.Visibility = Visibility.Collapsed;

    private void FpsPreset_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button b || !int.TryParse(b.Tag?.ToString(), out int fps)) return;
        bool prev = _updatingUi;
        _updatingUi = true;
        App.Settings.TargetFps = fps;
        if (fps > 0) FpsTargetSlider.Value = fps;
        FpsTargetLabel.Text = fps > 0 ? $"{fps} FPS" : "Auto";
        _updatingUi = prev;
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.SaveSettings();
        UpdateFpsTelemetryUi();
        ShowOsd("\uEC4A", fps > 0 ? $"Target FPS: {fps}" : "Target FPS: Auto");
    }

    private void FpsTargetSlider_ValueChanged(object sender, Microsoft.UI.Xaml.Controls.Primitives.RangeBaseValueChangedEventArgs e)
    {
        if (_updatingUi) return;
        int fps = (int)Math.Round(e.NewValue);
        App.Settings.TargetFps = fps;
        FpsTargetLabel.Text = $"{fps} FPS";
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.SaveSettings();
    }

    private void FrameGenToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_updatingUi) return;
        App.Settings.FrameGenEnabled = FrameGenToggle.IsOn;
        if (App.Settings.FrameGenEnabled && App.Settings.TargetFps == 0)
        {
            App.Settings.TargetFps = 60;
            bool prev = _updatingUi;
            _updatingUi = true;
            FpsTargetSlider.Value = 60;
            FpsTargetLabel.Text = "60 FPS";
            _updatingUi = prev;
        }
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.SaveSettings();
        UpdateFpsTelemetryUi();
        ShowOsd("\uEC4A", App.Settings.FrameGenEnabled ? $"Frame Generation On ({App.Settings.TargetFps} FPS)" : "Frame Generation Off");
    }

    private void FrameGenModeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || FrameGenModeCombo.SelectedItem is not ComboBoxItem ci) return;
        App.Settings.FrameGenMode = ci.Tag?.ToString() ?? "MotionAdaptive";
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.SaveSettings();
        UpdateFpsTelemetryUi();
    }

    private void UpdateFsrFrameGenButtonText()
    {
        if (BtnFsrFrameGen == null) return;
        BtnFsrFrameGen.Content = App.Settings.FrameGenEnabled
            ? $"GPU Frame Gen Active ({(App.Settings.TargetFps > 0 ? App.Settings.TargetFps : 144)} FPS) — Turn Off"
            : "Enable GPU Frame Gen (144 FPS)";
    }

    private void FsrToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_updatingUi) return;
        App.Settings.FsrEnabled = FsrToggle.IsOn;
        FsrOptionsPanel.Visibility = App.Settings.FsrEnabled ? Visibility.Visible : Visibility.Collapsed;
        App.Player.SetFsrConfig(App.Settings.FsrEnabled, App.Settings.FsrTargetHeight, App.Settings.FsrSharpness);
        App.SaveSettings();
        UpdateFpsTelemetryUi();
        ShowOsd("\uEC4A", App.Settings.FsrEnabled ? "AMD FSR 1 Upscaling On" : "AMD FSR 1 Upscaling Off");
    }

    private void FsrResCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || FsrResCombo.SelectedItem is not ComboBoxItem ci) return;
        if (int.TryParse(ci.Tag?.ToString(), out int h))
        {
            App.Settings.FsrTargetHeight = h;
            App.Player.SetFsrConfig(App.Settings.FsrEnabled, h, App.Settings.FsrSharpness);
            App.SaveSettings();
            UpdateFpsTelemetryUi();
        }
    }

    private void FsrSharpSlider_ValueChanged(object sender, Microsoft.UI.Xaml.Controls.Primitives.RangeBaseValueChangedEventArgs e)
    {
        if (_updatingUi) return;
        int pct = (int)Math.Round(e.NewValue);
        FsrSharpLabel.Text = $"{pct}%";
        App.Settings.FsrSharpness = pct / 100.0;
        App.Player.SetFsrConfig(App.Settings.FsrEnabled, App.Settings.FsrTargetHeight, App.Settings.FsrSharpness);
        App.SaveSettings();
    }

    private void BtnFsrFrameGen_Click(object sender, RoutedEventArgs e)
    {
        bool enable = !App.Settings.FrameGenEnabled;
        bool prev = _updatingUi;
        _updatingUi = true;
        App.Settings.FrameGenEnabled = enable;
        FrameGenToggle.IsOn = enable;
        if (enable)
        {
            App.Settings.TargetFps = 144;
            FpsTargetSlider.Value = 144;
            FpsTargetLabel.Text = "144 FPS";
        }
        _updatingUi = prev;
        App.Player.SetFrameGeneration(App.Settings.FrameGenEnabled, App.Settings.TargetFps, App.Settings.FrameGenMode);
        App.SaveSettings();
        UpdateFpsTelemetryUi();
        ShowOsd("\uEC4A", enable ? "GPU Frame Gen On (144 FPS)" : "GPU Frame Gen Off");
    }

    private void SaveResumeNow()
    {
        if (_currentMedia != null && _currentMedia.Id > 0 && App.Player.PositionSecs > 1)
            App.Db.UpdateResume(_currentMedia.Id, App.Player.PositionSecs, App.Player.DurationSecs);
    }

    private void HandleEndOfFile()
    {
        if (_currentMedia != null) App.Db.UpdateResume(_currentMedia.Id, 0, App.Player.DurationSecs);
        if (App.Settings.RepeatMode == "One" && _currentMedia != null)
        {
            _currentMedia.ResumePos = 0;
            PlayMedia(_currentMedia, false);
        }
        else if (App.Settings.AutoplayNext && _queue.Count > 1 && (_queueIndex + 1 < _queue.Count || App.Settings.RepeatMode == "All"))
        {
            Next_Click(this, new RoutedEventArgs());
        }
        else
        {
            _updatingUi = true;
            var dur = App.Player.DurationSecs > 0 ? App.Player.DurationSecs : (_currentMedia?.DurationSecs ?? 0);
            if (dur > 0) { SeekSlider.Maximum = dur; SeekSlider.Value = dur; BarPosText.Text = MediaFormats.FormatTime(dur); BarDurText.Text = MediaFormats.FormatTime(dur); }
            BarPlayIcon.Glyph = "\uE768";
            _updatingUi = false;
            ShowOsd("\uE768", "Playback finished");
        }
    }

    // ---- Native Win32 File & Folder Pickers ----
    private void OpenFile_Click(object sender, RoutedEventArgs e)
    {
        var path = NativeDialogs.PickFile(_hwnd, "Open Media or Document",
        [
            ("All Supported Files", "*.mp4;*.mkv;*.avi;*.mov;*.wmv;*.webm;*.mpeg;*.mpg;*.flv;*.ts;*.m4v;*.mp3;*.flac;*.wav;*.aac;*.m4a;*.ogg;*.opus;*.wma;*.aiff;*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.ico;*.tif;*.tiff;*.pdf;*.xlsx;*.xlsm;*.csv;*.tsv;*.docx;*.txt;*.md;*.json;*.xml;*.log"),
            ("Video Files", "*.mp4;*.mkv;*.avi;*.mov;*.wmv;*.webm;*.mpeg;*.mpg;*.flv;*.ts;*.m2ts;*.m4v;*.3gp;*.ogv;*.vob"),
            ("Audio Files", "*.mp3;*.flac;*.wav;*.aac;*.m4a;*.ogg;*.opus;*.wma;*.aiff;*.aif"),
            ("Images", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.ico;*.tif;*.tiff"),
            ("Documents", "*.pdf;*.xlsx;*.xlsm;*.csv;*.tsv;*.docx;*.txt;*.md;*.json;*.xml;*.log"),
            ("All Files", "*.*"),
        ]);
        if (!string.IsNullOrEmpty(path)) OpenFilePath(path);
    }

    private void OpenMultiple_Click(object sender, RoutedEventArgs e)
    {
        var files = NativeDialogs.PickMultipleFiles(_hwnd, "Open Multiple Media Files",
        [
            ("Media Files", "*.mp4;*.mkv;*.avi;*.mov;*.wmv;*.webm;*.mp3;*.flac;*.wav;*.aac;*.m4a;*.ogg;*.opus;*.wma"),
            ("All Files", "*.*"),
        ]);
        if (files.Count == 0) return;
        _queue.Clear();
        foreach (var f in files)
        {
            var m = MakeAdHoc(f);
            m.Id = App.Db.UpsertMedia(m);
            _queue.Add(m);
        }
        _queueIndex = 0;
        ReloadLibrary();
        PlayMedia(_queue[0], false);
    }

    private void AddFolder_Click(object sender, RoutedEventArgs e)
    {
        var folder = NativeDialogs.PickFolder(_hwnd, "Select Folder to Add to Library");
        if (!string.IsNullOrEmpty(folder))
        {
            App.Db.AddFolder(folder, "mixed");
            ReloadLibrary();
            App.Scanner.StartScan();
            ShowOsd("\uE8F4", $"Scanning {Path.GetFileName(folder)}...");
        }
    }

    private void OpenFilePath(string path, bool fromExternalLaunch = false)
    {
        var m = MakeAdHoc(path);
        m.Id = App.Db.UpsertMedia(m);
        ReloadLibrary();
        var hydrated = _allMedia.FirstOrDefault(x => x.Id == m.Id) ?? m;
        if (hydrated.IsVideo)
            PlayMedia(hydrated, buildQueue: true, fromExternalLaunch: fromExternalLaunch);
        else
            OpenItem(hydrated);
    }

    private static MediaItem MakeAdHoc(string path)
    {
        var fi = new FileInfo(path);
        return new MediaItem
        {
            Path = path,
            FileName = fi.Name,
            MediaType = MediaFormats.Classify(path) ?? "video",
            Title = Path.GetFileNameWithoutExtension(fi.Name),
            Format = fi.Extension.TrimStart('.').ToUpperInvariant(),
            FileSize = fi.Exists ? fi.Length : 0,
            ModifiedAt = fi.Exists ? new DateTimeOffset(fi.LastWriteTimeUtc).ToUnixTimeSeconds() : 0,
            AddedAt = DateTimeOffset.UtcNow.ToUnixTimeSeconds()
        };
    }

    // ---- Transport Handlers ----
    private void PlayPause_Click(object sender, RoutedEventArgs e)
    {
        if (!App.Player.HasFile && _currentMedia != null) { PlayMedia(_currentMedia, false); ShowOsd("\uE768", "Playing"); }
        else if (!App.Player.HasFile && _allMedia.FirstOrDefault(m => m.IsVideo || m.IsAudio) is { } first) { PlayMedia(first); ShowOsd("\uE768", "Playing"); }
        else
        {
            bool willPlay = !App.Player.IsPlaying || App.Player.EofReached;
            App.Player.TogglePause();
            ShowOsd(willPlay ? "\uE768" : "\uE769", willPlay ? "Playing" : "Paused");
        }
    }

    private void Stop_Click(object sender, RoutedEventArgs e)
    {
        _hasActiveVideoOverlayMode = false;
        SaveResumeNow();
        App.Player.Stop();
        VideoImage.Source = null;
        MusicBanner.Visibility = Visibility.Collapsed;
        BarPlayIcon.Glyph = "\uE768";
        BarTitle.Text = "Nothing Playing";
        BarArtist.Text = "";
        BarArtImage.Source = null;
        _updatingUi = true; SeekSlider.Value = 0; BarPosText.Text = "0:00"; BarDurText.Text = "0:00"; _updatingUi = false;
        if (_inNowPlayingVideo || _inNowPlayingMusic) HideAllOverlays();
        ShowOsd("\uE71A", "Stopped");
    }

    private void Prev_Click(object sender, RoutedEventArgs e)
    {
        if (App.Player.PositionSecs > 4) { App.Player.SeekAbs(0); ShowOsd("\uE892", "Restarted"); return; }
        if (_queue.Count == 0) return;
        _queueIndex = Math.Clamp(_queueIndex, 0, _queue.Count - 1);
        _queueIndex = _queueIndex > 0 ? _queueIndex - 1 : _queue.Count - 1;
        PlayMedia(_queue[_queueIndex], false);
        ShowOsd("\uE892", _queue[_queueIndex].DisplayTitle);
    }

    private void Next_Click(object sender, RoutedEventArgs e)
    {
        if (_queue.Count == 0) return;
        _queueIndex = Math.Clamp(_queueIndex, -1, _queue.Count - 1);
        if (App.Settings.Shuffle && _queue.Count > 1)
        {
            int pick;
            do { pick = _rng.Next(_queue.Count); } while (pick == _queueIndex);
            _queueIndex = pick;
        }
        else if (_queueIndex + 1 < _queue.Count) _queueIndex++;
        else if (App.Settings.RepeatMode == "All") _queueIndex = 0;
        else return;
        PlayMedia(_queue[_queueIndex], false);
        ShowOsd("\uE893", _queue[_queueIndex].DisplayTitle);
    }

    private void SeekBack10_Click(object sender, RoutedEventArgs e) { App.Player.SeekRel(-10); ShowOsd("\uED3C", $"−10s  ·  {MediaFormats.FormatTime(App.Player.PositionSecs)}"); }
    private void SeekFwd30_Click(object sender, RoutedEventArgs e) { App.Player.SeekRel(30); ShowOsd("\uED3D", $"+30s  ·  {MediaFormats.FormatTime(App.Player.PositionSecs)}"); }
    private void SeekSlider_PointerPressed(object sender, PointerRoutedEventArgs e) => _isDraggingSeek = true;
    private void SeekSlider_PointerReleased(object sender, PointerRoutedEventArgs e) { _isDraggingSeek = false; App.Player.SeekAbs(SeekSlider.Value); }
    private void SeekSlider_ValueChanged(object sender, Microsoft.UI.Xaml.Controls.Primitives.RangeBaseValueChangedEventArgs e)
    {
        if (!_updatingUi && _isDraggingSeek)
        {
            BarPosText.Text = MediaFormats.FormatTime(e.NewValue);
            App.Player.ScrubTo(e.NewValue);
        }
    }

    private void VolumeSlider_ValueChanged(object sender, Microsoft.UI.Xaml.Controls.Primitives.RangeBaseValueChangedEventArgs e)
    {
        if (_updatingUi || VolumePercentText == null) return;
        App.Settings.Volume = e.NewValue / 100.0;
        App.Settings.Muted = false;
        App.Player.SetVolume(App.Settings.Volume);
        App.Player.SetMute(false);
        int pct = (int)Math.Round(e.NewValue);
        VolumePercentText.Text = $"{pct}";
        UpdateVolumeIcons();
        App.SaveSettings();
        ShowOsd(pct == 0 ? "\uE74F" : "\uE767", $"Volume {pct}%");
    }

    private void Mute_Click(object sender, RoutedEventArgs e)
    {
        App.Settings.Muted = !App.Settings.Muted;
        App.Player.SetMute(App.Settings.Muted);
        MenuMute.IsChecked = App.Settings.Muted;
        UpdateVolumeIcons();
        App.SaveSettings();
        ShowOsd(App.Settings.Muted ? "\uE74F" : "\uE767", App.Settings.Muted ? "Muted" : $"Volume {(int)Math.Round(App.Settings.Volume * 100)}%");
    }

    private void UpdateVolumeIcons()
    {
        var glyph = (App.Settings.Muted || App.Settings.Volume < 0.01) ? "\uE74F" : "\uE767";
        BarVolIcon.Glyph = glyph;
        FlyoutVolIcon.Glyph = glyph;
    }

    private void Shuffle_Click(object sender, RoutedEventArgs e)
    {
        App.Settings.Shuffle = !App.Settings.Shuffle;
        MenuShuffle.IsChecked = App.Settings.Shuffle;
        UpdateShuffleRepeatVisuals();
        App.SaveSettings();
        ShowOsd("\uE8B1", App.Settings.Shuffle ? "Shuffle On" : "Shuffle Off");
    }

    private void Repeat_Click(object sender, RoutedEventArgs e)
    {
        App.Settings.RepeatMode = App.Settings.RepeatMode switch { "Off" => "All", "All" => "One", _ => "Off" };
        MenuRepeat.Text = $"Repeat: {App.Settings.RepeatMode}";
        UpdateShuffleRepeatVisuals();
        App.SaveSettings();
        ShowOsd(App.Settings.RepeatMode == "One" ? "\uE8ED" : "\uE8EE", $"Repeat: {App.Settings.RepeatMode}");
    }

    private void UpdateShuffleRepeatVisuals()
    {
        bool isDark = _inNowPlayingVideo || _inImageViewer ||
                      RootGrid.RequestedTheme == ElementTheme.Dark ||
                      (RootGrid.RequestedTheme == ElementTheme.Default && RootGrid.ActualTheme == ElementTheme.Dark);
        var accentColor = ParseHexColor(App.Settings.AccentHex) ?? (isDark ? ColorHelper.FromArgb(255, 96, 205, 255) : ColorHelper.FromArgb(255, 0, 95, 184));
        var accent = new SolidColorBrush(accentColor);
        var normal = new SolidColorBrush(isDark ? ColorHelper.FromArgb(215, 255, 255, 255) : ColorHelper.FromArgb(215, 26, 26, 26));
        BarShuffleIcon.Foreground = App.Settings.Shuffle ? accent : normal;
        BarRepeatIcon.Glyph = App.Settings.RepeatMode == "One" ? "\uE8ED" : "\uE8EE";
        BarRepeatIcon.Foreground = App.Settings.RepeatMode != "Off" ? accent : normal;
    }

    private void SpeedItem_Click(object sender, RoutedEventArgs e)
    {
        if (sender is MenuFlyoutItem m && double.TryParse(m.Tag?.ToString(), System.Globalization.CultureInfo.InvariantCulture, out var s))
        {
            App.Settings.Speed = s;
            App.Player.SetSpeed(s);
            App.SaveSettings();
            ShowOsd("\uEC4A", $"Speed {s:0.##}×");
        }
    }

    private void AspectItem_Click(object sender, RoutedEventArgs e)
    {
        if (sender is MenuFlyoutItem m && m.Tag is string tag)
        {
            App.Settings.AspectRatio = tag;
            App.Player.SetAspectRatio(tag);
            App.SaveSettings();
            ShowOsd("\uE799", $"Aspect ratio: {(tag == "-1" ? "Auto" : tag)}");
        }
    }

    private void Rotate_Click(object sender, RoutedEventArgs e) { _rotation = (_rotation + 90) % 360; ApplyVideoTransform(); ShowOsd("\uE7AD", $"Rotated {_rotation}°"); }
    private void Flip_Click(object sender, RoutedEventArgs e) { _flipH = !_flipH; ApplyVideoTransform(); ShowOsd("\uE8AB", _flipH ? "Flipped Horizontal" : "Normal"); }
    private void ZoomIn_Click(object sender, RoutedEventArgs e) { _zoom = Math.Min(3.0, _zoom + 0.15); ApplyVideoTransform(); ShowOsd("\uE8A3", $"Zoom {(int)Math.Round(_zoom * 100)}%"); }
    private void ZoomOut_Click(object sender, RoutedEventArgs e) { _zoom = Math.Max(0.5, _zoom - 0.15); ApplyVideoTransform(); ShowOsd("\uE71F", $"Zoom {(int)Math.Round(_zoom * 100)}%"); }
    private void Screenshot_Click(object sender, RoutedEventArgs e) =>
        App.Player.Screenshot(Path.Combine(App.Paths.ScreenshotsDir, $"Whallie_{DateTime.Now:yyyyMMdd_HHmmss}.png"));

    private void ToggleFullscreen() => ToggleFullscreen(true);

    private void ToggleFullscreen(bool showOsd)
    {
        if (_isMiniPlayer) ToggleMiniPlayer();
        _isFullscreen = !_isFullscreen;
        _appWin.SetPresenter(_isFullscreen ? AppWindowPresenterKind.FullScreen : AppWindowPresenterKind.Default);
        BarFullscreenIcon.Glyph = _isFullscreen ? "\uE73F" : "\uE740";
        TitleBarRow.Height = _isFullscreen ? new GridLength(0) : new GridLength(38);
        TopHoverZone.IsHitTestVisible = _isFullscreen;
        _fsTopBarHovered = false;
        _fsTopBarHideTimer?.Stop();
        SetFullscreenTopBarVisible(false, immediate: true);
        SetControlsVisibility(true);
        if (showOsd)
            ShowOsd(_isFullscreen ? "\uE740" : "\uE73F", _isFullscreen ? "Fullscreen" : "Windowed");
    }

    private void ToggleMiniPlayer()
    {
        if (_isFullscreen) ToggleFullscreen();
        _isMiniPlayer = !_isMiniPlayer;
        if (_isMiniPlayer)
        {
            if (_currentMedia != null && _currentMedia.IsVideo && !_inNowPlayingVideo) EnterNowPlayingVideo();
            _appWin.SetPresenter(AppWindowPresenterKind.CompactOverlay);
            BtnTitleBack.Visibility = Visibility.Collapsed;
        }
        else
        {
            _appWin.SetPresenter(AppWindowPresenterKind.Default);
            BtnTitleBack.Visibility = _inNowPlayingVideo ? Visibility.Visible : Visibility.Collapsed;
        }
        SetControlsVisibility(true);
        ShowOsd("\uE944", _isMiniPlayer ? "Mini Player" : "Normal View");
    }

    private void Fullscreen_Click(object sender, RoutedEventArgs e) => ToggleFullscreen();
    private void MiniPlayer_Click(object sender, RoutedEventArgs e) => ToggleMiniPlayer();
    private void VideoCanvas_DoubleTapped(object sender, DoubleTappedRoutedEventArgs e)
    {
        _videoTapTimer.Stop();
        ToggleFullscreen();
    }

    private void VideoCanvas_Tapped(object sender, TappedRoutedEventArgs e)
    {
        _videoTapTimer.Stop();
        _videoTapTimer.Start();
    }

    private void LoadSub_Click(object sender, RoutedEventArgs e)
    {
        var path = NativeDialogs.PickFile(_hwnd, "Load Subtitle File",
        [
            ("Subtitle Files", "*.srt;*.ass;*.ssa;*.vtt"),
            ("All Files", "*.*"),
        ]);
        if (!string.IsNullOrEmpty(path)) App.Player.LoadExternalSub(path);
    }

    // ---- Transport Bar Flyouts ----
    private void SubAudioFlyout_Opening(object? sender, object e)
    {
        SubAudioFlyout.Items.Clear();
        SubAudioFlyout.Items.Add(new MenuFlyoutItem { Text = "Subtitles", IsEnabled = false, Icon = Icon("\uE7F0") });
        SubAudioFlyout.Items.Add(MakeMenuItem("Off", "\uE711", () => { App.Player.SetSubTrack(null); ShowOsd("\uE7F0", "Subtitles Off"); }));
        foreach (var t in App.Player.SubTracks)
            SubAudioFlyout.Items.Add(MakeMenuItem(t.DisplayName, t.Selected ? "\uE73E" : "\uE7F0", () => { App.Player.SetSubTrack(t.Id); ShowOsd("\uE7F0", t.DisplayName); }));
        SubAudioFlyout.Items.Add(MakeMenuItem("Choose subtitle file...", "\uE8E5", () => LoadSub_Click(this, new RoutedEventArgs())));
        SubAudioFlyout.Items.Add(MakeMenuItem("Subtitle settings...", "\uE713", () => QueueDialog(() => OpenSubSettings_Click(this, new RoutedEventArgs()))));
        SubAudioFlyout.Items.Add(new MenuFlyoutSeparator());
        SubAudioFlyout.Items.Add(new MenuFlyoutItem { Text = "Audio", IsEnabled = false, Icon = Icon("\uE767") });
        foreach (var t in App.Player.AudioTracks)
            SubAudioFlyout.Items.Add(MakeMenuItem(t.DisplayName, t.Selected ? "\uE73E" : "\uE8D6", () => { App.Player.SetAudioTrack(t.Id); ShowOsd("\uE8D6", t.DisplayName); }));
        if (App.Player.OutputDevices.Count > 0)
        {
            var devSub = new MenuFlyoutSubItem { Text = "Output device", Icon = Icon("\uE7F5") };
            foreach (var (name, desc) in App.Player.OutputDevices)
            {
                var mi = new MenuFlyoutItem { Text = desc, Icon = Icon(App.Settings.OutputDevice == name ? "\uE73E" : "\uE7F5") };
                mi.Click += (_, _) => { App.Settings.OutputDevice = name; App.Player.SetAudioDevice(name); App.SaveSettings(); ShowOsd("\uE7F5", desc); };
                devSub.Items.Add(mi);
            }
            SubAudioFlyout.Items.Add(devSub);
        }
    }

    private void MoreFlyout_Opening(object? sender, object e)
    {
        MoreFlyout.Items.Clear();

        var speedSub = new MenuFlyoutSubItem { Text = $"Speed ({App.Settings.Speed:0.##}×)", Icon = Icon("\uEC4A") };
        foreach (var s in new[] { 0.5, 0.75, 1.0, 1.25, 1.5, 2.0 })
        {
            var mi = new MenuFlyoutItem { Text = $"{s:0.##}×", Icon = Math.Abs(App.Settings.Speed - s) < 0.01 ? Icon("\uE73E") : null, Tag = s.ToString(System.Globalization.CultureInfo.InvariantCulture) };
            mi.Click += SpeedItem_Click;
            speedSub.Items.Add(mi);
        }
        MoreFlyout.Items.Add(speedSub);

        var arSub = new MenuFlyoutSubItem { Text = "Aspect ratio", Icon = Icon("\uE799") };
        foreach (var (label, tag) in new[] { ("Auto", "-1"), ("16:9", "16:9"), ("4:3", "4:3"), ("21:9", "21:9"), ("1:1", "1:1") })
        {
            var mi = new MenuFlyoutItem { Text = label, Icon = App.Settings.AspectRatio == tag ? Icon("\uE73E") : null, Tag = tag };
            mi.Click += AspectItem_Click;
            arSub.Items.Add(mi);
        }
        MoreFlyout.Items.Add(arSub);

        MoreFlyout.Items.Add(new MenuFlyoutSeparator());
        MoreFlyout.Items.Add(MakeMenuItem("Equalizer...", "\uE9E9", () => QueueDialog(() => OpenEqualizer_Click(this, new RoutedEventArgs()))));
        MoreFlyout.Items.Add(MakeMenuItem("Ambience mode...", "\uE790", () => QueueDialog(() => OpenAmbience_Click(this, new RoutedEventArgs()))));
        MoreFlyout.Items.Add(MakeMenuItem("Color adjustments...", "\uE706", () => QueueDialog(() => OpenVideoAdjust_Click(this, new RoutedEventArgs()))));

        MoreFlyout.Items.Add(new MenuFlyoutSeparator());
        MoreFlyout.Items.Add(MakeMenuItem("Rotate 90°", "\uE7AD", () => Rotate_Click(this, new RoutedEventArgs())));
        MoreFlyout.Items.Add(MakeMenuItem("Flip horizontal", "\uE8AB", () => Flip_Click(this, new RoutedEventArgs())));
        MoreFlyout.Items.Add(MakeMenuItem("Zoom in", "\uE8A3", () => ZoomIn_Click(this, new RoutedEventArgs())));
        MoreFlyout.Items.Add(MakeMenuItem("Zoom out", "\uE71F", () => ZoomOut_Click(this, new RoutedEventArgs())));
        MoreFlyout.Items.Add(MakeMenuItem("Capture screenshot", "\uE722", () => Screenshot_Click(this, new RoutedEventArgs())));

        MoreFlyout.Items.Add(new MenuFlyoutSeparator());
        MoreFlyout.Items.Add(MakeMenuItem("Play queue", "\uE90B", () => NavigateTo("Playlists")));
        MoreFlyout.Items.Add(MakeMenuItem("Properties...", "\uE946", () => QueueDialog(() => OpenMediaInfo_Click(this, new RoutedEventArgs()))));
        MoreFlyout.Items.Add(MakeMenuItem("Stop playback", "\uE71A", () => Stop_Click(this, new RoutedEventArgs())));
    }

    // ---- Home & Queue Context Menus ----
    private void MediaItem_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not MediaItem item) return;
        e.Handled = true;
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem(item.IsImage ? "View image" : item.IsDocument ? "Open document" : "Play", item.IsImage ? "\uE91B" : item.IsDocument ? "\uE8A5" : "\uE768", () => OpenItem(item)));
        if (item.IsVideo || item.IsAudio)
            fly.Items.Add(MakeMenuItem("Add to play queue", "\uE90B", () => { _queue.Add(item); ShowOsd("\uE90B", $"Queued: {item.DisplayTitle}"); }));
        fly.Items.Add(MakeMenuItem(item.IsFavorite ? "Remove from Favourites" : "Add to Favourites", item.IsFavorite ? "\uE735" : "\uE734", () => ToggleItemFavorite(item)));
        fly.Items.Add(MakeMenuItem("Copy file (paste anywhere)", "\uE8C8", async () => { var n = await ShellTransferService.CopyToClipboardAsync([item.Path], _hwnd); ShowOsd(n > 0 ? "\uE8C8" : "\uE783", n > 0 ? "Copied file — paste anywhere" : "Clipboard busy"); }));
        fly.Items.Add(MakeMenuItem("Copy to folder...", "\uE8F4", () => CopyPathsToPickedFolder([item.Path])));
        fly.Items.Add(MakeMenuItem("Move to folder...", "\uE8DE", () => MoveMediaToPickedFolder([item])));
        fly.Items.Add(MakeMenuItem("Share...", "\uE72D", () => { if (!ShellTransferService.ShareFiles(_hwnd, item.DisplayTitle, [item.Path])) ShowOsd("\uE783", "Unable to open Windows Share"); }));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Show in File Explorer", "\uE8B7", () => RevealInExplorer(item.Path)));
        fly.Items.Add(MakeMenuItem("Properties", "\uE946", () => QueueDialog(() => ShowItemProperties(item))));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Remove from library", "\uE74D", () => { App.Db.RemoveMedia(item.Id); ReloadLibrary(); ShowOsd("\uE74D", "Removed from library"); }));
        fly.ShowAt(fe, e.GetPosition(fe));
    }

    private void FolderItem_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not FolderEntry f) return;
        e.Handled = true;
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem("Open in Whallie", "\uE8E5", () => OpenFolderInApp(f.Path)));
        fly.Items.Add(MakeMenuItem("Open in File Explorer", "\uE8B7", () => RevealInExplorer(f.Path)));
        fly.Items.Add(MakeMenuItem("Rescan library", "\uE72C", () => App.Scanner.StartScan()));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Remove folder", "\uE74D", () => { App.Db.RemoveFolder(f.Id, f.Path); ReloadLibrary(); ShowOsd("\uE74D", $"Removed: {f.Name}"); }));
        fly.ShowAt(fe, e.GetPosition(fe));
    }

    private void PlaylistItem_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not PlaylistEntry pl) return;
        e.Handled = true;
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem("Play playlist", "\uE768", () =>
        {
            var items = App.Db.GetPlaylistItems(pl.Id);
            if (items.Count == 0) return;
            _queue.Clear(); foreach (var m in items) _queue.Add(m);
            _queueIndex = 0; PlayMedia(_queue[0], false);
        }));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Delete playlist", "\uE74D", () => { App.Db.DeletePlaylist(pl.Id); ReloadLibrary(); }));
        fly.ShowAt(fe, e.GetPosition(fe));
    }

    private void QueueItem_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (sender is not FrameworkElement fe || fe.DataContext is not MediaItem m) return;
        e.Handled = true;
        int idx = _queue.IndexOf(m);
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem("Play now", "\uE768", () => PlayMedia(m, false)));
        if (idx > 0) fly.Items.Add(MakeMenuItem("Move up", "\uE74A", () => _queue.Move(idx, idx - 1)));
        if (idx >= 0 && idx < _queue.Count - 1) fly.Items.Add(MakeMenuItem("Move down", "\uE74B", () => _queue.Move(idx, idx + 1)));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Remove from queue", "\uE74D", () => { if (idx >= 0) _queue.RemoveAt(idx); }));
        fly.ShowAt(fe, e.GetPosition(fe));
    }

    private void VideoCanvas_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        e.Handled = true;
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem(App.Player.IsPlaying ? "Pause" : "Play", App.Player.IsPlaying ? "\uE769" : "\uE768", () => PlayPause_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Skip back 10s", "\uED3C", () => SeekBack10_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Skip forward 30s", "\uED3D", () => SeekFwd30_Click(this, new RoutedEventArgs())));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Ambience mode...", "\uE790", () => QueueDialog(() => OpenAmbience_Click(this, new RoutedEventArgs()))));
        fly.Items.Add(MakeMenuItem("Equalizer...", "\uE9E9", () => QueueDialog(() => OpenEqualizer_Click(this, new RoutedEventArgs()))));
        fly.Items.Add(MakeMenuItem("Color adjustments...", "\uE706", () => QueueDialog(() => OpenVideoAdjust_Click(this, new RoutedEventArgs()))));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Rotate 90°", "\uE7AD", () => Rotate_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Flip horizontal", "\uE8AB", () => Flip_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Zoom in", "\uE8A3", () => ZoomIn_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Zoom out", "\uE71F", () => ZoomOut_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Capture screenshot", "\uE722", () => Screenshot_Click(this, new RoutedEventArgs())));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Fullscreen", "\uE740", ToggleFullscreen));
        fly.Items.Add(MakeMenuItem("Mini player", "\uE944", ToggleMiniPlayer));
        fly.Items.Add(MakeMenuItem("Properties...", "\uE946", () => QueueDialog(() => OpenMediaInfo_Click(this, new RoutedEventArgs()))));
        fly.Items.Add(MakeMenuItem("Back to library", "\uE72B", ExitNowPlayingVideo));
        fly.ShowAt(NowPlayingCanvas, e.GetPosition(NowPlayingCanvas));
    }

    private void ImageViewer_RightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        e.Handled = true;
        var fly = new MenuFlyout();
        fly.Items.Add(MakeMenuItem("Zoom in", "\uE8A3", () => ImgZoomIn_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Zoom out", "\uE71F", () => ImgZoomOut_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Reset zoom", "\uE8A2", () => ImgZoomReset_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Rotate 90°", "\uE7AD", () => ImgRotate_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Flip horizontal", "\uE8AB", () => ImgFlip_Click(this, new RoutedEventArgs())));
        fly.Items.Add(new MenuFlyoutSeparator());
        fly.Items.Add(MakeMenuItem("Show in File Explorer", "\uE8B7", () => ImgReveal_Click(this, new RoutedEventArgs())));
        fly.Items.Add(MakeMenuItem("Back to library", "\uE72B", HideAllOverlays));
        fly.ShowAt(ImageViewerCanvas, e.GetPosition(ImageViewerCanvas));
    }

    private async void ShowItemProperties(MediaItem item)
    {
        var text = $"Name: {item.FileName}\nType: {item.MediaType.ToUpperInvariant()} ({item.Format})\nSize: {item.SizeText}\n" +
                   (item.HasDuration ? $"Duration: {item.DurationText}\n" : "") +
                   (!string.IsNullOrEmpty(item.ResolutionText) ? $"Resolution: {item.ResolutionText}\n" : "") +
                   $"Modified: {item.DateModifiedText}\nPath: {item.Path}";
        await ShowSafeDialogAsync(new ContentDialog { Title = "Properties", Content = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true }, CloseButtonText = "Close" });
    }

    private void MediaItem_Click(object sender, ItemClickEventArgs e) { if (e.ClickedItem is MediaItem m) OpenItem(m); }
    private void FolderItem_Click(object sender, ItemClickEventArgs e)
    {
        if (e.ClickedItem is FolderEntry f) OpenFolderInApp(f.Path);
    }
    private void RefreshLibrary_Click(object sender, RoutedEventArgs e) { App.Scanner.StartScan(); ShowOsd("\uE72C", "Scanning library..."); }
    private void PruneMissing_Click(object sender, RoutedEventArgs e) { var n = App.Db.PruneMissing(); ReloadLibrary(); ShowOsd("\uE74D", $"Removed {n} missing entries"); }
    private void Exit_Click(object sender, RoutedEventArgs e) => Close();

    // ---- Playlists & Queue ----
    private void CreatePlaylist_Click(object sender, RoutedEventArgs e)
    {
        var name = NewPlaylistBox.Text.Trim();
        if (string.IsNullOrEmpty(name)) return;
        App.Db.CreatePlaylist(name);
        NewPlaylistBox.Text = "";
        ReloadLibrary();
        ShowOsd("\uE90B", $"Created playlist: {name}");
    }

    private void PlaylistsList_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (PlaylistsList.SelectedItem is PlaylistEntry pl)
        {
            _queue.Clear();
            _queueIndex = -1;
            foreach (var m in App.Db.GetPlaylistItems(pl.Id)) _queue.Add(m);
            ShowOsd("\uE90B", $"Loaded playlist: {pl.Name} ({_queue.Count})");
        }
    }

    private void ImportPlaylist_Click(object sender, RoutedEventArgs e)
    {
        var path = NativeDialogs.PickFile(_hwnd, "Import Playlist", [("Playlists", "*.m3u;*.m3u8;*.pls"), ("All Files", "*.*")]);
        if (string.IsNullOrEmpty(path)) return;
        var pid = App.Db.CreatePlaylist(Path.GetFileNameWithoutExtension(path));
        var ids = new List<long>();
        foreach (var p in LibraryScanner.ParsePlaylist(path).Where(File.Exists)) ids.Add(App.Db.UpsertMedia(MakeAdHoc(p)));
        App.Db.SetPlaylistItems(pid, ids);
        ReloadLibrary();
        ShowOsd("\uE90B", $"Imported {ids.Count} items");
    }

    private void SaveQueue_Click(object sender, RoutedEventArgs e)
    {
        if (_queue.Count == 0) return;
        var pid = App.Db.CreatePlaylist($"Queue {DateTime.Now:MMM dd HH:mm}");
        App.Db.SetPlaylistItems(pid, _queue.Select(m => m.Id));
        ReloadLibrary();
        ShowOsd("\uE74E", "Queue saved as playlist");
    }

    private void ClearQueue_Click(object sender, RoutedEventArgs e) { _queue.Clear(); _queueIndex = -1; ShowOsd("\uE74D", "Queue cleared"); }
    private void QueueItem_Click(object sender, ItemClickEventArgs e) { if (e.ClickedItem is MediaItem m) PlayMedia(m, false); }

    // ---- Settings, Themes, Accent Colors & System Fonts ----
    private static Windows.UI.Color? ParseHexColor(string? hex)
    {
        if (string.IsNullOrWhiteSpace(hex)) return null;
        var s = hex.Trim().TrimStart('#');
        try
        {
            if (s.Length == 6)
                return ColorHelper.FromArgb(255, Convert.ToByte(s[..2], 16), Convert.ToByte(s[2..4], 16), Convert.ToByte(s[4..6], 16));
            if (s.Length == 8)
                return ColorHelper.FromArgb(Convert.ToByte(s[..2], 16), Convert.ToByte(s[2..4], 16), Convert.ToByte(s[4..6], 16), Convert.ToByte(s[6..8], 16));
        }
        catch { }
        return null;
    }

    private void PopulateFontsAndThemes()
    {
        // Load ALL installed Windows fonts + embedded Poppins at top
        FontCombo.Items.Clear();
        foreach (var f in FontCatalog.GetAvailableFonts())
            FontCombo.Items.Add(f);
        FontCombo.SelectedItem = FontCombo.Items.Contains(App.Settings.FontFamilyName) ? App.Settings.FontFamilyName : "Poppins";

        // Accent color swatches
        AccentSwatchesPanel.Children.Clear();
        foreach (var hex in new[] { "#0078D4", "#00B4D8", "#7B2FF7", "#10B981", "#F59E0B", "#F43F5E", "#FF6B6B", "#64748B" })
        {
            var col = ParseHexColor(hex) ?? Colors.DodgerBlue;
            var btn = new Button
            {
                Width = 22, Height = 22, Padding = new Thickness(0),
                CornerRadius = new CornerRadius(11),
                Background = new SolidColorBrush(col),
                BorderBrush = new SolidColorBrush(ColorHelper.FromArgb(120, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                Tag = hex
            };
            ToolTipService.SetToolTip(btn, hex);
            btn.Click += (_, _) =>
            {
                App.Settings.AccentHex = hex;
                _updatingUi = true; AccentHexBox.Text = hex; _updatingUi = false;
                ApplyAccentColor(hex);
                App.SaveSettings();
                ShowOsd("\uE790", $"Accent {hex}");
            };
            AccentSwatchesPanel.Children.Add(btn);
        }

        RefreshCustomThemeCombo();
    }

    private void RefreshCustomThemeCombo()
    {
        bool prev = _updatingUi;
        _updatingUi = true;
        CustomThemeCombo.Items.Clear();
        foreach (var t in App.Settings.CustomThemes) CustomThemeCombo.Items.Add(t.Name);
        if (!string.IsNullOrEmpty(App.Settings.ActiveCustomTheme) && CustomThemeCombo.Items.Contains(App.Settings.ActiveCustomTheme))
            CustomThemeCombo.SelectedItem = App.Settings.ActiveCustomTheme;
        _updatingUi = prev;
    }

    private void ApplyAccentColor(string hex)
    {
        var c = ParseHexColor(hex);
        if (!c.HasValue) return;
        var brush = new SolidColorBrush(c.Value);
        BtnPlayPause.BorderBrush = brush;
        Application.Current.Resources["SystemAccentColor"] = c.Value;
        Application.Current.Resources["AccentFillColorDefaultBrush"] = brush;
        Application.Current.Resources["AccentTextFillColorPrimaryBrush"] = brush;
        foreach (var k in new[] { "SliderTrackValueFill", "SliderTrackValueFillPointerOver", "SliderTrackValueFillPressed", "SliderThumbBackground", "SliderThumbBackgroundPointerOver", "SliderThumbBackgroundPressed" })
        {
            SeekSlider.Resources[k] = brush;
            VolumeSlider.Resources[k] = brush;
        }
        UpdateShuffleRepeatVisuals();
    }

    private void ApplyFontFamily(string fontName)
    {
        try
        {
            FontFamily ff = fontName.Equals("Poppins", StringComparison.OrdinalIgnoreCase)
                ? (FontFamily)Application.Current.Resources["PoppinsFont"]
                : new FontFamily(fontName);
            Application.Current.Resources["ContentControlThemeFontFamily"] = ff;
            ApplyFontRecursive(RootGrid, ff);
        }
        catch { }
    }

    private static void ApplyFontRecursive(DependencyObject root, FontFamily ff)
    {
        int n = VisualTreeHelper.GetChildrenCount(root);
        for (int i = 0; i < n; i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);
            if (child is TextBlock tb) tb.FontFamily = ff;
            else if (child is Control ctl && child is not FontIcon) ctl.FontFamily = ff;
            ApplyFontRecursive(child, ff);
        }
    }

    private void ApplyCustomTheme(CustomThemePreset t)
    {
        ApplyStaticPalette($"custom:{t.Name}", t.BaseMode, t.BackgroundHex, t.CardHex, t.CardHex, t.CardHex,
            t.BaseMode.Equals("Light", StringComparison.OrdinalIgnoreCase) ? "#D0D0D6" : "#3A3A44",
            t.AccentHex, t.TextHex, t.TextHex, t.TextHex);
        ApplyFontFamily(t.FontFamilyName);

        bool prev = _updatingUi;
        _updatingUi = true;
        SelectComboByTag(ThemeCombo, t.BaseMode);
        AccentHexBox.Text = t.AccentHex;
        if (FontCombo.Items.Contains(t.FontFamilyName)) FontCombo.SelectedItem = t.FontFamilyName;
        _updatingUi = prev;
    }

    private void ThemeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || ThemeCombo.SelectedItem is not ComboBoxItem ci) return;
        App.Settings.ThemeMode = ci.Tag?.ToString() ?? "System";
        App.Settings.ActiveCustomTheme = "";
        _updatingUi = true; CustomThemeCombo.SelectedIndex = -1; _updatingUi = false;
        var builtIn = ThemeCatalog.Find(App.Settings.ThemeMode);
        if (builtIn != null)
        {
            App.Settings.AccentHex = builtIn.AccentHex;
            _updatingUi = true; AccentHexBox.Text = builtIn.AccentHex; _updatingUi = false;
        }
        if (!_inNowPlayingVideo && !_inImageViewer && !_inNowPlayingMusic) ApplyTheme(App.Settings.ThemeMode);
        App.SaveSettings();
        ShowOsd("\uE790", $"Theme: {App.Settings.ThemeMode}");
    }

    private void LaunchModeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || LaunchModeCombo.SelectedItem is not ComboBoxItem ci) return;
        App.Settings.LaunchMode = ci.Tag?.ToString() ?? "Windowed";
        App.SaveSettings();
        ShowOsd("\uE740", $"Launch mode: {App.Settings.LaunchMode}");
    }

    private void VideoLaunchModeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || VideoLaunchModeCombo.SelectedItem is not ComboBoxItem ci) return;
        App.Settings.VideoLaunchMode = ci.Tag?.ToString() ?? "SameAsApp";
        App.SaveSettings();
        var label = ci.Content?.ToString() ?? App.Settings.VideoLaunchMode;
        ShowOsd("\uE714", $"Video launch mode: {label}");
    }

    private void FontCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || FontCombo.SelectedItem is not string name) return;
        App.Settings.FontFamilyName = name;
        ApplyFontFamily(name);
        App.SaveSettings();
        ShowOsd("\uE8D2", $"Font: {name}");
    }

    private void AccentHexBox_Changed(object sender, TextChangedEventArgs e)
    {
        if (_updatingUi) return;
        var hex = AccentHexBox.Text.Trim();
        if (hex.Length == 7 && hex.StartsWith('#') && ParseHexColor(hex).HasValue)
        {
            App.Settings.AccentHex = hex;
            ApplyAccentColor(hex);
            App.SaveSettings();
        }
    }

    private void CustomThemeCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || CustomThemeCombo.SelectedItem is not string name) return;
        var t = App.Settings.CustomThemes.FirstOrDefault(x => x.Name == name);
        if (t == null) return;
        App.Settings.ActiveCustomTheme = t.Name;
        App.Settings.AccentHex = t.AccentHex;
        App.Settings.FontFamilyName = t.FontFamilyName;
        ApplyCustomTheme(t);
        App.SaveSettings();
        ShowOsd("\uE790", $"Theme: {t.Name}");
    }

    private async void CreateTheme_Click(object sender, RoutedEventArgs e)
    {
        var panel = new StackPanel { Spacing = 10, MinWidth = 360 };
        var nameBox = new TextBox { Header = "Theme name", PlaceholderText = "Midnight Aurora", Text = $"Theme {App.Settings.CustomThemes.Count + 1}" };
        var baseCb = new ComboBox { Header = "Base mode", Width = 180 };
        baseCb.Items.Add("Dark"); baseCb.Items.Add("Light"); baseCb.SelectedIndex = 0;
        var accentBox = new TextBox { Header = "Accent color (#RRGGBB)", Text = App.Settings.AccentHex };
        var bgBox = new TextBox { Header = "Background color (#RRGGBB)", Text = "#14161D" };
        var cardBox = new TextBox { Header = "Bar / surface color (#RRGGBB)", Text = "#1E222D" };
        var fontCb = new ComboBox { Header = "Font family", Width = 240 };
        foreach (var f in FontCatalog.GetAvailableFonts()) fontCb.Items.Add(f);
        fontCb.SelectedItem = fontCb.Items.Contains(App.Settings.FontFamilyName) ? App.Settings.FontFamilyName : "Poppins";

        panel.Children.Add(nameBox); panel.Children.Add(baseCb); panel.Children.Add(accentBox);
        panel.Children.Add(bgBox); panel.Children.Add(cardBox); panel.Children.Add(fontCb);

        var dlg = new ContentDialog { Title = "Create Custom Theme", Content = panel, PrimaryButtonText = "Save & Apply", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
        if (await ShowSafeDialogAsync(dlg) != ContentDialogResult.Primary) return;

        var preset = new CustomThemePreset
        {
            Name = string.IsNullOrWhiteSpace(nameBox.Text) ? $"Theme {App.Settings.CustomThemes.Count + 1}" : nameBox.Text.Trim(),
            BaseMode = baseCb.SelectedItem?.ToString() ?? "Dark",
            AccentHex = accentBox.Text.Trim(),
            BackgroundHex = bgBox.Text.Trim(),
            CardHex = cardBox.Text.Trim(),
            FontFamilyName = fontCb.SelectedItem?.ToString() ?? "Poppins"
        };
        App.Settings.CustomThemes.RemoveAll(x => x.Name.Equals(preset.Name, StringComparison.OrdinalIgnoreCase));
        App.Settings.CustomThemes.Add(preset);
        App.Settings.ActiveCustomTheme = preset.Name;
        App.Settings.AccentHex = preset.AccentHex;
        App.Settings.FontFamilyName = preset.FontFamilyName;
        RefreshCustomThemeCombo();
        ApplyCustomTheme(preset);
        App.SaveSettings();
        ShowOsd("\uE790", $"Saved theme: {preset.Name}");
    }

    private void DeleteTheme_Click(object sender, RoutedEventArgs e)
    {
        if (CustomThemeCombo.SelectedItem is not string name) return;
        App.Settings.CustomThemes.RemoveAll(x => x.Name == name);
        if (App.Settings.ActiveCustomTheme == name)
        {
            App.Settings.ActiveCustomTheme = "";
            ApplyTheme(App.Settings.ThemeMode);
        }
        RefreshCustomThemeCombo();
        App.SaveSettings();
        ShowOsd("\uE74D", $"Deleted theme: {name}");
    }

    private void HwDecCombo_Changed(object sender, SelectionChangedEventArgs e)
    {
        if (_updatingUi || HwDecCombo.SelectedItem is not ComboBoxItem ci) return;
        App.Settings.HwAccel = ci.Tag?.ToString() ?? "auto-copy-safe";
        App.Player.SetHwAccel(App.Settings.HwAccel);
        App.SaveSettings();
    }

    private void SettingsToggle_Changed(object sender, RoutedEventArgs e)
    {
        if (_updatingUi) return;
        if (_inNowPlayingVideo || _inNowPlayingMusic)
        {
            BottomHoverZone.IsHitTestVisible = false;
        }
        App.Settings.ResumePlayback = ResumeToggle.IsOn;
        App.Settings.AutoHideMusic = AutoHideMusicToggle.IsOn;
        App.Settings.AutoHideVideo = AutoHideVideoToggle.IsOn;
        App.Settings.AutoHideImage = AutoHideImageToggle.IsOn;
        App.Settings.HoverShowBottomBar = HoverShowBottomBarToggle.IsOn;
        App.Settings.HideContinue = HideContinueToggle.IsOn;
        App.Settings.HideRecentAdded = HideRecentAddedToggle.IsOn;
        App.Settings.HideMostPlayed = HideMostPlayedToggle.IsOn;
        RefreshHomeSectionsVisibility();
        SetControlsVisibility(true);
        App.SaveSettings();
    }

    private void OpenDataFolder_Click(object sender, RoutedEventArgs e) => RevealInExplorer(App.Paths.DataDir);

    // ---- Dynamic Audio/Subtitle MenuBar ----
    private void RebuildDynamicMenus()
    {
        MenuAudioDevices.Items.Clear();
        if (App.Player.OutputDevices.Count == 0)
            MenuAudioDevices.Items.Add(new MenuFlyoutItem { Text = "Auto (System Default)", IsEnabled = false, Icon = Icon("\uE7F5") });
        foreach (var (name, desc) in App.Player.OutputDevices)
        {
            var mi = new MenuFlyoutItem { Text = desc, Icon = Icon(App.Settings.OutputDevice == name ? "\uE73E" : "\uE7F5") };
            mi.Click += (_, _) => { App.Settings.OutputDevice = name; App.Player.SetAudioDevice(name); App.SaveSettings(); ShowOsd("\uE7F5", desc); };
            MenuAudioDevices.Items.Add(mi);
        }

        MenuAudioTracks.Items.Clear();
        if (App.Player.AudioTracks.Count == 0)
            MenuAudioTracks.Items.Add(new MenuFlyoutItem { Text = "No audio tracks", IsEnabled = false, Icon = Icon("\uE8D6") });
        foreach (var t in App.Player.AudioTracks)
        {
            var mi = new MenuFlyoutItem { Text = t.DisplayName, Icon = Icon(t.Selected ? "\uE73E" : "\uE8D6") };
            mi.Click += (_, _) => { App.Player.SetAudioTrack(t.Id); ShowOsd("\uE8D6", t.DisplayName); };
            MenuAudioTracks.Items.Add(mi);
        }

        MenuSubTracks.Items.Clear();
        MenuSubTracks.Items.Add(MakeMenuItem("Disable Subtitles", "\uE711", () => { App.Player.SetSubTrack(null); ShowOsd("\uE7F0", "Subtitles Off"); }));
        foreach (var t in App.Player.SubTracks)
        {
            var mi = new MenuFlyoutItem { Text = t.DisplayName, Icon = Icon(t.Selected ? "\uE73E" : "\uE7F0") };
            mi.Click += (_, _) => { App.Player.SetSubTrack(t.Id); ShowOsd("\uE7F0", t.DisplayName); };
            MenuSubTracks.Items.Add(mi);
        }
    }

    // ---- Dialogs ----
    private async void OpenStream_Click(object sender, RoutedEventArgs e)
    {
        var tb = new TextBox { PlaceholderText = "https://example.com/stream.m3u8", Width = 380 };
        var dlg = new ContentDialog { Title = "Open Network Stream", Content = tb, PrimaryButtonText = "Play", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Primary };
        if (await ShowSafeDialogAsync(dlg) != ContentDialogResult.Primary) return;
        if (MediaFormats.IsStreamUrl(tb.Text))
        {
            var url = tb.Text.Trim();
            PlayMedia(new MediaItem { Id = -1, Path = url, FileName = url, Title = url, MediaType = "video", Format = "STREAM" }, false);
        }
        else
        {
            ShowOsd("\uE783", "Enter a valid http/https/rtsp/rtmp URL");
        }
    }

    private async void OpenEqualizer_Click(object sender, RoutedEventArgs e)
    {
        var eq = App.Settings.Equalizer;
        var panel = new StackPanel { Spacing = 12, MinWidth = 480 };
        var enable = new ToggleSwitch { Header = "Enable 10-Band Equalizer", IsOn = eq.Enabled };
        var preset = new ComboBox { Header = "Preset", Width = 200 };
        foreach (var k in EqualizerConfig.BuiltinPresets.Keys) preset.Items.Add(k);
        preset.SelectedItem = eq.PresetName;

        var sliders = new Slider[10];
        var grid = new Grid { ColumnSpacing = 6, Margin = new Thickness(0, 6, 0, 0) };
        for (int i = 0; i < 10; i++)
        {
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            var col = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center, Spacing = 4 };
            var sl = new Slider { Orientation = Orientation.Vertical, Height = 150, Minimum = -12, Maximum = 12, Value = eq.BandsDb[i], StepFrequency = 0.5 };
            int idx = i;
            sl.ValueChanged += (_, args) => { eq.BandsDb[idx] = args.NewValue; App.Player.ApplyAudioDsp(eq, App.Settings.Ambience); };
            sliders[i] = sl;
            col.Children.Add(sl);
            col.Children.Add(new TextBlock { Text = EqualizerConfig.Labels[i], FontSize = 11, HorizontalAlignment = HorizontalAlignment.Center });
            Grid.SetColumn(col, i);
            grid.Children.Add(col);
        }
        enable.Toggled += (_, _) => { eq.Enabled = enable.IsOn; App.Player.ApplyAudioDsp(eq, App.Settings.Ambience); ShowOsd("\uE9E9", enable.IsOn ? "Equalizer On" : "Equalizer Off"); };
        preset.SelectionChanged += (_, _) =>
        {
            if (preset.SelectedItem is string name && EqualizerConfig.BuiltinPresets.TryGetValue(name, out var val))
            {
                eq.PresetName = name; eq.PreampDb = val.Preamp; Array.Copy(val.Bands, eq.BandsDb, 10);
                for (int i = 0; i < 10; i++) sliders[i].Value = val.Bands[i];
                enable.IsOn = true; eq.Enabled = true;
                App.Player.ApplyAudioDsp(eq, App.Settings.Ambience);
            }
        };

        panel.Children.Add(enable); panel.Children.Add(preset); panel.Children.Add(grid);
        await ShowSafeDialogAsync(new ContentDialog { Title = "Audio Equalizer", Content = panel, CloseButtonText = "Done" });
        App.SaveSettings();
    }

    private async void OpenAmbience_Click(object sender, RoutedEventArgs e)
    {
        var amb = App.Settings.Ambience;
        var panel = new StackPanel { Spacing = 10, MinWidth = 400 };
        var modeCb = new ComboBox { Header = "Ambience Mode", Width = 240 };
        foreach (var m in new[] { "Disabled", "Both", "VisualOnly", "AudioOnly" }) modeCb.Items.Add(m);
        modeCb.SelectedItem = amb.Mode;
        var presetCb = new ComboBox { Header = "Preset", Width = 240 };
        foreach (var p in new[] { "Aurora", "Calm", "Deep Space", "Atmospheric", "Cinematic" }) presetCb.Items.Add(p);
        presetCb.SelectedItem = amb.Preset;
        var reverb = new Slider { Header = "Reverb Mix", Minimum = 0, Maximum = 0.7, Value = amb.ReverbMix, StepFrequency = 0.02 };
        var width = new Slider { Header = "Stereo Width", Minimum = 0.5, Maximum = 2.0, Value = amb.StereoWidth, StepFrequency = 0.05 };
        var bass = new Slider { Header = "Bass Enhancement (dB)", Minimum = 0, Maximum = 9, Value = amb.BassBoostDb, StepFrequency = 0.2 };
        var note = new TextBlock { Text = "Video uses real-time blurred ambient glow from the playing frame (YouTube-style). Music uses animated Aurora presets. Audio uses stereo spatial processing (not multichannel surround).", FontSize = 11.5, TextWrapping = TextWrapping.Wrap, Opacity = 0.7 };

        void Push()
        {
            App.Player.ApplyAudioDsp(App.Settings.Equalizer, amb);
            UpdateAmbienceVisuals();
            ApplyVideoTransform();
        }
        modeCb.SelectionChanged += (_, _) => { if (modeCb.SelectedItem is string s) { amb.Mode = s; Push(); ShowOsd("\uE790", $"Ambience: {s}"); } };
        presetCb.SelectionChanged += (_, _) => { if (presetCb.SelectedItem is string p) { amb.ApplyPreset(p); reverb.Value = amb.ReverbMix; width.Value = amb.StereoWidth; bass.Value = amb.BassBoostDb; Push(); ShowOsd("\uE790", $"Preset: {p}"); } };
        reverb.ValueChanged += (_, a) => { amb.ReverbMix = a.NewValue; Push(); };
        width.ValueChanged += (_, a) => { amb.StereoWidth = a.NewValue; Push(); };
        bass.ValueChanged += (_, a) => { amb.BassBoostDb = a.NewValue; Push(); };

        panel.Children.Add(modeCb); panel.Children.Add(presetCb); panel.Children.Add(reverb); panel.Children.Add(width); panel.Children.Add(bass); panel.Children.Add(note);
        await ShowSafeDialogAsync(new ContentDialog { Title = "Ambience Mode", Content = panel, CloseButtonText = "Done" });
        App.SaveSettings();
    }

    private async void OpenVideoAdjust_Click(object sender, RoutedEventArgs e)
    {
        var adj = App.Settings.VideoAdjust;
        var panel = new StackPanel { Spacing = 8, MinWidth = 380 };
        var enable = new ToggleSwitch { Header = "Enable Color Adjustments", IsOn = adj.Enabled };
        enable.Toggled += (_, _) => { adj.Enabled = enable.IsOn; App.Player.ApplyVideoAdjustments(adj); ShowOsd("\uE706", enable.IsOn ? "Color adjustments On" : "Color adjustments Off"); };
        panel.Children.Add(enable);

        Slider Mk(string h, double v, Action<double> set)
        {
            var lbl = new TextBlock { Text = $"{Math.Round(v):+#;-#;0}", FontSize = 12, Width = 38, TextAlignment = TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
            var row = new Grid { ColumnSpacing = 10 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var s = new Slider { Header = h, Minimum = -100, Maximum = 100, Value = v };
            s.ValueChanged += (_, a) => { lbl.Text = $"{Math.Round(a.NewValue):+#;-#;0}"; set(a.NewValue); adj.Enabled = true; enable.IsOn = true; App.Player.ApplyVideoAdjustments(adj); };
            Grid.SetColumn(s, 0); Grid.SetColumn(lbl, 1);
            row.Children.Add(s); row.Children.Add(lbl);
            panel.Children.Add(row);
            return s;
        }
        Mk("Brightness", adj.Brightness, v => adj.Brightness = v);
        Mk("Contrast", adj.Contrast, v => adj.Contrast = v);
        Mk("Saturation", adj.Saturation, v => adj.Saturation = v);
        Mk("Hue", adj.Hue, v => adj.Hue = v);
        Mk("Gamma", adj.Gamma, v => adj.Gamma = v);
        var dlg = new ContentDialog { Title = "Video Color Adjustments", Content = panel, PrimaryButtonText = "Reset", CloseButtonText = "Done" };
        if (await ShowSafeDialogAsync(dlg) == ContentDialogResult.Primary) { adj.Reset(); adj.Enabled = true; App.Player.ApplyVideoAdjustments(adj); ShowOsd("\uE706", "Color adjustments reset"); }
        App.SaveSettings();
    }

    private async void OpenSubSettings_Click(object sender, RoutedEventArgs e)
    {
        var sub = App.Settings.Subtitles;
        var panel = new StackPanel { Spacing = 10, MinWidth = 360 };
        var en = new ToggleSwitch { Header = "Show Subtitles", IsOn = sub.Enabled };
        var sz = new Slider { Header = "Font Size", Minimum = 20, Maximum = 84, Value = sub.FontSize };
        var dl = new Slider { Header = "Delay (seconds)", Minimum = -10, Maximum = 10, Value = sub.DelaySecs, StepFrequency = 0.1 };
        var pos = new Slider { Header = "Vertical Position (%)", Minimum = 15, Maximum = 100, Value = sub.PositionPercent };
        void Push() => App.Player.ApplySubtitles(sub);
        en.Toggled += (_, _) => { sub.Enabled = en.IsOn; Push(); };
        sz.ValueChanged += (_, a) => { sub.FontSize = (int)a.NewValue; Push(); };
        dl.ValueChanged += (_, a) => { sub.DelaySecs = a.NewValue; Push(); };
        pos.ValueChanged += (_, a) => { sub.PositionPercent = (int)a.NewValue; Push(); };
        panel.Children.Add(en); panel.Children.Add(sz); panel.Children.Add(dl); panel.Children.Add(pos);
        await ShowSafeDialogAsync(new ContentDialog { Title = "Subtitle Settings", Content = panel, CloseButtonText = "Done" });
        App.SaveSettings();
    }

    private async void OpenMediaInfo_Click(object sender, RoutedEventArgs e)
    {
        var text = _currentMedia == null
            ? "No media is currently loaded."
            : $"Title: {_currentMedia.DisplayTitle}\nFormat: {_currentMedia.Format}\nDuration: {MediaFormats.FormatTime(App.Player.DurationSecs)}\nResolution: {App.Player.VideoWidth}×{App.Player.VideoHeight}\nVideo Codec: {App.Player.VideoCodec}\nAudio Codec: {App.Player.AudioCodec}\nHW Decoder: {App.Player.HwDecActive}\nPath: {_currentMedia.Path}";
        await ShowSafeDialogAsync(new ContentDialog { Title = "Media Information", Content = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap, IsTextSelectionEnabled = true }, CloseButtonText = "Close" });
    }

    private async void OpenShortcuts_Click(object sender, RoutedEventArgs e)
    {
        var text =
            "PLAYBACK\n" +
            "  Space / K — Play / Pause\n" +
            "  Left / J — Skip −10s   |   Right — Skip +30s   |   L — Skip +10s\n" +
            "  Shift + Left / P — Previous   |   Shift + Right / N — Next\n" +
            "  Up / Down — Volume +5% / −5%   |   M — Mute\n" +
            "  [ / ] — Speed −0.25× / +0.25×   |   0–9 — Jump 0%–90%\n" +
            "  Home / End — Start / End   |   E — Frame step (paused)\n" +
            "  S — Shuffle   |   C — Subtitles   |   A — Aspect ratio   |   D — Ambience\n\n" +
            "MOUSE & DRAG\n" +
            "  Scroll Up / Down (Video/Music) — Volume +5% / −5%\n" +
            "  Shift + Scroll (Video) — Zoom In / Out\n" +
            "  Ctrl + Scroll (Video/Music) — Seek +5s / −5s\n" +
            "  Scroll (Image Viewer) — Previous / Next image (Ctrl+Scroll: Zoom)\n" +
            "  Normal Drag — Copy only   |   Shift + Drag — Move\n" +
            "  Drag & hold on Drive/Folder/Playlists — Auto-open / Create playlist\n\n" +
            "APP & NUMPAD\n" +
            "  Ctrl+H — Dismiss / Restore player bar   |   Ctrl+D — Favourite\n" +
            "  Ctrl+A / Ctrl+Shift+A — Select all / Clear   |   Ctrl+C — Copy files\n" +
            "  Ctrl+1..7 — Home / Music / Video / Images / Docs / Playlists / Favourites\n" +
            "  Ctrl+O / Ctrl+Shift+O — Open file / Add folder   |   Ctrl+L — Stream\n" +
            "  Ctrl+E — Equalizer   |   Ctrl+I — Info   |   Ctrl+S — Screenshot   |   F / F11 — Fullscreen\n" +
            "  F5 — Refresh   |   R — Rotate 90°   |   V — Now Playing   |   Ctrl+Q — Quit\n" +
            "  Numpad: 5/0 Play, 4/6 Seek, 7/9 Prev/Next, 8/2 Vol, +/- Zoom, * Rotate, / Mute";
        await ShowSafeDialogAsync(new ContentDialog { Title = "Keyboard, Mouse & Drag Shortcuts", Content = new ScrollViewer { MaxHeight = 460, Content = new TextBlock { Text = text, LineHeight = 22, FontSize = 12.5 } }, CloseButtonText = "Close" });
    }

    private async void OpenAbout_Click(object sender, RoutedEventArgs e)
    {
        var text = $"Whallie v{UpdateService.CurrentVersion}\nNaroTech Studio\n\nNative Windows 11 Media & Document Player built with WinUI 3 (Windows App SDK), Mica backdrop, uniform Poppins typography (SIL OFL 1.1), SQLite, Windows.Data.Pdf, OOXML Excel/Word readers, Living Aurora Ambience, and dynamic libmpv / FFmpeg (API {App.Player.ApiVersion}).";
        await ShowSafeDialogAsync(new ContentDialog { Title = "About Whallie", Content = new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap }, CloseButtonText = "Close" });
    }

    private void OpenWebsite_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            Process.Start(new ProcessStartInfo("https://narotechindia-code.github.io/Whallie/") { UseShellExecute = true });
        }
        catch { ShowOsd("\uE783", "Could not open website"); }
    }

    private async void CheckUpdates_Click(object sender, RoutedEventArgs e)
    {
        ShowOsd("\uE895", "Checking for updates...");
        var (ok, release, hasUpdate, error) = await UpdateService.CheckLatestAsync();
        if (!ok || release == null)
        {
            await ShowSafeDialogAsync(new ContentDialog
            {
                Title = "Update Check Failed",
                Content = new TextBlock { Text = error ?? "Unable to check for updates right now.", TextWrapping = TextWrapping.Wrap },
                CloseButtonText = "Close"
            });
            return;
        }

        if (!hasUpdate)
        {
            await ShowSafeDialogAsync(new ContentDialog
            {
                Title = "You're Up to Date",
                Content = new TextBlock { Text = $"Whallie v{UpdateService.CurrentVersion} is the latest available release.", TextWrapping = TextWrapping.Wrap },
                CloseButtonText = "OK"
            });
            return;
        }

        await PromptUpdateDialogAsync(release);
    }

    private async Task PromptUpdateDialogAsync(ReleaseInfo release)
    {
        var isPortable = App.Paths.IsPortable;
        var assetUrl = isPortable ? release.PortableUrl : release.SetupUrl;
        var assetName = isPortable ? release.PortableFileName : release.SetupFileName;
        var assetSize = isPortable ? release.PortableSize : release.SetupSize;

        var notesPreview = string.IsNullOrWhiteSpace(release.Notes)
            ? "A new version of Whallie is ready to install."
            : (release.Notes.Length > 480 ? release.Notes[..480] + "..." : release.Notes);

        var sizeLabel = assetSize > 0 ? $" ({MediaFormats.FormatSize(assetSize)})" : "";
        var content = new StackPanel { Spacing = 8 };
        content.Children.Add(new TextBlock
        {
            Text = $"Whallie v{release.Version} is available (you have v{UpdateService.CurrentVersion}).",
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            TextWrapping = TextWrapping.Wrap
        });
        content.Children.Add(new ScrollViewer
        {
            MaxHeight = 200,
            Content = new TextBlock { Text = notesPreview, TextWrapping = TextWrapping.Wrap, FontSize = 12.5 }
        });

        var dlg = new ContentDialog
        {
            Title = "Update Available",
            Content = content,
            PrimaryButtonText = assetUrl != null ? $"Download{(isPortable ? " Portable" : " & Install")}{sizeLabel}" : "Open Release Page",
            CloseButtonText = "Later",
            DefaultButton = ContentDialogButton.Primary
        };

        var result = await ShowSafeDialogAsync(dlg);
        if (result != ContentDialogResult.Primary) return;

        if (assetUrl == null || assetName == null)
        {
            try { Process.Start(new ProcessStartInfo(release.PageUrl) { UseShellExecute = true }); } catch { }
            return;
        }

        await DownloadAndRunUpdateAsync(assetUrl, assetName, isPortable);
    }

    private async Task DownloadAndRunUpdateAsync(string url, string fileName, bool isPortable)
    {
        var status = new TextBlock { Text = "Connecting to download server...", TextWrapping = TextWrapping.Wrap };
        var bar = new ProgressBar { Minimum = 0, Maximum = 100, Value = 0, IsIndeterminate = true };
        var panel = new StackPanel { Spacing = 10, MinWidth = 340 };
        panel.Children.Add(status);
        panel.Children.Add(bar);

        var cts = new CancellationTokenSource();
        var dlg = new ContentDialog
        {
            Title = "Downloading Update",
            Content = panel,
            CloseButtonText = "Cancel",
            XamlRoot = RootGrid.XamlRoot
        };
        dlg.CloseButtonClick += (_, _) => cts.Cancel();

        var downloadTask = Task.Run(async () =>
        {
            var prog = new Progress<(long Received, long Total)>(p =>
            {
                DispatcherQueue.TryEnqueue(() =>
                {
                    if (p.Total > 0)
                    {
                        bar.IsIndeterminate = false;
                        bar.Value = Math.Clamp((double)p.Received / p.Total * 100.0, 0, 100);
                        status.Text = $"Downloaded {MediaFormats.FormatSize(p.Received)} of {MediaFormats.FormatSize(p.Total)} ({bar.Value:F0}%)";
                    }
                    else
                    {
                        status.Text = $"Downloaded {MediaFormats.FormatSize(p.Received)}...";
                    }
                });
            });
            return await UpdateService.DownloadAssetAsync(url, fileName, prog, cts.Token);
        });

        _dialogOpen = true;
        var showTask = dlg.ShowAsync().AsTask();
        string? savedPath = null;
        Exception? dlError = null;
        try
        {
            savedPath = await downloadTask;
            dlg.Hide();
        }
        catch (OperationCanceledException) { }
        catch (Exception ex) { dlError = ex; dlg.Hide(); }
        finally
        {
            try { await showTask; } catch { }
            _dialogOpen = false;
            cts.Dispose();
        }

        if (dlError != null)
        {
            await ShowSafeDialogAsync(new ContentDialog
            {
                Title = "Download Failed",
                Content = new TextBlock { Text = "The update download could not be completed. Please try again later.", TextWrapping = TextWrapping.Wrap },
                CloseButtonText = "Close"
            });
            return;
        }

        if (savedPath == null) return;

        if (isPortable)
        {
            RevealInExplorer(savedPath);
            ShowOsd("\uE896", "Portable update downloaded");
        }
        else
        {
            ShowOsd("\uE895", "Launching installer...");
            UpdateService.LaunchInstaller(savedPath);
            await Task.Delay(300);
            Close();
        }
    }

    // ---- Drag & Drop + PreviewKeyDown Shortcuts ----
    private void RootGrid_DragOver(object sender, DragEventArgs e)
    {
        if (_internalDragActive)
        {
            e.AcceptedOperation = DataPackageOperation.None;
            return;
        }
        if (e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
            if (e.DragUIOverride != null)
            {
                e.DragUIOverride.Caption = "Open or add to Whallie";
                e.DragUIOverride.IsCaptionVisible = true;
            }
        }
    }

    private async void RootGrid_Drop(object sender, DragEventArgs e)
    {
        if (_internalDragActive) { _internalDragActive = false; return; }
        try
        {
            if (!e.DataView.Contains(StandardDataFormats.StorageItems)) return;
            var items = await e.DataView.GetStorageItemsAsync();
            if (items.Count == 0) return;

            int foldersAdded = 0;
            var droppedMedia = new List<MediaItem>();

            foreach (var it in items)
            {
                if (Directory.Exists(it.Path))
                {
                    App.Db.AddFolder(it.Path, "mixed");
                    foldersAdded++;
                }
                else if (File.Exists(it.Path) && MediaFormats.Classify(it.Path) != null)
                {
                    var m = MakeAdHoc(it.Path);
                    m.Id = App.Db.UpsertMedia(m);
                    droppedMedia.Add(m);
                }
            }

            if (foldersAdded > 0)
            {
                ReloadLibrary();
                App.Scanner.StartScan();
                ShowOsd("\uE8F4", $"Added {foldersAdded} folder(s) — scanning...");
            }

            if (droppedMedia.Count == 1)
            {
                ReloadLibrary();
                var hydrated = _allMedia.FirstOrDefault(x => x.Id == droppedMedia[0].Id) ?? droppedMedia[0];
                OpenItem(hydrated);
            }
            else if (droppedMedia.Count > 1)
            {
                ReloadLibrary();
                var playable = droppedMedia.Where(m => m.IsAudio || m.IsVideo).ToList();
                if (playable.Count > 0)
                {
                    _queue.Clear();
                    foreach (var m in playable) _queue.Add(m);
                    _queueIndex = 0;
                    PlayMedia(_queue[0], false);
                    ShowOsd("\uE90B", $"Loaded {playable.Count} dropped file(s)");
                }
                else
                {
                    OpenItem(droppedMedia[0]);
                }
            }
        }
        catch (Exception ex) { ShowOsd("\uE783", $"Drop failed: {ex.Message}"); }
    }

    private void RootGrid_PreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (FocusManager.GetFocusedElement(RootGrid.XamlRoot) is TextBox or AutoSuggestBox or PasswordBox) return;

        bool shift = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);
        bool ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control).HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down);

        if (ctrl)
        {
            switch (e.Key)
            {
                case VirtualKey.O: if (shift) AddFolder_Click(sender, e); else OpenFile_Click(sender, e); e.Handled = true; return;
                case VirtualKey.H: SetPlayerDismissed(!_playerDismissed); e.Handled = true; return;
                case VirtualKey.D:
                    if (_currentMedia != null && (_inNowPlayingVideo || _inNowPlayingMusic)) ToggleItemFavorite(_currentMedia);
                    else if (_currentImage != null && _inImageViewer) ToggleItemFavorite(_currentImage);
                    else if (_currentDoc != null && _inDocViewer) ToggleItemFavorite(_currentDoc);
                    e.Handled = true; return;
                case VirtualKey.A:
                    if (shift) { ClearSelection_Click(sender, e); e.Handled = true; return; }
                    if (!_inNowPlayingVideo && !_inNowPlayingMusic && _activeSection is "Music" or "Video" or "Images" or "Documents" or "Favourites" or "Drive")
                    { SelectAllBtn_Click(sender, e); e.Handled = true; return; }
                    return;
                case VirtualKey.C:
                    if (GetCheckedEntries().Count > 0) { SelCopyClipboard_Click(sender, e); e.Handled = true; return; }
                    if ((_inNowPlayingVideo || _inNowPlayingMusic) && _currentMedia != null) { MusicStageCopy_Click(sender, e); e.Handled = true; return; }
                    return;
                case VirtualKey.L: OpenStream_Click(sender, e); e.Handled = true; return;
                case VirtualKey.E: OpenEqualizer_Click(sender, e); e.Handled = true; return;
                case VirtualKey.I: OpenMediaInfo_Click(sender, e); e.Handled = true; return;
                case VirtualKey.S: Screenshot_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Q: Close(); e.Handled = true; return;
                case VirtualKey.Number1: NavigateTo("Home"); e.Handled = true; return;
                case VirtualKey.Number2: NavigateTo("Music"); e.Handled = true; return;
                case VirtualKey.Number3: NavigateTo("Video"); e.Handled = true; return;
                case VirtualKey.Number4: NavigateTo("Images"); e.Handled = true; return;
                case VirtualKey.Number5: NavigateTo("Documents"); e.Handled = true; return;
                case VirtualKey.Number6: NavigateTo("Playlists"); e.Handled = true; return;
                case VirtualKey.Number7: NavigateTo("Favourites"); e.Handled = true; return;
            }
            return;
        }

        if (_inImageViewer)
        {
            switch (e.Key)
            {
                case VirtualKey.Left: ImgPrev_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Right: ImgNext_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Up: ImgZoomIn_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Down: ImgZoomOut_Click(sender, e); e.Handled = true; return;
                case VirtualKey.R: ImgRotate_Click(sender, e); e.Handled = true; return;
                case VirtualKey.F: ToggleFullscreen(); e.Handled = true; return;
                case VirtualKey.Escape: if (_isFullscreen) ToggleFullscreen(); else HideAllOverlays(); e.Handled = true; return;
            }
            return;
        }

        if (_inDocViewer)
        {
            switch (e.Key)
            {
                case VirtualKey.Left when _pdfDoc != null: PdfPrev_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Right when _pdfDoc != null: PdfNext_Click(sender, e); e.Handled = true; return;
                case VirtualKey.Escape: HideAllOverlays(); e.Handled = true; return;
            }
            return;
        }

        if (e.Key == VirtualKey.Back && !_inNowPlayingVideo && _activeSection is "Music" or "Video" or "Images" or "Documents" or "Favourites" or "Drive")
        {
            FolderUp_Click(sender, e);
            e.Handled = true;
            return;
        }

        switch (e.Key)
        {
            case VirtualKey.Space:
            case VirtualKey.K:
            case VirtualKey.NumberPad5:
            case VirtualKey.NumberPad0: PlayPause_Click(sender, e); e.Handled = true; break;
            case VirtualKey.J:
            case VirtualKey.NumberPad4: SeekBack10_Click(sender, e); e.Handled = true; break;
            case VirtualKey.L:
            case VirtualKey.NumberPad6: App.Player.SeekRel(10); ShowOsd("\uED3D", $"+10s  ·  {MediaFormats.FormatTime(App.Player.PositionSecs)}"); e.Handled = true; break;
            case VirtualKey.Left: if (shift) Prev_Click(sender, e); else SeekBack10_Click(sender, e); e.Handled = true; break;
            case VirtualKey.Right: if (shift) Next_Click(sender, e); else SeekFwd30_Click(sender, e); e.Handled = true; break;
            case VirtualKey.P:
            case VirtualKey.NumberPad7: Prev_Click(sender, e); e.Handled = true; break;
            case VirtualKey.N:
            case VirtualKey.NumberPad9: Next_Click(sender, e); e.Handled = true; break;
            case VirtualKey.Up: if (shift) ZoomIn_Click(sender, e); else AdjustVolumeStep(5); e.Handled = true; break;
            case VirtualKey.Down: if (shift) ZoomOut_Click(sender, e); else AdjustVolumeStep(-5); e.Handled = true; break;
            case VirtualKey.NumberPad8: AdjustVolumeStep(5); e.Handled = true; break;
            case VirtualKey.NumberPad2: AdjustVolumeStep(-5); e.Handled = true; break;
            case VirtualKey.Add: ZoomIn_Click(sender, e); e.Handled = true; break;
            case VirtualKey.Subtract: ZoomOut_Click(sender, e); e.Handled = true; break;
            case VirtualKey.Multiply: Rotate_Click(sender, e); e.Handled = true; break;
            case VirtualKey.Divide: Mute_Click(sender, e); e.Handled = true; break;
            case VirtualKey.F:
            case VirtualKey.F11: ToggleFullscreen(); e.Handled = true; break;
            case VirtualKey.F5: RefreshLibrary_Click(sender, e); e.Handled = true; break;
            case VirtualKey.M: Mute_Click(sender, e); e.Handled = true; break;
            case VirtualKey.R: Rotate_Click(sender, e); e.Handled = true; break;
            case VirtualKey.S: Shuffle_Click(sender, e); e.Handled = true; break;
            case VirtualKey.V: EnterNowPlaying_Click(sender, e); e.Handled = true; break;
            case VirtualKey.C:
                App.Settings.Subtitles.Enabled = !App.Settings.Subtitles.Enabled;
                App.Player.ApplySubtitles(App.Settings.Subtitles);
                App.SaveSettings();
                ShowOsd("\uE7F0", App.Settings.Subtitles.Enabled ? "Subtitles On" : "Subtitles Off");
                e.Handled = true; break;
            case VirtualKey.A:
                var nextAr = App.Settings.AspectRatio switch { "-1" => "16:9", "16:9" => "4:3", "4:3" => "21:9", "21:9" => "1:1", _ => "-1" };
                App.Settings.AspectRatio = nextAr;
                App.Player.SetAspectRatio(nextAr);
                App.SaveSettings();
                ShowOsd("\uE799", $"Aspect ratio: {(nextAr == "-1" ? "Auto" : nextAr)}");
                e.Handled = true; break;
            case VirtualKey.D:
                App.Settings.Ambience.Mode = App.Settings.Ambience.IsActive ? "Disabled" : "Both";
                App.Player.ApplyAudioDsp(App.Settings.Equalizer, App.Settings.Ambience);
                UpdateAmbienceVisuals();
                ApplyVideoTransform();
                App.SaveSettings();
                ShowOsd("\uE790", $"Ambience: {App.Settings.Ambience.Mode}");
                e.Handled = true; break;
            case VirtualKey.E:
                App.Player.FrameStep();
                ShowOsd("\uE768", "Frame step");
                e.Handled = true; break;
            case VirtualKey.Home:
                if (App.Player.HasFile) { App.Player.SeekAbs(0); ShowOsd("\uE892", "Jump to start"); }
                e.Handled = true; break;
            case VirtualKey.End:
                if (App.Player.HasFile && App.Player.DurationSecs > 1) { App.Player.SeekAbs(Math.Max(0, App.Player.DurationSecs - 1)); ShowOsd("\uE893", "Jump to end"); }
                e.Handled = true; break;
            case (VirtualKey)219: // [
                App.Settings.Speed = Math.Max(0.25, Math.Round(App.Settings.Speed - 0.25, 2));
                App.Player.SetSpeed(App.Settings.Speed);
                App.SaveSettings();
                ShowOsd("\uEC4A", $"Speed {App.Settings.Speed:0.##}×");
                e.Handled = true; break;
            case (VirtualKey)221: // ]
                App.Settings.Speed = Math.Min(4.0, Math.Round(App.Settings.Speed + 0.25, 2));
                App.Player.SetSpeed(App.Settings.Speed);
                App.SaveSettings();
                ShowOsd("\uEC4A", $"Speed {App.Settings.Speed:0.##}×");
                e.Handled = true; break;
            case VirtualKey.Number0: case VirtualKey.Number1: case VirtualKey.Number2: case VirtualKey.Number3: case VirtualKey.Number4:
            case VirtualKey.Number5: case VirtualKey.Number6: case VirtualKey.Number7: case VirtualKey.Number8: case VirtualKey.Number9:
                if (App.Player.HasFile && App.Player.DurationSecs > 1)
                {
                    int pct = ((int)e.Key - (int)VirtualKey.Number0) * 10;
                    var t = App.Player.DurationSecs * pct / 100.0;
                    App.Player.SeekAbs(t);
                    ShowOsd("\uEC4A", $"{pct}%  ·  {MediaFormats.FormatTime(t)}");
                    e.Handled = true;
                }
                break;
            case VirtualKey.Escape:
                if (_isFullscreen) ToggleFullscreen();
                else if (_isMiniPlayer) ToggleMiniPlayer();
                else if (_inNowPlayingVideo) ExitNowPlayingVideo();
                else if (_inNowPlayingMusic) HideAllOverlays();
                else if (GetCheckedEntries().Count > 0) ClearSelection_Click(sender, e);
                e.Handled = true; break;
        }
    }
}
