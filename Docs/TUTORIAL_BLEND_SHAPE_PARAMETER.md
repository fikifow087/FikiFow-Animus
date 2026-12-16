# Tutorial & Panduan Setup — Blend Shape Parameter

Panduan langkah demi langkah untuk memahami dan menggunakan sistem **Blend Shape Parameter** (gabungan **Shape Keys + Drivers** ala Blender dan **1D/2D Parameter** ala Live2D) di **FIKIFOW Animus**.

---

## 1. Konsep Dasar (Wajib Tahu Sebelum Mulai)

1. **`Original State` adalah Titik Nol (`0`)**:
   - Semua Blend Shape bekerja dengan menghitung **selisih (delta)** dari `Original State`.
   - Sebelum membuat Blend Shape, pastikan pose dasar karakter (posisi Layer, vertex Mesh, Bone, dan Warp Deformer) sudah benar, lalu klik **`Update As Original State`** di panel Inspector jika Anda baru mengubah pose dasar.
2. **Additive Blending (Tidak Saling Menimpa)**:
   - Anda bisa mengaktifkan beberapa parameter sekaligus (misal `Mouth Smile = 0.8` + `Mouth Open = 1.0`).
   - Hasil akhir adalah: `Original State + Delta(Param 1) + Delta(Param 2) + ...`.
3. **Apa saja yang bisa di-Bind ke Parameter?**
   - **Layer:** Posisi (`X, Y`), Rotasi, Skala, dan Opacity.
   - **Mesh Vertices:** Perubahan posisi vertex dari `Vertex God`.
   - **Bone:** Posisi pangkal, Rotasi (`True Rotation`), dan Panjang Bone.
   - **Warp Deformer:** Perubahan posisi titik-titik grid FFD.

---

## 2. Membuka & Setup Multi-Monitor

1. Klik tombol **`Parameters (F2)`** di kanan atas Top Toolbar (atau menu **`View > Blend Shape Parameters (F2)`**, atau tekan tombol **`F2`**).
2. Secara default, jendela **Blend Shape Parameters** terbuka sebagai **OS Window terpisah** (*Separate Window*).
   - **Dual Monitor:** Seret jendela ini ke monitor kedua Anda, lalu maksimalkan atau atur ukurannya sesuka hati.
   - **Single Monitor:** Klik **`Dock Inside App`** di pojok kanan atas jendela jika ingin menaruhnya sebagai jendela mengambang di dalam aplikasi utama.

---

## 3. Mengatur Bento Grid Dashboard (`Edit Grid`)

Jendela parameter menggunakan **Continuous Proportional Bento Grid** yang ukurannya otomatis menyesuaikan lebar/tinggi jendela:

1. Klik tombol **`Edit Grid`** di bar atas untuk masuk ke mode penyuntingan layout.
2. **Mengubah Ukuran Sel:** Arahkan kursor ke garis pemisah biru (vertikal) atau oranye (horizontal), lalu **klik-tahan dan geser** (*drag*).
3. **Memecah / Menggabung Sel:**
   - Klik badge sel (misal `A1`, `B1`, `A2`) untuk memilih sel.
   - Klik **`Split V`** (pecah kiri/kanan) atau **`Split H`** (pecah atas/bawah).
   - Klik **`Merge`** untuk menggabungkan sel terpilih ke sel tetangganya.
4. **Mengubah Tipe Isi Sel:** Di sebelah badge sel, pilih tipe isi dari dropdown:
   - **`1D Sliders`**: Daftar seluruh parameter 1D.
   - **`2D Pad`**: Kotak grid 2D (misal `3x3` untuk vokal mulut `I - NEUTRAL - U / E - A - O`).
   - **`Bindings`**: Inspector untuk merekam pose, bind target, dan mengatur Driver.
5. Setelah selesai menata layout, klik **`Done Grid`** agar splitter terkunci dan aman saat menggeser slider.

