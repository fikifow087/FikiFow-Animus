use serde::{Deserialize, Serialize};

/// Tipe kurva Bezier pada Warp Deformer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipeBezier {
    RetainControlStructure,
    Smooth,
}

impl TipeBezier {
    pub fn nama_tampilan(&self) -> &'static str {
        match self {
            TipeBezier::RetainControlStructure => "Retain Control structure",
            TipeBezier::Smooth => "Smooth",
        }
    }
}

/// Warp Deformer (2D Grid Cage FFD) sesuai Section 7.1 PRD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataWarpDeformer {
    pub id_unik: String,
    pub parent_deformer: Option<String>,
    pub opasitas_persen: f32,
    pub multiply_color: [f32; 4],
    pub screen_color: [f32; 4],
    pub warp_division_w: usize,
    pub warp_division_h: usize,
    pub bezier_division_w: usize,
    pub bezier_division_h: usize,
    pub bezier_type: TipeBezier,
    pub auto_update_original_shape: bool,
    pub posisi_pusat: [f32; 2],
    pub lebar: f32,
    pub tinggi: f32,
    /// Titik kontrol kisi (grid) ukuran (warp_division_w + 1) * (warp_division_h + 1).
    pub titik_kontrol: Vec<[f32; 2]>,
    pub titik_kontrol_awal: Vec<[f32; 2]>,
    /// Daftar ID layer target yang terikat (untuk Bind To Layer & Boilerplate Rig Template).
    pub daftar_layer_terikat: Vec<String>,
}

impl DataWarpDeformer {
    pub fn baru(
        id_unik: String,
        posisi_pusat: [f32; 2],
        lebar: f32,
        tinggi: f32,
        div_w: usize,
        div_h: usize,
    ) -> Self {
        let dw = div_w.clamp(1, 8);
        let dh = div_h.clamp(1, 8);
        let titik_kontrol = Self::bangkitkan_grid(posisi_pusat, lebar, tinggi, dw, dh);
        Self {
            id_unik,
            parent_deformer: None,
            opasitas_persen: 100.0,
            multiply_color: [1.0, 1.0, 1.0, 1.0],
            screen_color: [0.0, 0.0, 0.0, 0.0],
            warp_division_w: dw,
            warp_division_h: dh,
            bezier_division_w: dw,
            bezier_division_h: dh,
            bezier_type: TipeBezier::RetainControlStructure,
            auto_update_original_shape: false,
            posisi_pusat,
            lebar: lebar.max(20.0),
            tinggi: tinggi.max(20.0),
            titik_kontrol_awal: titik_kontrol.clone(),
            titik_kontrol,
            daftar_layer_terikat: Vec::new(),
        }
    }

    pub fn bangkitkan_grid(
        pusat: [f32; 2],
        lebar: f32,
        tinggi: f32,
        div_w: usize,
        div_h: usize,
    ) -> Vec<[f32; 2]> {
        let mut hasil = Vec::with_capacity((div_w + 1) * (div_h + 1));
        let setengah_w = lebar * 0.5;
        let setengah_h = tinggi * 0.5;
        for iy in 0..=div_h {
            let fy = iy as f32 / div_h as f32;
            for ix in 0..=div_w {
                let fx = ix as f32 / div_w as f32;
                hasil.push([
                    pusat[0] - setengah_w + fx * lebar,
                    pusat[1] - setengah_h + fy * tinggi,
                ]);
            }
        }
        hasil
    }

    /// Tombol `Reset bezier controllers` pada Inspector.
    pub fn reset_bezier_controllers(&mut self) {
        self.titik_kontrol = Self::bangkitkan_grid(
            self.posisi_pusat,
            self.lebar,
            self.tinggi,
            self.warp_division_w,
            self.warp_division_h,
        );
        if self.auto_update_original_shape {
            self.titik_kontrol_awal = self.titik_kontrol.clone();
        }
    }

    pub fn simpan_state_awal(&mut self) {
        self.titik_kontrol_awal = self.titik_kontrol.clone();
    }

    pub fn kembalikan_ke_state_awal(&mut self) {
        if self.titik_kontrol_awal.len() == self.titik_kontrol.len() {
            self.titik_kontrol = self.titik_kontrol_awal.clone();
        }
    }

    /// Mengubah jumlah divisi grid sambil mereset titik kontrol secara bersih.
    pub fn atur_divisi(&mut self, div_w: usize, div_h: usize) {
        self.warp_division_w = div_w.clamp(1, 8);
        self.warp_division_h = div_h.clamp(1, 8);
        self.titik_kontrol = Self::bangkitkan_grid(
            self.posisi_pusat,
            self.lebar,
            self.tinggi,
            self.warp_division_w,
            self.warp_division_h,
        );
        self.titik_kontrol_awal = self.titik_kontrol.clone();
    }

