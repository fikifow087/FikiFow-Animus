//! Library logika murni untuk fitur **Manual Keyform** (terinspirasi dialog *Edit keyform* Live2D Cubism).
//!
//! Seluruh fungsi di modul ini bebas dari dependensi GUI (`egui`), sehingga mudah
//! digunakan ulang dan diuji lewat unit test tanpa membuka jendela aplikasi.

use crate::model::{ParameterBlendShape, PoseKunciParameter, TipeParameterBlendShape};

/// Toleransi pembandingan nilai titik keyform agar tidak ada duplikat.
pub const TOL_DUPLIKAT_KEYFORM: f32 = 1e-4;

/// State transaksional (draft) untuk dialog **Manual Keyform**.
///
/// Perubahan selalu dilakukan pada `draft_nilai`, sehingga tombol `Cancel`
/// tidak akan merusak data parameter asli maupun stack Undo.
#[derive(Debug, Clone)]
pub struct ManualKeyformDialog {
    /// ID parameter yang sedang diedit (atau kosong saat `mode_buat_baru == true`).
    pub id_parameter: String,
    /// Nama parameter yang ditampilkan di judul dialog (dan dipakai saat `mode_buat_baru`).
    pub nama_parameter: String,
    pub batas_min: f32,
    pub batas_max: f32,
    pub nilai_neutral: f32,
    /// Salinan kerja daftar titik keyform (selalu terurut menaik / ascending).
    pub draft_nilai: Vec<f32>,
    /// Baris yang sedang dipilih di tabel `No | Value`.
    pub indeks_baris_terpilih: Option<usize>,
    /// Jika `true`, klik/drag pada penggaris di-snap ke kelipatan `0.1`; jika `false` ke `0.01`.
    pub snap_ke_bulat: bool,
    /// Buffer edit inline untuk sel kolom `Value`: `(indeks_baris, teks)`.
    pub input_baris_edit: Option<(usize, String)>,
    /// Menampilkan konfirmasi singkat bila ada pose terekam yang akan terhapus saat OK.
    pub tampilkan_konfirmasi_hapus_pose: bool,
    /// Nilai terakhir posisi hover pada penggaris (dipakai sebagai default tombol `+` baris tabel).
    pub nilai_hover_terakhir: Option<f32>,
    /// Indeks titik keyform yang sedang di-drag di penggaris.
    pub indeks_drag: Option<usize>,
    /// `true` bila dialog dibuka dari **Shape Parameter Library** untuk membuat parameter baru.
    pub mode_buat_baru: bool,
    /// ID sel Bento tujuan saat `mode_buat_baru == true`.
    pub id_sel_tujuan: Option<String>,
}

impl ManualKeyformDialog {
    /// Membuka dialog untuk mengedit parameter 1D yang sudah ada.
    pub fn dari_parameter(param: &ParameterBlendShape) -> Self {
        let mut draft = param.titik_key_1d.clone();
        normalisasi_daftar_key(&mut draft, param.rentang_x[0], param.rentang_x[1]);
        Self {
            id_parameter: param.id_unik.clone(),
            nama_parameter: param.nama.clone(),
            batas_min: param.rentang_x[0],
            batas_max: param.rentang_x[1],
            nilai_neutral: param.default_x,
            draft_nilai: draft,
            indeks_baris_terpilih: None,
            snap_ke_bulat: true,
            input_baris_edit: None,
            tampilkan_konfirmasi_hapus_pose: false,
            nilai_hover_terakhir: None,
            indeks_drag: None,
            mode_buat_baru: false,
            id_sel_tujuan: None,
        }
    }

    /// Membuka dialog dari **Shape Parameter Library** untuk membuat parameter Manual Keyform baru.
    pub fn buat_baru(nama: String, id_sel_tujuan: String, min: f32, max: f32, neutral: f32) -> Self {
        Self {
            id_parameter: String::new(),
            nama_parameter: nama,
            batas_min: min,
            batas_max: max,
            nilai_neutral: neutral,
            draft_nilai: preset_3_key(min, neutral, max),
            indeks_baris_terpilih: None,
            snap_ke_bulat: true,
            input_baris_edit: None,
            tampilkan_konfirmasi_hapus_pose: false,
            nilai_hover_terakhir: None,
            indeks_drag: None,
            mode_buat_baru: true,
            id_sel_tujuan: Some(id_sel_tujuan),
        }
    }
}

