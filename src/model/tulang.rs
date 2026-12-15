use crate::model::{normalisasi_sudut_derajat, DataMesh};
use serde::{Deserialize, Serialize};

/// Panjang maksimum sebuah Bone (px). Panjang minimum 0.0 (Point Bone).
pub const PANJANG_BONE_MAKS: f32 = 500.0;

/// Mode kinematika pada rantai Bone: FK (Forward Kinematics) atau IK (Inverse Kinematics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeKinematika {
    FK,
    IK,
}

/// Target untuk Inverse Kinematics (IK).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TargetIK {
    pub aktif: bool,
    pub posisi_target: [f32; 2],
    pub balik_tekukan: bool,
}

impl Default for TargetIK {
    fn default() -> Self {
        Self {
            aktif: false,
            posisi_target: [0.0, 0.0],
            balik_tekukan: false,
        }
    }
}

/// Representasi satu objek Bone di dalam folder `Bone`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataBone {
    pub id_unik: String,
    pub id_bone_induk: Option<String>,
    pub posisi_pangkal: [f32; 2],
    /// Panjang bone dalam px. `0.0` berarti **Point Bone** (hanya titik sendi).
    pub panjang: f32,
    /// **True Rotation**: rotasi kinematika sebenarnya. Menggerakkan child bone
    /// pada rantai FK dan mendeformasi layer/vertex yang terikat.
    pub rotasi_lokal_derajat: f32,
    /// **Fake Rotation**: hanya memutar arah tampilan visual bone di Viewport
    /// (rest/setup orientation). Tidak memutar child bone maupun layer terikat.
    /// `#[serde(default)]` menjaga file `.animus_rig` lama tetap terbaca.
    #[serde(default)]
    pub rotasi_palsu_derajat: f32,
    pub mode_kinematika: ModeKinematika,
    pub target_ik: TargetIK,
    /// Daftar ID layer target yang terikat (digunakan untuk Bind To Layer & Boilerplate Rig Template).
    pub daftar_layer_terikat: Vec<String>,
    /// Snapshot Original State untuk Bone.
    pub posisi_awal: [f32; 2],
    pub rotasi_awal_derajat: f32,
    #[serde(default)]
    pub rotasi_palsu_awal_derajat: f32,
    pub panjang_awal: f32,
}

impl DataBone {
    pub fn baru(id_unik: String, posisi_pangkal: [f32; 2], panjang: f32, rotasi_derajat: f32) -> Self {
        Self {
            id_unik,
            id_bone_induk: None,
            posisi_pangkal,
            // Point Bone (panjang 0.0) harus diizinkan: tidak ada batas minimum.
            panjang: panjang.clamp(0.0, PANJANG_BONE_MAKS),
            rotasi_lokal_derajat: normalisasi_sudut_derajat(rotasi_derajat),
            rotasi_palsu_derajat: 0.0,
            mode_kinematika: ModeKinematika::FK,
            target_ik: TargetIK::default(),
            daftar_layer_terikat: Vec::new(),
            posisi_awal: posisi_pangkal,
            rotasi_awal_derajat: normalisasi_sudut_derajat(rotasi_derajat),
            rotasi_palsu_awal_derajat: 0.0,
            panjang_awal: panjang.clamp(0.0, PANJANG_BONE_MAKS),
        }
    }

    /// `true` bila bone tidak punya panjang (digambar sebagai crosshair).
    pub fn apakah_point_bone(&self) -> bool {
        self.panjang <= 0.0
    }

    /// Arah visual bone di dunia: True Rotation dunia + Fake Rotation.
    /// Hanya dipakai untuk menggambar gizmo tulang, **bukan** untuk FK.
    pub fn rotasi_visual_derajat(&self, rotasi_dunia_derajat: f32) -> f32 {
        normalisasi_sudut_derajat(rotasi_dunia_derajat + self.rotasi_palsu_derajat)
    }

    pub fn simpan_state_awal(&mut self) {
        self.posisi_awal = self.posisi_pangkal;
        self.rotasi_awal_derajat = self.rotasi_lokal_derajat;
        self.rotasi_palsu_awal_derajat = self.rotasi_palsu_derajat;
        self.panjang_awal = self.panjang;
    }

