use crate::model::{
    normalisasi_sudut_derajat, DataBone, DataMesh, DataWarpDeformer, NodeHierarki,
    PANJANG_BONE_MAKS,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Tipe parameter Blend Shape (1D Slider ala Blender/Live2D atau 2D Pad Grid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipeParameterBlendShape {
    SatuDimensi,
    DuaDimensi,
}

/// Sumbu sumber untuk Driver antar-parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SumbuDriver {
    X,
    Y,
}

/// Kurva pemetaan nilai Driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KurvaDriver {
    Linear,
    EaseInOut,
    Clamp01,
}

/// Konfigurasi Driver (mirip Blender Driver) agar satu parameter digerakkan oleh parameter lain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriverParameter {
    pub aktif: bool,
    pub id_parameter_sumber: String,
    pub sumbu_sumber: SumbuDriver,
    pub pengali: f32,
    pub offset: f32,
    pub kurva: KurvaDriver,
}

impl Default for DriverParameter {
    fn default() -> Self {
        Self {
            aktif: true,
            id_parameter_sumber: String::new(),
            sumbu_sumber: SumbuDriver::X,
            pengali: 1.0,
            offset: 0.0,
            kurva: KurvaDriver::Linear,
        }
    }
}

/// Delta transformasi & opasitas untuk satu Layer (`NodeHierarki`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DeltaTransformasiLayer {
    pub posisi: [f32; 2],
    pub rotasi_derajat: f32,
    pub skala: [f32; 2],
    pub opasitas: f32,
}

impl DeltaTransformasiLayer {
    pub fn apakah_nol(&self) -> bool {
        self.posisi[0].abs() < 1e-4
            && self.posisi[1].abs() < 1e-4
            && self.rotasi_derajat.abs() < 1e-4
            && self.skala[0].abs() < 1e-4
            && self.skala[1].abs() < 1e-4
            && self.opasitas.abs() < 1e-4
    }

    pub fn skala_bobot(&self, w: f32) -> Self {
        Self {
            posisi: [self.posisi[0] * w, self.posisi[1] * w],
            rotasi_derajat: self.rotasi_derajat * w,
            skala: [self.skala[0] * w, self.skala[1] * w],
            opasitas: self.opasitas * w,
        }
    }

    pub fn tambah(&mut self, lain: &Self) {
        self.posisi[0] += lain.posisi[0];
        self.posisi[1] += lain.posisi[1];
        self.rotasi_derajat += lain.rotasi_derajat;
        self.skala[0] += lain.skala[0];
        self.skala[1] += lain.skala[1];
        self.opasitas += lain.opasitas;
    }
}

/// Delta properti untuk satu Bone (`DataBone`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DeltaBone {
    pub posisi: [f32; 2],
    pub rotasi_derajat: f32,
    pub panjang: f32,
}

impl DeltaBone {
    pub fn apakah_nol(&self) -> bool {
        self.posisi[0].abs() < 1e-4
            && self.posisi[1].abs() < 1e-4
            && self.rotasi_derajat.abs() < 1e-4
            && self.panjang.abs() < 1e-4
    }

    pub fn skala_bobot(&self, w: f32) -> Self {
        Self {
            posisi: [self.posisi[0] * w, self.posisi[1] * w],
            rotasi_derajat: self.rotasi_derajat * w,
            panjang: self.panjang * w,
        }
    }

    pub fn tambah(&mut self, lain: &Self) {
        self.posisi[0] += lain.posisi[0];
        self.posisi[1] += lain.posisi[1];
        self.rotasi_derajat += lain.rotasi_derajat;
        self.panjang += lain.panjang;
    }
}

/// Seluruh delta target yang direkam pada satu titik key parameter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeltaPoseTarget {
    #[serde(default)]
    pub delta_layer: HashMap<String, DeltaTransformasiLayer>,
    #[serde(default)]
    pub delta_vertex_mesh: HashMap<String, Vec<(usize, [f32; 2])>>,
    #[serde(default)]
    pub delta_bone: HashMap<String, DeltaBone>,
    #[serde(default)]
    pub delta_warp: HashMap<String, Vec<(usize, [f32; 2])>>,
}

impl DeltaPoseTarget {
    pub fn kosongkan(&mut self) {
        self.delta_layer.clear();
        self.delta_vertex_mesh.clear();
        self.delta_bone.clear();
        self.delta_warp.clear();
    }

    pub fn jumlah_binding(&self) -> usize {
        self.delta_layer.len()
            + self.delta_vertex_mesh.len()
            + self.delta_bone.len()
            + self.delta_warp.len()
    }
}

/// Satu titik pose kunci pada parameter 1D (`iy = 0`) atau 2D (`(ix, iy)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoseKunciParameter {
    pub indeks_x: usize,
    pub indeks_y: usize,
    pub delta: DeltaPoseTarget,
}

