using System.Collections.Concurrent;
using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text.Json;
using Whallie.Models;

namespace Whallie.Services;

public sealed class MpvPlayerService : IDisposable
{
    [DllImport("winmm.dll")]
    private static extern uint timeBeginPeriod(uint uPeriod);

    [DllImport("winmm.dll")]
    private static extern uint timeEndPeriod(uint uPeriod);

    private readonly ConcurrentQueue<Action<MpvNative>> _cmds = new();
    private readonly AppPaths _paths;
    private readonly Thread _thread;
    private volatile bool _running = true;
    private int _renderW = 1280;
    private int _renderH = 720;
    private byte[] _prevBuf = new byte[1280 * 720 * 4];
    private byte[] _currBuf = new byte[1280 * 720 * 4];
    private byte[] _interpBuf = new byte[1280 * 720 * 4];
    private byte[] _scratchBuf = new byte[1280 * 720 * 4];
    private bool _hasPrevFrame;
    private bool _hasCurrFrame;
    private long _currFrameStamp;
    private double _smoothedIntervalSecs = 1.0 / 30.0;
    private long _lastOutputStamp;
    private int _renderedFramesWin;
    private int _generatedFramesWin;
    private long _fpsWinStartStamp = Stopwatch.GetTimestamp();

    // Real-time Frame Generation, Ambient & GPU FSR 1 toggles
    private volatile bool _frameGenEnabled;
    private volatile int _targetFps; // 0 = Auto
    private volatile string _frameGenMode = "MotionAdaptive"; // Smooth | MotionAdaptive
    private volatile bool _ambientVisualActive;
    private volatile bool _fsrEnabled;
    private volatile int _fsrTargetHeight;
    private float _fsrSharpness = 0.65f;
    private volatile bool _flipH;
    private volatile int _rotDeg;
    private D3D11FsrPresenter? _gpuPresenter;

    public bool IsGpuPresenterActive => _gpuPresenter?.IsInitialized == true;
    public bool UsingHardwareGpu => _gpuPresenter?.UsingHardwareGpu == true;
    public int FsrRenderW => _gpuPresenter?.RenderTargetW ?? 0;
    public int FsrRenderH => _gpuPresenter?.RenderTargetH ?? 0;

    public void AttachGpuPresenter(D3D11FsrPresenter? presenter) => _gpuPresenter = presenter;

    private bool _lastNotifiedPlaying;
    private bool _lastNotifiedPaused;
    private double _lastNotifiedPos = -1;
    private double _lastNotifiedDur = -1;
    private long _lastNotifiedTick;
    public void SetFsrConfig(bool enabled, int targetHeight, double sharpness01)
    {
        _fsrEnabled = enabled;
        _fsrTargetHeight = targetHeight;
        _fsrSharpness = (float)Math.Clamp(sharpness01, 0.0, 1.0);
        // Immediately re-present current GPU frame when toggling FSR even while paused!
        var gpu = _gpuPresenter;
        if (gpu?.IsInitialized == true && HasFile)
        {
            double aspect = VideoWidth > 0 && VideoHeight > 0 ? (double)VideoWidth / VideoHeight : 0;
            gpu.RePresentLast(enabled, targetHeight, _fsrSharpness, _flipH, _rotDeg, aspect);
        }
    }

    public const int AmbientW = 48;
    public const int AmbientH = 27;
    private readonly byte[] _ambientTmp = new byte[AmbientW * AmbientH * 4];
    private readonly byte[] _ambientBuf = new byte[AmbientW * AmbientH * 4];
    private bool _hasNewAmbient;
    private int _ambientTick;
    private readonly object _frameLock = new();
    private byte[]? _latestFrame;
    private int _latestW, _latestH;
    private bool _hasNewFrame;
    private bool _replacingFile;
    private bool _forceRender;
    private bool _gotFirstFrame;
    private long _fileLoadedTick;
    private bool _hwFallbackTried;
    private bool _eofFiredForCurrent;
    private long _seekHoldUntilTick;
    private long _pendingScrubBits = -1;
    private long _lastScrubTick;
    private long _loadEpoch;
    private long _activeEpoch;
    public string CurrentPath { get; private set; } = "";

    public bool IsAvailable { get; private set; }
    public string ApiVersion { get; private set; } = "";
    public string HwDecActive { get; private set; } = "";
    public double PositionSecs { get; private set; }
    public double DurationSecs { get; private set; }
    public bool IsPlaying { get; private set; }
    public bool IsPaused { get; private set; }
    public bool EofReached { get; private set; }
    public bool HasFile { get; private set; }
    public string VideoCodec { get; private set; } = "";
    public string AudioCodec { get; private set; } = "";
    public int VideoWidth { get; private set; }
    public int VideoHeight { get; private set; }
    public double SourceFps { get; private set; }
    public double RenderedFps { get; private set; }
    public double GeneratedFps { get; private set; }
    public double OutputFps { get; private set; }
    public long DroppedFrames { get; private set; }
    public List<TrackInfo> AudioTracks { get; private set; } = [];
    public List<TrackInfo> SubTracks { get; private set; } = [];
    public List<(string Name, string Description)> OutputDevices { get; private set; } = [];
    public string LastError { get; private set; } = "";

    public event Action? StateChanged;
    public event Action? EndOfFile;
    public event Action<string>? Notification;

