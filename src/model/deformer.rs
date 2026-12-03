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

fn bawaan_lebar_pengaruh() -> f32 {
    200.0
}

fn bawaan_kekerasan() -> f32 {
    0.5
}

/// Jumlah sub-segmen Catmull-Rom per rentang pin saat menyampel kurva halus.
pub const SUBDIVISI_KURVA_SPLINE: usize = 20;

/// Spline Mesh Deformer (Curve-Based Deformation) sesuai Section 7.2 PRD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSplineDeformer {
    pub id_layer_mesh: String,
    pub daftar_pin: Vec<PinSpline>,
    /// `Deform Path Width` (Live2D): lebar total area pengaruh kurva dalam piksel dunia.
    #[serde(default = "bawaan_lebar_pengaruh")]
    pub lebar_pengaruh: f32,
    /// `Deform Path Hardness` 0.0..=1.0: porsi area dalam yang bergerak penuh,
    /// sebelum bobot meluruh mulus ke tepi [`Self::lebar_pengaruh`].
    #[serde(default = "bawaan_kekerasan")]
    pub kekerasan: f32,
}

impl DataSplineDeformer {
    pub fn baru(id_layer_mesh: String) -> Self {
        Self {
            id_layer_mesh,
            daftar_pin: Vec::new(),
            lebar_pengaruh: bawaan_lebar_pengaruh(),
            kekerasan: bawaan_kekerasan(),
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

    /// Polyline halus (Catmull-Rom) dari posisi pin **awal** — kurva referensi $C_0$.
    pub fn polyline_awal(&self) -> Vec<[f32; 2]> {
        let titik: Vec<[f32; 2]> = self.daftar_pin.iter().map(|p| p.posisi_awal).collect();
        sampel_kurva_catmull_rom(&titik, SUBDIVISI_KURVA_SPLINE)
    }

    /// Polyline halus (Catmull-Rom) dari posisi pin **saat ini** — kurva deformasi $C_1$.
    pub fn polyline_saat_ini(&self) -> Vec<[f32; 2]> {
        let titik: Vec<[f32; 2]> = self
            .daftar_pin
            .iter()
            .map(|p| p.posisi_saat_ini)
            .collect();
        sampel_kurva_catmull_rom(&titik, SUBDIVISI_KURVA_SPLINE)
    }

    /// Menyiapkan $C_0$ & $C_1$ sekali untuk banyak vertex (dipakai renderer).
    pub fn siapkan_deformasi(&self) -> Option<SplineSiap> {
        if self.daftar_pin.len() < 2 {
            return None;
        }
        let awal = KurvaSampel::baru(self.polyline_awal());
        if awal.total < 1e-4 {
            return None;
        }
        Some(SplineSiap {
            awal,
            kini: KurvaSampel::baru(self.polyline_saat_ini()),
            lebar_pengaruh: self.lebar_pengaruh,
            kekerasan: self.kekerasan,
        })
    }

    /// Mendeformasi satu titik dari kurva awal ke kurva saat ini memakai
    /// *local tangent/normal frame skinning* (rotasi normal ikut orientasi kurva).
    ///
    /// Selama `posisi_saat_ini` semua pin sama dengan `posisi_awal`, $C_1 == C_0$
    /// sehingga hasilnya identik dengan `titik_awal` (mesh tidak berubah).
    pub fn deformasi_titik_spline(&self, titik_awal: [f32; 2]) -> [f32; 2] {
        match self.siapkan_deformasi() {
            Some(siap) => siap.deformasi(titik_awal),
            None => titik_awal,
        }
    }
}

/// Kurva yang sudah disampel: titik-titik polyline + panjang busur kumulatif.
pub struct KurvaSampel {
    titik: Vec<[f32; 2]>,
    kumulatif: Vec<f32>,
    total: f32,
}

impl KurvaSampel {
    fn baru(titik: Vec<[f32; 2]>) -> Self {
        let mut kumulatif = Vec::with_capacity(titik.len());
        let mut total = 0.0f32;
        for (i, p) in titik.iter().enumerate() {
            if i > 0 {
                let q = titik[i - 1];
                let dx = p[0] - q[0];
                let dy = p[1] - q[1];
                total += (dx * dx + dy * dy).sqrt();
            }
            kumulatif.push(total);
        }
        Self {
            titik,
            kumulatif,
            total,
        }
    }

    fn segmen(&self, i: usize) -> ([f32; 2], [f32; 2], f32) {
        let a = self.titik[i];
        let b = self.titik[i + 1];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let panjang = (dx * dx + dy * dy).sqrt();
        let tangen = if panjang > 1e-6 {
            [dx / panjang, dy / panjang]
        } else {
            [1.0, 0.0]
        };
        (a, tangen, panjang)
    }

    /// Proyeksi terdekat sebuah titik ke polyline → `(posisi, tangen satuan, s ternormalisasi)`.
    fn proyeksi(&self, titik: [f32; 2]) -> ([f32; 2], [f32; 2], f32) {
        if self.titik.len() < 2 || self.total < 1e-6 {
            let pos = self.titik.first().copied().unwrap_or(titik);
            return (pos, [1.0, 0.0], 0.0);
        }

        let mut terbaik = (f32::INFINITY, [0.0f32; 2], [1.0f32, 0.0], 0.0f32);
        for i in 0..(self.titik.len() - 1) {
            let (a, tangen, panjang) = self.segmen(i);
            let ap = [titik[0] - a[0], titik[1] - a[1]];
            let t = if panjang > 1e-6 {
                ((ap[0] * tangen[0] + ap[1] * tangen[1]) / panjang).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pos = [a[0] + tangen[0] * panjang * t, a[1] + tangen[1] * panjang * t];
            let jarak_sq = (titik[0] - pos[0]).powi(2) + (titik[1] - pos[1]).powi(2);
            if jarak_sq < terbaik.0 {
                let s = ((self.kumulatif[i] + panjang * t) / self.total).clamp(0.0, 1.0);
                terbaik = (jarak_sq, pos, tangen, s);
            }
        }
        (terbaik.1, terbaik.2, terbaik.3)
    }

    /// Posisi & tangen satuan pada parameter panjang busur ternormalisasi `s`.
    fn evaluasi(&self, s: f32) -> ([f32; 2], [f32; 2]) {
        if self.titik.len() < 2 || self.total < 1e-6 {
            let pos = self.titik.first().copied().unwrap_or([0.0, 0.0]);
            return (pos, [1.0, 0.0]);
        }

        let target = s.clamp(0.0, 1.0) * self.total;
        let mut indeks = self.titik.len() - 2;
        for i in 0..(self.titik.len() - 1) {
            if target <= self.kumulatif[i + 1] + 1e-6 {
                indeks = i;
                break;
            }
        }
        let (a, tangen, panjang) = self.segmen(indeks);
        let t = if panjang > 1e-6 {
            ((target - self.kumulatif[indeks]) / panjang).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            [a[0] + tangen[0] * panjang * t, a[1] + tangen[1] * panjang * t],
            tangen,
        )
    }
}

/// Kurva $C_0$/$C_1$ yang siap dipakai berulang untuk mendeformasi banyak vertex.
pub struct SplineSiap {
    awal: KurvaSampel,
    kini: KurvaSampel,
    lebar_pengaruh: f32,
    kekerasan: f32,
}

impl SplineSiap {
    /// Lihat [`DataSplineDeformer::deformasi_titik_spline`].
    pub fn deformasi(&self, titik_awal: [f32; 2]) -> [f32; 2] {
        let (pos0, tan0, s) = self.awal.proyeksi(titik_awal);
        let normal0 = [-tan0[1], tan0[0]];
        let dx = titik_awal[0] - pos0[0];
        let dy = titik_awal[1] - pos0[1];
        // Offset tegak lurus bertanda + sisa offset tangensial (titik di luar ujung kurva).
        let d = dx * normal0[0] + dy * normal0[1];
        let u = dx * tan0[0] + dy * tan0[1];
        let r = (d * d + u * u).sqrt();

        let radius = (self.lebar_pengaruh * 0.5).max(1.0);
        if r >= radius {
            return titik_awal;
        }

        let inti = self.kekerasan.clamp(0.0, 1.0) * radius;
        let bobot = if r <= inti {
            1.0
        } else {
            let jangkauan = radius - inti;
            if jangkauan <= 1e-5 {
                0.0
            } else {
                let t = ((r - inti) / jangkauan).clamp(0.0, 1.0);
                1.0 - (t * t * (3.0 - 2.0 * t))
            }
        };
        if bobot <= 1e-5 {
            return titik_awal;
        }

        let (pos1, tan1) = self.kini.evaluasi(s);
        let normal1 = [-tan1[1], tan1[0]];
        let penuh = [
            pos1[0] + d * normal1[0] + u * tan1[0],
            pos1[1] + d * normal1[1] + u * tan1[1],
        ];

        [
            titik_awal[0] + (penuh[0] - titik_awal[0]) * bobot,
            titik_awal[1] + (penuh[1] - titik_awal[1]) * bobot,
        ]
    }
}

/// Satu evaluasi kurva Catmull-Rom (uniform, dengan *phantom endpoints* di pemanggil).
fn catmull_rom(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let mut hasil = [0.0f32; 2];
    for k in 0..2 {
        hasil[k] = 0.5
            * (2.0 * p1[k]
                + (-p0[k] + p2[k]) * t
                + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t2
                + (-p0[k] + 3.0 * p1[k] - 3.0 * p2[k] + p3[k]) * t3);
    }
    hasil
}

/// Menyampel polyline mulus Catmull-Rom yang melewati setiap titik pin.
///
/// Titik phantom di ujung pertama/terakhir menjaga kurva tetap mulus sampai pin terakhir.
pub fn sampel_kurva_catmull_rom(titik_pin: &[[f32; 2]], subdivisi: usize) -> Vec<[f32; 2]> {
    if titik_pin.is_empty() {
        return Vec::new();
    }
    if titik_pin.len() == 1 {
        return vec![titik_pin[0]];
    }

    let sub = subdivisi.max(2);
    let n = titik_pin.len();
    let mut hasil = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..(n - 1) {
        let p1 = titik_pin[i];
        let p2 = titik_pin[i + 1];
        let p0 = if i == 0 {
            [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1]]
        } else {
            titik_pin[i - 1]
        };
        let p3 = if i + 2 < n {
            titik_pin[i + 2]
        } else {
            [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1]]
        };
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            hasil.push(catmull_rom(p0, p1, p2, p3, t));
        }
    }
    hasil.push(titik_pin[n - 1]);
    hasil
}

