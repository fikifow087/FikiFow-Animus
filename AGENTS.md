# AGENTS.md — FIKIFOW Animus v0.1 Prototype

Panduan konteks proyek untuk coding AI agent agar dapat langsung melanjutkan pengembangan tanpa kehilangan konteks.

---

## 1. Ringkasan Proyek
**FIKIFOW Animus** adalah aplikasi 2D Rigging & Tweening Animation Suite berbasis Rust (`eframe` / `egui` 0.29 + `glow` OpenGL), ditujukan agar ringan di RAM dan berjalan lancar di **legacy integrated GPUs** (Intel HD Graphics 3000/4000, OpenGL 2.1/3.0+, tanpa Vulkan/DX12).

---

## 2. Build, Test, dan Toolchain (WAJIB)
Mesin Windows ini **tidak** menggunakan MSVC (`link.exe`). Selalu gunakan toolchain GNU (`MinGW-w64`):

```powershell
# Unit tests
cargo +stable-x86_64-pc-windows-gnu test

# Build release
cargo +stable-x86_64-pc-windows-gnu build --release

# Jalankan aplikasi release
.\target\release\fikifow_animus.exe
```

---

## 3. Konvensi Kode & UI
- **Penamaan internal Rust**: Bahasa Indonesia untuk variabel, fungsi, struct, dan komentar (mis. `NodeHierarki`, `ProyekAnimus`, `daftar_warp_deformer`).
- **Istilah teknis grafis/animasi**: Tetap gunakan bahasa Inggris standar (`Mesh`, `Bone`, `FK`, `IK`, `Warp Deformer`, `Spline Deformer`, `Clipping Mask`, `Dopesheet`, `Weight Paint`).
- **Seluruh teks UI**: 100% **English** (menu, tombol, label inspector, log konsol UI).
- **Judul + Summary Commit (WAJIB setiap selesai perbaikan)**: Di akhir setiap respons perbaikan/fitur, AI wajib mencantumkan blok siap-copas berisi **Judul commit** (satu baris, gaya title-case ringkas seperti riwayat commit proyek) dan **Commit summary/description** (penjelasan perubahan: akar masalah + yang diubah + berkas utama) agar user tinggal menempelkannya ke GitKraken/Git. Jangan hanya menyebut "sudah diperbaiki" tanpa blok commit ini.
- **Immutable Root Folders**: `Character`, `Bone`, dan `Warp Deformer` adalah folder root sistem — tidak boleh bisa dihapus oleh user, dan ditampilkan berwarna merah di panel Hierarchy (`src/ui/hierarki_panel.rs`).

---

## 4. Peta Arsitektur (`src/`)
- `src/main.rs` — Entry point aplikasi GUI (`eframe` + `glow`), panic hook crash log, dan mode CLI `--mcp`.
- `src/debug_log.rs` — Menulis `fikifow_animus_debug.log` & `fikifow_animus_crash_log.txt` di sebelah `.exe`.
- `src/model/`
  - `proyek.rs` — `ProyekAnimus`, penyimpanan/lookup node, state awal (`Original State`), bone, deformer.
  - `hierarki.rs` — `NodeHierarki`, `TipeNode`, `KategoriRoot`, validasi ID unik.
  - `mesh.rs` — **data-only**: `ParameterAutoMesh`, `DataMesh`, `VertexMesh`, `SegitigaMesh` (+ serde). Tidak boleh berisi algoritma meshing.
  - `meshing/` — **seluruh kalkulasi & algoritma Auto Mesh** (titik improvisasi utama, terpisah agar mudah diedit):
    - `meshing/mod.rs` — entry point `bangun_auto_mesh()` / `bangun_auto_mesh_dengan_mask()` + urutan pipeline 5 tahap.
    - `meshing/kontur.rs` — tracing siluet alpha (`MaskAlfa`): ambang alpha, dilasi elips `Outline Expand`, Marching Squares, perangkaian loop.
    - `meshing/interior.rs` — kisi heksagonal titik interior (`Mesh Density`, `Mesh Neatness`); konstanta pola ada di atas file.
    - `meshing/triangulasi.rs` — Delaunay (`delaunator`) + buang segitiga di luar kontur + Laplacian smoothing.
    - `meshing/geometri.rs` — primitif 2D: kontur persegi, resampling arc-length, point-in-polygon, jarak ke tepi, penghalusan polygon.
  - `pemilihan.rs` — kalkulasi *Pixel-Accurate Layer Picking*: titik dunia → `(u, v)` tekstur (transformasi balik, barisentrik segitiga mesh terdeformasi, grid Spline/Warp) + uji alpha piksel. Entry point `pilih_layer_di_titik()`.
  - `spasial.rs` — konversi koordinat kanvas: dunia ↔ piksel dokumen (`dunia_ke_piksel_kanvas`, `titik_di_dalam_kanvas`, `uv_kanvas`) + `PemetaanTangkapanKanvas` (piksel gambar `canvas_only` → dunia) untuk penempatan Bone/Spline Pin/Warp Deformer via MCP.
  - `gizmo.rs` — kalkulasi *Universal Transform Gizmo*: geometri handle layar (`GeometriGizmo`, `mode_di_titik`), `DragGizmo`, dan `terapkan_drag_gizmo()` untuk geser posisi X/Y/bebas & rotasi `transformasi.rotasi_derajat` (dinormalkan ke `(-180, 180]`).
  - `tulang.rs` — `DataBone`, solver FK rantai & IK 2-tulang (`hitung_fk_rantai`, `hitung_ik_dua_tulang`).
  - `deformer.rs` — `DataWarpDeformer` (2D Grid Cage FFD bilinear) & `DataSplineDeformer`.
  - `animasi.rs` — Dopesheet, keyframe, timeline playback.