    public MpvPlayerService(AppPaths paths, AppSettings settings)
    {
        _paths = paths;
        _frameGenEnabled = settings.FrameGenEnabled;
        _targetFps = settings.TargetFps;
        _frameGenMode = settings.FrameGenMode;
        _fsrEnabled = settings.FsrEnabled;
        _fsrTargetHeight = settings.FsrTargetHeight;
        _fsrSharpness = (float)Math.Clamp(settings.FsrSharpness, 0.0, 1.0);
        _thread = new Thread(() => RunLoop(settings)) { IsBackground = true, Name = "whallie-mpv", Priority = ThreadPriority.AboveNormal };
        _thread.Start();
    }

    public void SetFrameGeneration(bool enabled, int targetFps, string mode)
    {
        _frameGenEnabled = enabled;
        _targetFps = targetFps <= 0 ? 0 : Math.Clamp(targetFps, 24, 144);
        _frameGenMode = string.Equals(mode, "Smooth", StringComparison.OrdinalIgnoreCase) ? "Smooth" : "MotionAdaptive";
    }

    public void SetAmbientVisualActive(bool active) => _ambientVisualActive = active;

    private void Enqueue(Action<MpvNative> a) => _cmds.Enqueue(a);

    public void Load(string path, double startPos = 0, bool paused = false)
    {
        var epoch = Interlocked.Increment(ref _loadEpoch);
        CurrentPath = path;
        PositionSecs = Math.Max(0, startPos);
        DurationSecs = 0;
        EofReached = false;
        Enqueue(mpv =>
        {
            if (epoch != Volatile.Read(ref _loadEpoch)) return;
            _activeEpoch = epoch;
            _replacingFile = true;
            _gotFirstFrame = false;
            _hwFallbackTried = false;
            _eofFiredForCurrent = false;
            _forceRender = true;
            HasFile = false;
            EofReached = false;
            IsPlaying = false;
            IsPaused = paused;
            PositionSecs = Math.Max(0, startPos);
            DurationSecs = 0;
            LastError = "";
            _hasPrevFrame = false;
            _hasCurrFrame = false;
            SourceFps = 0;
            RenderedFps = 0;
            GeneratedFps = 0;
            OutputFps = 0;
            DroppedFrames = 0;
            lock (_frameLock) { _latestFrame = null; _hasNewFrame = false; }

            mpv.SetProperty("start", startPos > 1.0 ? startPos.ToString("F2", CultureInfo.InvariantCulture) : "none");
            mpv.SetPropertyFlag("pause", paused);
            var rc = mpv.Command("loadfile", path, "replace");
            if (rc < 0)
            {
                _replacingFile = false;
                LastError = $"Unable to open media (error {rc})";
                Notification?.Invoke(LastError);
                StateChanged?.Invoke();
            }
        });
    }

    public void Play() => Enqueue(m =>
    {
        if (EofReached)
        {
            m.Command("seek", "0", "absolute");
            EofReached = false;
            _eofFiredForCurrent = false;
            PositionSecs = 0;
        }
        m.SetPropertyFlag("pause", false);
        IsPaused = false;
        IsPlaying = HasFile;
        _forceRender = true;
        StateChanged?.Invoke();
    });

    public void Pause() => Enqueue(m =>
    {
        m.SetPropertyFlag("pause", true);
        IsPaused = true;
        IsPlaying = false;
        StateChanged?.Invoke();
    });

    public void TogglePause() => Enqueue(m =>
    {
        if (EofReached)
        {
            m.Command("seek", "0", "absolute");
            EofReached = false;
            _eofFiredForCurrent = false;
            PositionSecs = 0;
            m.SetPropertyFlag("pause", false);
            IsPaused = false;
            IsPlaying = HasFile;
            _forceRender = true;
            StateChanged?.Invoke();
            return;
        }
        bool p = m.GetFlag("pause") ?? false;
        m.SetPropertyFlag("pause", !p);
        IsPaused = !p;
        IsPlaying = HasFile && p;
        _forceRender = true;
        StateChanged?.Invoke();
    });

    public void Stop()
    {
        Interlocked.Increment(ref _loadEpoch);
        CurrentPath = "";
        Enqueue(m =>
        {
            _replacingFile = false;
            _forceRender = false;
            _eofFiredForCurrent = false;
            EofReached = false;
            m.Command("stop");
            HasFile = false; IsPlaying = false; IsPaused = false; PositionSecs = 0; DurationSecs = 0;
            _hasPrevFrame = false; _hasCurrFrame = false;
            SourceFps = 0; RenderedFps = 0; GeneratedFps = 0; OutputFps = 0; DroppedFrames = 0;
            lock (_frameLock) { _latestFrame = null; _hasNewFrame = false; }
            StateChanged?.Invoke();
        });
    }

    public void SeekAbs(double secs)
    {
        var target = Math.Max(0, secs);
        Interlocked.Exchange(ref _pendingScrubBits, -1);
        PositionSecs = target;
        _seekHoldUntilTick = Environment.TickCount64 + 450;
        Enqueue(m =>
        {
            EofReached = false;
            _eofFiredForCurrent = false;
            m.Command("seek", target.ToString("F3", CultureInfo.InvariantCulture), "absolute");
            _forceRender = true;
        });
    }

    /// <summary>
    /// Live throttled keyframe scrub: drops stale intermediate slider ticks and always seeks
    /// straight to the latest slider position so video previews smoothly WHILE dragging.
    /// </summary>
    public void ScrubTo(double secs)
    {
        var target = Math.Max(0, secs);
        PositionSecs = target;
        _seekHoldUntilTick = Environment.TickCount64 + 500;
        Interlocked.Exchange(ref _pendingScrubBits, BitConverter.DoubleToInt64Bits(target));
    }