/// Definisi satu Blend Shape Parameter (1D Slider atau 2D Pad).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterBlendShape {
    pub id_unik: String,
    pub nama: String,
    pub tipe: TipeParameterBlendShape,
    pub rentang_x: [f32; 2],
    pub rentang_y: [f32; 2],
    pub nilai_x: f32,
    pub nilai_y: f32,
    pub default_x: f32,
    pub default_y: f32,
    /// Titik stops untuk parameter 1D (terurut menaik).
    pub titik_key_1d: Vec<f32>,
    /// Dimensi grid untuk parameter 2D (mis. 3x3).
    pub kolom_2d: usize,
    pub baris_2d: usize,
    /// Label opsional tiap titik 2D (panjang `kolom_2d * baris_2d`).
    #[serde(default)]
    pub label_titik_2d: Vec<String>,
    /// Daftar key pose yang tersimpan.
    #[serde(default)]
    pub daftar_key_pose: Vec<PoseKunciParameter>,
    /// Daftar ID target yang di-bind secara eksplisit ke parameter ini.
    #[serde(default)]
    pub target_terikat: Vec<String>,
    /// Driver opsional dari parameter lain.
    #[serde(default)]
    pub driver: Option<DriverParameter>,
}

impl ParameterBlendShape {
    pub fn baru_1d(id_unik: String, nama: String, min: f32, max: f32, default: f32) -> Self {
        let tengah = (min + max) * 0.5;
        let titik = if (default - min).abs() < 1e-4 {
            vec![min, tengah, max]
        } else {
            vec![min, default, max]
        };
        Self {
            id_unik,
            nama,
            tipe: TipeParameterBlendShape::SatuDimensi,
            rentang_x: [min, max],
            rentang_y: [0.0, 0.0],
            nilai_x: default.clamp(min, max),
            nilai_y: 0.0,
            default_x: default.clamp(min, max),
            default_y: 0.0,
            titik_key_1d: titik,
            kolom_2d: 1,
            baris_2d: 1,
            label_titik_2d: Vec::new(),
            daftar_key_pose: Vec::new(),
            target_terikat: Vec::new(),
            driver: None,
        }
    }

    pub fn baru_2d(id_unik: String, nama: String, kolom: usize, baris: usize) -> Self {
        let k = kolom.max(2);
        let b = baris.max(2);
        let mut label = vec![String::new(); k * b];
        if k == 3 && b == 3 {
            label = vec![
                "I".into(),
                "NEUTRAL".into(),
                "U".into(),
                "".into(),
                "".into(),
                "".into(),
                "E".into(),
                "A".into(),
                "O".into(),
            ];
        }
        Self {
            id_unik,
            nama,
            tipe: TipeParameterBlendShape::DuaDimensi,
            rentang_x: [-1.0, 1.0],
            rentang_y: [-1.0, 1.0],
            nilai_x: 0.0,
            nilai_y: 0.0,
            default_x: 0.0,
            default_y: 0.0,
            titik_key_1d: Vec::new(),
            kolom_2d: k,
            baris_2d: b,
            label_titik_2d: label,
            daftar_key_pose: Vec::new(),
            target_terikat: Vec::new(),
            driver: None,
        }
    }

    /// Nilai X/Y untuk koordinat grid `(ix, iy)` pada mode 2D.
    pub fn koordinat_titik_2d(&self, ix: usize, iy: usize) -> [f32; 2] {
        let tx = if self.kolom_2d > 1 {
            ix as f32 / (self.kolom_2d - 1) as f32
        } else {
            0.0
        };
        let ty = if self.baris_2d > 1 {
            iy as f32 / (self.baris_2d - 1) as f32
        } else {
            0.0
        };
        [
            self.rentang_x[0] + (self.rentang_x[1] - self.rentang_x[0]) * tx,
            self.rentang_y[0] + (self.rentang_y[1] - self.rentang_y[0]) * ty,
        ]
    }

    /// Mengambil atau membuat `PoseKunciParameter` pada indeks `(ix, iy)`.
    pub fn ambil_atau_buat_pose_mut(
        &mut self,
        ix: usize,
        iy: usize,
    ) -> &mut PoseKunciParameter {
        if let Some(pos) = self
            .daftar_key_pose
            .iter()
            .position(|p| p.indeks_x == ix && p.indeks_y == iy)
        {
            return &mut self.daftar_key_pose[pos];
        }
        self.daftar_key_pose.push(PoseKunciParameter {
            indeks_x: ix,
            indeks_y: iy,
            delta: DeltaPoseTarget::default(),
        });
        self.daftar_key_pose.last_mut().unwrap()
    }

    pub fn cari_pose(&self, ix: usize, iy: usize) -> Option<&PoseKunciParameter> {
        self.daftar_key_pose
            .iter()
            .find(|p| p.indeks_x == ix && p.indeks_y == iy)
    }

