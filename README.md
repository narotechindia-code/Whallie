# Whallie

**Music, Video, Image & Document Player for Windows 11**  
Built by [Narotech Studio](https://narotech.in)

- **Website:** https://narotechindia-code.github.io/Whallie/
- **Downloads:** https://github.com/narotechindia-code/Whallie/releases/latest
- **Contact:** contact@narotech.in

## Highlights

- **Unified Library:** Browse Music, Videos, Images, Documents (`PDF`, `XLSX`, `CSV`, `DOCX`, text), Playlists, Favourites, and Windows Drives in a File Explorer-style workspace with clickable breadcrumbs, grid/list/detail views, sorting, filtering, and search.
- **Floating Transport Bar:** Minimal bottom player controls hover cleanly over playback, collapse to a corner button (`Ctrl+H`), and return when hovering the bottom edge.
- **Split Music Player:** Blurred album-art stage, icon-only controls with tooltips, and a full-height drag-to-reorder Up Next queue.
- **Video Controls & Ambience:** Live scrubbed seeking, real-time color adjustments (`Brightness`, `Contrast`, `Saturation`, `Hue`, `Gamma`), YouTube-style blurred live video Ambience Mode, subtitle support (`SRT`, `ASS`, `SSA`, `VTT`), audio track selection, rotation, flip, zoom, and screenshots.
- **Audio Equalizer & Spatial DSP:** 10-band equalizer with presets plus configurable reverb, stereo width, and bass enhancement.
- **Universal Drag & Drop:** Multi-select checkboxes with a native command bar, normal drag = Copy only, `Shift + Drag` = Move, spring-open hover navigation on drives/folders, and drop-on-Playlists creation.
- **Keyboard, Mouse & Numpad Shortcuts:** Full keyboard shortcuts, scroll-wheel volume/seek/photo stepping, and numpad bindings.
- **Built-in Dynamic Auto-Updater:** Checks GitHub Releases silently on startup and manually from **Settings → About** or **Help → Check for Updates**.

## Editions

- **Installer (`Whallie-Setup-x64.exe`):** Standard Windows 11 setup with Start Menu shortcut, optional Desktop shortcut, clean uninstaller, and seamless in-app upgrades.
- **Portable (`Whallie-Portable-x64.zip`):** Self-contained portable archive storing its database, artwork cache, screenshots, and logs locally inside its `data\` directory.

## Documentation

- [User Guide](docs/USER_GUIDE.md)
- [Keyboard Shortcuts](docs/KEYBOARD_SHORTCUTS.md)
- [Supported Formats](docs/SUPPORTED_FORMATS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Build Instructions](docs/BUILD_INSTRUCTIONS.md)
- [Third-Party Licenses](docs/THIRD_PARTY_LICENSES.md)

## Repository Layout

- `winui/` — Native Windows 11 WinUI 3 (.NET 10 + Windows App SDK + dynamic `libmpv`) desktop application
- `installer/` — NSIS installer script (`whallie.nsi`)
- `web/` — Public static website (Poppins, light-first theme with pure-CSS dark toggle, zero-JS interactive preview)
- `docs/` — Product and developer documentation
- `.github/workflows/pages.yml` — Automated GitHub Pages deployment for `web/`

## License & Attribution

Copyright © 2026 Narotech Studio. See [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md) for bundled open-source notices (Poppins font under SIL OFL 1.1, `libmpv` / FFmpeg, etc.).
