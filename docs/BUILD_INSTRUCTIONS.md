# Whallie — Build & Packaging Instructions

**Developer:** NaroTech Studio  
**Version:** 26.12.30E  
**Primary UI:** Native Windows 11 WinUI 3 (Windows App SDK 2.7.2 + .NET 10, self-contained)  
**Media Engine:** Dynamic `libmpv-2.dll` (FFmpeg + Direct3D 11 HW decoding fallback)

## Prerequisites
All toolchains are centralized under `X:\NaroLibSpace`:
- .NET SDK 10.0.405: `X:\NaroLibSpace\dotnet\dotnet.exe`
- NuGet cache (Windows App SDK, SQLite, etc.): `X:\NaroLibSpace\nuget`
- `libmpv-2.dll` (API 2.7) + headers: `X:\NaroLibSpace\libmpv`
- NSIS 3.10: `X:\NaroLibSpace\NSIS\nsis-3.10\makensis.exe`
- Fonts: `X:\NaroLibSpace\fonts\Poppins` (embedded in `winui\Assets\Fonts\`)

## Build WinUI 3 Release
```powershell
$env:DOTNET_CLI_HOME="X:\NaroLibSpace\.dotnet"
$env:NUGET_PACKAGES="X:\NaroLibSpace\nuget"
$env:PATH="X:\NaroLibSpace\dotnet;$env:PATH"
dotnet build winui\Whallie.csproj -c Release -p:Platform=x64 --no-restore
```

## Publish Self-Contained Portable Edition
```powershell
$portable = "dist\Portable"
if (Test-Path $portable) { Remove-Item $portable -Recurse -Force }
dotnet publish winui\Whallie.csproj -c Release -p:Platform=x64 -r win-x64 --self-contained true --no-restore -o $portable
$bin = "winui\bin\x64\Release\net10.0-windows10.0.26100.0\win-x64"
Copy-Item "$bin\App.xbf", "$bin\MainWindow.xbf", "$bin\Whallie.pri" $portable -Force
Copy-Item X:\NaroLibSpace\libmpv\libmpv-2.dll "$portable\libmpv-2.dll" -Force
New-Item -ItemType File -Force -Path "$portable\portable.flag" | Out-Null
Get-ChildItem -Path $portable -Filter *.pdb -Recurse | Remove-Item -Force
```

## Build NSIS Setup Installer
```powershell
& "X:\NaroLibSpace\NSIS\nsis-3.10\makensis.exe" installer\whallie.nsi
```
Output: `dist\Setup\Whallie-Setup.exe`

## Legacy Rust Prototype (`src\`)
The original Rust + `egui`/`wgpu` implementation remains intact in `src\` (built with `cargo +stable-x86_64-pc-windows-msvc build --release` and `CARGO_HOME`/`RUSTUP_HOME` in `X:\NaroLibSpace`). It contains the standalone WGSL Aurora FFT visualizer prototype.