    pub fn kembalikan_ke_state_awal(&mut self) {
        self.posisi_pangkal = self.posisi_awal;
        self.rotasi_lokal_derajat = self.rotasi_awal_derajat;
        self.rotasi_palsu_derajat = self.rotasi_palsu_awal_derajat;
        self.panjang = self.panjang_awal;
    }

    /// Menghitung posisi ujung tulang berdasarkan rotasi dan panjangnya (FK).
    pub fn hitung_ujung_tulang(&self, rotasi_dunia_derajat: f32) -> [f32; 2] {
        let arah = arah_bone_derajat(rotasi_dunia_derajat);
        [
            self.posisi_pangkal[0] + self.panjang * arah[0],
            self.posisi_pangkal[1] + self.panjang * arah[1],
        ]
    }
}

/// Arah sumbu bone pada sudut tertentu (0° = lurus ke atas, positif searah jarum jam).
///
/// Konvensi ini dipakai bersama oleh FK, IK, gambar bone, dan hit-test ujung bone.
/// Sumbu Y layar/dunia mengarah ke bawah, jadi 0° = (0, -1) dan 90° = (1, 0).
pub fn arah_bone_derajat(derajat: f32) -> [f32; 2] {
    let rad = derajat.to_radians();
    [rad.sin(), -rad.cos()]
}

/// Menghitung posisi & rotasi dunia untuk seluruh rantai tulang (Forward Kinematics).
///
/// Evaluasi dilakukan secara **topologis** (parent selalu dihitung lebih dulu),
/// bukan mengikuti urutan array. Dengan begitu child yang dibuat lebih dulu
/// daripada parent tetap mendapat posisi & rotasi yang benar.
///
/// Fake Rotation (`rotasi_palsu_derajat`) **tidak** ikut dihitung di sini: ia
/// hanya memutar tampilan visual bone, bukan kinematika rantai.
pub fn hitung_fk_rantai(daftar_bone: &mut [DataBone]) -> Vec<([f32; 2], [f32; 2], f32)> {
    let n = daftar_bone.len();
    let mut hasil: Vec<([f32; 2], [f32; 2], f32)> = vec![([0.0, 0.0], [0.0, 0.0], 0.0); n];

    // Peta ID -> indeks agar pencarian induk O(1).
    let peta: std::collections::HashMap<&str, usize> = daftar_bone
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id_unik.as_str(), i))
        .collect();

    let indeks_induk: Vec<Option<usize>> = daftar_bone
        .iter()
        .map(|b| {
            b.id_bone_induk
                .as_deref()
                .and_then(|id| peta.get(id).copied())
                .filter(|&i| i != peta.get(b.id_unik.as_str()).copied().unwrap_or(usize::MAX))
        })
        .collect();

    // Kedalaman = jumlah leluhur; urutkan naik agar induk dievaluasi lebih dulu.
    let mut urutan: Vec<(usize, usize)> = Vec::with_capacity(n);
    for i in 0..n {
        let mut kedalaman = 0usize;
        let mut cur = indeks_induk[i];
        let mut penjaga = 0usize;
        while let Some(p) = cur {
            kedalaman += 1;
            cur = indeks_induk[p];
            penjaga += 1;
            if penjaga > n {
                // Siklus tak terduga: hentikan penelusuran agar tidak infinite loop.
                break;
            }
        }
        urutan.push((kedalaman, i));
    }
    urutan.sort_unstable();

    for (_, i) in urutan {
        let mut rotasi_akumulasi = daftar_bone[i].rotasi_lokal_derajat;
        if let Some(idx_induk) = indeks_induk[i] {
            let (_, ujung_induk, rot_induk) = hasil[idx_induk];
            daftar_bone[i].posisi_pangkal = ujung_induk;
            rotasi_akumulasi += rot_induk;
        }
        let ujung = daftar_bone[i].hitung_ujung_tulang(rotasi_akumulasi);
        hasil[i] = (daftar_bone[i].posisi_pangkal, ujung, rotasi_akumulasi);
    }
    hasil
}