/// Membulatkan nilai ke kelipatan `0.1` (bila `snap == true`) atau `0.01` (bila `false`).
pub fn bulatkan_nilai_keyform(nilai: f32, snap: bool) -> f32 {
    let langkah = if snap { 10.0_f32 } else { 100.0_f32 };
    let hasil = (nilai * langkah).round() / langkah;
    if hasil.abs() < 1e-6 {
        0.0
    } else {
        hasil
    }
}

/// Memformat angka keyform dengan rapi (menghindari `-0.0`).
pub fn format_nilai_keyform(nilai: f32) -> String {
    let bersih = if nilai.abs() < 1e-5 { 0.0 } else { nilai };
    let satu_desimal = (bersih * 10.0).round() / 10.0;
    if (bersih - satu_desimal).abs() < 1e-4 {
        format!("{satu_desimal:.1}")
    } else {
        format!("{bersih:.2}")
    }
}

/// Mengonversi posisi X layar (`egui`) menjadi nilai parameter dalam `[min, max]`.
pub fn nilai_dari_x_layar(
    x: f32,
    rect_left: f32,
    rect_width: f32,
    min: f32,
    max: f32,
    snap: bool,
) -> f32 {
    if rect_width <= 1e-6 || (max - min).abs() <= 1e-6 {
        return min;
    }
    let t = ((x - rect_left) / rect_width).clamp(0.0, 1.0);
    let mentah = min + (max - min) * t;
    bulatkan_nilai_keyform(mentah, snap).clamp(min, max)
}

/// Mengonversi nilai parameter menjadi posisi X layar (`egui`) di dalam penggaris.
pub fn x_layar_dari_nilai(
    nilai: f32,
    rect_left: f32,
    rect_width: f32,
    min: f32,
    max: f32,
) -> f32 {
    let span = (max - min).max(1e-6);
    let t = ((nilai - min) / span).clamp(0.0, 1.0);
    rect_left + rect_width * t
}

/// Menormalkan daftar titik keyform: clamp ke `[min, max]`, urut ascending, dan hapus duplikat.
pub fn normalisasi_daftar_key(daftar: &mut Vec<f32>, min: f32, max: f32) {
    for v in daftar.iter_mut() {
        *v = v.clamp(min, max);
    }
    daftar.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    daftar.dedup_by(|a, b| (*a - *b).abs() < TOL_DUPLIKAT_KEYFORM);
}

/// Menambahkan satu titik keyform ke `daftar` (clamp, cegah duplikat `< 1e-4`, sort ascending).
/// Mengembalikan `true` jika titik baru berhasil ditambahkan.
pub fn tambah_titik_key(daftar: &mut Vec<f32>, nilai: f32, min: f32, max: f32) -> bool {
    let v = nilai.clamp(min, max);
    if daftar.iter().any(|&x| (x - v).abs() < TOL_DUPLIKAT_KEYFORM) {
        return false;
    }
    daftar.push(v);
    daftar.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    true
}

/// Menghapus titik keyform pada indeks tertentu.
pub fn hapus_titik_di_indeks(daftar: &mut Vec<f32>, idx: usize) -> Option<f32> {
    if idx < daftar.len() {
        Some(daftar.remove(idx))
    } else {
        None
    }
}

/// Preset **Add 2 Keyforms**: `[min, max]`.
pub fn preset_2_key(min: f32, max: f32) -> Vec<f32> {
    let mut hasil = vec![min];
    if (max - min).abs() >= TOL_DUPLIKAT_KEYFORM {
        hasil.push(max);
    }
    normalisasi_daftar_key(&mut hasil, min, max);
    hasil
}

/// Preset **Add 3 Keyforms**: `[min, neutral, max]`.
/// Bila `neutral` berada di luar atau berimpit dengan ujung, gunakan titik tengah `(min + max) / 2`.
pub fn preset_3_key(min: f32, neutral: f32, max: f32) -> Vec<f32> {
    let tengah = if neutral > min + TOL_DUPLIKAT_KEYFORM && neutral < max - TOL_DUPLIKAT_KEYFORM {
        neutral
    } else {
        (min + max) * 0.5
    };
    let mut hasil = vec![min, tengah, max];
    normalisasi_daftar_key(&mut hasil, min, max);
    hasil
}

/// Preset **Delete All Keyforms**: mengembalikan daftar kosong.
pub fn hapus_semua_key() -> Vec<f32> {
    Vec::new()
}

