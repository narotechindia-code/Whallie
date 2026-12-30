# Whallie — User Guide

**NaroTech Studio | Version 26.12.30E | Windows 11**

Whallie is a native, GPU-accelerated music and video player built in Rust with a glossy, iOS-inspired interface and uniform **Poppins** typography.

## Sections

- **Home** — Quick access to Open File, Add Folder, Open Network Stream, Ambience Mode, Continue Listening, Continue Watching, Recently Added, and indexed folders.
- **Music** — Dedicated music player with album artwork, ambient backdrop tinting, real-time Aurora Visualizer (Aurora Wave, Spectrum Bars, Circular, Sound Wave), Wave Adjuster, search, sorting, and Grid / List / Folder browsing.
- **Video** — Full video player powered dynamically by `libmpv` / FFmpeg with D3D11VA hardware decoding fallback, fullscreen auto-hiding controls, rotation, flip, zoom, aspect ratio, frame stepping, screenshots, live color adjustments (brightness, contrast, saturation, hue, gamma), embedded & external subtitles (SRT, ASS, SSA, VTT), and audio-track selection.
- **Playlists** — Create, delete, reorder, play, shuffle, import (M3U / M3U8 / PLS), and export (M3U8) playlists alongside the live playback queue.
- **Settings** — 11 sections covering Appearance (Dark / Light / System themes, accents, glass intensity), Playback, Audio, Video, Visualizer, Ambience, Shortcuts & Numpad, Library folders, Subtitles, Advanced & Diagnostics, and About.

## Ambience Mode

Click **Ambience** in the top bar (or press `A`) to toggle combined **Visual + Audio Ambience Mode**. Inside the Ambience Stage overlay you can independently pick:
- **Visual + Audio**
- **Visual Only**
- **Audio Only**
- **Off**

Available presets: **Aurora**, **Calm**, **Deep Space**, **Atmospheric**, **Cinematic**, and **Custom**.

> **Audio note:** Spatial Ambience applies decorrelated stereo early-reflection processing for headphones and stereo speakers. It does not synthesize discrete multichannel surround sound.

## Installed vs. Portable Editions

- **Installed (`Whallie-Setup.exe`)** stores settings, SQLite library database, cached artwork, logs, and screenshots in `%APPDATA%\NaroTech Studio\Whallie\`.
- **Portable (`Whallie-Portable.exe`)** keeps all data self-contained inside `<exe_dir>\data\`.

Media files are never copied or moved out of their original folders.