    /// Menghitung pasangan `(indeks_x, indeks_y, bobot)` yang berkontribusi pada nilai saat ini.
    pub fn bobot_interpolasi_aktif(&self) -> Vec<(usize, usize, f32)> {
        match self.tipe {
            TipeParameterBlendShape::SatuDimensi => {
                if self.titik_key_1d.is_empty() {
                    return Vec::new();
                }
                let x = self
                    .nilai_x
                    .clamp(self.rentang_x[0], self.rentang_x[1]);
                if self.titik_key_1d.len() == 1 || x <= self.titik_key_1d[0] {
                    return vec![(0, 0, 1.0)];
                }
                let last = self.titik_key_1d.len() - 1;
                if x >= self.titik_key_1d[last] {
                    return vec![(last, 0, 1.0)];
                }
                for i in 0..last {
                    let a = self.titik_key_1d[i];
                    let b = self.titik_key_1d[i + 1];
                    if x >= a && x <= b {
                        let span = (b - a).max(1e-6);
                        let t = ((x - a) / span).clamp(0.0, 1.0);
                        return vec![(i, 0, 1.0 - t), (i + 1, 0, t)];
                    }
                }
                vec![(0, 0, 1.0)]
            }
            TipeParameterBlendShape::DuaDimensi => {
                let k = self.kolom_2d.max(2);
                let b = self.baris_2d.max(2);
                let span_x = (self.rentang_x[1] - self.rentang_x[0]).max(1e-6);
                let span_y = (self.rentang_y[1] - self.rentang_y[0]).max(1e-6);
                let nx = ((self.nilai_x - self.rentang_x[0]) / span_x).clamp(0.0, 1.0)
                    * (k - 1) as f32;
                let ny = ((self.nilai_y - self.rentang_y[0]) / span_y).clamp(0.0, 1.0)
                    * (b - 1) as f32;
                let ix0 = (nx.floor() as usize).min(k - 2);
                let iy0 = (ny.floor() as usize).min(b - 2);
                let ix1 = ix0 + 1;
                let iy1 = iy0 + 1;
                let tx = (nx - ix0 as f32).clamp(0.0, 1.0);
                let ty = (ny - iy0 as f32).clamp(0.0, 1.0);
                vec![
                    (ix0, iy0, (1.0 - tx) * (1.0 - ty)),
                    (ix1, iy0, tx * (1.0 - ty)),
                    (ix0, iy1, (1.0 - tx) * ty),
                    (ix1, iy1, tx * ty),
                ]
            }
        }
    }
}

/// Isi sebuah sel pada Continuous Proportional Bento Grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IsiSelBento {
    DaftarParameter1D(Vec<String>),
    PadParameter2D(Option<String>),
    InspectorBinding,
}

impl Default for IsiSelBento {
    fn default() -> Self {
        Self::DaftarParameter1D(Vec::new())
    }
}

/// Satu sel siku-siku 90 derajat dalam sistem Continuous Proportional Bento Grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelBento {
    pub id: String,
    pub label: String,
    /// Posisi & ukuran ternormalisasi `0.0..=1.0`.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub isi: IsiSelBento,
}

/// Layout dashboard Bento Grid untuk window Blend Shape Parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutBentoBlendShape {
    pub daftar_sel: Vec<SelBento>,
    #[serde(default)]
    pub mode_edit_grid: bool,
    #[serde(default)]
    pub sel_terpilih: Option<String>,
}

pub const MIN_UKURAN_SEL_BENTO: f32 = 0.08;
const TOL_TEPI_BENTO: f32 = 0.006;

impl Default for LayoutBentoBlendShape {
    fn default() -> Self {
        Self {
            daftar_sel: vec![
                SelBento {
                    id: "sel_a1".to_string(),
                    label: "A1".to_string(),
                    x: 0.0,
                    y: 0.0,
                    w: 0.52,
                    h: 0.58,
                    isi: IsiSelBento::DaftarParameter1D(Vec::new()),
                },
                SelBento {
                    id: "sel_b1".to_string(),
                    label: "B1".to_string(),
                    x: 0.52,
                    y: 0.0,
                    w: 0.48,
                    h: 0.58,
                    isi: IsiSelBento::PadParameter2D(None),
                },
                SelBento {
                    id: "sel_a2".to_string(),
                    label: "A2".to_string(),
                    x: 0.0,
                    y: 0.58,
                    w: 1.0,
                    h: 0.42,
                    isi: IsiSelBento::InspectorBinding,
                },
            ],
            mode_edit_grid: false,
            sel_terpilih: Some("sel_a1".to_string()),
        }
    }
}

impl LayoutBentoBlendShape {
    /// Memecah satu sel menjadi dua sel proporsional (vertikal = kiri/kanan, horizontal = atas/bawah).
    pub fn split_sel(&mut self, id_sel: &str, vertikal: bool) -> bool {
        let Some(idx) = self.daftar_sel.iter().position(|s| s.id == id_sel) else {
            return false;
        };
        let s = self.daftar_sel[idx].clone();
        if vertikal && s.w < MIN_UKURAN_SEL_BENTO * 2.0 {
            return false;
        }
        if !vertikal && s.h < MIN_UKURAN_SEL_BENTO * 2.0 {
            return false;
        }
        let nomor_baru = self.daftar_sel.len() + 1;
        let id_baru = format!("sel_{}", nomor_baru);
        let label_baru = format!("S{}", nomor_baru);
        if vertikal {
            let setengah = s.w * 0.5;
            self.daftar_sel[idx].w = setengah;
            self.daftar_sel.push(SelBento {
                id: id_baru.clone(),
                label: label_baru,
                x: s.x + setengah,
                y: s.y,
                w: s.w - setengah,
                h: s.h,
                isi: IsiSelBento::DaftarParameter1D(Vec::new()),
            });
        } else {
            let setengah = s.h * 0.5;
            self.daftar_sel[idx].h = setengah;
            self.daftar_sel.push(SelBento {
                id: id_baru.clone(),
                label: label_baru,
                x: s.x,
                y: s.y + setengah,
                w: s.w,
                h: s.h - setengah,
                isi: IsiSelBento::DaftarParameter1D(Vec::new()),
            });
        }
        self.sel_terpilih = Some(id_baru);
        true
    }

