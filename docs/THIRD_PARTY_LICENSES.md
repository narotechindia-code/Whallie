# Whallie — Third-Party Licenses & Notices

**Whallie** — Copyright (c) 2026 NaroTech Studio. All rights reserved.

Whallie dynamically loads and incorporates the following open-source software components:

1. **Poppins Typeface** — Copyright (c) 2014 Indian Type Foundry  
   License: SIL Open Font License 1.1 (OFL-1.1)  
   Embedded TTFs: Light, Regular, Medium, SemiBold, Bold, ExtraBold, Italic.

2. **libmpv / FFmpeg (`libmpv-2.dll`)**  
   Dynamically loaded at runtime from `shinchiro/mpv-winbuild-cmake` release `20261210`.  
   License: LGPLv2.1+ / GPLv2+ depending on build configuration. Source code for mpv and FFmpeg is publicly available from their respective upstream repositories (https://mpv.io, https://ffmpeg.org).

3. **Rust Crates** (see `Cargo.lock` for exact pinned versions):
   - `eframe`, `egui`, `wgpu`, `raw-window-handle` — MIT / Apache-2.0
   - `cpal`, `rustfft`, `crossbeam-channel`, `parking_lot`, `walkdir`, `serde`, `serde_json`, `chrono`, `directories`, `image`, `rfd`, `libloading`, `windows-sys` — MIT / Apache-2.0
   - `symphonia` — MPL-2.0
   - `lofty` — MIT / Apache-2.0
   - `rusqlite` (bundled SQLite) — MIT / Public Domain
