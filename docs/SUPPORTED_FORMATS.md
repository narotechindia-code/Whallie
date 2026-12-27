# Whallie — Supported Media Formats

## Audio Formats
- **Native Rust engine (`symphonia` + DSP + FFT):** MP3, FLAC, WAV, AAC, M4A, ALAC, OGG/Vorbis, AIFF, PCM, ADPCM, MP1, MP2.
- **Dynamic `libmpv` / FFmpeg fallback:** Opus, WMA, APE, WV, MKA, and additional codecs bundled in `libmpv-2.dll`.

## Video Formats (`libmpv` / FFmpeg)
MP4, MKV, AVI, MOV, WMV, WebM, MPEG/MPG, FLV, TS/M2TS, M4V, 3GP, OGV, VOB.

## Subtitles
SRT, ASS, SSA, VTT (embedded and external).

## Playlists
M3U, M3U8 (import & export), PLS (import).

## Network Streams
HTTP, HTTPS, RTSP, RTMP, MMS, UDP.

Actual codec compatibility depends on the bundled `libmpv-2.dll` build and system hardware decoding support (D3D11VA with automatic software fallback).
