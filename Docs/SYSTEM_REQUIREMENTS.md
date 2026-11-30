# FIKIFOW Animus v0.1 Prototype — System Requirements

**FIKIFOW Animus** adalah aplikasi 2D Rigging & Tweening Animation Suite berbasis **Rust (`eframe` / `egui` 0.29 + `glow` OpenGL)** yang dirancang khusus agar ringan di RAM dan tetap berjalan lancar pada GPU lama (*legacy integrated GPUs*).

---

## 1. End-User Runtime Requirements (Untuk Menjalankan Software)

| Komponen | Minimum | Rekomendasi |
|---|---|---|
| **Operating System** | Windows 10 (64-bit) / Windows 7 SP1 (64-bit) | Windows 10 / 11 (64-bit) |
| **Processor (CPU)** | Dual-Core x86_64 (Intel Core i3 Gen 2 / AMD setara) | Quad-Core x86_64 (Intel Core i5 Gen 4+ / Ryzen) |
| **Memory (RAM)** | **512 MB** bebas (saat idle ~110 MB dengan PSD karakter 36 MB) | **2 GB+** bebas (untuk PSD multi-karakter / kanvas besar) |
| **Graphics (GPU)** | **Intel HD Graphics 3000 / 4000** atau GPU dengan dukungan **OpenGL 2.1 / 3.0+** | GPU dengan dukungan **OpenGL 3.3 / 4.0+** |
| **Display** | 1280 × 720 px | 1920 × 1080 px |
| **Storage (Disk)** | **~15 MB** untuk binary release (`fikifow_animus.exe`) + ruang file proyek/PSD | **100 MB+** SSD |
| **Runtime Tambahan** | Tidak memerlukan .NET, JVM, atau Visual C++ Redistributable (kompilasi `x86_64-pc-windows-gnu` statis) | — |

### Catatan Arsitektur GPU & Memori
- **Backend Grafis**: Menggunakan OpenGL (`glow` via `eframe` 0.29), **bukan** Vulkan atau DirectX 12, sehingga kompatibel dengan driver Intel HD lawas.
- **Manajemen Memori PSD**:
  - Setiap layer PSD di-*auto-trim* ke *bounding box* piksel non-transparan dan otomatis di-*downscale* dengan **nearest neighbour** (tanpa filter) jika melebihi `1024 px` (`BATAS_MAKS_TEKSTUR_PX`).
  - Buffer piksel CPU (`piksel_rgba`) ditahan setelah upload ke VRAM agar tekstur bisa dibangun ulang saat filter Viewport diganti (`View > Smoothing`: `Off (Nearest)` default, `Bilinear`). Konsekuensinya RAM sesi lebih besar dari sebelumnya (~110 MB pada file PSD 36 MB).
  - *Dirty flag* pada Viewport mencegah traversal ulang tree node setiap frame saat tidak ada tekstur baru.

### Port & File Output Lokal
- **MCP Server (Opsional / Headless / Live)**: TCP Port `7420` (localhost) atau mode `--mcp` (stdio JSON-RPC 2.0).
- **Log & Crash Diagnostics** (otomatis dibuat di sebelah `.exe`):
  - `fikifow_animus_debug.log`
  - `fikifow_animus_crash_log.txt`
- **Konfigurasi Tema**: `Preferences/Themes/dark_theme.json` & `light_theme.json`.

---

## 2. Developer Build Requirements (Untuk Compile dari Source)

Jika ingin meng-compile ulang dari source code (`Cargo.toml`):

| Kebutuhan | Versi / Detail |
|---|---|
| **Rust Toolchain** | `stable-x86_64-pc-windows-gnu` |
| **C/Linker Toolchain** | **MinGW-w64** (`gcc.exe`, mis. di `C:\Tools\mingw64\bin`) — proyek ini tidak memakai `msvc` (`link.exe`) |
| **RAM saat Compile** | Minimal 4 GB (disarankan 8 GB untuk `--release` LTO/optimisasi) |
| **Disk saat Build** | ~1.5–2 GB untuk folder `target/` dan cache crate Cargo |
| **Dependensi Utama (`Cargo.toml`)** | `eframe` 0.29 (`glow`, `default_fonts`, `persistence`), `egui` 0.29, `psd` 0.3, `image` 0.25 (`png`), `delaunator` 1.0, `serde` / `serde_json` 1.0, `rfd` 0.15, `rand` 0.8, `chrono` 0.4, `glam` 0.29 |