    /// Menghapus sel terpilih dengan menggabungkannya ke sel tetangga yang berbagi tepi penuh.
    pub fn gabung_ke_tetangga(&mut self, id_sel: &str) -> bool {
        if self.daftar_sel.len() <= 1 {
            return false;
        }
        let Some(idx) = self.daftar_sel.iter().position(|s| s.id == id_sel) else {
            return false;
        };
        let s = self.daftar_sel[idx].clone();
        // Cari tetangga yang tepat bersebelahan dan panjang tepinya identik
        let mut kandidat: Option<(usize, u8)> = None; // (idx_tetangga, arah: 0=kiri,1=kanan,2=atas,3=bawah)
        for (i, t) in self.daftar_sel.iter().enumerate() {
            if i == idx {
                continue;
            }
            let y_sama = (t.y - s.y).abs() < TOL_TEPI_BENTO && (t.h - s.h).abs() < TOL_TEPI_BENTO;
            let x_sama = (t.x - s.x).abs() < TOL_TEPI_BENTO && (t.w - s.w).abs() < TOL_TEPI_BENTO;
            if y_sama && ((t.x + t.w) - s.x).abs() < TOL_TEPI_BENTO {
                kandidat = Some((i, 0));
                break;
            }
            if y_sama && (t.x - (s.x + s.w)).abs() < TOL_TEPI_BENTO {
                kandidat = Some((i, 1));
                break;
            }
            if x_sama && ((t.y + t.h) - s.y).abs() < TOL_TEPI_BENTO {
                kandidat = Some((i, 2));
                break;
            }
            if x_sama && (t.y - (s.y + s.h)).abs() < TOL_TEPI_BENTO {
                kandidat = Some((i, 3));
                break;
            }
        }
        let Some((idx_t, arah)) = kandidat else {
            return false;
        };
        match arah {
            0 => self.daftar_sel[idx_t].w += s.w,
            1 => {
                self.daftar_sel[idx_t].x = s.x;
                self.daftar_sel[idx_t].w += s.w;
            }
            2 => self.daftar_sel[idx_t].h += s.h,
            _ => {
                self.daftar_sel[idx_t].y = s.y;
                self.daftar_sel[idx_t].h += s.h;
            }
        }
        let id_t = self.daftar_sel[idx_t].id.clone();
        self.daftar_sel.remove(idx);
        self.sel_terpilih = Some(id_t);
        true
    }

    /// Menggeser garis splitter vertikal pada koordinat `x_lama` ke `x_baru` untuk sel-sel yang berbagi tepi tersebut.
    /// Mengembalikan koordinat `x` akhir yang diterapkan.
    pub fn geser_splitter_vertikal(&mut self, x_lama: f32, x_baru: f32) -> f32 {
        let mut batas_min = 0.0_f32;
        let mut batas_max = 1.0_f32;
        let mut kiri = Vec::new();
        let mut kanan = Vec::new();
        for (i, s) in self.daftar_sel.iter().enumerate() {
            if ((s.x + s.w) - x_lama).abs() < TOL_TEPI_BENTO {
                kiri.push(i);
                batas_min = batas_min.max(s.x + MIN_UKURAN_SEL_BENTO);
            } else if (s.x - x_lama).abs() < TOL_TEPI_BENTO {
                kanan.push(i);
                batas_max = batas_max.min(s.x + s.w - MIN_UKURAN_SEL_BENTO);
            }
        }
        if kiri.is_empty() || kanan.is_empty() || batas_min > batas_max {
            return x_lama;
        }
        let x_target = x_baru.clamp(batas_min, batas_max);
        for i in kiri {
            let s = &mut self.daftar_sel[i];
            s.w = (x_target - s.x).max(MIN_UKURAN_SEL_BENTO);
        }
        for i in kanan {
            let s = &mut self.daftar_sel[i];
            let kanan_tetap = s.x + s.w;
            s.x = x_target;
            s.w = (kanan_tetap - x_target).max(MIN_UKURAN_SEL_BENTO);
        }
        x_target
    }

    /// Menggeser garis splitter horizontal pada koordinat `y_lama` ke `y_baru`.
    /// Mengembalikan koordinat `y` akhir yang diterapkan.
    pub fn geser_splitter_horizontal(&mut self, y_lama: f32, y_baru: f32) -> f32 {
        let mut batas_min = 0.0_f32;
        let mut batas_max = 1.0_f32;
        let mut atas = Vec::new();
        let mut bawah = Vec::new();
        for (i, s) in self.daftar_sel.iter().enumerate() {
            if ((s.y + s.h) - y_lama).abs() < TOL_TEPI_BENTO {
                atas.push(i);
                batas_min = batas_min.max(s.y + MIN_UKURAN_SEL_BENTO);
            } else if (s.y - y_lama).abs() < TOL_TEPI_BENTO {
                bawah.push(i);
                batas_max = batas_max.min(s.y + s.h - MIN_UKURAN_SEL_BENTO);
            }
        }
        if atas.is_empty() || bawah.is_empty() || batas_min > batas_max {
            return y_lama;
        }
        let y_target = y_baru.clamp(batas_min, batas_max);
        for i in atas {
            let s = &mut self.daftar_sel[i];
            s.h = (y_target - s.y).max(MIN_UKURAN_SEL_BENTO);
        }
        for i in bawah {
            let s = &mut self.daftar_sel[i];
            let bawah_tetap = s.y + s.h;
            s.y = y_target;
            s.h = (bawah_tetap - y_target).max(MIN_UKURAN_SEL_BENTO);
        }
        y_target
    }
}

