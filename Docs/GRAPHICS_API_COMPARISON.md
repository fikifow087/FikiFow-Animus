# Perbandingan Graphics API untuk Software 2D Rigging & Animation

Dokumen belajar untuk memahami perbedaan **performa**, **fitur**, dan **kompatibilitas** antara teknologi yang sedang dipakai **FIKIFOW Animus** saat ini (`OpenGL 2.0+` via `egui_glow`) dengan **OpenGL 3.0–4.6**, **DirectX 11**, dan **Vulkan**.

---

## 1. Ringkasan Cepat (Tabel Perbandingan)

| Aspek | OpenGL 2.0+ (`egui_glow` saat ini) | OpenGL 3.0 – 4.6 | DirectX 11 (DX11) | Vulkan |
|---|---|---|---|---|
| **Generasi** | Legacy (Fixed/Early Shader) | Modern Legacy | Modern (High-Level) | Next-Gen (Low-Level) |
| **Driver Overhead (Beban CPU)** | Tinggi | Sedang | Rendah–Sedang | **Sangat Rendah** |
| **Multithreading Render** | Tidak (Single-thread context) | Terbatas (Single-thread context) | Parsial (Deferred Context) | **Penuh (Multi-thread Command Buffer)** |
| **Clipping Mask (FBO + Stencil)** | Tidak ada di `egui_glow` standar | **Ada** (FBO + Stencil sejak GL 3.0) | **Ada** (RenderTarget + DepthStencil) | **Ada** (RenderPass + Stencil) |
| **Compute Shader (GPU Skinning/Physics)** | Tidak ada | Baru ada di **OpenGL 4.3+** | **Ada** (DirectCompute / CS 5.0) | **Ada** (Native Compute Pipeline) |
| **Kompatibilitas Intel HD 3000** | **Jalan** (maks GL 3.1) | GL 3.0–3.1 jalan, **4.x gagal** | Parsial (DX10.1 Feature Level) | **Tidak jalan** |
| **Kompatibilitas Intel HD 4000** | **Jalan** (maks GL 4.0) | GL 3.0–4.0 jalan, **4.3+ gagal** | **Jalan penuh** | **Tidak jalan** (Windows) |
| **Cross-Platform** | Windows, Linux, macOS (deprecated) | Windows, Linux, macOS (max 4.1) | **Windows Only** | Windows, Linux, Android (macOS via MoltenVK) |
| **Tingkat Kesulitan Kode** | Mudah (via `egui_glow`) | Sedang | Sedang | **Sangat Sulit** (manual memory & sync) |

---

## 2. Penjelasan Detail Tiap Teknologi

### A. OpenGL 2.0+ (`egui_glow` — yang dipakai Animus sekarang)
- **Cara kerja**: Menggunakan 1 shader UI sederhana untuk menggambar semua widget dan `egui::Mesh` (segitiga bertekstur).
- **Kelebihan**:
  - Jalan hampir di semua GPU dari tahun 2008 ke atas, termasuk **Intel HD 3000/4000**.
  - Sangat ringan di RAM (~54 MB pada PSD 36 MB di Animus).
- **Kekurangan**:
  - Semua kalkulasi deformasi (*Warp Deformer*, *Spline*, *Bone*) harus dihitung di **CPU** dulu, baru hasilnya dikirim ke GPU.
  - Tidak mendukung *Clipping Mask* sejati di GPU karena `egui_glow` standar tidak memakai *Stencil Buffer* atau *Framebuffer Object (FBO)* terpisah per layer.

---

### B. OpenGL 3.0 – 4.6
- **Apa yang berubah dibanding OpenGL 2.0?**
  - **OpenGL 3.0 – 3.3**: Memperkenalkan **FBO (Framebuffer Object)**, **VAO (Vertex Array Object)**, dan **Instancing**. Dengan ini, software 2D bisa membuat *Clipping Mask* sejati, *Multiply/Screen* blend mode, dan *blur* langsung di GPU.
  - **OpenGL 4.0 – 4.6**: Memperkenalkan **Tessellation** dan **Compute Shader (mulai 4.3)** — memungkinkan simulasi mesh, fisika rambut/baju, dan *skinning* ribuan vertex langsung di GPU.
- **Kekurangan**:
  - Tetap berbasis *single-threaded context* (hanya 1 thread CPU yang boleh mengirim perintah gambar ke GPU).
  - Driver OpenGL di Windows (terutama AMD/Intel lawas) kadang kurang optimal dibanding DirectX.

---

### C. DirectX 11 (DX11)
- **Kenapa banyak software kreatif Windows pakai DX11?**
  - Stabil, driver Windows sangat matang, dan API-nya bersih (punya *Vertex Shader*, *Pixel Shader*, *Compute Shader*, *RenderTarget*, *DepthStencil*).
  - Cocok untuk software 2D/3D seperti **Clip Studio Paint, Spine, Unity/Unreal legacy, dan Affinity (DX11/WARP)**.
- **Performa vs OpenGL**:
  - Umumnya lebih konsisten dan lebih rendah *CPU driver overhead*-nya di Windows dibanding OpenGL 2/3.
- **Kekurangan**:
  - **Hanya jalan di Windows** (tidak bisa langsung dipakai di Linux atau macOS).

---

### D. Vulkan (dan DirectX 12)
- **Apa bedanya dengan DX11 & OpenGL?**
  - Vulkan dan DX12 adalah API **low-level**. Driver tidak lagi menebak-nebak apa yang ingin dilakukan programmer; programmer mengatur sendiri alokasi memori VRAM, *pipeline state*, *barrier*, dan *synchronization*.
- **Performa**:
  - **CPU overhead paling rendah** dan mendukung **multi-threading penuh** (beberapa thread CPU bisa menyiapkan perintah render secara paralel).
  - Sangat terasa jika merender **puluhan ribu objek/partikel** atau animasi berat di 120+ FPS.
- **Kekurangan**:
  - **Overkill & rumit** jika ditulis manual untuk aplikasi 2D rigging sederhana.
  - **Tidak jalan di GPU lawas** (Intel HD 3000/4000 di Windows tidak punya driver Vulkan/DX12).

---

## 3. Kesimpulan Praktis untuk Belajar & Pengembangan Animus

1. **Untuk GPU Lawas (Intel HD 3000/4000)**:
   - **OpenGL 2.0/3.1 (`glow`)** adalah pilihan terbaik karena Vulkan/DX12 tidak didukung hardware tersebut.
2. **Untuk Menambah Fitur Pro (Clipping Mask, Blend Mode, GPU Skinning) Tanpa Membuang GPU Lawas**:
   - Gunakan **Custom OpenGL 3.0 / 3.3** di dalam `egui::PaintCallback` (masih tetap di dalam `glow`).
3. **Untuk Masa Depan (GPU Modern)**:
   - Di Rust, tidak perlu menulis Vulkan atau DX12 secara manual — cukup pakai **`wgpu`**, karena `wgpu` otomatis memilih **Vulkan / DX12 / Metal / DX11** sesuai OS dan GPU user.