/// Rotasi dunia (**True Rotation** akumulasi) sebuah bone tanpa mengubah data apa pun.
/// Dipakai untuk menghitung arah tampilan gizmo tulang di luar `hitung_fk_rantai`.
pub fn rotasi_dunia_bone(daftar_bone: &[DataBone], indeks: usize) -> f32 {
    let mut total = 0.0;
    let mut cur = Some(indeks);
    let mut penjaga = 0usize;
    while let Some(i) = cur {
        let Some(bone) = daftar_bone.get(i) else {
            break;
        };
        total += bone.rotasi_lokal_derajat;
        cur = bone
            .id_bone_induk
            .as_deref()
            .and_then(|id| daftar_bone.iter().position(|b| b.id_unik == id));
        penjaga += 1;
        if penjaga > daftar_bone.len() {
            break;
        }
    }
    total
}

/// Pose satu bone untuk skinning: pangkal & rotasi dunia pada kondisi saat ini
/// (FK dengan `rotasi_lokal_derajat`) dan pada rest pose bind
/// (FK dengan `rotasi_awal_derajat`), tanpa mengubah data bone asal.
#[derive(Debug, Clone)]
pub struct PoseBoneSkinning {
    pub id_bone: String,
    pub pangkal_saat_ini: [f32; 2],
    pub rotasi_saat_ini_derajat: f32,
    pub pangkal_rest: [f32; 2],
    pub rotasi_rest_derajat: f32,
}

/// Bangun pose skinning seluruh bone (klon internal; input tidak diubah pangkalnya).
pub fn bangun_pose_skinning(daftar_bone: &[DataBone]) -> Vec<PoseBoneSkinning> {
    if daftar_bone.is_empty() {
        return Vec::new();
    }
    let mut salinan_ini = daftar_bone.to_vec();
    let pose_ini = hitung_fk_rantai(&mut salinan_ini);

    let mut salinan_rest = daftar_bone.to_vec();
    for bone in &mut salinan_rest {
        bone.rotasi_lokal_derajat = bone.rotasi_awal_derajat;
    }
    let pose_rest = hitung_fk_rantai(&mut salinan_rest);

    daftar_bone
        .iter()
        .enumerate()
        .map(|(i, bone)| PoseBoneSkinning {
            id_bone: bone.id_unik.clone(),
            pangkal_saat_ini: pose_ini[i].0,
            rotasi_saat_ini_derajat: pose_ini[i].2,
            pangkal_rest: pose_rest[i].0,
            rotasi_rest_derajat: pose_rest[i].2,
        })
        .collect()
}

/// Deformasi satu titik dunia oleh bone lewat *linear blend skinning*.
///
/// Setiap bone memutar titik secara rigid mengelilingi pangkalnya sebesar
/// delta rotasi (saat ini − rest), lalu semua kontribusi dicampur sesuai
/// `bobot` per bone. Sisa bobot di bawah 1.0 menahan titik di posisi rest;
/// total bobot di atas 1.0 dinormalisasi. Titik tanpa bobot tidak bergerak.
pub fn deformasi_titik_oleh_bone(
    titik_dunia: [f32; 2],
    bobot: &std::collections::HashMap<String, f32>,
    daftar_pose: &[PoseBoneSkinning],
) -> [f32; 2] {
    if bobot.is_empty() || daftar_pose.is_empty() {
        return titik_dunia;
    }
    let mut total = 0.0f32;
    let mut hasil = [0.0f32, 0.0f32];
    for (id_bone, w) in bobot.iter() {
        let w = w.clamp(0.0, 1.0);
        if w <= 0.0 {
            continue;
        }
        let Some(pose) = daftar_pose.iter().find(|p| &p.id_bone == id_bone) else {
            continue;
        };
        let delta = (pose.rotasi_saat_ini_derajat - pose.rotasi_rest_derajat).to_radians();
        let (sin_d, cos_d) = delta.sin_cos();
        let rel = [
            titik_dunia[0] - pose.pangkal_rest[0],
            titik_dunia[1] - pose.pangkal_rest[1],
        ];
        // Rotasi searah jarum jam pada layar (konsisten dengan `arah_bone_derajat`):
        // sudut 0 = atas (0,-1) -> sudut 90 = kanan (1,0).
        let diputar = [
            cos_d * rel[0] - sin_d * rel[1],
            sin_d * rel[0] + cos_d * rel[1],
        ];
        hasil[0] += w * (diputar[0] + pose.pangkal_saat_ini[0]);
        hasil[1] += w * (diputar[1] + pose.pangkal_saat_ini[1]);
        total += w;
    }
    if total <= 0.0 {
        return titik_dunia;
    }
    if total > 1.0 {
        [hasil[0] / total, hasil[1] / total]
    } else {
        let sisa = 1.0 - total;
        [
            hasil[0] + sisa * titik_dunia[0],
            hasil[1] + sisa * titik_dunia[1],
        ]
    }
}