/// Mengevaluasi seluruh Driver antar-parameter (satu pass berurutan).
pub fn evaluasi_driver_parameter(daftar: &mut [ParameterBlendShape]) {
    let peta_nilai: HashMap<String, (f32, f32)> = daftar
        .iter()
        .map(|p| (p.id_unik.clone(), (p.nilai_x, p.nilai_y)))
        .collect();
    for p in daftar.iter_mut() {
        let Some(drv) = &p.driver else {
            continue;
        };
        if !drv.aktif || drv.id_parameter_sumber == p.id_unik {
            continue;
        }
        let Some(&(sx, sy)) = peta_nilai.get(&drv.id_parameter_sumber) else {
            continue;
        };
        let v_sumber = match drv.sumbu_sumber {
            SumbuDriver::X => sx,
            SumbuDriver::Y => sy,
        };
        let mut hasil = v_sumber * drv.pengali + drv.offset;
        hasil = match drv.kurva {
            KurvaDriver::Linear => hasil,
            KurvaDriver::Clamp01 => hasil.clamp(0.0, 1.0),
            KurvaDriver::EaseInOut => {
                let t = hasil.clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            }
        };
        p.nilai_x = hasil.clamp(p.rentang_x[0], p.rentang_x[1]);
    }
}

/// Menerapkan evaluasi **Additive Delta** seluruh `ParameterBlendShape` ke proyek
/// berdasarkan `Original State` masing-masing target yang terikat.
pub fn terapkan_semua_blend_shape(
    daftar_param: &[ParameterBlendShape],
    folder_character: &mut NodeHierarki,
    peta_mesh: &mut HashMap<String, DataMesh>,
    daftar_bone: &mut [DataBone],
    daftar_warp: &mut [DataWarpDeformer],
) {
    if daftar_param.is_empty() {
        return;
    }

    let mut acc_layer: HashMap<String, DeltaTransformasiLayer> = HashMap::new();
    let mut acc_mesh: HashMap<String, HashMap<usize, [f32; 2]>> = HashMap::new();
    let mut acc_bone: HashMap<String, DeltaBone> = HashMap::new();
    let mut acc_warp: HashMap<String, HashMap<usize, [f32; 2]>> = HashMap::new();

    // Kumpulkan semua target yang memang terikat pada minimal satu parameter,
    // sehingga saat parameter bernilai 0, target tetap kembali ke Original State.
    let mut layer_terikat = HashSet::new();
    let mut mesh_terikat = HashSet::new();
    let mut bone_terikat = HashSet::new();
    let mut warp_terikat = HashSet::new();

    for param in daftar_param {
        for pose in &param.daftar_key_pose {
            layer_terikat.extend(pose.delta.delta_layer.keys().cloned());
            mesh_terikat.extend(pose.delta.delta_vertex_mesh.keys().cloned());
            bone_terikat.extend(pose.delta.delta_bone.keys().cloned());
            warp_terikat.extend(pose.delta.delta_warp.keys().cloned());
        }

        let bobot_list = param.bobot_interpolasi_aktif();
        for (ix, iy, bobot) in bobot_list {
            if bobot.abs() < 1e-6 {
                continue;
            }
            let Some(pose) = param.cari_pose(ix, iy) else {
                continue;
            };
            for (id, d) in &pose.delta.delta_layer {
                acc_layer
                    .entry(id.clone())
                    .or_default()
                    .tambah(&d.skala_bobot(bobot));
            }
            for (id, verts) in &pose.delta.delta_vertex_mesh {
                let peta = acc_mesh.entry(id.clone()).or_default();
                for &(idx_v, dv) in verts {
                    let e = peta.entry(idx_v).or_insert([0.0, 0.0]);
                    e[0] += dv[0] * bobot;
                    e[1] += dv[1] * bobot;
                }
            }
            for (id, d) in &pose.delta.delta_bone {
                acc_bone
                    .entry(id.clone())
                    .or_default()
                    .tambah(&d.skala_bobot(bobot));
            }
            for (id, pts) in &pose.delta.delta_warp {
                let peta = acc_warp.entry(id.clone()).or_default();
                for &(idx_p, dp) in pts {
                    let e = peta.entry(idx_p).or_insert([0.0, 0.0]);
                    e[0] += dp[0] * bobot;
                    e[1] += dp[1] * bobot;
                }
            }
        }
    }

    for id in layer_terikat {
        if let Some(node) = folder_character.cari_node_mut(&id) {
            let d = acc_layer.get(&id).copied().unwrap_or_default();
            let base = node
                .state_awal
                .as_ref()
                .map(|s| s.transformasi)
                .unwrap_or_default();
            node.transformasi.posisi = [base.posisi[0] + d.posisi[0], base.posisi[1] + d.posisi[1]];
            node.transformasi.rotasi_derajat =
                normalisasi_sudut_derajat(base.rotasi_derajat + d.rotasi_derajat);
            node.transformasi.skala = [base.skala[0] + d.skala[0], base.skala[1] + d.skala[1]];
            node.opasitas_persen = (100.0 + d.opasitas * 100.0).clamp(0.0, 100.0);
        }
    }

    for id in mesh_terikat {
        if let Some(mesh) = peta_mesh.get_mut(&id) {
            let peta_d = acc_mesh.get(&id);
            for (i, v) in mesh.daftar_vertex.iter_mut().enumerate() {
                let dv = peta_d
                    .and_then(|m| m.get(&i))
                    .copied()
                    .unwrap_or([0.0, 0.0]);
                v.posisi_saat_ini = [v.posisi_awal[0] + dv[0], v.posisi_awal[1] + dv[1]];
            }
        }
    }

    for bone in daftar_bone.iter_mut() {
        if !bone_terikat.contains(&bone.id_unik) {
            continue;
        }
        let d = acc_bone.get(&bone.id_unik).copied().unwrap_or_default();
        bone.posisi_pangkal = [
            bone.posisi_awal[0] + d.posisi[0],
            bone.posisi_awal[1] + d.posisi[1],
        ];
        bone.rotasi_lokal_derajat =
            normalisasi_sudut_derajat(bone.rotasi_awal_derajat + d.rotasi_derajat);
        bone.panjang = (bone.panjang_awal + d.panjang).clamp(0.0, PANJANG_BONE_MAKS);
    }

    for warp in daftar_warp.iter_mut() {
        if !warp_terikat.contains(&warp.id_unik) {
            continue;
        }
        let peta_d = acc_warp.get(&warp.id_unik);
        for (i, pt) in warp.titik_kontrol.iter_mut().enumerate() {
            let base = warp.titik_kontrol_awal.get(i).copied().unwrap_or(*pt);
            let dp = peta_d
                .and_then(|m| m.get(&i))
                .copied()
                .unwrap_or([0.0, 0.0]);
            *pt = [base[0] + dp[0], base[1] + dp[1]];
        }
    }
}