    public void SeekRel(double delta)
    {
        var est = Math.Clamp(PositionSecs + delta, 0, DurationSecs > 0 ? DurationSecs : double.MaxValue);
        PositionSecs = est;
        _seekHoldUntilTick = Environment.TickCount64 + 450;
        Enqueue(m =>
        {
            EofReached = false;
            _eofFiredForCurrent = false;
            m.Command("seek", delta.ToString("F3", CultureInfo.InvariantCulture), "relative");
            _forceRender = true;
        });
    }

    public void SetVolume(double vol01) => Enqueue(m => m.SetPropertyDouble("volume", Math.Clamp(vol01, 0, 1.5) * 100.0));
    public void SetMute(bool muted) => Enqueue(m => m.SetPropertyFlag("mute", muted));
    public void SetSpeed(double spd) => Enqueue(m => m.SetPropertyDouble("speed", Math.Clamp(spd, 0.25, 4.0)));
    public void SetRotation(int deg)
    {
        _rotDeg = ((deg % 360) + 360) % 360;
        var gpu = _gpuPresenter;
        if (gpu?.IsInitialized == true && HasFile)
        {
            double aspect = VideoWidth > 0 && VideoHeight > 0 ? (double)VideoWidth / VideoHeight : 0;
            gpu.RePresentLast(_fsrEnabled, _fsrTargetHeight, _fsrSharpness, _flipH, _rotDeg, aspect);
        }
        Enqueue(m => { m.SetPropertyInt("video-rotate", _rotDeg); _forceRender = true; });
    }
    public void SetAspectRatio(string val) => Enqueue(m => { m.SetProperty("video-aspect-override", val); _forceRender = true; });
    public void SetZoom(double zoom) => Enqueue(m => { m.SetPropertyDouble("video-zoom", Math.Log2(Math.Clamp(zoom, 0.25, 4.0))); _forceRender = true; });
    public void SetFlip(bool hflip)
    {
        _flipH = hflip;
        var gpu = _gpuPresenter;
        if (gpu?.IsInitialized == true && HasFile)
        {
            double aspect = VideoWidth > 0 && VideoHeight > 0 ? (double)VideoWidth / VideoHeight : 0;
            gpu.RePresentLast(_fsrEnabled, _fsrTargetHeight, _fsrSharpness, _flipH, _rotDeg, aspect);
        }
        Enqueue(m => { m.SetProperty("vf", hflip ? "hflip" : ""); _forceRender = true; });
    }
    public void SetHwAccel(string mode) => Enqueue(m => m.SetProperty("hwdec", mode));
    public void SetAudioDevice(string name) => Enqueue(m => m.SetProperty("audio-device", string.IsNullOrWhiteSpace(name) ? "auto" : name));
    public void SetAudioTrack(long id) => Enqueue(m => m.SetProperty("aid", id.ToString()));
    public void SetSubTrack(long? id) => Enqueue(m => { m.SetProperty("sid", id.HasValue ? id.Value.ToString() : "no"); if (id.HasValue) m.SetPropertyFlag("sub-visibility", true); _forceRender = true; });
    public void LoadExternalSub(string path) => Enqueue(m =>
    {
        var rc = m.Command("sub-add", path, "select");
        _forceRender = true;
        Notification?.Invoke(rc >= 0 ? "Subtitle loaded" : "Failed to load subtitle");
    });
    public void FrameStep() => Enqueue(m => { m.Command("frame-step"); _forceRender = true; });
    public void FrameBackStep() => Enqueue(m => { m.Command("frame-back-step"); _forceRender = true; });

    public void Screenshot(string destPath) => Enqueue(m =>
    {
        var rc = m.Command("screenshot-to-file", destPath, "video");
        Notification?.Invoke(rc >= 0 ? $"Screenshot saved: {Path.GetFileName(destPath)}" : "Screenshot failed");
    });

    public void ApplyVideoAdjustments(VideoAdjustments adj) => Enqueue(m =>
    {
        bool neutral = !adj.Enabled ||
                       (Math.Abs(adj.Brightness) < 0.5 && Math.Abs(adj.Contrast) < 0.5 &&
                        Math.Abs(adj.Saturation) < 0.5 && Math.Abs(adj.Hue) < 0.5 && Math.Abs(adj.Gamma) < 0.5);
        if (neutral)
        {
            m.SetProperty("vf", "");
        }
        else
        {
            double br = Math.Clamp(adj.Brightness / 100.0 * 0.65, -0.8, 0.8);
            double ct = Math.Clamp(1.0 + adj.Contrast / 100.0 * 0.9, 0.1, 2.5);
            double sat = adj.Saturation < 0
                ? Math.Clamp(1.0 + adj.Saturation / 100.0, 0.0, 1.0)
                : Math.Clamp(1.0 + adj.Saturation / 100.0 * 1.5, 1.0, 3.0);
            double gam = Math.Clamp(Math.Pow(2.0, adj.Gamma / 100.0 * 1.1), 0.2, 3.5);
            double hue = Math.Clamp(adj.Hue * 1.8, -180.0, 180.0);

            var chain = new List<string>
            {
                $"eq=brightness={br.ToString("F3", CultureInfo.InvariantCulture)}:contrast={ct.ToString("F3", CultureInfo.InvariantCulture)}:saturation={sat.ToString("F3", CultureInfo.InvariantCulture)}:gamma={gam.ToString("F3", CultureInfo.InvariantCulture)}"
            };
            if (Math.Abs(hue) > 0.5)
                chain.Add($"hue=h={hue.ToString("F1", CultureInfo.InvariantCulture)}");

            m.SetProperty("vf", $"lavfi=[{string.Join(",", chain)}]");
        }
        _forceRender = true;
    });