/// Mengembalikan `true` jika daftar titik keyform bukan preset standar 2pt `[0.0, 1.0]`
/// maupun 3pt `[-1.0, 0.0, 1.0]`.
pub fn apakah_keyform_custom(daftar: &[f32]) -> bool {
    let cocok_2pt = daftar.len() == 2
        && (daftar[0] - 0.0).abs() < TOL_DUPLIKAT_KEYFORM
        && (daftar[1] - 1.0).abs() < TOL_DUPLIKAT_KEYFORM;
    let cocok_3pt = daftar.len() == 3
        && (daftar[0] - (-1.0)).abs() < TOL_DUPLIKAT_KEYFORM
        && (daftar[1] - 0.0).abs() < TOL_DUPLIKAT_KEYFORM
        && (daftar[2] - 1.0).abs() < TOL_DUPLIKAT_KEYFORM;
    !(cocok_2pt || cocok_3pt)
}

/// Menghitung berapa banyak pose terekam pada `param` yang akan terhapus jika `draft_nilai` diterapkan.
pub fn hitung_pose_terhapus_saat_terapkan(
    param: &ParameterBlendShape,
    draft_nilai: &[f32],
) -> usize {
    let mut terhapus = 0usize;
    for pose in &param.daftar_key_pose {
        if pose.indeks_y != 0 || pose.delta.jumlah_binding() == 0 {
            continue;
        }
        let Some(&nilai_lama) = param.titik_key_1d.get(pose.indeks_x) else {
            continue;
        };
        let masih_ada = draft_nilai
            .iter()
            .any(|&v| (v - nilai_lama).abs() < TOL_DUPLIKAT_KEYFORM);
        if !masih_ada {
            terhapus += 1;
        }
    }
    terhapus
}

/// Menerapkan `draft_nilai` ke `param` sambil mempertahankan data pose lama untuk
/// setiap titik yang nilainya masih cocok dalam toleransi `1e-4`.
///
/// Mengembalikan `(jumlah_pose_dipertahankan, jumlah_pose_terhapus)`.
pub fn terapkan_manual_keyform_ke_parameter(
    param: &mut ParameterBlendShape,
    draft_nilai: &[f32],
) -> (usize, usize) {
    let mut nilai_baru = draft_nilai.to_vec();
    normalisasi_daftar_key(&mut nilai_baru, param.rentang_x[0], param.rentang_x[1]);

    let nilai_lama = param.titik_key_1d.clone();
    let mut pose_baru: Vec<PoseKunciParameter> = Vec::new();
    let mut dipertahankan = 0usize;
    let mut terhapus = 0usize;

    for pose in param.daftar_key_pose.drain(..) {
        if pose.indeks_y != 0 {
            pose_baru.push(pose);
            continue;
        }
        let Some(&v_lama) = nilai_lama.get(pose.indeks_x) else {
            if pose.delta.jumlah_binding() > 0 {
                terhapus += 1;
            }
            continue;
        };
        if let Some(idx_baru) = nilai_baru
            .iter()
            .position(|&v| (v - v_lama).abs() < TOL_DUPLIKAT_KEYFORM)
        {
            if pose.delta.jumlah_binding() > 0 {
                dipertahankan += 1;
            }
            pose_baru.push(PoseKunciParameter {
                indeks_x: idx_baru,
                indeks_y: 0,
                delta: pose.delta,
            });
        } else if pose.delta.jumlah_binding() > 0 {
            terhapus += 1;
        }
    }

    param.titik_key_1d = nilai_baru;
    param.daftar_key_pose = pose_baru;
    param.nilai_x = param.nilai_x.clamp(param.rentang_x[0], param.rentang_x[1]);

    (dipertahankan, terhapus)
}