/// Pilih bone target Weight Paint untuk sebuah layer.
///
/// Urutan: pilihan eksplisit user di Inspector → bone yang sedang dipilih di
/// Hierarchy (bila yang terpilih adalah bone) → bone pertama yang terikat ke
/// layer → bone pertama yang ada. Mengembalikan `None` bila belum ada bone.
pub fn bone_target_weight_paint(
    daftar_bone: &[DataBone],
    id_layer: &str,
    id_terpilih: Option<&str>,
    pilihan_user: Option<&str>,
) -> Option<String> {
    let ada = |id: &str| daftar_bone.iter().any(|b| b.id_unik == id);
    if let Some(id) = pilihan_user {
        if ada(id) {
            return Some(id.to_string());
        }
    }
    if let Some(id) = id_terpilih {
        if ada(id) {
            return Some(id.to_string());
        }
    }
    if let Some(bone) = daftar_bone
        .iter()
        .find(|b| b.daftar_layer_terikat.iter().any(|l| l == id_layer))
    {
        return Some(bone.id_unik.clone());
    }
    daftar_bone.first().map(|b| b.id_unik.clone())
}

/// Solver Inverse Kinematics 2-Tulang (Law of Cosines) untuk anggota gerak seperti lengan dan kaki.
/// Mengembalikan `(rotasi_pangkal_derajat, rotasi_tengah_lokal_derajat)`.
pub fn hitung_ik_dua_tulang(
    pangkal: [f32; 2],
    panjang_1: f32,
    panjang_2: f32,
    target: [f32; 2],
    balik_tekukan: bool,
) -> (f32, f32) {
    let dx = target[0] - pangkal[0];
    let dy = target[1] - pangkal[1];
    let jarak_mentah = (dx * dx + dy * dy).sqrt();
    let jarak_maks = (panjang_1 + panjang_2 - 0.01).max(0.1);
    let jarak_min = (panjang_1 - panjang_2).abs().max(0.1);
    let d = jarak_mentah.clamp(jarak_min, jarak_maks);

    // Konvensi bone: 0° = atas, jadi sudut target = atan2(dx, -dy).
    let sudut_target = dx.atan2(-dy);

    let cos_a = ((panjang_1 * panjang_1 + d * d - panjang_2 * panjang_2) / (2.0 * panjang_1 * d))
        .clamp(-1.0, 1.0);
    let sudut_a = cos_a.acos();

    let cos_b = ((panjang_1 * panjang_1 + panjang_2 * panjang_2 - d * d) / (2.0 * panjang_1 * panjang_2))
        .clamp(-1.0, 1.0);
    let sudut_b = cos_b.acos();

    let arah = if balik_tekukan { -1.0 } else { 1.0 };
    let rotasi_1 = sudut_target - arah * sudut_a;
    let rotasi_2_lokal = arah * (std::f32::consts::PI - sudut_b);

    (rotasi_1.to_degrees(), rotasi_2_lokal.to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_point_bone_panjang_nol_diizinkan() {
        let bone = DataBone::baru("B - Point".to_string(), [5.0, 5.0], 0.0, 0.0);
        assert_eq!(bone.panjang, 0.0, "panjang 0.0 harus diizinkan (Point Bone)");
        assert!(bone.apakah_point_bone());
        assert_eq!(bone.panjang_awal, 0.0);

        let panjang = DataBone::baru("B - Long".to_string(), [0.0, 0.0], 999.0, 0.0);
        assert_eq!(panjang.panjang, PANJANG_BONE_MAKS, "panjang maksimum 500");
        assert!(!panjang.apakah_point_bone());
    }

    #[test]
    fn uji_fake_rotation_hanya_visual() {
        let mut induk = DataBone::baru("B - Root".to_string(), [0.0, 0.0], 100.0, 0.0);
        // Fake Rotation 90° hanya memutar TAMPILAN induk.
        induk.rotasi_palsu_derajat = 90.0;
        let mut anak = DataBone::baru("B - Child".to_string(), [0.0, 0.0], 50.0, 0.0);
        anak.id_bone_induk = Some("B - Root".to_string());
        let mut daftar = vec![induk, anak];

        let pose = hitung_fk_rantai(&mut daftar);
        // Child tetap di ujung True Rotation induk (0° = atas) = (0, -100), bukan (0, 100).
        assert!(pose[1].0[0].abs() < 1e-3);
        assert!((pose[1].0[1] + 100.0).abs() < 1e-3);
        // Arah visual induk mengikuti Fake Rotation.
        assert!((daftar[0].rotasi_visual_derajat(pose[0].2) - 90.0).abs() < 1e-3);

        // True Rotation benar-benar memutar rantai & memindahkan child.
        daftar[0].rotasi_palsu_derajat = 0.0;
        daftar[0].rotasi_lokal_derajat = 90.0;
        let pose = hitung_fk_rantai(&mut daftar);
        // 90° = searah jarum jam ke kanan: child di (100, 0).
        assert!((pose[1].0[0] - 100.0).abs() < 1e-3);
        assert!(pose[1].0[1].abs() < 1e-3);
    }

    #[test]
    fn uji_skinning_bobot_parsial_dan_penuh() {
        // Bone di pangkal (0,0): rest 0° (ke atas), saat ini 90° (ke kanan).
        let mut bone = DataBone::baru("B - Uji".to_string(), [0.0, 0.0], 100.0, 0.0);
        bone.rotasi_lokal_derajat = 90.0;
        let poses = bangun_pose_skinning(&[bone]);
        let titik = [0.0, -10.0];

        // Tanpa bobot: tidak bergerak.
        let bobot_kosong = std::collections::HashMap::new();
        assert_eq!(deformasi_titik_oleh_bone(titik, &bobot_kosong, &poses), titik);

        // Bobot penuh: ikut berputar 90° ke kanan.
        let bobot_penuh = std::collections::HashMap::from([("B - Uji".to_string(), 1.0)]);
        let p = deformasi_titik_oleh_bone(titik, &bobot_penuh, &poses);
        assert!((p[0] - 10.0).abs() < 1e-3 && p[1].abs() < 1e-3, "bobot penuh: {p:?}");

        // Bobot 0.5: titik di tengah antara rest (0,-10) dan terputar (10,0).
        let bobot_setengah = std::collections::HashMap::from([("B - Uji".to_string(), 0.5)]);
        let p = deformasi_titik_oleh_bone(titik, &bobot_setengah, &poses);
        assert!((p[0] - 5.0).abs() < 1e-3 && (p[1] + 5.0).abs() < 1e-3, "bobot 0.5: {p:?}");
    }

    #[test]
    fn uji_skinning_di_rest_identitas_walau_berbobot() {
        // Regresi: sesudah weight paint, gambar TIDAK boleh berubah selama
        // bone masih di rest (pose saat ini == pose awal).
        let bone = DataBone::baru("B - Diam".to_string(), [3.0, -4.0], 100.0, 25.0);
        let poses = bangun_pose_skinning(&[bone]);
        let bobot = std::collections::HashMap::from([("B - Diam".to_string(), 1.0)]);
        for titik in [[0.0, 0.0], [10.0, -30.0], [-45.0, 12.5]] {
            assert_eq!(deformasi_titik_oleh_bone(titik, &bobot, &poses), titik);
        }
    }

    #[test]
    fn uji_target_bone_weight_paint() {
        let mut b1 = DataBone::baru("B - Satu".to_string(), [0.0, 0.0], 10.0, 0.0);
        b1.daftar_layer_terikat.push("Teeth Top".to_string());
        let b2 = DataBone::baru("B - Dua".to_string(), [0.0, 0.0], 10.0, 0.0);
        let daftar = vec![b1, b2];

        // Pilihan user menang atas bone terpilih.
        assert_eq!(
            bone_target_weight_paint(&daftar, "Teeth Top", Some("B - Satu"), Some("B - Dua")),
            Some("B - Dua".to_string())
        );
        // Bone terpilih di Hierarchy menang atas binding.
        assert_eq!(
            bone_target_weight_paint(&daftar, "Teeth Top", Some("B - Dua"), None),
            Some("B - Dua".to_string())
        );
        // Tanpa pilihan: bone terikat ke layer.
        assert_eq!(
            bone_target_weight_paint(&daftar, "Teeth Top", None, None),
            Some("B - Satu".to_string())
        );
        // Layer tanpa binding: fallback bone pertama; daftar kosong: None.
        assert_eq!(
            bone_target_weight_paint(&daftar, "Layer Lain", None, None),
            Some("B - Satu".to_string())
        );
        assert_eq!(bone_target_weight_paint(&[], "Teeth Top", None, None), None);
    }

    #[test]
    fn uji_weight_paint_memakai_posisi_rest() {
        use crate::model::{SegitigaMesh, VertexMesh};
        let mut mesh = DataMesh {
            id_layer: "Teeth Top".to_string(),
            lebar_layer: 100.0,
            tinggi_layer: 100.0,
            parameter: Default::default(),
            daftar_vertex: vec![VertexMesh {
                posisi_awal: [0.0, 0.0],
                // Terdeformasi manual jauh dari rest; kuas di rest tetap mengenai.
                posisi_saat_ini: [90.0, 90.0],
                uv: [0.5, 0.5],
                adalah_outline: false,
                adalah_batas_siluet: false,
                bobot_tulang: Default::default(),
            }],
            daftar_segitiga: Vec::<SegitigaMesh>::new(),
            spline_mesh_linker_ke: None,
        };
        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 10.0, 1.0, true);
        let w = mesh.daftar_vertex[0].bobot_tulang["B - Uji"];
        assert!((w - 1.0).abs() < 1e-3, "kuas di rest harus memberi bobot penuh: {w}");
    }

    #[test]
    fn uji_kuas_weight_strength_penuh_mengisi_seluruh_inti() {
        use crate::model::{SegitigaMesh, VertexMesh};
        let buat_vertex = |x: f32| VertexMesh {
            posisi_awal: [x, 0.0],
            posisi_saat_ini: [x, 0.0],
            uv: [0.5, 0.5],
            adalah_outline: false,
            adalah_batas_siluet: false,
            bobot_tulang: Default::default(),
        };
        // Radius 100: inti 0..=75, cincin tepi 75..=100.
        let mut mesh = DataMesh {
            id_layer: "Teeth Top".to_string(),
            lebar_layer: 400.0,
            tinggi_layer: 100.0,
            parameter: Default::default(),
            daftar_vertex: vec![
                buat_vertex(0.0),
                buat_vertex(60.0),
                buat_vertex(75.0),
                buat_vertex(87.5),
                buat_vertex(100.0),
            ],
            daftar_segitiga: Vec::<SegitigaMesh>::new(),
            spline_mesh_linker_ke: None,
        };

        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 100.0, 1.0, true);
        let bobot: Vec<f32> = mesh
            .daftar_vertex
            .iter()
            .map(|v| v.bobot_tulang["B - Uji"])
            .collect();
        // Pusat, 60%, dan batas inti 75% semuanya langsung 1.0.
        assert!((bobot[0] - 1.0).abs() < 1e-3, "pusat: {}", bobot[0]);
        assert!((bobot[1] - 1.0).abs() < 1e-3, "60%: {}", bobot[1]);
        assert!((bobot[2] - 1.0).abs() < 1e-3, "batas inti: {}", bobot[2]);
        // Tengah cincin tepi: smoothstep(0.5) = 0.5 -> delta 0.5.
        assert!((bobot[3] - 0.5).abs() < 1e-3, "cincin tepi: {}", bobot[3]);
        // Tepat di tepi kuas: tidak mendapat bobot.
        assert!(bobot[4].abs() < 1e-6, "tepi kuas: {}", bobot[4]);
    }

    #[test]
    fn uji_kuas_weight_strength_sebagian_dan_subtract() {
        use crate::model::{SegitigaMesh, VertexMesh};
        let mut mesh = DataMesh {
            id_layer: "Teeth Top".to_string(),
            lebar_layer: 100.0,
            tinggi_layer: 100.0,
            parameter: Default::default(),
            daftar_vertex: vec![
                VertexMesh {
                    posisi_awal: [0.0, 0.0],
                    posisi_saat_ini: [0.0, 0.0],
                    uv: [0.5, 0.5],
                    adalah_outline: false,
                    adalah_batas_siluet: false,
                    bobot_tulang: Default::default(),
                },
                VertexMesh {
                    posisi_awal: [90.0, 0.0],
                    posisi_saat_ini: [90.0, 0.0],
                    uv: [0.5, 0.5],
                    adalah_outline: false,
                    adalah_batas_siluet: false,
                    bobot_tulang: Default::default(),
                },
            ],
            daftar_segitiga: Vec::<SegitigaMesh>::new(),
            spline_mesh_linker_ke: None,
        };

        // Strength 0.4: pusat (dalam inti) = 0.4; 90% radius = 0.4 × smoothstep sisa.
        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 100.0, 0.4, true);
        let pusat = mesh.daftar_vertex[0].bobot_tulang["B - Uji"];
        let tepi = mesh.daftar_vertex[1].bobot_tulang["B - Uji"];
        assert!((pusat - 0.4).abs() < 1e-3, "strength sebagian di inti: {pusat}");
        assert!(tepi > 0.0 && tepi < 0.4, "falloff di cincin tepi: {tepi}");

        // Add berulang tidak boleh melewati 1.0.
        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 100.0, 1.0, true);
        assert!((mesh.daftar_vertex[0].bobot_tulang["B - Uji"] - 1.0).abs() < 1e-6);

        // Subtract strength 1.0 mengosongkan inti dan tidak turun di bawah 0.0.
        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 100.0, 1.0, false);
        hitung_bobot_vertex(&mut mesh, "B - Uji", [0.0, 0.0], 100.0, 1.0, false);
        assert!(mesh.daftar_vertex[0].bobot_tulang["B - Uji"].abs() < 1e-6);
    }

    #[test]
    fn uji_skinning_bobot_penuh_kaku_tanpa_shear() {
        // Satu bone diputar 90°; dua titik dengan bobot 1.0 harus berputar kaku:
        // jarak dan sudut relatif antar-titik tidak berubah (tidak ada shear).
        let mut bone = DataBone::baru("B - Kaku".to_string(), [10.0, -20.0], 100.0, 0.0);
        bone.rotasi_lokal_derajat = 90.0;
        let poses = bangun_pose_skinning(&[bone]);
        let bobot = std::collections::HashMap::from([("B - Kaku".to_string(), 1.0)]);
        let a = [0.0, -10.0];
        let b = [30.0, -50.0];
        let a2 = deformasi_titik_oleh_bone(a, &bobot, &poses);
        let b2 = deformasi_titik_oleh_bone(b, &bobot, &poses);

        let jarak = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        let jarak_awal = jarak(a, b);
        let jarak_akhir = jarak(a2, b2);
        assert!((jarak_awal - jarak_akhir).abs() < 1e-3, "jarak berubah: {jarak_awal} -> {jarak_akhir}");
        // Vektor relatif juga harus berputar tepat 90° searah jarum jam.
        let rel_awal = [b[0] - a[0], b[1] - a[1]];
        let rel_akhir = [b2[0] - a2[0], b2[1] - a2[1]];
        assert!((rel_akhir[0] + rel_awal[1]).abs() < 1e-3, "x tidak berputar kaku: {rel_akhir:?}");
        assert!((rel_akhir[1] - rel_awal[0]).abs() < 1e-3, "y tidak berputar kaku: {rel_akhir:?}");
    }

    #[test]
    fn uji_fk_topologis_child_dibuat_lebih_dulu() {
        let mut anak = DataBone::baru("B - Child".to_string(), [0.0, 0.0], 50.0, 0.0);
        anak.id_bone_induk = Some("B - Root".to_string());
        let induk = DataBone::baru("B - Root".to_string(), [0.0, 0.0], 100.0, 90.0);
        // Child berada di indeks 0 (dibuat lebih dulu daripada parent).
        let mut daftar = vec![anak, induk];

        let pose = hitung_fk_rantai(&mut daftar);
        // Induk 90° = lurus ke kanan: ujung (100, 0).
        assert!((pose[1].1[0] - 100.0).abs() < 1e-3);
        // Child menempel di ujung induk walau urutan array terbalik.
        assert!((pose[0].0[0] - 100.0).abs() < 1e-3);
    }
}