    public void ApplySubtitles(SubtitleConfig cfg) => Enqueue(m =>
    {
        m.SetPropertyFlag("sub-visibility", cfg.Enabled);
        m.SetPropertyDouble("sub-delay", cfg.DelaySecs);
        m.SetPropertyInt("sub-font-size", Math.Clamp(cfg.FontSize, 16, 120));
        m.SetPropertyInt("sub-pos", Math.Clamp(cfg.PositionPercent, 10, 100));
        if (!string.IsNullOrWhiteSpace(cfg.PreferredLang)) m.SetProperty("slang", cfg.PreferredLang);
        _forceRender = true;
    });

    public void ApplyAudioDsp(EqualizerConfig eq, AmbienceConfig amb) => Enqueue(m =>
    {
        var filters = new List<string>();
        if (eq.Enabled)
        {
            if (Math.Abs(eq.PreampDb) > 0.1)
                filters.Add($"volume={Math.Clamp(eq.PreampDb, -12, 12).ToString("F1", CultureInfo.InvariantCulture)}dB");
            for (int i = 0; i < 10; i++)
            {
                var g = Math.Clamp(eq.BandsDb[i], -12, 12);
                if (Math.Abs(g) > 0.15)
                    filters.Add($"equalizer=f={EqualizerConfig.Frequencies[i].ToString("F1", CultureInfo.InvariantCulture)}:t=q:w=1.41:g={g.ToString("F1", CultureInfo.InvariantCulture)}");
            }
        }
        if (amb.AudioActive)
        {
            if (amb.BassBoostEnabled && amb.BassBoostDb > 0.1)
                filters.Add($"bass=g={Math.Clamp(amb.BassBoostDb, 0, 9).ToString("F1", CultureInfo.InvariantCulture)}:f=85:w=0.7");
            if (amb.StereoWidthEnabled && Math.Abs(amb.StereoWidth - 1.0) > 0.05)
                filters.Add($"extrastereo=m={Math.Clamp(amb.StereoWidth, 0.1, 2.0).ToString("F2", CultureInfo.InvariantCulture)}");
            if (amb.ReverbEnabled && amb.ReverbMix > 0.05)
            {
                int d = (int)Math.Round(35 + amb.ReverbRoomSize * 55);
                double decay = Math.Clamp(0.18 + amb.ReverbMix * 0.42, 0.1, 0.6);
                filters.Add($"aecho=0.82:0.78:{d}:{decay.ToString("F2", CultureInfo.InvariantCulture)}");
            }
            if (amb.SoundEnhanceEnabled && amb.SoundEnhanceAmount > 0.05)
                filters.Add($"treble=g={(Math.Clamp(amb.SoundEnhanceAmount, 0, 1) * 3.5).ToString("F1", CultureInfo.InvariantCulture)}:f=9000:w=0.7");
            filters.Add("alimiter=limit=0.95:attack=5:release=50");
        }
        m.SetProperty("af", filters.Count == 0 ? "" : $"lavfi=[{string.Join(",", filters)}]");
    });

    public void SetViewport(int w, int h)
    {
        int nw = Math.Clamp(w, 320, 1280);
        int nh = Math.Clamp(h, 180, 720);
        if (nw != _renderW || nh != _renderH)
        {
            _renderW = nw;
            _renderH = nh;
            _forceRender = true;
        }
    }

    public bool CopyAmbientTo(Stream destination)
    {
        lock (_frameLock)
        {
            if (!_hasNewAmbient) return false;
            int len = AmbientW * AmbientH * 4;
            if (destination.Length < len) return false;
            destination.Seek(0, SeekOrigin.Begin);
            destination.Write(_ambientBuf, 0, len);
            _hasNewAmbient = false;
            return true;
        }
    }