- `src/importer/psd_importer.rs` — Parser `.psd` async (background thread) dengan auto-trim, downscale nearest neighbour `> 1024 px` (tanpa filter), Ignore List (Adjustment/FX/Filter), dan `terapkan_hasil_impor_psd()`.
- `src/ui/`
  - `mod.rs` — `StateAntarmuka` (alat aktif, state dialog, `perlu_reset_cache_tekstur`, log konsol F1).
  - `app.rs` — Layout utama bergaya Affinity v3 (Toolbar, Hierarchy kiri, Viewport tengah, Inspector kanan, Dopesheet bawah).
  - `viewport.rs` — Render kanvas checkerboard, rulers, sumbu tengah, tekstur GPU (`egui::Mesh` terdeformasi saat punya Mesh/Warp/Spline, atau quad 4 sudut saat statis), wireframe, Weight Paint, interaksi drag titik kontrol Warp/Spline/Bone, Universal Transform Gizmo (gambar + drag), toolbar vertikal mengambang di kiri atas Viewport, dan HUD koordinat kursor real-time (X/Y dunia, piksel kanvas, ukuran kanvas) di pojok kanan-bawah area kerja.
  - `hierarki_panel.rs` — Tree Hierarchy, visibility toggle, context menu (`Auto Mesh`, `Create Bone`, `Create Warp Deformer`, `Move Up/Down`, `Delete`).
  - `inspector_panel.rs` — Properti node/mesh/bone/warp terpilih.
  - `dopesheet_panel.rs` — Timeline & keyframe.
  - `jendela_khusus.rs` — Dialog mengambang (Import PSD async, Clipping Mask, Bind To Layer, Console F1).
- `src/preferensi/tema.rs` — Loader tema Dark/Light dari `Preferences/Themes/`.
- `src/mcp/server_mcp.rs` — Server MCP JSON-RPC 2.0 (TCP port `7420` & `--mcp` stdio) + tool spasial (`get_canvas_info`, `get_viewport_state`) dan `capture_viewport` dua mode (`full_window`, `canvas_only`).
- `src/mcp/jembatan.rs` — Jembatan GUI ↔ MCP: snapshot camera/kursor Viewport (`InfoViewportMcp`) tiap frame, permintaan screenshot lewat `ViewportCommand::Screenshot` + `Event::Screenshot`, crop kanvas, PNG Base64, dan metadata pemetaan koordinat.

---

## 5. Known Quirks & Perbaikan Penting yang Sudah Diterapkan
Jangan sampai regresi pada poin-poin berikut:
1. **Quirk `psd` crate `0.3.5` (`src/importer/psd_importer.rs`)**:
   - `layer.visible()`, `grup.visible()`, dan `layer.is_clipping_mask()` mengembalikan nilai **terbalik** — wajib dinegasikan (`!layer.visible()`, `!grup.visible()`, `!layer.is_clipping_mask()`).
   - `psd.layers()` sudah berurutan **atas-ke-bawah** (indeks `0` = layer paling atas di Photoshop). Jangan di-`.rev()`, gunakan indeks ascending (`ia.cmp(&ib)`) dan `min` untuk `indeks_teratas_grup`.
