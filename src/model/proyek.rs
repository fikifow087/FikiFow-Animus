use crate::model::{
    buat_id_otomatis, DataBone, DataDopesheet, DataMesh, DataSplineDeformer, DataWarpDeformer,
    JenisAutoPrefix, KategoriRoot, NodeHierarki, PinSpline, TipeNode,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Mode kerja utama pada top toolbar (terinspirasi dari persona bar Affinity v3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModeKerja {
    Rigging,
    Animating,
}

/// Format file simpanan khusus Rigging Mode (Live2D-Style Decoupled Save).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSimpananRig {
    pub versi_format: String,
    pub nama_dokumen: String,
    pub lebar_kanvas: u32,
    pub tinggi_kanvas: u32,
    pub folder_character: NodeHierarki,
    pub folder_bone: NodeHierarki,
    pub folder_warp_deformer: NodeHierarki,
    pub peta_mesh: HashMap<String, DataMesh>,
    pub daftar_bone: Vec<DataBone>,
    pub daftar_warp_deformer: Vec<DataWarpDeformer>,
    pub daftar_spline_deformer: Vec<DataSplineDeformer>,
}

/// Format file simpanan khusus Animating Mode (hanya data animasi & keyframe).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataSimpananAnimasi {
    pub versi_format: String,
    pub nama_dokumen_rig: String,
    pub dopesheet: DataDopesheet,
}

/// State proyek utama FIKIFOW Animus.
#[derive(Debug, Clone)]
pub struct ProyekAnimus {
    pub nama_dokumen: String,
    pub mode_kerja: ModeKerja,
    pub lebar_kanvas: u32,
    pub tinggi_kanvas: u32,
    pub folder_character: NodeHierarki,
    pub folder_bone: NodeHierarki,
    pub folder_warp_deformer: NodeHierarki,
    pub peta_mesh: HashMap<String, DataMesh>,
    pub daftar_bone: Vec<DataBone>,
    pub daftar_warp_deformer: Vec<DataWarpDeformer>,
    pub daftar_spline_deformer: Vec<DataSplineDeformer>,
    pub dopesheet: DataDopesheet,
    pub id_terpilih: Option<String>,
}

impl Default for ProyekAnimus {
    fn default() -> Self {
        Self::baru("Untitled Project - FIKIFOW")
    }
}

impl ProyekAnimus {
    /// Membuat proyek kosong dengan 3 Immutable Root Folders: Character, Bone, Warp Deformer.
    pub fn baru(nama_dokumen: &str) -> Self {
        Self {
            nama_dokumen: nama_dokumen.to_string(),
            mode_kerja: ModeKerja::Rigging,
            lebar_kanvas: 1280,
            tinggi_kanvas: 1024,
            folder_character: NodeHierarki::buat_folder_root(KategoriRoot::Character),
            folder_bone: NodeHierarki::buat_folder_root(KategoriRoot::Bone),
            folder_warp_deformer: NodeHierarki::buat_folder_root(KategoriRoot::WarpDeformer),
            peta_mesh: HashMap::new(),
            daftar_bone: Vec::new(),
            daftar_warp_deformer: Vec::new(),
            daftar_spline_deformer: Vec::new(),
            dopesheet: DataDopesheet::default(),
            id_terpilih: None,
        }
    }

    /// Mengumpulkan seluruh ID unik di ketiga root folder.
    pub fn kumpulkan_semua_id(&self) -> HashSet<String> {
        let mut himpunan = HashSet::new();
        self.folder_character.kumpulkan_semua_id(&mut himpunan);
        self.folder_bone.kumpulkan_semua_id(&mut himpunan);
        self.folder_warp_deformer.kumpulkan_semua_id(&mut himpunan);
        himpunan
    }

    /// Memeriksa apakah sebuah layer ID ada di dalam folder `Character`.
    pub fn apakah_layer_ada_di_character(&self, id_layer: &str) -> bool {
        self.folder_character.cari_node(id_layer).is_some()
    }

    /// Mencari node di mana saja dalam ketiga root folder.
    pub fn cari_node(&self, id_unik: &str) -> Option<&NodeHierarki> {
        self.folder_character
            .cari_node(id_unik)
            .or_else(|| self.folder_bone.cari_node(id_unik))
            .or_else(|| self.folder_warp_deformer.cari_node(id_unik))
    }

