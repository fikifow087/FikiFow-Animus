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
        let pin_awal: Vec<[f32; 2]> = self.daftar_pin.iter().map(|p| p.posisi_awal).collect();
        let awal = KurvaSampel::baru(&pin_awal, SUBDIVISI_KURVA_SPLINE);
        if awal.total < 1e-4 {
            return None;
        }
        let pin_kini: Vec<[f32; 2]> = self
            .daftar_pin
            .iter()
            .map(|p| p.posisi_saat_ini)
            .collect();
        // Kurva diam total (tidak ada pin yang bergeser): mesh harus identitas
        // eksak, bukan hasil pembulatan evaluasi kurva. Ini bukan gate per-pin;
        // segmen yang tidak berubah tetap diam karena $C_1 == C_0$ di sana.
        let statis = self.daftar_pin.iter().all(|p| {
            (p.posisi_saat_ini[0] - p.posisi_awal[0]).abs() <= 1e-6
                && (p.posisi_saat_ini[1] - p.posisi_awal[1]).abs() <= 1e-6
        });
        Some(SplineSiap {
            awal,
            kini: KurvaSampel::baru(&pin_kini, SUBDIVISI_KURVA_SPLINE),
            statis,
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

    /// Menggeser satu pin aktif sebesar `delta` sambil menarik pin tetangga di
    /// dalam radius `Deform Path Width` secara elastis (*soft-pin propagation*).
    ///
    /// Bobot mengikuti `Deform Path Hardness`: pin di dalam lingkaran hardness
    /// ikut bergeser penuh, lalu bobot meluruh mulus sampai `0.0` di tepi radius.
    /// Hanya `posisi_saat_ini` yang berubah, sehingga mesh terdeformasi dari
    /// bentuk awalnya (bukan ikut bergeser kaku).
    pub fn geser_pin_dengan_pengaruh(&mut self, indeks_pin_aktif: usize, delta: [f32; 2]) {
        let jumlah_pin = self.daftar_pin.len();
        if jumlah_pin == 0 || indeks_pin_aktif >= jumlah_pin {
            return;
        }
        if delta[0] == 0.0 && delta[1] == 0.0 {
            return;
        }
        let radius = (self.lebar_pengaruh * 0.5).max(1.0);
        let pusat = self.daftar_pin[indeks_pin_aktif].posisi_saat_ini;
        let posisi: Vec<[f32; 2]> = self
            .daftar_pin
            .iter()
            .map(|p| p.posisi_saat_ini)
            .collect();
        for (i, pin) in self.daftar_pin.iter_mut().enumerate() {
            let bobot = if i == indeks_pin_aktif {
                1.0
            } else {
                let dx = posisi[i][0] - pusat[0];
                let dy = posisi[i][1] - pusat[1];
                bobot_jangkauan((dx * dx + dy * dy).sqrt(), radius, self.kekerasan)
            };
            if bobot > 1e-5 {
                pin.posisi_saat_ini = [
                    posisi[i][0] + delta[0] * bobot,
                    posisi[i][1] + delta[1] * bobot,
                ];
            }
        }
    }
}

/// Jumlah pass penghalusan medan tangen/normal (filter Laplacian 1-2-1).
const PASS_PENGHALUSAN_NORMAL: usize = 3;

/// Batas aman offset sisi cekung terhadap radius kelengkungan kurva kini.
const BATAS_KOMPRESI_DALAM: f32 = 0.85;

/// Satu titik sampel kurva beserta letak parametriknya pada rentang pin.
#[derive(Debug, Clone, Copy)]
struct SampelKurva {
    posisi: [f32; 2],
    /// Indeks rentang pin (`0..=jumlah_pin - 2`) tempat sampel ini berada.
    seg_idx: usize,
    /// Parameter lokal di dalam rentang pin tersebut (`0.0..=1.0`).
    t_seg: f32,
}

/// Hasil proyeksi sebuah titik ke kurva awal $C_0$.
struct ProyeksiKurva {
    /// Titik terdekat pada polyline $C_0$.
    posisi: [f32; 2],
    /// Indeks segmen polyline (sub-sampel Catmull-Rom) tempat proyeksi berada.
    segmen: usize,
    /// Parameter lokal di dalam segmen polyline tersebut (`0.0..=1.0`).
    t: f32,
    /// Indeks rentang pin tempat proyeksi berada.
    seg_pin: usize,
    /// Parameter lokal di dalam rentang pin tersebut (`0.0..=1.0`).
    t_pin: f32,
}

fn satuan(v: [f32; 2]) -> [f32; 2] {
    let panjang = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if panjang > 1e-6 {
        [v[0] / panjang, v[1] / panjang]
    } else {
        [1.0, 0.0]
    }
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Bobot radial: `1.0` di dalam inti hardness, lalu meluruh *smoothstep*
/// mulus sampai `0.0` tepat di tepi `radius`.
fn bobot_jangkauan(r: f32, radius: f32, kekerasan: f32) -> f32 {
    let inti = kekerasan.clamp(0.0, 1.0) * radius;
    if r <= inti {
        return 1.0;
    }
    let jangkauan = radius - inti;
    if jangkauan <= 1e-5 {
        return 0.0;
    }
    let t = ((r - inti) / jangkauan).clamp(0.0, 1.0);
    1.0 - (t * t * (3.0 - 2.0 * t))
}

/// Empat titik kontrol Catmull-Rom untuk rentang pin `i -> i+1`
/// (titik phantom di ujung menjaga kurva tetap mulus sampai pin terakhir).
fn segmen_catmull_rom(
    titik_pin: &[[f32; 2]],
    i: usize,
) -> ([f32; 2], [f32; 2], [f32; 2], [f32; 2]) {
    let n = titik_pin.len();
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
    (p0, p1, p2, p3)
}

/// Menyampel polyline mulus Catmull-Rom lengkap dengan indeks rentang pin
/// (`seg_idx`) dan parameter lokal rentang pin (`t_seg`) tiap titik sampel.
fn sampel_kurva_terindeks(titik_pin: &[[f32; 2]], subdivisi: usize) -> Vec<SampelKurva> {
    if titik_pin.is_empty() {
        return Vec::new();
    }
    if titik_pin.len() == 1 {
        return vec![SampelKurva {
            posisi: titik_pin[0],
            seg_idx: 0,
            t_seg: 0.0,
        }];
    }

    let sub = subdivisi.max(2);
    let n = titik_pin.len();
    let mut hasil = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..(n - 1) {
        let (p0, p1, p2, p3) = segmen_catmull_rom(titik_pin, i);
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            hasil.push(SampelKurva {
                posisi: catmull_rom(p0, p1, p2, p3, t),
                seg_idx: i,
                t_seg: t,
            });
        }
    }
    hasil.push(SampelKurva {
        posisi: titik_pin[n - 1],
        seg_idx: n - 2,
        t_seg: 1.0,
    });
    hasil
}

/// Tangen mentah tiap sampel dari beda titik pusatnya.
fn tangen_mentah(titik: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = titik.len();
    let mut hasil = Vec::with_capacity(n);
    for i in 0..n {
        let a = titik[i.saturating_sub(1)];
        let b = titik[(i + 1).min(n.saturating_sub(1))];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let panjang = (dx * dx + dy * dy).sqrt();
        hasil.push(if panjang > 1e-6 {
            [dx / panjang, dy / panjang]
        } else {
            [1.0, 0.0]
        });
    }
    hasil
}

/// Satu pass Laplacian `N'ᵢ = normalize(0.25·Nᵢ₋₁ + 0.50·Nᵢ + 0.25·Nᵢ₊₁)`;
/// titik ujung hanya dinormalisasi.
fn haluskan_medan(medan: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = medan.len();
    if n < 3 {
        return medan.iter().map(|v| satuan(*v)).collect();
    }
    let mut hasil = Vec::with_capacity(n);
    for i in 0..n {
        if i == 0 || i == n - 1 {
            hasil.push(satuan(medan[i]));
            continue;
        }
        hasil.push(satuan([
            0.25 * medan[i - 1][0] + 0.5 * medan[i][0] + 0.25 * medan[i + 1][0],
            0.25 * medan[i - 1][1] + 0.5 * medan[i][1] + 0.25 * medan[i + 1][1],
        ]));
    }
    hasil
}

/// Lengkung bertanda (`dθ/ds`) tiap sampel. Positif berarti pusat lengkung
/// berada di sisi `+normal`, yaitu sisi cekung kurva.
fn lengkung_bertanda(tangen: &[[f32; 2]], panjang_segmen: &[f32]) -> Vec<f32> {
    let n = tangen.len();
    let mut hasil = vec![0.0f32; n];
    if n < 3 || panjang_segmen.len() < 2 {
        return hasil;
    }
    for i in 0..n {
        let i0 = i.saturating_sub(1);
        let i1 = (i + 1).min(n - 1);
        if i1 == i0 {
            continue;
        }
        let mut panjang_busur = 0.0f32;
        for k in i0..i1 {
            panjang_busur += panjang_segmen[k];
        }
        if panjang_busur <= 1e-6 {
            continue;
        }
        let dt = [
            tangen[i1][0] - tangen[i0][0],
            tangen[i1][1] - tangen[i0][1],
        ];
        let normal = [-tangen[i][1], tangen[i][0]];
        hasil[i] = (dt[0] * normal[0] + dt[1] * normal[1]) / panjang_busur;
    }
    hasil
}

/// Kurva yang sudah disampel: posisi, frame ternormalisasi (tangen + normal),
/// lengkung, dan pemetaan `(seg_idx, t_seg)` untuk setiap titik sampel.
pub struct KurvaSampel {
    pin: Vec<[f32; 2]>,
    titik: Vec<[f32; 2]>,
    seg_idx: Vec<usize>,
    t_seg: Vec<f32>,
    tangen: Vec<[f32; 2]>,
    normal: Vec<[f32; 2]>,
    lengkung: Vec<f32>,
    total: f32,
}

impl KurvaSampel {
    fn baru(pin: &[[f32; 2]], subdivisi: usize) -> Self {
        let sampel = sampel_kurva_terindeks(pin, subdivisi);
        let titik: Vec<[f32; 2]> = sampel.iter().map(|s| s.posisi).collect();
        let seg_idx: Vec<usize> = sampel.iter().map(|s| s.seg_idx).collect();
        let t_seg: Vec<f32> = sampel.iter().map(|s| s.t_seg).collect();

        let mut panjang_segmen = Vec::with_capacity(titik.len().saturating_sub(1));
        let mut total = 0.0f32;
        for i in 1..titik.len() {
            let dx = titik[i][0] - titik[i - 1][0];
            let dy = titik[i][1] - titik[i - 1][1];
            let panjang = (dx * dx + dy * dy).sqrt();
            panjang_segmen.push(panjang);
            total += panjang;
        }

        // Tangen mentah lalu dihaluskan 3 pass Laplacian supaya tidak ada
        // patahan sudut antar sub-segmen Catmull-Rom (anti-spike).
        let mut tangen = tangen_mentah(&titik);
        for _ in 0..PASS_PENGHALUSAN_NORMAL {
            tangen = haluskan_medan(&tangen);
        }
        let normal: Vec<[f32; 2]> = tangen.iter().map(|t| [-t[1], t[0]]).collect();
        let lengkung = lengkung_bertanda(&tangen, &panjang_segmen);

        Self {
            pin: pin.to_vec(),
            titik,
            seg_idx,
            t_seg,
            tangen,
            normal,
            lengkung,
            total,
        }
    }

    /// Pemetaan `(segmen polyline, t lokal)` → `(segmen pin, t lokal pin)`.
    /// Parameter ini **tidak** memakai persentase panjang kurva sehingga
    /// menarik satu pin tidak menggeser vertex yang dipetakan ke segmen lain.
    fn param_pin(&self, segmen: usize, t: f32) -> (usize, f32) {
        if self.seg_idx.is_empty() {
            return (0, 0.0);
        }
        let i = segmen.min(self.seg_idx.len() - 1);
        let seg = self.seg_idx[i];
        let t_lokal = t.clamp(0.0, 1.0);
        if i + 1 < self.seg_idx.len() {
            let seg_berikut = self.seg_idx[i + 1];
            if seg_berikut == seg {
                return (seg, self.t_seg[i] + (self.t_seg[i + 1] - self.t_seg[i]) * t_lokal);
            }
        }
        (seg, self.t_seg[i] + (1.0 - self.t_seg[i]) * t_lokal)
    }

    /// Posisi kurva pada `(segmen pin, t lokal)`, dievaluasi langsung pada
    /// titik pin kurva ini (bukan persentase panjang busur).
    fn posisi_pada(&self, seg_pin: usize, t_pin: f32) -> [f32; 2] {
        if self.pin.len() < 2 {
            return self.pin.first().copied().unwrap_or([0.0, 0.0]);
        }
        let i = seg_pin.min(self.pin.len() - 2);
        let (p0, p1, p2, p3) = segmen_catmull_rom(&self.pin, i);
        catmull_rom(p0, p1, p2, p3, t_pin.clamp(0.0, 1.0))
    }

    /// Frame ternormalisasi (tangen, normal) pada `(segmen polyline, t lokal)`.
    fn frame_pada(&self, segmen: usize, t: f32) -> ([f32; 2], [f32; 2]) {
        if self.titik.len() < 2 {
            return ([1.0, 0.0], [0.0, 1.0]);
        }
        let i = segmen.min(self.titik.len() - 2);
        let t = t.clamp(0.0, 1.0);
        let tangen = satuan(lerp2(self.tangen[i], self.tangen[i + 1], t));
        let normal = satuan(lerp2(self.normal[i], self.normal[i + 1], t));
        (tangen, normal)
    }

    /// Lengkung bertanda pada `(segmen polyline, t lokal)`.
    fn lengkung_pada(&self, segmen: usize, t: f32) -> f32 {
        if self.lengkung.len() < 2 {
            return 0.0;
        }
        let i = segmen.min(self.lengkung.len() - 2);
        self.lengkung[i] + (self.lengkung[i + 1] - self.lengkung[i]) * t.clamp(0.0, 1.0)
    }

    /// Proyeksi terdekat sebuah titik ke polyline $C_0$ (segment-local).
    fn proyeksi(&self, titik: [f32; 2]) -> ProyeksiKurva {
        let n = self.titik.len();
        if n < 2 || self.total < 1e-6 {
            let posisi = self.titik.first().copied().unwrap_or(titik);
            let (seg_pin, t_pin) = self.param_pin(0, 0.0);
            return ProyeksiKurva {
                posisi,
                segmen: 0,
                t: 0.0,
                seg_pin,
                t_pin,
            };
        }

        let mut terbaik = (f32::INFINITY, 0usize, 0.0f32, [0.0f32; 2]);
        for i in 0..(n - 1) {
            let a = self.titik[i];
            let b = self.titik[i + 1];
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let panjang2 = ex * ex + ey * ey;
            let t = if panjang2 > 1e-12 {
                (((titik[0] - a[0]) * ex + (titik[1] - a[1]) * ey) / panjang2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let posisi = [a[0] + ex * t, a[1] + ey * t];
            let dx = titik[0] - posisi[0];
            let dy = titik[1] - posisi[1];
            let jarak2 = dx * dx + dy * dy;
            if jarak2 < terbaik.0 {
                terbaik = (jarak2, i, t, posisi);
            }
        }

        let (seg_pin, t_pin) = self.param_pin(terbaik.1, terbaik.2);
        ProyeksiKurva {
            posisi: terbaik.3,
            segmen: terbaik.1,
            t: terbaik.2,
            seg_pin,
            t_pin,
        }
    }

    /// Tangen ternormalisasi pada titik ujung pin yang diminta.
    fn tangen_ujung(&self, indeks_pin: usize) -> [f32; 2] {
        if indeks_pin == 0 {
            self.tangen.first().copied().unwrap_or([1.0, 0.0])
        } else {
            self.tangen.last().copied().unwrap_or([1.0, 0.0])
        }
    }
}

/// Kurva $C_0$/$C_1$ yang siap dipakai berulang untuk mendeformasi banyak vertex.
pub struct SplineSiap {
    awal: KurvaSampel,
    kini: KurvaSampel,
    /// True bila seluruh pin diam (mesh harus identitas eksak).
    statis: bool,
    lebar_pengaruh: f32,
    kekerasan: f32,
}

impl SplineSiap {
    /// Lihat [`DataSplineDeformer::deformasi_titik_spline`].
    pub fn deformasi(&self, titik_awal: [f32; 2]) -> [f32; 2] {
        if self.statis {
            return titik_awal;
        }
        let proy = self.awal.proyeksi(titik_awal);
        let (tan0, normal0) = self.awal.frame_pada(proy.segmen, proy.t);
        let dx = titik_awal[0] - proy.posisi[0];
        let dy = titik_awal[1] - proy.posisi[1];
        let d = dx * normal0[0] + dy * normal0[1];
        let u = dx * tan0[0] + dy * tan0[1];
        let r = (d * d + u * u).sqrt();

        let radius = (self.lebar_pengaruh * 0.5).max(1.0);
        if r >= radius {
            return titik_awal;
        }

        // Tanpa gate per-pin: pada segmen yang tidak berubah $C_1 == C_0$,
        // sehingga vertex di sana otomatis diam walau tidak ada pengali aktivitas.
        let bobot = self.bobot_falloff(r, radius);
        if bobot <= 1e-5 {
            return titik_awal;
        }

        let jumlah_pin = self.awal.pin.len();
        let penuh = if proy.seg_pin == 0 && proy.t_pin <= 1e-6 {
            self.deformasi_ujung_kaku(titik_awal, 0)
        } else if jumlah_pin >= 2
            && proy.seg_pin == jumlah_pin - 2
            && proy.t_pin >= 1.0 - 1e-6
        {
            self.deformasi_ujung_kaku(titik_awal, jumlah_pin - 1)
        } else {
            self.deformasi_interior(&proy, d, u)
        };

        [
            titik_awal[0] + (penuh[0] - titik_awal[0]) * bobot,
            titik_awal[1] + (penuh[1] - titik_awal[1]) * bobot,
        ]
    }

    /// Bobot radial berdasarkan `Deform Path Width` / `Deform Path Hardness`.
    fn bobot_falloff(&self, r: f32, radius: f32) -> f32 {
        bobot_jangkauan(r, radius, self.kekerasan)
    }

    /// Pemetaan interior: posisi pada `(segmen pin, t lokal)` yang sama di $C_1$,
    /// ditambah offset normal `d` dan sisa offset tangensial `u`.
    ///
    /// Offset sisi cekung dibatasi terhadap radius kelengkungan $C_1$ supaya
    /// vertex dalam tidak melipat melewati pusat lengkung (spike lancip).
    fn deformasi_interior(&self, proy: &ProyeksiKurva, d: f32, u: f32) -> [f32; 2] {
        let (tan1, normal1) = self.kini.frame_pada(proy.segmen, proy.t);
        let pos1 = self.kini.posisi_pada(proy.seg_pin, proy.t_pin);

        let mut d_efektif = d;
        let lengkung = self.kini.lengkung_pada(proy.segmen, proy.t);
        if lengkung.abs() > 1e-5 && d * lengkung > 0.0 {
            let batas = BATAS_KOMPRESI_DALAM / lengkung.abs();
            if d.abs() > batas {
                d_efektif = batas.copysign(d);
            }
        }

        [
            pos1[0] + d_efektif * normal1[0] + u * tan1[0],
            pos1[1] + d_efektif * normal1[1] + u * tan1[1],
        ]
    }

    /// Frame kaku di ujung kurva: offset vertex dirotasi bersama orientasi
    /// tangen ujung tersebut, sehingga ujung lancip `Hair Base` + `Hair Outline`
    /// selalu menempel presisi (tidak pecah/terbuka).
    fn deformasi_ujung_kaku(&self, titik_awal: [f32; 2], indeks_pin: usize) -> [f32; 2] {
        if indeks_pin >= self.awal.pin.len() || indeks_pin >= self.kini.pin.len() {
            return titik_awal;
        }
        let p0 = self.awal.pin[indeks_pin];
        let p1 = self.kini.pin[indeks_pin];
        let t0 = self.awal.tangen_ujung(indeks_pin);
        let t1 = self.kini.tangen_ujung(indeks_pin);
        let silang = t0[0] * t1[1] - t0[1] * t1[0];
        let titik_dot = t0[0] * t1[0] + t0[1] * t1[1];
        let (sin_d, cos_d) = silang.atan2(titik_dot).sin_cos();
        let vx = titik_awal[0] - p0[0];
        let vy = titik_awal[1] - p0[1];
        [
            p1[0] + vx * cos_d - vy * sin_d,
            p1[1] + vx * sin_d + vy * cos_d,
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
pub fn sampel_kurva_catmull_rom(titik_pin: &[[f32; 2]], subdivisi: usize) -> Vec<[f32; 2]> {
    sampel_kurva_terindeks(titik_pin, subdivisi)
        .into_iter()
        .map(|s| s.posisi)
        .collect()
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

    #[test]
    fn uji_geser_pin_membawa_pin_tetangga() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![
            pin([0.0, 0.0]),
            pin([60.0, 0.0]),
            pin([120.0, 0.0]),
            pin([400.0, 0.0]),
        ];
        // Radius pengaruh = 240 * 0.5 = 120 (sama dengan radius falloff mesh).
        spline.lebar_pengaruh = 240.0;
        spline.kekerasan = 0.0;

        spline.geser_pin_dengan_pengaruh(0, [0.0, 120.0]);

        // Pin aktif bergeser penuh.
        assert!(dekat(spline.daftar_pin[0].posisi_saat_ini, [0.0, 120.0], 1e-3));
        // Pin tetangga ikut bergeser sebagian (elastis, bukan kaku).
        let tetangga = spline.daftar_pin[1].posisi_saat_ini;
        assert!(
            tetangga[1] > 0.0 && tetangga[1] < 120.0,
            "pin ke-2 harus ikut tertarik sebagian: {tetangga:?}"
        );
        // Pin di tepi radius & di luarnya tidak bergerak.
        assert!(dekat(spline.daftar_pin[2].posisi_saat_ini, [120.0, 0.0], 1e-3));
        assert!(dekat(spline.daftar_pin[3].posisi_saat_ini, [400.0, 0.0], 1e-3));
    }

    #[test]
    fn uji_geser_pin_hardness_penuh_di_dalam_inti() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![pin([0.0, 0.0]), pin([50.0, 0.0]), pin([110.0, 0.0])];
        spline.lebar_pengaruh = 240.0; // radius 120
        spline.kekerasan = 1.0; // seluruh radius adalah inti keras

        spline.geser_pin_dengan_pengaruh(0, [0.0, 40.0]);
        // Dengan hardness 100%, pin di dalam radius bergeser penuh bersama pin aktif.
        assert!(dekat(spline.daftar_pin[1].posisi_saat_ini, [50.0, 40.0], 1e-3));
        assert!(dekat(spline.daftar_pin[2].posisi_saat_ini, [110.0, 40.0], 1e-3));
    }

    #[test]
    fn uji_tarik_pin_bawah_tidak_menggeser_vertex_atas() {
        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin = vec![
            pin([0.0, 0.0]),
            pin([0.0, 100.0]),
            pin([0.0, 200.0]),
            pin([0.0, 300.0]),
            pin([0.0, 400.0]),
        ];
        spline.lebar_pengaruh = 400.0;
        spline.kekerasan = 0.5;
        // Hanya pin paling bawah yang ditarik jauh (kasus yang sama di Live2D).
        spline.daftar_pin[4].posisi_saat_ini = [320.0, 460.0];

        // Vertex di sekitar pin atas yang diam harus tetap di tempatnya.
        for titik in [
            [20.0f32, 40.0f32],
            [-20.0, 90.0],
            [15.0, 150.0],
            [-25.0, 130.0],
            [0.0, 0.0],
        ] {
            let hasil = spline.deformasi_titik_spline(titik);
            assert!(
                dekat(hasil, titik, 1e-3),
                "vertex di dekat pin diam tidak boleh ikut bergeser: {titik:?} -> {hasil:?}"
            );
        }

        // Vertex di dekat pin yang ditarik tetap harus ikut bergerak.
        let ujung = [30.0f32, 380.0f32];
        let hasil_ujung = spline.deformasi_titik_spline(ujung);
        assert!(
            !dekat(hasil_ujung, ujung, 1.0),
            "vertex di ujung kurva yang ditarik harus ikut bergerak: {hasil_ujung:?}"
        );
    }
}