#[cfg(test)]
mod uji_kurva_spline {
    use super::*;

    fn pin(posisi: [f32; 2]) -> PinSpline {
        PinSpline {
            id_unik: format!("pin-{}-{}", posisi[0], posisi[1]),
            posisi_awal: posisi,
            posisi_saat_ini: posisi,
        }
    }

    fn dekat(a: [f32; 2], b: [f32; 2], toleransi: f32) -> bool {
        (a[0] - b[0]).abs() <= toleransi && (a[1] - b[1]).abs() <= toleransi
    }

    #[test]
    fn uji_identitas_saat_pin_tidak_digeser() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![pin([0.0, 0.0]), pin([0.0, 100.0]), pin([0.0, 200.0])];

        for titik in [
            [0.0f32, 0.0f32],
            [0.0, 100.0],
            [-20.0, 50.0],
            [20.0, 150.0],
            [0.0, 260.0],
            [80.0, -40.0],
        ] {
            let hasil = spline.deformasi_titik_spline(titik);
            assert!(
                dekat(hasil, titik, 1e-3),
                "kurva diam harus identitas: {titik:?} -> {hasil:?}"
            );
        }
    }

    #[test]
    fn uji_rotasi_normal_mencegah_melipat() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![pin([0.0, 0.0]), pin([0.0, 100.0])];
        spline.lebar_pengaruh = 200.0;
        spline.kekerasan = 0.5;
        // Ujung kurva digeser ke samping: (0, 100) -> (100, 100).
        spline.daftar_pin[1].posisi_saat_ini = [100.0, 100.0];

        let kiri = spline.deformasi_titik_spline([-20.0, 100.0]);
        let kanan = spline.deformasi_titik_spline([20.0, 100.0]);

        // Frame normal ikut berputar ±45°: sisi kiri naik, sisi kanan turun.
        assert!(
            kiri[0] < 100.0 && kiri[1] > 100.0,
            "sisi kiri harus ikut memutar mengikuti kurva baru: {kiri:?}"
        );
        assert!(
            kanan[0] > 100.0 && kanan[1] < 100.0,
            "sisi kanan harus ikut memutar mengikuti kurva baru: {kanan:?}"
        );

        // Tanpa rotasi frame, kedua sisi akan bertumpuk (collapse). Jarak harus terjaga.
        let jarak = ((kanan[0] - kiri[0]).powi(2) + (kanan[1] - kiri[1]).powi(2)).sqrt();
        assert!(
            (jarak - 40.0).abs() < 2.0,
            "lebar kurva harus terjaga (tanpa self-intersect), dapat {jarak}"
        );
        // Dan keduanya tidak melipat ke sisi yang sama.
        assert!(
            (kanan[0] - kiri[0]) * (kanan[1] - kiri[1]) < 0.0,
            "kedua sisi tidak boleh melipat ke arah yang sama: {kiri:?} / {kanan:?}"
        );
    }

    #[test]
    fn uji_reposisi_pin_tanpa_deformasi() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![
            pin([0.0, 0.0]),
            pin([40.0, 80.0]),
            pin([0.0, 200.0]),
        ];

        let titik_uji = [
            [0.0f32, 0.0f32],
            [40.0, 80.0],
            [-30.0, 120.0],
            [30.0, 60.0],
        ];
        let hasil_awal: Vec<[f32; 2]> = titik_uji
            .iter()
            .map(|t| spline.deformasi_titik_spline(*t))
            .collect();

        // Ctrl + Left Drag: posisi_awal & posisi_saat_ini pin bergeser bersama.
        let delta = [37.0f32, -12.0];
        for pin in &mut spline.daftar_pin {
            pin.posisi_awal = [pin.posisi_awal[0] + delta[0], pin.posisi_awal[1] + delta[1]];
            pin.posisi_saat_ini = [
                pin.posisi_saat_ini[0] + delta[0],
                pin.posisi_saat_ini[1] + delta[1],
            ];
        }

        for (i, titik) in titik_uji.iter().enumerate() {
            let hasil = spline.deformasi_titik_spline(*titik);
            assert!(
                dekat(hasil, *titik, 1e-3),
                "reposisi pin tidak boleh mendeformasi mesh: {titik:?} -> {hasil:?}"
            );
            assert!(
                dekat(hasil, hasil_awal[i], 1e-3),
                "hasil harus sama seperti sebelum pin dipindah"
            );
        }
    }

    #[test]
    fn uji_kompatibilitas_json_lama_tanpa_parameter_kurva() {
        let json = r#"{"id_layer_mesh":"Hair Base","daftar_pin":[{"id_unik":"Spline Deformer Pin 1","posisi_awal":[0.0,0.0],"posisi_saat_ini":[0.0,0.0]}]}"#;
        let spline: DataSplineDeformer =
            serde_json::from_str(json).expect("JSON .animus_rig lama harus tetap terbaca");
        assert!((spline.lebar_pengaruh - 200.0).abs() < 1e-6);
        assert!((spline.kekerasan - 0.5).abs() < 1e-6);
        assert_eq!(spline.daftar_pin.len(), 1);
    }
}