/// Merekam delta kondisi saat ini (terhadap `Original State`) untuk target-target yang
/// terikat pada parameter (atau seluruh objek yang berubah dari Original State) ke titik key `(ix, iy)`.
pub fn rekam_pose_saat_ini_ke_parameter(
    param: &mut ParameterBlendShape,
    ix: usize,
    iy: usize,
    folder_character: &NodeHierarki,
    peta_mesh: &HashMap<String, DataMesh>,
    daftar_bone: &[DataBone],
    daftar_warp: &[DataWarpDeformer],
) -> usize {
    let mut delta = DeltaPoseTarget::default();
    let filter_target: HashSet<String> = param.target_terikat.iter().cloned().collect();
    let pakai_filter = !filter_target.is_empty();

    // 1. Layer transform & opacity
    kumpulkan_delta_layer_rekursif(folder_character, &filter_target, pakai_filter, &mut delta);

    // 2. Mesh vertices
    for (id, mesh) in peta_mesh {
        if pakai_filter && !filter_target.contains(id) {
            continue;
        }
        let mut verts = Vec::new();
        for (i, v) in mesh.daftar_vertex.iter().enumerate() {
            let dx = v.posisi_saat_ini[0] - v.posisi_awal[0];
            let dy = v.posisi_saat_ini[1] - v.posisi_awal[1];
            if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                verts.push((i, [dx, dy]));
            }
        }
        if !verts.is_empty() {
            delta.delta_vertex_mesh.insert(id.clone(), verts);
        }
    }

    // 3. Bones
    for bone in daftar_bone {
        if pakai_filter && !filter_target.contains(&bone.id_unik) {
            continue;
        }
        let d = DeltaBone {
            posisi: [
                bone.posisi_pangkal[0] - bone.posisi_awal[0],
                bone.posisi_pangkal[1] - bone.posisi_awal[1],
            ],
            rotasi_derajat: normalisasi_sudut_derajat(
                bone.rotasi_lokal_derajat - bone.rotasi_awal_derajat,
            ),
            panjang: bone.panjang - bone.panjang_awal,
        };
        if !d.apakah_nol() {
            delta.delta_bone.insert(bone.id_unik.clone(), d);
        }
    }

    // 4. Warp Deformers
    for warp in daftar_warp {
        if pakai_filter && !filter_target.contains(&warp.id_unik) {
            continue;
        }
        let mut pts = Vec::new();
        for (i, pt) in warp.titik_kontrol.iter().enumerate() {
            let base = warp.titik_kontrol_awal.get(i).copied().unwrap_or(*pt);
            let dx = pt[0] - base[0];
            let dy = pt[1] - base[1];
            if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
                pts.push((i, [dx, dy]));
            }
        }
        if !pts.is_empty() {
            delta.delta_warp.insert(warp.id_unik.clone(), pts);
        }
    }

    let jumlah = delta.jumlah_binding();
    let pose = param.ambil_atau_buat_pose_mut(ix, iy);
    pose.delta = delta;
    jumlah
}