    /// Mencari node secara mutable di mana saja dalam ketiga root folder.
    pub fn cari_node_mut(&mut self, id_unik: &str) -> Option<&mut NodeHierarki> {
        if let Some(n) = self.folder_character.cari_node_mut(id_unik) {
            return Some(n);
        }
        if let Some(n) = self.folder_bone.cari_node_mut(id_unik) {
            return Some(n);
        }
        self.folder_warp_deformer.cari_node_mut(id_unik)
    }

    /// Membuat Bone baru untuk layer target tertentu dengan Auto-Prefix `B - <Nama>`.
    pub fn tambah_bone_untuk_layer(
        &mut self,
        nama_layer_target: &str,
        posisi_pangkal: [f32; 2],
        panjang: f32,
    ) -> String {
        let id_terpakai = self.kumpulkan_semua_id();
        let id_bone = buat_id_otomatis(JenisAutoPrefix::Bone, nama_layer_target, &id_terpakai);

        let node_bone = NodeHierarki::buat_node_baru(id_bone.clone(), TipeNode::Bone);
        self.folder_bone.daftar_anak.push(node_bone);

        let mut bone = DataBone::baru(id_bone.clone(), posisi_pangkal, panjang, 0.0);
        if self.apakah_layer_ada_di_character(nama_layer_target) {
            bone.daftar_layer_terikat.push(nama_layer_target.to_string());
        }
        self.daftar_bone.push(bone);
        self.id_terpilih = Some(id_bone.clone());
        id_bone
    }

    /// Membuat Warp Deformer baru untuk layer target tertentu dengan Auto-Prefix `WD - <Nama>`.
    pub fn tambah_warp_deformer_untuk_layer(
        &mut self,
        nama_layer_target: &str,
        posisi_pusat: [f32; 2],
        lebar: f32,
        tinggi: f32,
    ) -> String {
        let id_terpakai = self.kumpulkan_semua_id();
        let id_wd = buat_id_otomatis(
            JenisAutoPrefix::WarpDeformer,
            nama_layer_target,
            &id_terpakai,
        );

        let node_wd = NodeHierarki::buat_node_baru(id_wd.clone(), TipeNode::WarpDeformer);
        self.folder_warp_deformer.daftar_anak.push(node_wd);

        let mut wd = DataWarpDeformer::baru(id_wd.clone(), posisi_pusat, lebar, tinggi, 3, 3);
        if self.apakah_layer_ada_di_character(nama_layer_target) {
            wd.daftar_layer_terikat.push(nama_layer_target.to_string());
        }
        self.daftar_warp_deformer.push(wd);
        self.id_terpilih = Some(id_wd.clone());
        id_wd
    }

    /// Menambahkan Spline Deformer Pin sebagai child dari layer Mesh target (`Spline Deformer Pin 1..N`).
    pub fn tambah_spline_pin_pada_layer(
        &mut self,
        id_layer_mesh: &str,
        posisi: [f32; 2],
    ) -> Option<String> {
        let id_terpakai = self.kumpulkan_semua_id();
        let nomor_berikutnya = self
            .daftar_spline_deformer
            .iter()
            .find(|s| s.id_layer_mesh == id_layer_mesh)
            .map(|s| s.daftar_pin.len() + 1)
            .unwrap_or(1);

        let id_pin = buat_id_otomatis(
            JenisAutoPrefix::SplineDeformerPin(nomor_berikutnya),
            id_layer_mesh,
            &id_terpakai,
        );

        let node_layer = self.folder_character.cari_node_mut(id_layer_mesh)?;
        node_layer
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(id_pin.clone(), TipeNode::SplineDeformerPin));

        if let Some(spline) = self
            .daftar_spline_deformer
            .iter_mut()
            .find(|s| s.id_layer_mesh == id_layer_mesh)
        {
            spline.daftar_pin.push(PinSpline {
                id_unik: id_pin.clone(),
                posisi_awal: posisi,
                posisi_saat_ini: posisi,
            });
        } else {
            let mut spline = DataSplineDeformer::baru(id_layer_mesh.to_string());
            spline.daftar_pin.push(PinSpline {
                id_unik: id_pin.clone(),
                posisi_awal: posisi,
                posisi_saat_ini: posisi,
            });
            self.daftar_spline_deformer.push(spline);
        }