### Perintah Build & Test
```powershell
# Jalankan unit test
cargo +stable-x86_64-pc-windows-gnu test

# Build release (menghasilkan target\release\fikifow_animus.exe)
cargo +stable-x86_64-pc-windows-gnu build --release

# Jalankan aplikasi
.\target\release\fikifow_animus.exe
```

---

## 3. Teknologi Grafis, Drawback OpenGL Saat Ini, & Rekomendasi Upgrade

### A. Teknologi Grafis yang Digunakan Saat Ini
- **Renderer**: `eframe::Renderer::Glow` (`egui_glow` 0.29.1 di atas crate `glow`).
- **Versi OpenGL Minimum**: **OpenGL 2.0+** (diverifikasi langsung di `egui_glow`: menolak context OpenGL 1.1 software renderer dan otomatis menyesuaikan versi GLSL via `ShaderVersion::get(&gl)` sesuai kemampuan driver GPU, misalnya OpenGL 2.1 / 3.0 / 3.1 pada **Intel HD Graphics 3000**, atau OpenGL 4.0 pada **Intel HD Graphics 4000**).
- **Alasan Pemilihan**: Maksimal kompatibel dengan laptop/PC lawas (*legacy integrated GPUs*) tanpa membutuhkan driver Vulkan atau DirectX 12.

### B. Drawback (Kekurangan) OpenGL 2.0+ / `egui_glow` Saat Ini
1. **Deformasi Vertex Masih Diproses di CPU**:
   - Seluruh perhitungan *Warp Deformer* (bilinear FFD), *Spline Deformer*, dan *Bone Skinning* dihitung di CPU setiap frame, lalu hasilnya dikirim ulang ke GPU sebagai `egui::Mesh`. Pada ratusan layer dengan mesh rapat, ini bisa menjadi *bottleneck* CPU.
2. **Belum Ada Clipping Mask & Blend Mode GPU Sejati**:
   - `egui_glow` standar hanya menyediakan satu shader UI dengan *alpha blending* biasa. *Clipping Mask* sejati, *Multiply/Screen Color* per-deformer, atau efek *blur/glow* membutuhkan **Framebuffer Object (FBO)** dan **Stencil Buffer** tersendiri (fitur OpenGL 3.0+).
3. **Tidak Ada Compute Shader / Modern GPU Instancing**:
   - OpenGL 2.0–3.1 tidak memiliki *Compute Shader* (baru hadir di OpenGL 4.3) maupun *SSBO*, sehingga tidak bisa melakukan simulasi fisika/rigging kompleks secara paralel di GPU.
4. **Dukungan Jangka Panjang OS**:
   - macOS sudah men-*deprecate* OpenGL (berhenti di 4.1), dan vendor GPU modern lebih memprioritaskan optimasi driver Vulkan / DirectX 12 / Metal.

### C. Teknologi yang Lebih Baik (Rekomendasi Arsitektur ke Depan)
1. **Upgrade Jangka Pendek (Tetap Ringan & Kompatibel GPU Lawas): Custom OpenGL 3.0 / 3.3 Renderer via `egui::PaintCallback`**
   - Tetap memakai `eframe` + `glow`, tetapi viewport kanvas memakai shader & FBO custom di dalam `PaintCallback`:
     - **FBO + Stencil Buffer**: *Clipping Mask* dan *Multiply/Screen* blend mode berjalan 100% akurat di GPU.
     - **Vertex Shader Skinning/Warp**: Perhitungan matriks Bone/Warp dipindah ke GPU sehingga CPU hampir nol beban saat playback 60 FPS.
     - Tetap jalan di Intel HD 3000 (OpenGL 3.1) dan HD 4000 (OpenGL 4.0).
2. **Upgrade Jangka Panjang (Performa Maksimal & Cross-Platform Modern): `wgpu` (`eframe::Renderer::Wgpu`)**
   - `wgpu` berjalan di atas **Vulkan / DirectX 12 / Metal** (dengan fallback DX11/GLES).
   - Mendukung *Compute Shader* untuk deformasi ribuan vertex/bone di GPU, *Render Pass* & *Stencil* modern, dan performa optimal di GPU modern.
   - **Catatan**: GPU sangat lawas seperti Intel HD 3000 tidak mendukung Vulkan/DX12, sehingga arsitektur terbaik untuk rilis produksi adalah **Dual-Backend** (`wgpu` sebagai default untuk GPU modern + `glow` OpenGL 3.0/2.1 sebagai *Legacy Mode*).