2. **Hemat RAM & Viewport Smooth (`src/ui/viewport.rs` & `psd_importer.rs`)**:
   - `DataGambarLayer.piksel_rgba` bertipe `Option<Vec<u8>>` dan **ditahan di RAM** setelah upload (tidak lagi di-`take()`): `unggah_tekstur_layer()` memakainya untuk membangun ulang tekstur saat filter Viewport berubah.
   - Filter sampling tekstur diatur `PenyaringTampilan` (`View > Smoothing`): `Off (Nearest)` = default (tanpa antialiasing), `Bilinear` = `Linear` + mipmap. Filter melekat pada tekstur egui, jadi `StateViewport.penyaring_terpasang` memicu `tekstur_cache.clear()` + upload ulang saat nilainya berubah.
   - Importer PSD memakai nearest neighbour (piksel titik tengah blok) saat downscale — jangan diganti box filter/bilinear, keputusan artist agar data sumber tidak dihaluskan.
   - `StateViewport.semua_tekstur_siap` bertindak sebagai *dirty flag* agar traversal node tidak dijalankan setiap frame saat pan/drag. Flag ini di-reset via `StateAntarmuka.perlu_reset_cache_tekstur = true` setelah impor PSD baru selesai.
3. **Warp / Spline Textured Deformation (`src/ui/viewport.rs`)**:
   - Layer yang memiliki Mesh (`peta_mesh`) atau terikat ke Warp/Spline Deformer **harus** dirender sebagai `egui::Mesh` bertekstur (`painter_kerja.add(egui::Shape::mesh(...))`), bukan `painter_kerja.image(...)`, agar gambar ikut melengkung bersama wireframe.
4. **Pemisahan Algoritma Meshing (`src/model/meshing/`)**:
   - Algoritma generate mesh **tidak boleh** ditaruh di `src/model/mesh.rs` (itu model data/serde saja). Tambah atau ubah perilaku meshing di submodul `meshing/` yang sesuai, lalu daftarkan tahapnya di `meshing/mod.rs`.
   - Submodul `meshing` bekerja pada `[f32; 2]`/indeks, bukan `VertexMesh`, agar algoritma bisa diganti tanpa mengubah format `.animus_rig`.
5. **Drag Titik Kontrol Responsif (`src/ui/viewport.rs`)**:
   - Gunakan `primary_pressed()` + radius `18 px` (pilih kandidat terdekat) + update selama `primary_down()` memakai `latest_pos()`, bukan `drag_started_by` / `respon_vp.dragged()`.
   - Input pointer dibaca **sekali** di awal frame (sebelum render) agar gizmo, drag titik kontrol, dan pixel picking konsisten.
6. **Universal Transform Gizmo (`src/model/gizmo.rs` + `src/ui/viewport.rs`)**:
   - Hit-test handle gizmo (pusat → panah X → panah Y → cincin rotasi) dijalankan **sebelum** pixel picking; bila gizmo menang, drag Warp/Spline/Bone & seleksi layer dilewati (`state_vp.drag_gizmo.is_none()`).
   - Ukuran handle konstan di layar (`PANJANG_SUMBU_GIZMO`, `RADIUS_CINCIN_GIZMO`), sedangkan perhitungan posisi memakai koordinat dunia; drag selalu dihitung dari kondisi awal (`DragGizmo`) agar tidak snap.
   - `transformasi.rotasi_derajat` **wajib** diterapkan di renderer (quad statis + `hitung_posisi_vertex` mesh/grid) dan di `pemilihan::posisi_lokal_ke_dunia`, supaya gambar, wireframe, dan hasil klik selalu sinkron.