    private unsafe void BuildAmbientGlow(byte[] srcBgra, int sw, int sh)
    {
        fixed (byte* src = srcBgra, tmp = _ambientTmp, dst = _ambientBuf)
        {
            // 1. Area-average downsample into 48x27
            for (int y = 0; y < AmbientH; y++)
            {
                int sy = Math.Min(sh - 1, (y * sh) / AmbientH);
                int sy2 = Math.Min(sh - 1, sy + Math.Max(1, sh / (AmbientH * 2)));
                for (int x = 0; x < AmbientW; x++)
                {
                    int sx = Math.Min(sw - 1, (x * sw) / AmbientW);
                    int sx2 = Math.Min(sw - 1, sx + Math.Max(1, sw / (AmbientW * 2)));
                    int i1 = (sy * sw + sx) * 4;
                    int i2 = (sy * sw + sx2) * 4;
                    int i3 = (sy2 * sw + sx) * 4;
                    int i4 = (sy2 * sw + sx2) * 4;
                    int di = (y * AmbientW + x) * 4;
                    tmp[di + 0] = (byte)((src[i1 + 0] + src[i2 + 0] + src[i3 + 0] + src[i4 + 0]) >> 2);
                    tmp[di + 1] = (byte)((src[i1 + 1] + src[i2 + 1] + src[i3 + 1] + src[i4 + 1]) >> 2);
                    tmp[di + 2] = (byte)((src[i1 + 2] + src[i2 + 2] + src[i3 + 2] + src[i4 + 2]) >> 2);
                    tmp[di + 3] = 255;
                }
            }

            // 2. Separable horizontal box blur (radius 4) -> dst
            const int rx = 4;
            for (int y = 0; y < AmbientH; y++)
            {
                int row = y * AmbientW;
                for (int x = 0; x < AmbientW; x++)
                {
                    int b = 0, g = 0, r = 0, cnt = 0;
                    int x0 = Math.Max(0, x - rx), x1 = Math.Min(AmbientW - 1, x + rx);
                    for (int xx = x0; xx <= x1; xx++)
                    {
                        int si = (row + xx) * 4;
                        b += tmp[si + 0]; g += tmp[si + 1]; r += tmp[si + 2]; cnt++;
                    }
                    int di = (row + x) * 4;
                    dst[di + 0] = (byte)(b / cnt);
                    dst[di + 1] = (byte)(g / cnt);
                    dst[di + 2] = (byte)(r / cnt);
                    dst[di + 3] = 255;
                }
            }

            // 3. Vertical box blur (radius 3) + YouTube-style saturation boost (1.45x) -> tmp -> dst
            const int ry = 3;
            for (int y = 0; y < AmbientH; y++)
            {
                int y0 = Math.Max(0, y - ry), y1 = Math.Min(AmbientH - 1, y + ry);
                for (int x = 0; x < AmbientW; x++)
                {
                    int b = 0, g = 0, r = 0, cnt = 0;
                    for (int yy = y0; yy <= y1; yy++)
                    {
                        int si = (yy * AmbientW + x) * 4;
                        b += dst[si + 0]; g += dst[si + 1]; r += dst[si + 2]; cnt++;
                    }
                    float fb = b / (float)cnt, fg = g / (float)cnt, fr = r / (float)cnt;
                    float lum = 0.2126f * fr + 0.7152f * fg + 0.0722f * fb;
                    // Boost saturation 1.55x + gentle glow lift so even dark videos cast rich ambient edge light
                    fr = Math.Clamp(lum + (fr - lum) * 1.55f + 8f, 0f, 255f);
                    fg = Math.Clamp(lum + (fg - lum) * 1.55f + 8f, 0f, 255f);
                    fb = Math.Clamp(lum + (fb - lum) * 1.55f + 10f, 0f, 255f);
                    int di = (y * AmbientW + x) * 4;
                    tmp[di + 0] = (byte)fb;
                    tmp[di + 1] = (byte)fg;
                    tmp[di + 2] = (byte)fr;
                    tmp[di + 3] = 255;
                }
            }

            Buffer.BlockCopy(_ambientTmp, 0, _ambientBuf, 0, AmbientW * AmbientH * 4);
        }
    }

    private void EnsureFrameBuffers(int need)
    {
        if (_prevBuf.Length < need) { _prevBuf = new byte[need]; _hasPrevFrame = false; }
        if (_currBuf.Length < need) { _currBuf = new byte[need]; _hasCurrFrame = false; }
        if (_interpBuf.Length < need) _interpBuf = new byte[need];
        if (_scratchBuf.Length < need) _scratchBuf = new byte[need];
    }

    private static unsafe void SetOpaqueAlpha64(byte[] buf, int byteLen)
    {
        fixed (byte* p = buf)
        {
            ulong* p64 = (ulong*)p;
            int count = byteLen >> 3;
            for (int i = 0; i < count; i++)
                p64[i] |= 0xFF000000FF000000UL;
            if ((byteLen & 4) != 0)
            {
                uint* p32 = (uint*)(p + (count << 3));
                *p32 |= 0xFF000000u;
            }
        }
    }

    private unsafe void InterpolateFrames(byte[] prev, byte[] curr, byte[] dst, int w, int h, float t, bool adaptive)
    {
        int w2 = Math.Clamp((int)(t * 256f), 0, 256);
        int w1 = 256 - w2;
        int stride = w * 4;

        Parallel.For(0, h, y =>
        {
            fixed (byte* pPrev = prev, pCurr = curr, pDst = dst)
            {
                byte* sp = pPrev + y * stride;
                byte* sc = pCurr + y * stride;
                byte* dp = pDst + y * stride;
                if (!adaptive)
                {
                    for (int x = 0; x < stride; x += 4)
                    {
                        dp[x + 0] = (byte)((sp[x + 0] * w1 + sc[x + 0] * w2) >> 8);
                        dp[x + 1] = (byte)((sp[x + 1] * w1 + sc[x + 1] * w2) >> 8);
                        dp[x + 2] = (byte)((sp[x + 2] * w1 + sc[x + 2] * w2) >> 8);
                        dp[x + 3] = 255;
                    }
                }
                else
                {
                    for (int x = 0; x < stride; x += 4)
                    {
                        int b0 = sp[x + 0], g0 = sp[x + 1], r0 = sp[x + 2];
                        int b1 = sc[x + 0], g1 = sc[x + 1], r1 = sc[x + 2];
                        int diff = Math.Abs(b1 - b0) + Math.Abs(g1 - g0) + Math.Abs(r1 - r0);
                        if (diff < 12 || diff > 210)
                        {
                            dp[x + 0] = (byte)b1;
                            dp[x + 1] = (byte)g1;
                            dp[x + 2] = (byte)r1;
                        }
                        else
                        {
                            dp[x + 0] = (byte)((b0 * w1 + b1 * w2) >> 8);
                            dp[x + 1] = (byte)((g0 * w1 + g1 * w2) >> 8);
                            dp[x + 2] = (byte)((r0 * w1 + r1 * w2) >> 8);
                        }
                        dp[x + 3] = 255;
                    }
                }
            }
        });
    }

    private void UpdateFpsCounters(long nowStamp)
    {
        double elapsed = (nowStamp - _fpsWinStartStamp) / (double)Stopwatch.Frequency;
        if (elapsed >= 0.45)
        {
            RenderedFps = _renderedFramesWin / elapsed;
            GeneratedFps = _generatedFramesWin / elapsed;
            OutputFps = RenderedFps + GeneratedFps;
            _renderedFramesWin = 0;
            _generatedFramesWin = 0;
            _fpsWinStartStamp = nowStamp;
        }
    }