fn kumpulkan_delta_layer_rekursif(
    node: &NodeHierarki,
    filter: &HashSet<String>,
    pakai_filter: bool,
    out: &mut DeltaPoseTarget,
) {
    if !pakai_filter || filter.contains(&node.id_unik) {
        let base = node
                .state_awal
                .as_ref()
                .map(|s| s.transformasi)
                .unwrap_or_default();
        let d = DeltaTransformasiLayer {
            posisi: [
                node.transformasi.posisi[0] - base.posisi[0],
                node.transformasi.posisi[1] - base.posisi[1],
            ],
            rotasi_derajat: normalisasi_sudut_derajat(
                node.transformasi.rotasi_derajat - base.rotasi_derajat,
            ),
            skala: [
                node.transformasi.skala[0] - base.skala[0],
                node.transformasi.skala[1] - base.skala[1],
            ],
            opasitas: (node.opasitas_persen - 100.0) / 100.0,
        };
        if !d.apakah_nol() {
            out.delta_layer.insert(node.id_unik.clone(), d);
        }
    }
    for anak in &node.daftar_anak {
        kumpulkan_delta_layer_rekursif(anak, filter, pakai_filter, out);
    }
}

/// Nama parameter sudah dipakai parameter lain dengan tipe sama (abaikan kapital/spasi tepi).
pub fn nama_parameter_sudah_dipakai(
    daftar: &[ParameterBlendShape],
    nama: &str,
    tipe: TipeParameterBlendShape,
) -> bool {
    let kunci = nama.trim().to_ascii_lowercase();
    !kunci.is_empty()
        && daftar
            .iter()
            .any(|p| p.tipe == tipe && p.nama.trim().to_ascii_lowercase() == kunci)
}

/// Indeks parameter 1D yang benar-benar tampil di satu sel `DaftarParameter1D`.
///
/// Sel menentukan isinya dari daftar ID di `IsiSelBento::DaftarParameter1D`.
/// Parameter 1D lama yang belum terdaftar di sel mana pun (data sebelum
/// scoping per-sel) tetap muncul di sel 1D pertama agar tidak hilang.
pub fn daftar_indeks_1d_untuk_sel(
    layout: &LayoutBentoBlendShape,
    daftar: &[ParameterBlendShape],
    id_sel: &str,
) -> Vec<usize> {
    let Some(sel) = layout.daftar_sel.iter().find(|s| s.id == id_sel) else {
        return Vec::new();
    };
    let IsiSelBento::DaftarParameter1D(ids) = &sel.isi else {
        return Vec::new();
    };

    let mut hasil: Vec<usize> = Vec::new();
    for id in ids {
        if let Some(i) = daftar
            .iter()
            .position(|p| &p.id_unik == id && p.tipe == TipeParameterBlendShape::SatuDimensi)
        {
            if !hasil.contains(&i) {
                hasil.push(i);
            }
        }
    }

    let sel_1d_pertama = layout
        .daftar_sel
        .iter()
        .find(|s| matches!(s.isi, IsiSelBento::DaftarParameter1D(_)));
    if sel_1d_pertama.map(|s| s.id.as_str()) == Some(id_sel) {
        let terdaftar: HashSet<&str> = layout
            .daftar_sel
            .iter()
            .flat_map(|s| match &s.isi {
                IsiSelBento::DaftarParameter1D(v) => v.iter().map(|x| x.as_str()).collect::<Vec<_>>(),
                _ => Vec::new(),
            })
            .collect();
        for (i, p) in daftar.iter().enumerate() {
            if p.tipe == TipeParameterBlendShape::SatuDimensi
                && !terdaftar.contains(p.id_unik.as_str())
                && !hasil.contains(&i)
            {
                hasil.push(i);
            }
        }
    }
    hasil
}

impl LayoutBentoBlendShape {
    /// Sel yang sedang dipilih user (berdasarkan `sel_terpilih`).
    pub fn sel_terpilih_obj(&self) -> Option<&SelBento> {
        self.sel_terpilih
            .as_ref()
            .and_then(|id| self.daftar_sel.iter().find(|s| &s.id == id))
    }

    /// ID sel 1D pertama dalam layout (pemilik fallback parameter orphan lama).
    pub fn id_sel_1d_pertama(&self) -> Option<String> {
        self.daftar_sel
            .iter()
            .find(|s| matches!(s.isi, IsiSelBento::DaftarParameter1D(_)))
            .map(|s| s.id.clone())
    }

