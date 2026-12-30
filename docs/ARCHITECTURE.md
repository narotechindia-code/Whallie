# Whallie — Technical Architecture

**Developer:** NaroTech Studio  
**Version:** 26.12.30E  
**Platform:** Windows 11 (x86_64)  
**Production UI:** Native WinUI 3 (Windows App SDK 2.7.2 + .NET 10, `winui\`)  
**Media & Thumbnail Engine:** Dynamic `libmpv-2.dll` (FFmpeg + `libass` + D3D11VA/HW decode fallback)  
**Legacy Prototype:** Rust (`src\`, `egui`/`wgpu` + `symphonia` + `cpal` + `rustfft` Aurora visualizer)

---

## 0. Current Production Stack (`winui\`)

Following user feedback requiring a genuine Windows 11 native interface (matching Notepad, File Explorer, and Windows 11 Settings), Whallie's shipped UI uses **real native WinUI 3** controls, **Mica backdrop**, extended custom titlebar with theme-aware caption buttons, real `MenuBar`, real `NavigationView`, native `ContentDialog`s, **uniform embedded Poppins typography** (SIL OFL 1.1), `Microsoft.Data.Sqlite` persistence, and dynamic P/Invoke to `libmpv-2.dll` for both playback and headless 480×270 PNG video thumbnail extraction via Windows Imaging Component (`BitmapEncoder`).

| Layer | Technology |
|---|---|
| Shell & UI | WinUI 3 (`Microsoft.WindowsAppSDK.WinUI 2.7.2`), `MicaBackdrop`, native `MenuBar` & `NavigationView` |
| Typography | Embedded **Poppins** TTFs applied globally via `App.xaml` |
| Playback & DSP | Dynamic `libmpv-2.dll` (API 2.7) SW render (`bgr0`) → `WriteableBitmap`, real `af=` 10-band EQ & stereo Ambience DSP filters |
| Thumbnails | Headless `libmpv` render + WIC `BitmapEncoder` PNG cache (`data\artwork_cache\v_<sha256>.png`) |
| Persistence | `Microsoft.Data.Sqlite 10.0.0` (folders, media metadata, playlists, resume positions, settings JSON) |
| Packaging | Self-contained `.NET 10` + WinAppSDK in `dist\Portable\` and NSIS 3.10 installer `dist\Setup\Whallie-Setup.exe` |

*Note: Sections 1–7 below document the original Rust/`wgpu` prototype kept in `src\`.*

---

## 1. Architectural Principles

Whallie is a native, GPU-accelerated Windows 11 music and video player built in Rust without Electron, WebView, or web-wrapper frameworks. Its visual identity is an original, glossy, iOS-inspired glassmorphic experience using **Poppins** uniformly across every surface, label, control, menu, dialog, and overlay.

Core separation of concerns:
- **Playback engines stay independent from UI navigation** — switching between Home, Music, Video, Playlists, and Settings never interrupts audio/video playback.
- **Background work never blocks the UI thread** — folder scanning, metadata extraction, artwork decoding, FFT analysis, audio synthesis/DSP, and video decoding each run on dedicated threads communicating through bounded channels and atomics/locks.
- **Real media technology only** — real audio decoding (`symphonia`), real WASAPI output (`cpal`), real 10-band biquad EQ & stereo Ambience DSP, real 2048-point FFT (`rustfft`), real FFmpeg/libmpv video playback (`libmpv-2.dll` loaded dynamically), real video color filters, real SRT/ASS/SSA/VTT subtitle rendering, and real SQLite persistence (`rusqlite` bundled).

---

## 2. Technology Stack

| Layer | Technology | Rationale |
|---|---|---|
| Core & Shell | Rust + `eframe` / `winit` | Native Windows 11 windowing, high-DPI, drag-and-drop, frameless glossy chrome |
| GPU Rendering | `wgpu` (Direct3D 12 / Vulkan) + custom WGSL shaders | True atmospheric Aurora shaders, smooth 60fps reactivity, hardware-accelerated video texture compositing |
| Typography | Embedded **Poppins** TTFs (Light 300 – ExtraBold 800 + Italic) | Uniform, crisp, high-DPI rendering bundled inside the binary |
| Audio Engine | `symphonia` + `cpal` (WASAPI) | Native decoding (MP3, FLAC, WAV, AAC, M4A, OGG, AIFF, ALAC), low-latency output, real device enumeration |
| Audio DSP | Custom Rust DSP pipeline | 10-band EQ + preamp, bass enhancement, M/S stereo width, stereo spatial ambience, Freeverb-style reverb, soft-clip limiter |
| Audio Analysis | `rustfft` (2048-pt Hann window) | Real-time bass/mid/treble energy + 64-bin logarithmic spectrum + waveform samples |
| Video & All-Format Engine | Dynamic `libmpv-2.dll` (FFmpeg + libass + D3D11VA/HW decode) | MP4, MKV, AVI, MOV, WMV, WebM, MPEG, FLV, TS, WMA, Opus, network streams, SRT/ASS/SSA/VTT subtitles, color filters, zoom/rotation/flip, frame step, screenshots |
| Metadata & Artwork | `lofty` + `image` | ID3/MP4/Vorbis/FLAC tags, embedded artwork extraction, dominant ambient color extraction |
| Persistence | `rusqlite` (bundled SQLite) | Versioned migrations, library index, playlists, queue, history, resume positions, settings, shortcuts, EQ & Ambience presets |
| OS Integration | `rfd` + `windows-sys` | Native file/folder dialogs, sleep prevention during video playback, taskbar metadata, `.ico` resource embedding |
| Packaging | NSIS 3.10 + Portable launcher mode | Clean `Whallie-Setup.exe` + self-contained `Whallie-Portable` edition |

---

## 3. Module Architecture

```
src/
├── main.rs                 # Entry point, portable detection, logging, wgpu/eframe launch
├── app.rs                  # Top-level WhallieApp orchestrating UI, engines, menus, shortcuts
├── config.rs               # Data paths (portable vs installed), settings, themes, presets
├── models.rs               # Core domain types (MediaItem, Playlist, TrackInfo, Menu, etc.)
├── db.rs                   # SQLite connection, versioned schema migrations, CRUD operations
├── metadata.rs             # lofty tag reader, embedded artwork extraction, dominant color extractor
├── scanner.rs              # Background folder scanner (incremental, cancellable, dedup)
├── dsp.rs                  # Real-time stereo DSP (10-band EQ, bass boost, width, spatial, reverb, limiter)
├── visualizer.rs           # Lock-free sample ring buffer + 2048-pt FFT + band smoothing
├── audio_engine.rs         # symphonia decoder + cpal WASAPI output + DSP + FFT tap + device switching
├── mpv_ffi.rs              # Exact ABI-verified dynamic loader for libmpv-2.dll (client + render SW API)
├── video_engine.rs         # Threaded libmpv controller (hwdec, filters, subtitles, tracks, screenshot)
├── shortcuts.rs            # Configurable keyboard + numpad shortcut manager & conflict detector
├── win_integration.rs      # Windows API helpers (sleep inhibit, portable detection, system paths)
├── diagnostics.rs          # Ring-buffer event log, runtime health stats, DB diagnostics
├── theme.rs                # Glossy Dark & independent Light design tokens, Poppins font setup
├── icons.rs                # Crisp vector-drawn UI icons (no emoji icons anywhere)
└── ui/
    ├── mod.rs              # Shared glossy widgets (glass panels, pill/circle controls, sliders, art)
    ├── chrome.rs           # Custom glossy top bar, VLC-inspired menus, sidebar nav, bottom mini-bar
    ├── home.rs             # Home: recently played, added, continue watching/listening, folders
    ├── music.rs            # Music library + dedicated player + Aurora stage + Wave Adjuster
    ├── video.rs            # Video library + cinema player + color/subtitle/track floating panels
    ├── playlists.rs        # Playlists CRUD, M3U/M3U8/PLS import/export, live queue + reorder
    ├── ambience.rs         # Combined visual & audio Ambience Mode overlay & DSP control drawer
    ├── aurora_shader.rs    # Custom WGSL / GPU-accelerated Aurora, Spectrum, Circular, Sound Wave renderers
    ├── dialogs.rs          # Equalizer, Wave Adjuster, Media Info, Open Stream, Shortcuts, Diagnostics, About
    └── settings.rs         # Complete 11-section glossy Settings view
```

---

## 4. Audio DSP & Visualizer Pipeline

```
[Decoded PCM f32 stereo]
        │
        ▼
  [Playback Speed / Linear Resampler]
        │
        ▼
  [Preamp + 10-Band Peaking Biquad EQ]  (Bypassable, Flat/Rock/Pop/Classical/Jazz/Electronic/Bass/Vocal/Custom)
        │
        ▼
  [Bass Enhancement]                    (Low-shelf 85 Hz + gentle warm harmonic saturation)
        │
        ▼
  [Stereo Width]                        (Mid/Side matrix scaling, 0% mono – 200% wide)
        │
        ▼
  [Stereo Spatial Ambience]             (Subtle decorrelated early-reflection crossfeed — stereo only, NOT multichannel)
        │
        ▼
  [Algorithmic Stereo Reverb]           (4-comb + 2-allpass Schroeder/Freeverb tank, damped lowpass feedback)
        │
        ▼
  [Sound Enhancement & Limiter]         (High-shelf air 9 kHz + tanh soft-clipper preventing digital clipping)
        │
        ▼
  [Smooth Volume Ramp & Mute]           (12ms exponential smoothing eliminates clicks/pops)
        │
        ├──► [FFT Analysis Tap (Post-DSP default, Pre-DSP toggleable)]
        │         └──► 2048-pt Hann FFT → 64 log bins + Bass/Mid/Treble + Waveform
        ▼
  [cpal WASAPI Output Device]
```

**Important honesty note:** Stereo spatial processing enhances perceived width and depth over headphones or stereo speakers. It is clearly labelled in the UI and documentation as *stereo spatial ambience*, not genuine discrete multichannel surround sound.

**Analysis point:** By default, the Aurora visualizer taps **post-DSP** audio (after EQ/Ambience, before mute/volume ramp so visuals still respond smoothly or reflect audible character). Users can switch between post-DSP and pre-DSP analysis in Settings → Visualizer.

---

## 5. Video Playback & Compositing Pipeline

- `libmpv-2.dll` is dynamically loaded via `libloading` from:
  1. `<exe_dir>\libmpv-2.dll` (Setup & Portable distributions)
  2. `<exe_dir>\runtime\libmpv-2.dll`
  3. `X:\NaroLibSpace\libmpv\libmpv-2.dll` (dev builds)
  4. Windows DLL search path (`PATH`)
- Uses `MPV_RENDER_API_TYPE_SW` with `hwdec=auto-copy` (GPU hardware decoding via D3D11VA/DXVA2/NVDEC when supported, automatic software fallback).
- Decoded `rgb0` video frames upload directly into an `egui`/`wgpu` GPU texture, allowing Whallie's glossy translucent controls, color adjustment drawer, subtitle menu, and Ambient Aura edge lighting to composite seamlessly over the video with zero Win32 HWND airspace glitches.
- Equalizer and basic audio enhancements synchronize with `libmpv` using `af=equalizer=...` / `af=acompressor=...` filter graphs when playing video or fallback audio formats.
- Video color adjustments (`brightness`, `contrast`, `saturation`, `hue`, `gamma`) map directly to `libmpv`'s real-time video properties.

---

## 6. Storage Modes (Installed vs. Portable)

Whallie detects portable mode automatically if **any** of the following holds:
- A `portable.flag` file exists beside `Whallie.exe`
- The executable name contains `portable` (case-insensitive)
- `--portable` command-line argument is passed

| Mode | Data Directory (`whallie.db`, `settings.json`, `artwork_cache/`, `logs/`, `screenshots/`) |
|---|---|
| Installed | `%APPDATA%\NaroTech Studio\Whallie\` |
| Portable | `<exe_dir>\data\` |

All media files remain at their original locations; Whallie never duplicates user media into its storage directory.

---

## 7. SQLite Schema (Version 1)

- `schema_meta(key, value)` — migration version tracking
- `folders(id, path, kind, added_at, last_scan_at)` — music/video/mixed library roots
- `media_items(id, path, file_name, media_type, title, artist, album, album_artist, genre, year, track_no, duration_secs, file_size, width, height, codec, bitrate, format, modified_at, added_at, last_played_at, play_count, resume_pos, artwork_hash, accent_rgb, unavailable)`
- `playlists(id, name, created_at, updated_at)`
- `playlist_items(id, playlist_id, media_id, position)`
- `playback_history(id, media_id, played_at, position_secs)`
- `settings(key, value)` — JSON-serialized persisted preferences
- `eq_presets(id, name, is_builtin, preamp_db, bands_json)`
- `ambience_presets(id, name, is_builtin, config_json)`
