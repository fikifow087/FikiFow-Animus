# PRD — Blend Shape Parameter (Shape Keys + Drivers + 2D Parameter Grid)

> **Status:** Draft / Living Document (terbuka untuk revisi & penambahan ide)  
> **Target Aplikasi:** FIKIFOW Animus (`eframe` / `egui` 0.29)

---

## 1. Visi & Tujuan
Menggabungkan fleksibilitas **Shape Keys + Drivers** (ala Blender) dengan kemudahan **1D/2D Parameter Binding** (ala Live2D), dalam sebuah **Multi-Monitor Bento Dashboard** yang dapat dibuka di jendela OS terpisah (*separate window*).

Pengguna dapat menaruh jendela **Blend Shape Parameter** di monitor kedua untuk mengatur, memodifikasi, dan menguji ekspresi/pose karakter secara *real-time* sambil tetap menjaga Viewport utama di monitor pertama tetap bersih dan luas.

---

## 2. Placement & Multi-Monitor Architecture

### 2.1 Titik Masuk UI (Placement)
- **Top Toolbar:** Tombol toggle **`Parameters`** (kapsul/ikon) di toolbar atas (berdekatan dengan `Rigging | Animating` atau di sisi kanan dekat `Console (F1)`), sehingga dapat dibuka kapan saja baik di mode `Rigging` maupun `Animating`.
- **Menu Bar:** `View > Blend Shape Parameters` (dengan shortcut, misal `F2`).

### 2.2 Separate OS Window (`egui` Multi-Viewport)
- Menggunakan `egui::Context::show_viewport_deferred` / `show_viewport_immediate` agar jendela **Blend Shape Parameter** benar-benar berupa **OS window terpisah** yang dapat diseret bebas ke monitor lain.
- Berbagi state `ProyekAnimus` secara langsung (*shared state* 60fps tanpa IPC/network overhead).
- Mendukung opsi **Dock / Pop-out** jika pengguna sedang bekerja di satu layar.

---

## 3. Sistem Parameter & Data Model (Blender + Live2D)

### 3.1 Tipe Parameter
1. **1D Slider Parameter**
   - Contoh: `Mouth Smile`, `Mouth Sorrow`, `Mouth Angry`, `Eye Blink L`.
   - Rentang nilai kustom (default `0.0 .. 1.0` atau `-1.0 .. 1.0`).
   - Memiliki daftar **Key Stops** (misal `[0.0, 0.5, 1.0]`).
2. **2D Grid Parameter (2D Pad)**
   - Contoh: `Mouth Vowel` (`I - NEUTRAL - U` / `E - A - O`), `Head Angle XY`.
   - Sumbu `X` dan `Y` dengan grid titik kontrol (misal `3x3`, atau kustom `NxM`).
   - Evaluasi menggunakan **Bilinear Interpolation** antar 4 titik sudut grid terdekat.

### 3.2 Multi-Target Binding
Satu parameter (atau titik pada 2D grid) dapat merekam perubahan (*delta*) ke berbagai tipe target secara bersamaan:
- **Layer (`NodeHierarki`):** `posisi` `[dx, dy]`, `rotasi_derajat`, `skala`, `opasitas`.
- **Mesh Vertices (`DataMesh`):** delta posisi `[dx, dy]` per indeks vertex (disimpan *sparse* hanya untuk vertex yang berubah dari `Original State`).
- **Bone (`DataBone`):** `posisi`, `rotasi_derajat`, `panjang` (additive terhadap pose FK/IK).
- **Warp Deformer (`DataWarpDeformer`):** delta posisi titik-titik grid FFD `[dx, dy]`.
- **Spline Pin (`DataSplineDeformer`):** *(opsional/fase lanjutan)* delta posisi pin spline.

### 3.3 Evaluasi & Additive Blending
- Basis `0` (netral) seluruh parameter mengacu pada **`Original State`** proyek.
- Evaluasi menggunakan **Additive Delta** agar beberapa parameter yang memengaruhi target/vertex yang sama dapat digabung tanpa saling menimpa:
  $$\text{Hasil Akhir} = \text{Original State} + \sum_{p \in \text{Parameters}} \Delta_p(\text{nilai}_p)$$