/// Porsi radius kuas Weight Paint yang menjadi **inti penuh**.
/// Di dalam inti, Strength 1.0 langsung memberi bobot 1.0 (tanpa falloff);
/// falloff halus hanya berlaku di cincin luar inti sampai tepi kuas.
pub const PORSI_INTI_KUAS_WEIGHT: f32 = 0.75;

/// Menghitung / mengaplikasikan kuas Weight Paint dari sebuah Bone ke titik-titik Vertex pada Mesh.
///
/// `pusat_kuas` dan radius harus berada di **koordinat lokal layer** yang sama
/// dengan posisi vertex. Jarak diukur dari `posisi_awal` (rest/bind pose),
/// karena bobot melekat pada vertex rest — bukan posisi yang sedang
/// terdeformasi manual lewat Vertex God.
///
/// Kuas terdiri dari dua zona:
/// - **Inti** (`0 ..= 0.75 × radius`): `delta = kekuatan` (Strength 1.0 = bobot penuh).
/// - **Cincin tepi** (`0.75 × radius .. radius`): `delta = kekuatan × falloff halus`
///   (smoothstep, turun sampai 0 di tepi kuas).
pub fn hitung_bobot_vertex(
    mesh: &mut DataMesh,
    id_bone: &str,
    pusat_kuas: [f32; 2],
    radius_kuas: f32,
    kekuatan: f32,
    tambah: bool,
) {
    let r = radius_kuas.max(1.0);
    let jari_inti = r * PORSI_INTI_KUAS_WEIGHT;
    let lebar_tepi = (r - jari_inti).max(1e-3);
    let kekuatan = kekuatan.clamp(0.0, 1.0);
    for vertex in &mut mesh.daftar_vertex {
        let dx = vertex.posisi_awal[0] - pusat_kuas[0];
        let dy = vertex.posisi_awal[1] - pusat_kuas[1];
        let jarak = (dx * dx + dy * dy).sqrt();
        if jarak <= r {
            let bobot_zona = if jarak <= jari_inti {
                1.0
            } else {
                // Smoothstep: 1 di batas inti, 0 di tepi kuas.
                let t = ((jarak - jari_inti) / lebar_tepi).clamp(0.0, 1.0);
                1.0 - t * t * (3.0 - 2.0 * t)
            };
            let delta = kekuatan * bobot_zona;
            let entri = vertex.bobot_tulang.entry(id_bone.to_string()).or_insert(0.0);
            if tambah {
                *entri = (*entri + delta).clamp(0.0, 1.0);
            } else {
                *entri = (*entri - delta).clamp(0.0, 1.0);
            }
        }
    }
}