    /// Mendeformasi sebuah titik dunia `(x, y)` menggunakan interpolasi bilinear pada sel grid FFD.
    pub fn deformasi_titik(&self, titik: [f32; 2]) -> [f32; 2] {
        let min_x = self.posisi_pusat[0] - self.lebar * 0.5;
        let min_y = self.posisi_pusat[1] - self.tinggi * 0.5;
        let u = ((titik[0] - min_x) / self.lebar.max(1.0)).clamp(0.0, 1.0);
        let v = ((titik[1] - min_y) / self.tinggi.max(1.0)).clamp(0.0, 1.0);

        let cols = self.warp_division_w + 1;
        let fx = u * self.warp_division_w as f32;
        let fy = v * self.warp_division_h as f32;

        let ix = (fx.floor() as usize).min(self.warp_division_w - 1);
        let iy = (fy.floor() as usize).min(self.warp_division_h - 1);
        let tx = fx - ix as f32;
        let ty = fy - iy as f32;

        let idx00 = iy * cols + ix;
        let idx10 = iy * cols + (ix + 1);
        let idx01 = (iy + 1) * cols + ix;
        let idx11 = (iy + 1) * cols + (ix + 1);

        if idx11 >= self.titik_kontrol.len() {
            return titik;
        }

        let p00 = self.titik_kontrol[idx00];
        let p10 = self.titik_kontrol[idx10];
        let p01 = self.titik_kontrol[idx01];
        let p11 = self.titik_kontrol[idx11];

        let atas_x = p00[0] * (1.0 - tx) + p10[0] * tx;
        let atas_y = p00[1] * (1.0 - tx) + p10[1] * tx;
        let bawah_x = p01[0] * (1.0 - tx) + p11[0] * tx;
        let bawah_y = p01[1] * (1.0 - tx) + p11[1] * tx;

        [
            atas_x * (1.0 - ty) + bawah_x * ty,
            atas_y * (1.0 - ty) + bawah_y * ty,
        ]
    }
}

/// Satu Pin kontrol pada Spline Mesh Deformer (`Spline Deformer Pin 1..N`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinSpline {
    pub id_unik: String,
    pub posisi_awal: [f32; 2],
    pub posisi_saat_ini: [f32; 2],
}

/// Spline Mesh Deformer (Curve-Based Deformation) sesuai Section 7.2 PRD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSplineDeformer {
    pub id_layer_mesh: String,
    pub daftar_pin: Vec<PinSpline>,
}

impl DataSplineDeformer {
    pub fn baru(id_layer_mesh: String) -> Self {
        Self {
            id_layer_mesh,
            daftar_pin: Vec::new(),
        }
    }

    pub fn simpan_state_awal(&mut self) {
        for pin in &mut self.daftar_pin {
            pin.posisi_awal = pin.posisi_saat_ini;
        }
    }

    pub fn kembalikan_ke_state_awal(&mut self) {
        for pin in &mut self.daftar_pin {
            pin.posisi_saat_ini = pin.posisi_awal;
        }
    }

    /// Menghitung deformasi kurva sebagai medan pergeseran (displacement field) pin.
    ///
    /// Selama pin belum digeser (`posisi_saat_ini == posisi_awal`), hasilnya identik
    /// dengan `titik_awal` sehingga bentuk mesh & tekstur tetap utuh saat pin baru
    /// ditambahkan. Pergeseran tiap pin disebar ke vertex di sekitarnya memakai bobot
    /// jarak terhadap segmen kurva, jadi area jauh tetap mempertahankan bentuk aslinya.
    pub fn deformasi_titik_spline(&self, titik_awal: [f32; 2]) -> [f32; 2] {
        if self.daftar_pin.len() < 2 {
            return titik_awal;
        }

        let mut total_bobot = 0.0f32;
        let mut geser_total = [0.0f32, 0.0f32];

        for i in 0..(self.daftar_pin.len() - 1) {
            let pin_a = &self.daftar_pin[i];
            let pin_b = &self.daftar_pin[i + 1];
            let ab = [
                pin_b.posisi_awal[0] - pin_a.posisi_awal[0],
                pin_b.posisi_awal[1] - pin_a.posisi_awal[1],
            ];
            let panjang_sq = ab[0] * ab[0] + ab[1] * ab[1];
            if panjang_sq < 1e-4 {
                continue;
            }

            // Proyeksi ortogonal titik ke segmen kurva awal
            let ap = [
                titik_awal[0] - pin_a.posisi_awal[0],
                titik_awal[1] - pin_a.posisi_awal[1],
            ];
            let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / panjang_sq).clamp(0.0, 1.0);
            let proyeksi = [
                pin_a.posisi_awal[0] + t * ab[0],
                pin_a.posisi_awal[1] + t * ab[1],
            ];
            let dx = titik_awal[0] - proyeksi[0];
            let dy = titik_awal[1] - proyeksi[1];
            let jarak = (dx * dx + dy * dy).sqrt();

            // Bobot lokal: 1 di atas kurva dan menghilang di luar radius pengaruh segmen
            let radius = (panjang_sq.sqrt() * 0.75).max(8.0);
            let rasio = jarak / radius;
            let bobot = 1.0 / (1.0 + rasio * rasio).powi(2);
            if bobot <= 1e-4 {
                continue;
            }

            // Pergeseran pin pada titik proyeksi (interpolasi linear sepanjang segmen)
            let geser_a = [
                pin_a.posisi_saat_ini[0] - pin_a.posisi_awal[0],
                pin_a.posisi_saat_ini[1] - pin_a.posisi_awal[1],
            ];
            let geser_b = [
                pin_b.posisi_saat_ini[0] - pin_b.posisi_awal[0],
                pin_b.posisi_saat_ini[1] - pin_b.posisi_awal[1],
            ];
            geser_total[0] += bobot * (geser_a[0] + t * (geser_b[0] - geser_a[0]));
            geser_total[1] += bobot * (geser_a[1] + t * (geser_b[1] - geser_a[1]));
            total_bobot += bobot;
        }

        if total_bobot <= 1e-4 {
            return titik_awal;
        }

        // Normalisasi hanya saat bobot menumpuk (area dekat beberapa segmen) agar area
        // jauh tetap memakai bobot kecilnya sendiri dan tidak ikut bergeser penuh.
        let skala = if total_bobot > 1.0 {
            1.0 / total_bobot
        } else {
            1.0
        };

        [
            titik_awal[0] + geser_total[0] * skala,
            titik_awal[1] + geser_total[1] * skala,
        ]
    }
}