### 3.4 Driver System (Blender-Style)
- Sebuah parameter dapat memiliki **Driver** yang nilainya digerakkan otomatis oleh parameter lain atau properti rig (misal: `Cheek Puff = Mouth Smile * 0.5`, atau `Hair Sway` mengikuti `Head Turn X` dengan kurva *easing* / ekspresi sederhana).

---

## 4. UI Layout Engine: Continuous Proportional Bento Grid

Mengadopsi prototipe `continuous_proportional_bento_grid_simulator.html` ke dalam renderer `egui`:

- **Koordinat Proporsional (`x%, y%, w%, h%` dalam `0.0..1.0`):**
  - Seluruh sel bento berbentuk siku-siku 90° dan skalanya menyesuaikan ukuran window secara otomatis (aman saat dipindah antar monitor dengan resolusi/DPI berbeda).
- **Dua Mode Interaksi Window:**
  1. **Use / Play Mode (Default):** Splitter dan junction node dikunci/disembunyikan agar pengguna bebas menggeser slider 1D & dot 2D Pad tanpa tidak sengaja mengubah layout.
  2. **Edit Grid Mode (Toggle):** Memunculkan splitter vertikal/horizontal, junction node 4-arah, *magnetic snap guides*, serta aksi **Split / Merge Cell** untuk menyusun dashboard parameter per karakter.
- **Tipe Isi Sel Bento:**
  - **1D Parameter Group:** Daftar slider 1D + titik key stops.
  - **2D Parameter Pad:** Kotak grid interaktif `3x3` (atau `NxM`) dengan label di tiap titik.
  - **Active Bindings / Inspector Mini:** Daftar target (Layer, Vertices, Bone, Warp Deformer) yang terikat pada parameter aktif.
- **Persistensi Layout:** Layout Bento disimpan per proyek (`.animus_rig`) dan/atau sebagai preset di `Preferences/`.

---

## 5. Workflow Perekaman Pose (Keying)

1. Pengguna memilih titik key pada slider 1D (misal `1.0`) atau titik di 2D Pad (misal `A`) di window **Blend Shape Parameter**.
2. Titik & sel tersebut masuk status **Active Key Recording** (indikator visual menyala).
3. Pengguna memodifikasi karakter di Viewport utama (geser vertex dengan **Vertex God**, putar **Bone**, tarik **Warp Deformer**, atau ubah transformasi **Layer**).
4. Perubahan dihitung sebagai delta terhadap `Original State` dan direkam ke titik key yang sedang aktif (mendukung mode **Auto-Record** maupun tombol manual **Update Key**).
5. **Integrasi Dopesheet (`Animating Mode`):** Nilai parameter (`1D` / `2D X,Y`) dapat di-keyframe langsung di Dopesheet sebagai track animasi tersendiri.

---

## 6. Rencana Bertahap (Milestones)

- **Fase 1 — Fondasi Data & Evaluasi Additive:**
  - Struct `ParameterBlendShape` (1D & 2D), `BindingTarget` (Layer, Vertex, Bone, Warp), penyimpanan delta sparse, dan fungsi evaluasi additive dari `Original State`.
- **Fase 2 — Separate OS Window & Kontrol Dasar:**
  - Tombol `Parameters` di Top Toolbar + menu `View`, membuka OS window terpisah (`egui` multi-viewport) berisi daftar slider 1D, 2D Pad, dan tombol Record/Update Key.
- **Fase 3 — Continuous Proportional Bento Grid di `egui`:**
  - Porting logika Bento Grid (proporsional `0.0..1.0`, splitter, junction node, magnetic snap, Split/Merge cell, Use Mode vs Edit Grid Mode).
- **Fase 4 — Driver & Integrasi Dopesheet:**
  - Sistem Driver antar-parameter + track animasi Parameter di Dopesheet.

---

## 7. Catatan Ide & Perubahan (Changelog)
- *2026-12-17:* Inisiasi PRD awal berdasarkan konsep gabungan Blender Shape Keys/Drivers + Live2D 1D/2D Parameters, multi-monitor separate window, dan prototipe Bento Grid HTML.
