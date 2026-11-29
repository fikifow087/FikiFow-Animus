use crate::model::DataMesh;
use serde::{Deserialize, Serialize};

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
    pub panjang: f32,
    pub rotasi_lokal_derajat: f32,
    pub mode_kinematika: ModeKinematika,
    pub target_ik: TargetIK,
    /// Daftar ID layer target yang terikat (digunakan untuk Bind To Layer & Boilerplate Rig Template).
    pub daftar_layer_terikat: Vec<String>,
    /// Snapshot Original State untuk Bone.
    pub posisi_awal: [f32; 2],
    pub rotasi_awal_derajat: f32,
    pub panjang_awal: f32,
}

impl DataBone {
    pub fn baru(id_unik: String, posisi_pangkal: [f32; 2], panjang: f32, rotasi_derajat: f32) -> Self {
        Self {
            id_unik,
            id_bone_induk: None,
            posisi_pangkal,
            panjang: panjang.max(10.0),
            rotasi_lokal_derajat: rotasi_derajat,
            mode_kinematika: ModeKinematika::FK,
            target_ik: TargetIK::default(),
            daftar_layer_terikat: Vec::new(),
            posisi_awal: posisi_pangkal,
            rotasi_awal_derajat: rotasi_derajat,
            panjang_awal: panjang.max(10.0),
        }
    }

    pub fn simpan_state_awal(&mut self) {
        self.posisi_awal = self.posisi_pangkal;
        self.rotasi_awal_derajat = self.rotasi_lokal_derajat;
        self.panjang_awal = self.panjang;
    }

    pub fn kembalikan_ke_state_awal(&mut self) {
        self.posisi_pangkal = self.posisi_awal;
        self.rotasi_lokal_derajat = self.rotasi_awal_derajat;
        self.panjang = self.panjang_awal;
    }

    /// Menghitung posisi ujung tulang berdasarkan rotasi dan panjangnya (FK).
    pub fn hitung_ujung_tulang(&self, rotasi_dunia_derajat: f32) -> [f32; 2] {
        let rad = rotasi_dunia_derajat.to_radians();
        [
            self.posisi_pangkal[0] + self.panjang * rad.cos(),
            self.posisi_pangkal[1] + self.panjang * rad.sin(),
        ]
    }
}

/// Menghitung posisi & rotasi dunia untuk seluruh rantai tulang (Forward Kinematics).
pub fn hitung_fk_rantai(daftar_bone: &mut [DataBone]) -> Vec<([f32; 2], [f32; 2], f32)> {
    let mut hasil: Vec<([f32; 2], [f32; 2], f32)> = vec![([0.0, 0.0], [0.0, 0.0], 0.0); daftar_bone.len()];

    for i in 0..daftar_bone.len() {
        let mut rotasi_akumulasi = daftar_bone[i].rotasi_lokal_derajat;
        if let Some(ref id_induk) = daftar_bone[i].id_bone_induk {
            if let Some(idx_induk) = daftar_bone.iter().position(|b| &b.id_unik == id_induk) {
                let (_, ujung_induk, rot_induk) = hasil[idx_induk];
                daftar_bone[i].posisi_pangkal = ujung_induk;
                rotasi_akumulasi += rot_induk;
            }
        }
        let ujung = daftar_bone[i].hitung_ujung_tulang(rotasi_akumulasi);
        hasil[i] = (daftar_bone[i].posisi_pangkal, ujung, rotasi_akumulasi);
    }
    hasil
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

    let sudut_target = dy.atan2(dx);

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

/// Menghitung / mengaplikasikan kuas Weight Paint dari sebuah Bone ke titik-titik Vertex pada Mesh.
pub fn hitung_bobot_vertex(
    mesh: &mut DataMesh,
    id_bone: &str,
    pusat_kuas: [f32; 2],
    radius_kuas: f32,
    kekuatan: f32,
    tambah: bool,
) {
    let r = radius_kuas.max(1.0);
    for vertex in &mut mesh.daftar_vertex {
        let dx = vertex.posisi_saat_ini[0] - pusat_kuas[0];
        let dy = vertex.posisi_saat_ini[1] - pusat_kuas[1];
        let jarak = (dx * dx + dy * dy).sqrt();
        if jarak <= r {
            let falloff = 1.0 - (jarak / r);
            let delta = kekuatan.clamp(0.0, 1.0) * falloff;
            let entri = vertex.bobot_tulang.entry(id_bone.to_string()).or_insert(0.0);
            if tambah {
                *entri = (*entri + delta).clamp(0.0, 1.0);
            } else {
                *entri = (*entri - delta).clamp(0.0, 1.0);
            }
        }
    }
}