---

## 4. Tutorial Step-by-Step: Membuat Parameter 1D (Contoh: `Mouth Smile`)

1. Ketik `Mouth Smile` di kotak **`New:`**, lalu klik **`+ 1D Slider`**.
2. Di sel **`1D Sliders`**, akan muncul slider `Mouth Smile` dengan 3 titik key (`0.0`, `0.5`, `1.0`).
3. **Klik titik key paling kanan (`1.0`)** pada garis slider (titik akan menyala biru).
4. *(Opsional)* Di panel Hierarchy/Viewport utama, pilih Layer/Bone/Warp yang ingin diikat, lalu di sel **`Bindings`** klik **`+ Bind '<nama>'`**.
   - Jika daftar `Bound Targets` dibiarkan kosong, sistem otomatis merekam **semua** objek yang berubah dari `Original State`.
5. Sekarang di **Viewport utama**, edit ekspresi tersenyum (misal geser vertex bibir pakai **Vertex God**, atau tarik **Warp Deformer**, atau putar **Bone**).
6. Kembali ke jendela Parameter, klik **`Capture Current Pose to Key`** di sel **`Bindings`**.
   - Titik key `1.0` pada slider kini berubah menjadi **hijau** (artinya pose sudah terekam!).
7. Coba geser-geser slider `Mouth Smile` dari `0.0` ke `1.0` — karakter akan beranimasi secara mulus secara *real-time*!

---

## 5. Tutorial Step-by-Step: Membuat Parameter 2D Grid (Contoh: `Mouth Vowel 3x3`)

1. Ketik `Mouth Vowel` di kotak **`New:`**, lalu klik **`+ 2D Grid (3x3)`**.
2. Di sel **`2D Pad`**, muncul kotak grid `3x3` dengan label `I`, `NEUTRAL`, `U`, `E`, `A`, `O`.
3. **Klik titik `A`** (bawah tengah) pada grid 2D (titik menyala biru dan dot merah pindah ke `A`).
4. Edit bentuk mulut huruf **`A`** di Viewport utama.
5. Klik **`Capture Current Pose to Key`** di sel **`Bindings`**.
6. Ulangi langkah 3–5 untuk titik **`I`**, **`U`**, **`E`**, **`O`**.
7. Sekarang geser dot merah di dalam kotak **2D Pad** — keempat sudut/titik terdekat akan berinterpolasi (*bilinear*) secara mulus!

---

## 6. Tutorial Step-by-Step: Menambahkan Driver (Ala Blender)

Ingin parameter `Cheek Puff` otomatis aktif setiap kali `Mouth Smile` digeser?

1. Buat parameter 1D baru bernama `Cheek Puff` dan rekam pose-nya di key `1.0`.
2. Klik nama `Cheek Puff` agar terpilih di sel **`Bindings`**.
3. Centang **`Enable Driver (Blender-Style)`**.
4. Atur:
   - **Source:** `Mouth Smile`
   - **Axis:** `X`
   - **Mult:** `0.5` (artinya saat `Mouth Smile = 1.0`, `Cheek Puff` otomatis menjadi `0.5`)
   - **Offset:** `0.0`
   - **Curve:** `Linear` (atau `EaseInOut` / `Clamp 0..1`).

---

## 7. Menganimasikan Parameter di Dopesheet

1. Pindah ke **`Animating`** Mode di Top Toolbar.
2. Geser playhead di **Dopesheet** ke frame yang diinginkan (misal frame `0`).
3. Atur nilai slider/2D Pad, lalu klik tombol **`Key`** (untuk 1D) atau **`Key XY`** (untuk 2D) di sebelah nama parameter.
4. Pindah ke frame `30`, ubah nilai parameter, lalu klik **`Key`** lagi.
5. Tekan **`▶ Play`** di Dopesheet — seluruh perubahan Blend Shape akan diputar otomatis!
