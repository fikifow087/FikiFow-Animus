# PRD: Switchable Graphics API in Preferences (FIKIFOW Animus)

> **Catatan untuk AI Agent**: Sebelum mulai coding, baca `AGENTS.md` dan `SYSTEM_REQUIREMENTS.md` terlebih dahulu untuk memahami konvensi penamaan, arsitektur `src/`, dan toolchain wajib (`cargo +stable-x86_64-pc-windows-gnu`).

---

## 1. Tujuan Fitur
Menambahkan opsi **Graphics API** yang dapat dipilih user melalui menu **Preferences** agar FIKIFOW Animus dapat berjalan optimal baik di GPU lawas (*legacy*) maupun GPU modern:
- **OpenGL** (`2.0`) — Default / Legacy-safe (`eframe::Renderer::Glow`)
- **DirectX** (`12.0`) — Windows modern (`eframe::Renderer::Wgpu` + `Backends::DX12`)
- **Vulkan** (`1.1`, `1.2`) — GPU menengah/lama dengan dukungan Vulkan 1.1/1.2 (`eframe::Renderer::Wgpu` + `Backends::VULKAN`)

---

## 2. UI & UX Specification (100% English UI)
Di dalam jendela/panel **Preferences**:
1. **Dropdown 1 — `Graphics API`**:
   - `OpenGL`
   - `DirectX`
   - `Vulkan`
2. **Dropdown 2 — Version (dinamis sesuai pilihan di atas)**:
   - Jika `OpenGL` dipilih → tampilkan: `2.0`
   - Jika `DirectX` dipilih → tampilkan: `12.0`
   - Jika `Vulkan` dipilih → tampilkan: `1.1`, `1.2`
3. **Peringatan Restart**:
   - Tampilkan teks informasi: *"Restart required to apply Graphics API changes."*
   - Perubahan langsung disimpan ke file konfigurasi lokal (mis. `Preferences/settings.json`), dan diterapkan saat aplikasi dibuka kembali.

---

## 3. Arsitektur & Implementasi Teknis

### A. `Cargo.toml`
- Aktifkan feature `glow` dan `wgpu` sekaligus pada `eframe` 0.29:
  ```toml
  eframe = { version = "0.29", default-features = false, features = ["glow", "wgpu", "default_fonts", "persistence"] }
  ```

### B. Model Konfigurasi (`src/preferensi/`)
- Buat struct konfigurasi (mis. `KonfigurasiGrafis` / `PreferensiAplikasi`) dengan `serde::{Serialize, Deserialize}`:
  - `api_grafis`: enum `ApiGrafis { OpenGL, DirectX, Vulkan }` (default: `OpenGL`)
  - `versi_api`: `String` (default: `"2.0"`, atau `"12.0"` untuk DirectX, `"1.1"` / `"1.2"` untuk Vulkan)
- Simpan dan muat dari `Preferences/settings.json`.

### C. Startup Renderer (`src/main.rs`)
- Baca `Preferences/settings.json` **sebelum** memanggil `eframe::run_native(...)`.
- Pilih `NativeOptions`:
  - `ApiGrafis::OpenGL` → `renderer: eframe::Renderer::Glow`
  - `ApiGrafis::DirectX` → `renderer: eframe::Renderer::Wgpu` dengan `wgpu_options` memakai `wgpu::Backends::DX12`
  - `ApiGrafis::Vulkan` → `renderer: eframe::Renderer::Wgpu` dengan `wgpu_options` memakai `wgpu::Backends::VULKAN` (kompatibel dengan Vulkan 1.1 & 1.2)
- Catat pilihan aktif ke `fikifow_animus_debug.log` saat startup.

### D. UI Preferences (`src/ui/`)
- Tambahkan akses **Preferences** di menu bar (mis. `File` atau `Edit` -> `Preferences...`).
- Render jendela mengambang Preferences berisi dropdown `Graphics API` dan sub-dropdown versi sesuai Section 2.

---

## 4. Kriteria Selesai (Acceptance Criteria)
- [ ] `cargo +stable-x86_64-pc-windows-gnu test` lulus tanpa error.
- [ ] `cargo +stable-x86_64-pc-windows-gnu build --release` sukses.
- [ ] User dapat memilih `OpenGL (2.0)`, `DirectX (12.0)`, atau `Vulkan (1.1 / 1.2)` di Preferences.
- [ ] Pilihan tersimpan di `Preferences/settings.json` dan aktif setelah aplikasi di-restart.
- [ ] Seluruh teks UI berbahasa Inggris dan kode internal Rust mengikuti konvensi Bahasa Indonesia di `AGENTS.md`.