/// Menyinkronkan dimensi grid `M x N` parameter 2D bila parameter sumber yang sedang
/// di-link mengalami perubahan jumlah titik keyform.
pub fn sinkronkan_dimensi_grid_2d(
    param_2d: &mut ParameterBlendShape,
    kolom_baru: usize,
    baris_baru: usize,
) {
    if param_2d.tipe != TipeParameterBlendShape::DuaDimensi {
        return;
    }
    let k = kolom_baru.max(2);
    let b = baris_baru.max(2);
    param_2d.kolom_2d = k;
    param_2d.baris_2d = b;
    param_2d
        .daftar_key_pose
        .retain(|pose| pose.indeks_x < k && pose.indeks_y < b);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DeltaBone;

    #[test]
    fn uji_mapping_x_layar_dan_snap() {
        let left = 100.0;
        let width = 200.0;
        // Tengah layar (x=200) -> 0.0
        assert!((nilai_dari_x_layar(200.0, left, width, -1.0, 1.0, true) - 0.0).abs() < 1e-4);
        // x=143 -> t=0.215 -> -0.57 -> snap 0.1 = -0.6, non-snap 0.01 = -0.57
        assert!((nilai_dari_x_layar(143.0, left, width, -1.0, 1.0, true) - (-0.6)).abs() < 1e-4);
        assert!((nilai_dari_x_layar(143.0, left, width, -1.0, 1.0, false) - (-0.57)).abs() < 1e-4);
        // Balik ke layar
        assert!((x_layar_dari_nilai(-0.6, left, width, -1.0, 1.0) - 140.0).abs() < 1e-4);
    }

    #[test]
    fn uji_tambah_hapus_duplikat_dan_urut() {
        let mut daftar = Vec::new();
        assert!(tambah_titik_key(&mut daftar, 0.4, -1.0, 1.0));
        assert!(tambah_titik_key(&mut daftar, -0.8, -1.0, 1.0));
        assert!(!tambah_titik_key(&mut daftar, 0.40005, -1.0, 1.0)); // duplikat < 1e-4
        assert!(tambah_titik_key(&mut daftar, 2.5, -1.0, 1.0)); // di-clamp ke 1.0
        assert_eq!(daftar, vec![-0.8, 0.4, 1.0]);

        let terhapus = hapus_titik_di_indeks(&mut daftar, 1);
        assert_eq!(terhapus, Some(0.4));
        assert_eq!(daftar, vec![-0.8, 1.0]);
    }

    #[test]
    fn uji_preset_2_3_dan_hapus_semua() {
        assert_eq!(preset_2_key(-1.0, 1.0), vec![-1.0, 1.0]);
        assert_eq!(preset_3_key(-1.0, 0.0, 1.0), vec![-1.0, 0.0, 1.0]);
        // Neutral sama dengan ujung -> pakai titik tengah
        assert_eq!(preset_3_key(0.0, 0.0, 1.0), vec![0.0, 0.5, 1.0]);
        assert!(hapus_semua_key().is_empty());
    }

    #[test]
    fn uji_ok_mempertahankan_pose_cocok_dan_buang_yang_dihapus() {
        let mut param = ParameterBlendShape::baru_1d("brow".into(), "BrowR Angle".into(), -1.0, 1.0, 0.0);
        param.titik_key_1d = vec![-1.0, 0.0, 1.0];
        param.ambil_atau_buat_pose_mut(0, 0).delta.delta_bone.insert(
            "B - Brow".into(),
            DeltaBone {
                posisi: [0.0, 0.0],
                rotasi_derajat: -15.0,
                panjang: 0.0,
            },
        );
        param.ambil_atau_buat_pose_mut(2, 0).delta.delta_bone.insert(
            "B - Brow".into(),
            DeltaBone {
                posisi: [0.0, 0.0],
                rotasi_derajat: 15.0,
                panjang: 0.0,
            },
        );

        let draft = vec![-1.0, -0.6, 0.4]; // 1.0 dihapus, -1.0 dipertahankan
        assert_eq!(hitung_pose_terhapus_saat_terapkan(&param, &draft), 1);
        let (dipertahankan, terhapus) = terapkan_manual_keyform_ke_parameter(&mut param, &draft);
        assert_eq!(dipertahankan, 1);
        assert_eq!(terhapus, 1);
        assert_eq!(param.titik_key_1d, vec![-1.0, -0.6, 0.4]);
        assert!(param.cari_pose(0, 0).is_some());
        assert!(param.cari_pose(2, 0).is_none());
    }

    #[test]
    fn uji_sinkronisasi_dimensi_grid_2d() {
        let mut p2d = ParameterBlendShape::baru_2d("mouth".into(), "Mouth".into(), 3, 3);
        p2d.ambil_atau_buat_pose_mut(0, 0);
        p2d.ambil_atau_buat_pose_mut(2, 2);
        sinkronkan_dimensi_grid_2d(&mut p2d, 2, 3);
        assert_eq!(p2d.kolom_2d, 2);
        assert_eq!(p2d.baris_2d, 3);
        assert!(p2d.cari_pose(0, 0).is_some());
        assert!(p2d.cari_pose(2, 2).is_none());
    }
}