- Gambar gizmo **wajib** disaring lewat `saring_gizmo_aktif(state_ui.tampilkan_gizmo_transform, ...)`; jangan memanggil `gambar_gizmo_transform` dengan info hasil hitung ulang tanpa cek flag (bug: toggle toolbar / `Q` tidak menyembunyikan gizmo). Toggle saat drag juga mereset `StateViewport.drag_gizmo`.
7. **Ruler, Z-Order Overlay & Warna Status (`src/ui/viewport.rs`, `src/preferensi/tema.rs`)**:
   - Ruler **wajib adaptif**: `hitung_langkah_ruler(zoom, SPASI_MIN_LABEL_RULER)` memberi langkah `1/2/5 × 10^n` dengan jarak label di layar >= 64 px, tick minor = mayor/5. Jangan kembali ke rentang/langkah hardcoded (bug: label menumpuk `-12001001000...` dan tick berhenti di tengah ruler).
   - Angka ruler memakai **koordinat dokumen** (0 = pojok kiri-atas kanvas) lewat `dokumen_ke_layar`/`layar_ke_dokumen`; kanvas 4000×4096 → ruler 0..4000 / 0..4096, angka ruler kiri diputar -90° via `egui::epaint::TextShape::with_angle`.
   - `Area` overlay Viewport (toolbar gizmo, chip Canvas) **jangan** memakai `Order::Foreground`: window Preferences/Console/Import PSD adalah `Order::Middle`, jadi overlay akan menutupinya. Biarkan default `Middle`.
   - Warna badge status (`MCP :port`, `Unsaved*`, `Saved`) diambil dari method tema `warna_status_mcp()`, `warna_status_belum_disimpan()`, `warna_status_tersimpan()` — jangan hardcode warna terang karena tidak terbaca di tema Light.
8. **Koordinat Kursor & Tangkapan MCP (`src/ui/viewport.rs`, `src/mcp/jembatan.rs`)**:
   - HUD koordinat memakai font monospace. `X`/`Y` = koordinat dunia (pusat kanvas = 0,0), `Px` = piksel dokumen (0 = pojok kiri-atas, sama dengan ruler). Jangan mencampur dua origin ini.
   - `JembatanMcp::tangani_frame()` **wajib** dipanggil sebelum guard `ProyekAnimus` dikunci di `AplikasiAnimus::update`, dan `capture_viewport` ditangani `tangkap_sebelum_guard()` **sebelum** `proyek.lock()` di listener TCP. GUI mengunci proyek setiap frame, jadi menunggu screenshot sambil memegang guard = deadlock.
   - `egui` 0.29: `ViewportCommand::Screenshot` tidak membawa `UserData`; hasilnya datang sebagai `egui::Event::Screenshot` satu frame kemudian (eframe glow & wgpu mendukungnya).
   - `canvas_only` memotong irisan `rect_kanvas ∩ rect_kerja`, menyembunyikan overlay mengambang via `StateViewport.sembunyikan_overlay_mcp`, dan menghitung `PemetaanTangkapanKanvas` dari camera yang dibekukan saat permintaan dibuat (`skala = zoom × pixels_per_point`). Piksel gambar (0,0) = `asal_dunia`, jadi jangan memakai `zoom` frame berikutnya.

---

## 6. Status Terakhir (Per 2026-12-03)
- `cargo +stable-x86_64-pc-windows-gnu test`: **79 passed, 0 failed** (termasuk gizmo, pixel picking, meshing, keybind, ruler adaptif/koordinat dokumen, warna status tema, konversi koordinat kanvas, pemetaan `canvas_only`, dan serialisasi JSON info spasial MCP).
- `cargo +stable-x86_64-pc-windows-gnu build --release`: sukses (`target\release\fikifow_animus.exe`, ~15 MB).
- Fitur inti v0.1 Prototype (PSD Importer hemat RAM + urutan layer sesuai Photoshop, Viewport bebas lag, Textured Warp Mesh + drag titik kontrol responsif, Hierarchy kontras tinggi + root folder merah, FK/IK Bone, Dopesheet, MCP port 7420) sudah terimplementasi dan terkompilasi.
- Perbaikan terakhir: ruler adaptif bergaya Affinity (koordinat dokumen, label anti-tumpuk, angka ruler kiri), badge status MCP/Unsaved sadar tema Light, dan overlay toolbar Viewport tidak lagi menutupi window mengambang.
- Fitur terakhir: HUD koordinat kursor real-time di Viewport (X/Y dunia, piksel kanvas, ukuran kanvas) + MCP `get_canvas_info` / `get_viewport_state` dan `capture_viewport` dua mode (`full_window`, `canvas_only`) dengan metadata pemetaan piksel → dunia untuk penempatan Bone/Spline Pin/Warp Deformer.