    private void PublishFrame(byte[] frame, int w, int h)
    {
        lock (_frameLock)
        {
            _latestFrame = frame;
            _latestW = w;
            _latestH = h;
            _hasNewFrame = true;
        }
    }

    public bool CopyFrameTo(Stream destination, int expectedW, int expectedH, out int w, out int h)
    {
        lock (_frameLock)
        {
            if (!_hasNewFrame || _latestFrame == null) { w = 0; h = 0; return false; }
            w = _latestW;
            h = _latestH;
            if (w != expectedW || h != expectedH)
            {
                // Leave _hasNewFrame=true so caller recreates WriteableBitmap and retries immediately!
                return true;
            }
            int len = w * h * 4;
            if (len > destination.Length) return true;
            destination.Seek(0, SeekOrigin.Begin);
            destination.Write(_latestFrame, 0, len);
            _hasNewFrame = false;
            return true;
        }
    }

    public bool TryTakeFrame(out byte[] bgra, out int w, out int h)
    {
        lock (_frameLock)
        {
            if (!_hasNewFrame || _latestFrame == null) { bgra = []; w = 0; h = 0; return false; }
            bgra = _latestFrame; w = _latestW; h = _latestH; _hasNewFrame = false; return true;
        }
    }

    private void RunLoop(AppSettings initial)
    {
        var dll = _paths.FindLibMpv();
        if (dll == null) { LastError = "libmpv-2.dll not found"; Notification?.Invoke(LastError); return; }

        MpvNative mpv;
        try
        {
            // Default to reliable software decode inside SW render context if AMD/GPU copy stalls
            mpv = new MpvNative(dll, initial.HwAccel);
            mpv.InitSwRender();
            ApiVersion = mpv.ApiVersion;
            IsAvailable = true;
        }
        catch (Exception ex) { LastError = ex.Message; Notification?.Invoke($"Video engine error: {ex.Message}"); return; }

        timeBeginPeriod(1);
        using (mpv)
        {
            try
            {
                ReadOutputDevices(mpv);
                SetVolume(initial.Volume);
                SetMute(initial.Muted);
                SetSpeed(initial.Speed);
                SetAspectRatio(initial.AspectRatio);
                SetAudioDevice(initial.OutputDevice);
                ApplyVideoAdjustments(initial.VideoAdjust);
                ApplySubtitles(initial.Subtitles);
                ApplyAudioDsp(initial.Equalizer, initial.Ambience);

                var lastPoll = 0L;
                var lastTrackPoll = 0L;
                double freq = Stopwatch.Frequency;

                while (_running)
                {
                    while (_cmds.TryDequeue(out var cmd))
                    {
                        try { cmd(mpv); } catch { }
                    }

                    // Coalesced live slider scrubbing (1 keyframe seek every ~55ms, zero queue lag!)
                    var nowScrub = Environment.TickCount64;
                    if (HasFile && nowScrub - _lastScrubTick >= 55)
                    {
                        var bits = Interlocked.Exchange(ref _pendingScrubBits, -1);
                        if (bits != -1)
                        {
                            _lastScrubTick = nowScrub;
                            double target = BitConverter.Int64BitsToDouble(bits);
                            EofReached = false;
                            _eofFiredForCurrent = false;
                            _hasPrevFrame = false;
                            mpv.Command("seek", target.ToString("F3", CultureInfo.InvariantCulture), "absolute+keyframes");
                            _forceRender = true;
                        }
                    }

                    while (true)
                    {
                        var (eid, err, reason) = mpv.PollEvent();
                        if (eid == MpvNative.MPV_EVENT_NONE) break;
                        if (eid == MpvNative.MPV_EVENT_FILE_LOADED)
                        {
                            _replacingFile = false;
                            _eofFiredForCurrent = false;
                            EofReached = false;
                            _hasPrevFrame = false;
                            _hasCurrFrame = false;
                            _fileLoadedTick = Environment.TickCount64;
                            HasFile = true;
                            IsPaused = mpv.GetFlag("pause") ?? false;
                            IsPlaying = !IsPaused;
                            var d = mpv.GetDouble("duration") ?? 0;
                            if (d > 0) DurationSecs = d;
                            _forceRender = true;
                            ReadProps(mpv);
                            StateChanged?.Invoke();
                        }
                        else if (eid is MpvNative.MPV_EVENT_VIDEO_RECONFIG or MpvNative.MPV_EVENT_PLAYBACK_RESTART or MpvNative.MPV_EVENT_SEEK)
                        {
                            if (!_replacingFile)
                            {
                                if (eid == MpvNative.MPV_EVENT_SEEK) _hasPrevFrame = false;
                                HasFile = true;
                                IsPaused = mpv.GetFlag("pause") ?? false;
                                IsPlaying = !IsPaused;
                                _forceRender = true;
                                ReadProps(mpv);
                                StateChanged?.Invoke();
                            }
                        }
                        else if (eid == MpvNative.MPV_EVENT_END_FILE)
                        {
                            if (reason == MpvNative.MPV_END_FILE_REASON_EOF && !_replacingFile && _activeEpoch == Volatile.Read(ref _loadEpoch))
                            {
                                EofReached = true;
                                IsPlaying = false;
                                IsPaused = true;
                                if (DurationSecs > 0) PositionSecs = DurationSecs;
                                EndOfFile?.Invoke();
                            }
                            else if (reason == MpvNative.MPV_END_FILE_REASON_ERROR && !_replacingFile)
                            {
                                HasFile = false;
                                IsPlaying = false;
                                IsPaused = false;
                                LastError = $"Playback error ({err})";
                                Notification?.Invoke(LastError);
                            }
                            StateChanged?.Invoke();
                        }
                    }

                    // Auto software-decode fallback if video loaded but HW decoder produced no frame within 1s
                    var now = Environment.TickCount64;
                    if (HasFile && !_gotFirstFrame && !_hwFallbackTried && VideoWidth > 0 && now - _fileLoadedTick > 1000)
                    {
                        _hwFallbackTried = true;
                        var curHw = mpv.GetString("hwdec-current") ?? "";
                        if (!string.IsNullOrEmpty(curHw) && curHw != "no")
                        {
                            mpv.SetProperty("hwdec", "no");
                            _forceRender = true;
                        }
                    }

                    long nowStamp = Stopwatch.GetTimestamp();
                    bool producedRealFrame = false;
                    bool genEnabled = _frameGenEnabled;
                    int tgtFps = _targetFps > 0 ? _targetFps : (genEnabled ? 60 : 0);
                    double minOutInterval = tgtFps > 0 ? (1.0 / tgtFps) : 0.0;

                    // Cap aspect-preserving software render surface to 720p pixel budget for silky fullscreen FPS
                    if (HasFile && (_forceRender || mpv.NeedsRender()))
                    {
                        _forceRender = false;
                        int w = _renderW, h = _renderH;
                        if (VideoWidth > 0 && VideoHeight > 0)
                        {
                            double aspect = (double)VideoWidth / VideoHeight;
                            if (aspect >= 1.0)
                            {
                                w = Math.Min(1280, Math.Max(320, _renderW));
                                h = Math.Max(180, ((int)Math.Round(w / aspect)) & ~1);
                                if (h > 720) { h = 720; w = Math.Max(320, ((int)Math.Round(h * aspect)) & ~1); }
                            }
                            else
                            {
                                h = Math.Min(720, Math.Max(180, _renderH));
                                w = Math.Max(180, ((int)Math.Round(h * aspect)) & ~1);
                            }
                            _renderW = w;
                            _renderH = h;
                        }
                        int need = w * h * 4;
                        EnsureFrameBuffers(need);

                        // Render directly into _scratchBuf (zero redundant copy from mpv!)
                        if (mpv.RenderBgra(w, h, _scratchBuf))
                        {
                            _gotFirstFrame = true;
                            var gpuActive = _gpuPresenter;
                            bool useGpu = gpuActive?.IsInitialized == true;

                            // Skip CPU alpha pass when GPU shader writes alpha = 1.0 directly!
                            if (!useGpu) SetOpaqueAlpha64(_scratchBuf, need);

                            if (_hasCurrFrame)
                            {
                                double dt = (nowStamp - _currFrameStamp) / freq;
                                if (dt >= 1.0 / 150.0 && dt <= 0.16)
                                    _smoothedIntervalSecs = _smoothedIntervalSecs * 0.72 + dt * 0.28;
                                (_prevBuf, _currBuf) = (_currBuf, _prevBuf);
                                _hasPrevFrame = true;
                            }
                            (_currBuf, _scratchBuf) = (_scratchBuf, _currBuf);
                            _hasCurrFrame = true;
                            _currFrameStamp = nowStamp;
                            _lastOutputStamp = nowStamp;
                            _renderedFramesWin++;
                            producedRealFrame = true;

                            if (useGpu)
                            {
                                gpuActive!.UploadDecodedFrame(_currBuf, w, h);
                                double aspect = VideoWidth > 0 && VideoHeight > 0 ? (double)VideoWidth / VideoHeight : 0;
                                gpuActive.RenderAndPresent(1f, 0, _fsrEnabled, _fsrTargetHeight, _fsrSharpness, _flipH, _rotDeg, aspect);
                            }
                            else
                            {
                                PublishFrame(_currBuf, w, h);
                            }

                            // Only compute ambient glow when Visual Ambience is actually active!
                            if (_ambientVisualActive && (++_ambientTick % 3) == 0)
                            {
                                if (useGpu) SetOpaqueAlpha64(_currBuf, need);
                                BuildAmbientGlow(_currBuf, w, h);
                                lock (_frameLock) { _hasNewAmbient = true; }
                            }
                        }
                    }

                    // Real-time Frame Generation by Temporal Interpolation (GPU shader fast-path hits 144 FPS!)
                    if (!producedRealFrame && HasFile && IsPlaying && genEnabled && _hasPrevFrame && _hasCurrFrame && minOutInterval > 0)
                    {
                        double sinceOut = (nowStamp - _lastOutputStamp) / freq;
                        double sinceCurr = (nowStamp - _currFrameStamp) / freq;
                        if (sinceOut >= minOutInterval * 0.90 && sinceCurr < _smoothedIntervalSecs * 1.15)
                        {
                            float t = (float)Math.Clamp(sinceCurr / Math.Max(0.008, _smoothedIntervalSecs), 0.0, 0.96);
                            var gpuFg = _gpuPresenter;
                            if (gpuFg?.IsInitialized == true)
                            {
                                int mode = _frameGenMode == "Smooth" ? 1 : 2;
                                double aspect = VideoWidth > 0 && VideoHeight > 0 ? (double)VideoWidth / VideoHeight : 0;
                                if (gpuFg.RenderAndPresent(t, mode, _fsrEnabled, _fsrTargetHeight, _fsrSharpness, _flipH, _rotDeg, aspect))
                                {
                                    _lastOutputStamp = nowStamp;
                                    _generatedFramesWin++;
                                }
                            }
                            else
                            {
                                int w = _renderW, h = _renderH;
                                int need = w * h * 4;
                                if (_prevBuf.Length >= need && _currBuf.Length >= need && _interpBuf.Length >= need)
                                {
                                    bool adaptive = _frameGenMode != "Smooth";
                                    InterpolateFrames(_prevBuf, _currBuf, _interpBuf, w, h, t, adaptive);
                                    PublishFrame(_interpBuf, w, h);
                                    _lastOutputStamp = nowStamp;
                                    _generatedFramesWin++;
                                }
                            }
                        }
                    }

                    UpdateFpsCounters(nowStamp);

                    if (HasFile && now - lastPoll > 100)
                    {
                        lastPoll = now;
                        var d = mpv.GetDouble("duration") ?? 0;
                        if (d > 0) DurationSecs = d;

                        bool eof = mpv.GetFlag("eof-reached") ?? false;
                        if (eof && !_eofFiredForCurrent && !_replacingFile && _activeEpoch == Volatile.Read(ref _loadEpoch))
                        {
                            _eofFiredForCurrent = true;
                            EofReached = true;
                            IsPlaying = false;
                            IsPaused = true;
                            if (DurationSecs > 0) PositionSecs = DurationSecs;
                            _lastNotifiedPlaying = false;
                            _lastNotifiedPaused = true;
                            _lastNotifiedPos = PositionSecs;
                            _lastNotifiedDur = DurationSecs;
                            _lastNotifiedTick = now;
                            StateChanged?.Invoke();
                            EndOfFile?.Invoke();
                        }
                        else if (!eof)
                        {
                            EofReached = false;
                            if (now > _seekHoldUntilTick)
                                PositionSecs = mpv.GetDouble("time-pos") ?? PositionSecs;
                            IsPaused = mpv.GetFlag("pause") ?? false;
                            IsPlaying = !IsPaused;

                            // Only push UI updates when state or time meaningfully changed (stops UI flicker/churn!)
                            bool changed = IsPlaying != _lastNotifiedPlaying ||
                                           IsPaused != _lastNotifiedPaused ||
                                           Math.Abs(DurationSecs - _lastNotifiedDur) >= 0.25 ||
                                           Math.Abs(PositionSecs - _lastNotifiedPos) >= 0.15 ||
                                           (IsPlaying && now - _lastNotifiedTick >= 400);
                            if (changed)
                            {
                                _lastNotifiedPlaying = IsPlaying;
                                _lastNotifiedPaused = IsPaused;
                                _lastNotifiedPos = PositionSecs;
                                _lastNotifiedDur = DurationSecs;
                                _lastNotifiedTick = now;
                                StateChanged?.Invoke();
                            }
                        }
                    }

                    if (HasFile && now - lastTrackPoll > 1000)
                    {
                        lastTrackPoll = now;
                        ReadProps(mpv);
                    }

                    // High-precision 1ms pacing when playing (no 15.6ms Windows sleep quantization!), 12ms idle
                    Thread.Sleep(HasFile && IsPlaying ? (genEnabled && tgtFps >= 90 ? 1 : 2) : 12);
                }
            }
            finally
            {
                timeEndPeriod(1);
            }
        }
    }

