# MinImage — Photographic Darkroom Native DX12 Image Viewer & Offline AI Studio

**MinImage** is a pure Rust native Windows 11 image viewer, batch compressor, lossless privacy scrubber, and offline DirectML AI studio — built with **Iced 0.14 + wgpu 27 (DirectX 12)**, zero WebView2, and zero Node.js.

## Highlights

- **Sub-15 ms Multi-Format Decoding (42 Formats / 21 Camera RAWs)**
  - SIMD-accelerated `zune-jpeg`, `zune-png`, `libwebp`, `jxl-oxide`, `resvg`, hardware-accelerated Windows WIC for **HEIC/AVIF**, PackBits RLE fast preview + layer toggle for **PSD/PSB**, and 2-stage progressive **Camera RAW** (`ARW`, `CR2`, `CR3`, `NEF`, `DNG`, `RAF`, `ORF`, `RW2`, `PEF`, `SRW`, and 11 more).
  - Full Stage-2 RAW demosaic using D65 `rawler` color matrices, optical active-area crop, per-channel black/white levels, and GPU/CPU parity.
- **Photographic Darkroom Native DX12 Viewport (120 FPS)**
  - Sequoia tactile frosted-glass SDF overlays in **Darkroom** (`#121215`) and **Warm Gallery Light** (`#F6F5F3`) modes, Catmull-Rom bicubic zoom, HiDPI-aware `SpringCamera`, Split Compare curtain (`\`), and real-time **Linear-light 9-parameter Develop** (`Exposure`, `Contrast`, `Highlights`, `Shadows`, `Temperature`, `Tint`, `Saturation`, `Vibrance`, `Vignette`) with sRGB clipping warning (`J`) and GPU/CPU Histogram.
- **100% Offline AI Studio (ONNX Runtime + DirectML GPU)**
  - **AI Cutout (Remove BG):** `U²-Net Lite`, `Silueta`, `ISNet Pro` with 4 backdrops (*Transparent*, *Solid* swatches, *Studio*, *AI Bokeh*), *Hair Edge*, *Edge Shift*, and *Color Decontamination*.
  - **AI Sharpen & 2×/4× Super-Resolution:** `Real-ESRGAN x4v3` overlap-tiled inference with memory ceiling guards + instant Rayon optical unsharp mask.
  - Cryptographically pinned **SHA-256 verification** for official catalog downloads plus air-gapped local `.onnx` import.
- **Rayon Parallel Batch Lab & Lossless Privacy Shield**
  - Multi-threaded batch conversion to **WebP, AVIF, JPEG, PNG** with Full RAW Stage-2 demosaic, optional metadata preservation (EXIF + ICC with orientation reset), lossless mode, recursive folder scan, and live split compression preview.
  - Lossless EXIF / GPS / XMP / IPTC / comment scrubber preserving ICC profiles & Adobe `APP14` color transforms, plus 1-click **Copy Clean (0 EXIF)** and **Save Clean PNG (0 EXIF)**.
- **Windows 11 Native Integration & Pure Rust SFX Installer**
  - Official HKCU `Capabilities` & `OpenWithProgids` for all 42 formats, Windows Explorer context menus (*Open with MinImage*, *Browse Folder in MinImage*), Single-Instance Named Pipe (`Local\`), Instant-Wake **System Tray** (resets to Home & frees photo RAM on close), full **Vietnamese / English** UI, and zero-UAC self-extracting LZMA2 installer (`crates/minimage-installer`).

## Download & Install

Download the standalone Windows 11 x64 installer (`MinImage_<version>_x64-setup.exe`) and verify against `SHA256SUMS.txt` from [GitHub Releases](https://github.com/pqminh-4/MinImage/releases/latest).

## Build from Source

### Prerequisites
- Windows 10/11 x64 with DirectX 12 GPU
- Rust toolchain (`rustup` stable MSVC)

### Commands
```powershell
# Run clippy & unit/regression tests (core + app + installer)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --nocapture

# Build optimized native DX12 binary
cargo build --release -p minimage-app

# Package Pure Rust SFX installer, latest.json & SHA256SUMS.txt -> dist-installer\
.\scripts\build-installer.ps1
```

## Workspace Structure

- `crates/minimage-core` — Decoders (RAW/HEIC/AVIF/PSD/JXL/SVG/raster), `wgpu` DX12 compute shaders, Rayon Batch Lab, Lossless Privacy Scrubber, SQLite Thumbnail & LRU Frame caches, ONNX DirectML AI runtime, Windows shell/registry integration, and OTA updater.
- `crates/minimage-app` — Iced 0.14 native UI, custom WGSL Photographic Darkroom viewport shader, HiDPI `SpringCamera`, System Tray, Command Palette, VI/EN i18n.
- `crates/minimage-installer` — Pure Rust LZMA2 self-extracting zero-UAC user-level installer & uninstaller with graceful `--quit` shutdown, disk-space validation, and clean 42-extension unregistration.