        Some(id_pin)
    }

    /// Revert To Original State untuk node terpilih.
    pub fn kembalikan_ke_state_awal(&mut self, id_node: &str) {
        if let Some(node) = self.cari_node_mut(id_node) {
            if let Some(ref awal) = node.state_awal {
                node.transformasi = awal.transformasi;
            }
        }
        if let Some(mesh) = self.peta_mesh.get_mut(id_node) {
            mesh.reset_ke_awal();
        }
        if let Some(bone) = self.daftar_bone.iter_mut().find(|b| b.id_unik == id_node) {
            bone.kembalikan_ke_state_awal();
        }
        if let Some(wd) = self
            .daftar_warp_deformer
            .iter_mut()
            .find(|w| w.id_unik == id_node)
        {
            wd.kembalikan_ke_state_awal();
        }
        if let Some(spline) = self
            .daftar_spline_deformer
            .iter_mut()
            .find(|s| s.id_layer_mesh == id_node)
        {
            spline.kembalikan_ke_state_awal();
        }
    }

    /// Update As Original State untuk node terpilih.
    pub fn perbarui_sebagai_state_awal(&mut self, id_node: &str) {
        if let Some(node) = self.cari_node_mut(id_node) {
            let transformasi_baru = node.transformasi;
            if let Some(ref mut awal) = node.state_awal {
                awal.transformasi = transformasi_baru;
            }
        }
        if let Some(mesh) = self.peta_mesh.get_mut(id_node) {
            mesh.perbarui_posisi_awal();
        }
        if let Some(bone) = self.daftar_bone.iter_mut().find(|b| b.id_unik == id_node) {
            bone.simpan_state_awal();
        }
        if let Some(wd) = self
            .daftar_warp_deformer
            .iter_mut()
            .find(|w| w.id_unik == id_node)
        {
            wd.simpan_state_awal();
        }
        if let Some(spline) = self
            .daftar_spline_deformer
            .iter_mut()
            .find(|s| s.id_layer_mesh == id_node)
        {
            spline.simpan_state_awal();
        }
    }

    /// Menyimpan file Rig (Rigging Mode — Live2D-style decoupled save).
    pub fn simpan_rig_ke_file(&self, jalur: &Path) -> Result<(), String> {
        let data = DataSimpananRig {
            versi_format: "0.1.0".to_string(),
            nama_dokumen: self.nama_dokumen.clone(),
            lebar_kanvas: self.lebar_kanvas,
            tinggi_kanvas: self.tinggi_kanvas,
            folder_character: self.folder_character.clone(),
            folder_bone: self.folder_bone.clone(),
            folder_warp_deformer: self.folder_warp_deformer.clone(),
            peta_mesh: self.peta_mesh.clone(),
            daftar_bone: self.daftar_bone.clone(),
            daftar_warp_deformer: self.daftar_warp_deformer.clone(),
            daftar_spline_deformer: self.daftar_spline_deformer.clone(),
        };
        let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        std::fs::write(jalur, json).map_err(|e| e.to_string())
    }

    /// Memuat file Rig.
    pub fn muat_rig_dari_file(&mut self, jalur: &Path) -> Result<(), String> {
        let isi = std::fs::read_to_string(jalur).map_err(|e| e.to_string())?;
        let data: DataSimpananRig = serde_json::from_str(&isi).map_err(|e| e.to_string())?;
        self.nama_dokumen = data.nama_dokumen;
        self.lebar_kanvas = data.lebar_kanvas;
        self.tinggi_kanvas = data.tinggi_kanvas;
        self.folder_character = data.folder_character;
        self.folder_bone = data.folder_bone;
        self.folder_warp_deformer = data.folder_warp_deformer;
        self.peta_mesh = data.peta_mesh;
        self.daftar_bone = data.daftar_bone;
        self.daftar_warp_deformer = data.daftar_warp_deformer;
        self.daftar_spline_deformer = data.daftar_spline_deformer;
        Ok(())
    }

    /// Menyimpan file Animasi (Animating Mode — hanya keyframe & timeline).
    pub fn simpan_animasi_ke_file(&self, jalur: &Path) -> Result<(), String> {
        let data = DataSimpananAnimasi {
            versi_format: "0.1.0".to_string(),
            nama_dokumen_rig: self.nama_dokumen.clone(),
            dopesheet: self.dopesheet.clone(),
        };
        let json = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        std::fs::write(jalur, json).map_err(|e| e.to_string())
    }

    /// Memuat file Animasi.
    pub fn muat_animasi_dari_file(&mut self, jalur: &Path) -> Result<(), String> {
        let isi = std::fs::read_to_string(jalur).map_err(|e| e.to_string())?;
        let data: DataSimpananAnimasi = serde_json::from_str(&isi).map_err(|e| e.to_string())?;
        self.dopesheet = data.dopesheet;
        Ok(())
    }
}