    private void ReadProps(MpvNative mpv)
    {
        VideoWidth = (int)(mpv.GetInt("width") ?? 0);
        VideoHeight = (int)(mpv.GetInt("height") ?? 0);
        VideoCodec = mpv.GetString("video-codec") ?? "";
        AudioCodec = mpv.GetString("audio-codec-name") ?? "";
        HwDecActive = mpv.GetString("hwdec-current") ?? "Software";
        double cfps = mpv.GetDouble("container-fps") ?? 0;
        double efps = mpv.GetDouble("estimated-vf-fps") ?? 0;
        SourceFps = cfps > 0.5 ? cfps : efps;
        DroppedFrames = mpv.GetInt("frame-drop-count") ?? 0;

        var aud = new List<TrackInfo>();
        var sub = new List<TrackInfo>();
        long count = Math.Clamp(mpv.GetInt("track-list/count") ?? 0, 0, 64);
        for (long i = 0; i < count; i++)
        {
            var p = $"track-list/{i}";
            var t = mpv.GetString($"{p}/type") ?? "";
            var info = new TrackInfo
            {
                Id = mpv.GetInt($"{p}/id") ?? i + 1,
                Type = t,
                Title = mpv.GetString($"{p}/title") ?? "",
                Lang = mpv.GetString($"{p}/lang") ?? "",
                Codec = mpv.GetString($"{p}/codec") ?? "",
                Selected = mpv.GetFlag($"{p}/selected") ?? false
            };
            if (t == "audio") aud.Add(info);
            else if (t == "sub") sub.Add(info);
        }
        AudioTracks = aud;
        SubTracks = sub;
    }

    private void ReadOutputDevices(MpvNative mpv)
    {
        var list = new List<(string, string)>();
        try
        {
            var json = mpv.GetString("audio-device-list");
            if (!string.IsNullOrEmpty(json))
            {
                using var doc = JsonDocument.Parse(json);
                foreach (var el in doc.RootElement.EnumerateArray())
                {
                    var name = el.TryGetProperty("name", out var n) ? n.GetString() ?? "" : "";
                    var desc = el.TryGetProperty("description", out var d) ? d.GetString() ?? name : name;
                    if (!string.IsNullOrEmpty(name)) list.Add((name, desc));
                }
            }
        }
        catch { }
        OutputDevices = list;
    }

    public void Dispose()
    {
        _running = false;
        try { _thread.Join(1200); } catch { }
    }
}