    /// ID sel 2D Pad kosong pertama, bila ada.
    pub fn id_sel_pad_kosong_pertama(&self) -> Option<String> {
        self.daftar_sel
            .iter()
            .find(|s| matches!(s.isi, IsiSelBento::PadParameter2D(None)))
            .map(|s| s.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DataMesh, KategoriRoot, VertexMesh};

    #[test]
    fn uji_interpolasi_1d_dan_2d_additive_blending() {
        let mut p1 = ParameterBlendShape::baru_1d(
            "smile".into(),
            "Mouth Smile".into(),
            0.0,
            1.0,
            0.0,
        );
        p1.ambil_atau_buat_pose_mut(2, 0)
            .delta
            .delta_vertex_mesh
            .insert("mouth".into(), vec![(0, [10.0, -5.0])]);

        let mut p2 = ParameterBlendShape::baru_1d(
            "open".into(),
            "Mouth Open".into(),
            0.0,
            1.0,
            0.0,
        );
        p2.ambil_atau_buat_pose_mut(2, 0)
            .delta
            .delta_vertex_mesh
            .insert("mouth".into(), vec![(0, [0.0, 20.0])]);

        p1.nilai_x = 0.75;
        p2.nilai_x = 1.0;

        let mut root = NodeHierarki::buat_folder_root(KategoriRoot::Character);
        let mut peta_mesh = HashMap::new();
        peta_mesh.insert(
            "mouth".into(),
            DataMesh {
                id_layer: "mouth".into(),
                lebar_layer: 100.0,
                tinggi_layer: 100.0,
                parameter: Default::default(),
                daftar_vertex: vec![VertexMesh {
                    posisi_awal: [100.0, 200.0],
                    posisi_saat_ini: [100.0, 200.0],
                    uv: [0.5, 0.5],
                    adalah_outline: false,
                    adalah_batas_siluet: false,
                    bobot_tulang: HashMap::new(),
                }],
                daftar_segitiga: Vec::new(),
                spline_mesh_linker_ke: None,
            },
        );
        let mut bones = Vec::new();
        let mut warps = Vec::new();

        terapkan_semua_blend_shape(&[p1, p2], &mut root, &mut peta_mesh, &mut bones, &mut warps);
        let pos = peta_mesh["mouth"].daftar_vertex[0].posisi_saat_ini;
        assert!((pos[0] - 105.0).abs() < 1e-4);
        assert!((pos[1] - 217.5).abs() < 1e-4);
    }

    #[test]
    fn uji_driver_antar_parameter() {
        let mut p1 = ParameterBlendShape::baru_1d("a".into(), "A".into(), 0.0, 1.0, 0.0);
        p1.nilai_x = 0.8;
        let mut p2 = ParameterBlendShape::baru_1d("b".into(), "B".into(), 0.0, 1.0, 0.0);
        p2.driver = Some(DriverParameter {
            aktif: true,
            id_parameter_sumber: "a".into(),
            sumbu_sumber: SumbuDriver::X,
            pengali: 0.5,
            offset: 0.1,
            kurva: KurvaDriver::Linear,
        });
        let mut daftar = vec![p1, p2];
        evaluasi_driver_parameter(&mut daftar);
        assert!((daftar[1].nilai_x - 0.5).abs() < 1e-4);
    }

    #[test]
    fn uji_scope_sel_1d_dan_deteksi_nama_duplikat() {
        let p1 = ParameterBlendShape::baru_1d("satu".into(), "Mouth Smile".into(), 0.0, 1.0, 0.0);
        let p2 = ParameterBlendShape::baru_1d("dua".into(), "Mouth Open".into(), 0.0, 1.0, 0.0);
        let p3 = ParameterBlendShape::baru_2d("pad".into(), "Mouth AIUEO".into(), 3, 3);
        let daftar = vec![p1, p2, p3];

        // Deteksi nama duplikat per tipe (kapital diabaikan).
        assert!(nama_parameter_sudah_dipakai(
            &daftar,
            "mouth smile",
            TipeParameterBlendShape::SatuDimensi
        ));
        assert!(!nama_parameter_sudah_dipakai(
            &daftar,
            "Mouth Smile",
            TipeParameterBlendShape::DuaDimensi
        ));
        assert!(!nama_parameter_sudah_dipakai(
            &daftar,
            "Nama Baru",
            TipeParameterBlendShape::SatuDimensi
        ));

        // Layout lama: Vec sel kosong -> orphan muncul di sel 1D pertama saja.
        let layout = LayoutBentoBlendShape::default();
        assert_eq!(
            daftar_indeks_1d_untuk_sel(&layout, &daftar, "sel_a1"),
            vec![0, 1]
        );

        // Sesudah "dua" terdaftar eksplisit di sel lain, sel pertama hanya berisi miliknya.
        let mut layout2 = LayoutBentoBlendShape::default();
        layout2.daftar_sel.push(SelBento {
            id: "sel_x1".into(),
            label: "X1".into(),
            x: 0.0,
            y: 0.58,
            w: 0.5,
            h: 0.42,
            isi: IsiSelBento::DaftarParameter1D(vec!["dua".to_string()]),
        });
        assert_eq!(
            daftar_indeks_1d_untuk_sel(&layout2, &daftar, "sel_x1"),
            vec![1]
        );
        assert_eq!(
            daftar_indeks_1d_untuk_sel(&layout2, &daftar, "sel_a1"),
            vec![0],
            "orphan 'satu' tetap di sel 1D pertama; 'dua' tidak lagi dobel"
        );
        // Sel non-1D tidak pernah mengembalikan indeks 1D.
        assert!(daftar_indeks_1d_untuk_sel(&layout2, &daftar, "sel_b1").is_empty());
    }

    #[test]
    fn uji_bento_split_dan_merge() {
        let mut layout = LayoutBentoBlendShape::default();
        assert_eq!(layout.daftar_sel.len(), 3);
        assert!(layout.split_sel("sel_a1", true));
        assert_eq!(layout.daftar_sel.len(), 4);
        let id_baru = layout.sel_terpilih.clone().unwrap();
        assert!(layout.gabung_ke_tetangga(&id_baru));
        assert_eq!(layout.daftar_sel.len(), 3);
    }
}
