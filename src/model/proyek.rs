use crate::model::{
    buat_id_otomatis, evaluasi_driver_parameter, normalisasi_sudut_derajat,
    terapkan_semua_blend_shape, validasi_nama_unik, DataBone, DataDopesheet, DataMesh,
    DataSplineDeformer, DataWarpDeformer, JenisAutoPrefix, KategoriRoot, LayoutBentoBlendShape,
    NodeHierarki, ParameterBlendShape, PinSpline, TipeNode,
};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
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
    /// Keyframe & timeline ikut disimpan agar indikator Unsaved Changes tidak berbohong
    /// setelah user mengedit Dopesheet. `default` menjaga file `.animus_rig` lama tetap terbaca.
    #[serde(default)]
    pub dopesheet: DataDopesheet,
    #[serde(default)]
    pub daftar_blend_shape: Vec<ParameterBlendShape>,
    #[serde(default)]
    pub layout_bento_blend_shape: LayoutBentoBlendShape,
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
    pub daftar_blend_shape: Vec<ParameterBlendShape>,
    pub layout_bento_blend_shape: LayoutBentoBlendShape,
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
            daftar_blend_shape: Vec::new(),
            layout_bento_blend_shape: LayoutBentoBlendShape::default(),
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

    /// Sidik (hash) isi proyek **tanpa** buffer piksel layer.
    ///
    /// Dipakai indikator Unsaved Changes: selama sidik ini sama dengan sidik saat
    /// terakhir disimpan, proyek dianggap bersih. Buffer piksel tidak ikut di-hash
    /// (bisa puluhan MB) — impor PSD tetap terdeteksi karena ID & dimensi layer berubah.
    pub fn sidik_keadaan(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.nama_dokumen.hash(&mut hasher);
        self.lebar_kanvas.hash(&mut hasher);
        self.tinggi_kanvas.hash(&mut hasher);
        std::mem::discriminant(&self.mode_kerja).hash(&mut hasher);
        hash_node_hierarki(&mut hasher, &self.folder_character);
        hash_node_hierarki(&mut hasher, &self.folder_bone);
        hash_node_hierarki(&mut hasher, &self.folder_warp_deformer);

        // `HashMap` tidak berurutan → urutkan ID agar sidik stabil antar frame.
        let mut id_mesh: Vec<&String> = self.peta_mesh.keys().collect();
        id_mesh.sort();
        for id in id_mesh {
            let mesh = &self.peta_mesh[id];
            id.hash(&mut hasher);
            hash_f32(&mut hasher, mesh.lebar_layer);
            hash_f32(&mut hasher, mesh.tinggi_layer);
            for v in &mesh.daftar_vertex {
                hash_titik(&mut hasher, &v.posisi_awal);
                hash_titik(&mut hasher, &v.posisi_saat_ini);
                // Bobot Weight Paint (per bone, urut ID agar sidik stabil)
                // ikut menentukan status Unsaved Changes.
                let mut id_bobot: Vec<&String> = v.bobot_tulang.keys().collect();
                id_bobot.sort();
                for id_bone in id_bobot {
                    id_bone.hash(&mut hasher);
                    hash_f32(&mut hasher, v.bobot_tulang[id_bone]);
                }
            }
            for t in &mesh.daftar_segitiga {
                t.indeks.hash(&mut hasher);
            }
            mesh.spline_mesh_linker_ke.hash(&mut hasher);
        }

        for bone in &self.daftar_bone {
            bone.id_unik.hash(&mut hasher);
            bone.id_bone_induk.hash(&mut hasher);
            hash_titik(&mut hasher, &bone.posisi_pangkal);
            hash_f32(&mut hasher, bone.panjang);
            hash_f32(&mut hasher, bone.rotasi_lokal_derajat);
            hash_f32(&mut hasher, bone.rotasi_palsu_derajat);
            hash_titik(&mut hasher, &bone.target_ik.posisi_target);
            for layer in &bone.daftar_layer_terikat {
                layer.hash(&mut hasher);
            }
        }

        for warp in &self.daftar_warp_deformer {
            warp.id_unik.hash(&mut hasher);
            hash_f32(&mut hasher, warp.opasitas_persen);
            hash_titik(&mut hasher, &warp.posisi_pusat);
            hash_f32(&mut hasher, warp.lebar);
            hash_f32(&mut hasher, warp.tinggi);
            for titik in &warp.titik_kontrol {
                hash_titik(&mut hasher, titik);
            }
            for layer in &warp.daftar_layer_terikat {
                layer.hash(&mut hasher);
            }
        }

        for spline in &self.daftar_spline_deformer {
            spline.id_layer_mesh.hash(&mut hasher);
            hash_f32(&mut hasher, spline.lebar_pengaruh);
            hash_f32(&mut hasher, spline.kekerasan);
            for pin in &spline.daftar_pin {
                pin.id_unik.hash(&mut hasher);
                hash_titik(&mut hasher, &pin.posisi_awal);
                hash_titik(&mut hasher, &pin.posisi_saat_ini);
            }
        }

        self.dopesheet.total_frame.hash(&mut hasher);
        for track in &self.dopesheet.daftar_track {
            track.id_target.hash(&mut hasher);
            track.nama_properti.hash(&mut hasher);
            for keyframe in &track.daftar_keyframe {
                keyframe.frame.hash(&mut hasher);
                hash_f32(&mut hasher, keyframe.nilai);
            }
        }

        for param in &self.daftar_blend_shape {
            param.id_unik.hash(&mut hasher);
            param.nama.hash(&mut hasher);
            hash_f32(&mut hasher, param.nilai_x);
            hash_f32(&mut hasher, param.nilai_y);
            param.daftar_key_pose.len().hash(&mut hasher);
        }

        hasher.finish()
    }

    /// Mencari Spline Deformer efektif milik sebuah layer.
    ///
    /// Jika layer memiliki Spline Deformer sendiri, kembalikan miliknya.
    /// Jika tidak, ikuti `spline_mesh_linker_ke` pada mesh layer (dengan validasi
    /// anti self-link/siklus) dan kembalikan Spline Deformer milik layer sumber.
    pub fn cari_spline_efektif_layer(&self, id_layer: &str) -> Option<&DataSplineDeformer> {
        if let Some(spline) = self
            .daftar_spline_deformer
            .iter()
            .find(|s| s.id_layer_mesh == id_layer)
        {
            return Some(spline);
        }
        let id_sumber = self
            .peta_mesh
            .get(id_layer)?
            .spline_mesh_linker_ke
            .as_deref()?;
        if id_sumber == id_layer {
            return None;
        }
        self.daftar_spline_deformer
            .iter()
            .find(|s| s.id_layer_mesh == id_sumber)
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

    /// Mendaftarkan `DataBone` + node `Bone` di Hierarchy (dipakai Bone God &
    /// Create Empty Bone). Node langsung dipilih & folder Bone dibuka.
    fn daftarkan_bone(
        &mut self,
        id_bone: String,
        posisi_pangkal: [f32; 2],
        panjang: f32,
        rotasi_palsu_derajat: f32,
    ) -> String {
        self.folder_bone
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                id_bone.clone(),
                TipeNode::Bone,
            ));
        self.folder_bone.terbuka_di_ui = true;

        let mut bone = DataBone::baru(id_bone.clone(), posisi_pangkal, panjang, 0.0);
        bone.rotasi_palsu_derajat = normalisasi_sudut_derajat(rotasi_palsu_derajat);
        bone.rotasi_palsu_awal_derajat = bone.rotasi_palsu_derajat;
        self.daftar_bone.push(bone);
        self.id_terpilih = Some(id_bone.clone());
        id_bone
    }

    /// Bone God: membuat bone baru di posisi dunia hasil klik/drag Viewport.
    ///
    /// `panjang == 0.0` menghasilkan **Point Bone**; panjang > 0 menghasilkan
    /// **Long Bone** yang arah visualnya mengikuti tarikan (`rotasi_palsu_derajat`).
    pub fn buat_bone_god(
        &mut self,
        posisi_pangkal: [f32; 2],
        panjang: f32,
        rotasi_palsu_derajat: f32,
    ) -> String {
        let id_terpakai = self.kumpulkan_semua_id();
        let mut nomor = 1;
        let id_bone = loop {
            let kandidat = format!("B - Bone {}", nomor);
            if !id_terpakai.contains(&kandidat) {
                break kandidat;
            }
            nomor += 1;
        };
        let id_bone = self.daftarkan_bone(id_bone, posisi_pangkal, panjang, rotasi_palsu_derajat);
        self.id_terpilih = Some(id_bone.clone());
        id_bone
    }

    /// Context menu Folder `Bone` → `Create Empty Bone`.
    ///
    /// Bone mandiri di pusat kanvas `[0, 0]` tanpa layer terikat. Nama pertama
    /// `B - Empty`, berikutnya `B - Empty (1)`, `B - Empty (2)`, dst.
    pub fn buat_bone_kosong(&mut self) -> String {
        let id_terpakai = self.kumpulkan_semua_id();
        let dasar = "B - Empty";
        let id_bone = if !id_terpakai.contains(dasar) {
            dasar.to_string()
        } else {
            let mut nomor = 1;
            loop {
                let kandidat = format!("{} ({})", dasar, nomor);
                if !id_terpakai.contains(&kandidat) {
                    break kandidat;
                }
                nomor += 1;
            }
        };
        let id_bone = self.daftarkan_bone(id_bone, [0.0, 0.0], 0.0, 0.0);
        self.id_terpilih = Some(id_bone.clone());
        id_bone
    }

    /// Rename Bone dengan keseluruhan ID sudah final (mis. `B - Hair Front`).
    ///
    /// Memperbarui node Hierarchy, `daftar_bone`, referensi `id_bone_induk` child,
    /// key `bobot_tulang` di semua Mesh, track Dopesheet, dan `id_terpilih`.
    pub fn ganti_nama_bone(&mut self, id_lama: &str, id_baru: &str) -> Result<(), String> {
        if id_lama == id_baru {
            return Ok(());
        }
        if !self.daftar_bone.iter().any(|b| b.id_unik == id_lama) {
            return Err(format!("'{}' is not a Bone", id_lama));
        }
        let id_terpakai = self.kumpulkan_semua_id();
        if !validasi_nama_unik(id_baru, &id_terpakai) {
            return Err(format!("'{}' is already used or empty", id_baru));
        }

        if let Some(node) = self.folder_bone.cari_node_mut(id_lama) {
            node.id_unik = id_baru.to_string();
        }
        for bone in &mut self.daftar_bone {
            if bone.id_unik == id_lama {
                bone.id_unik = id_baru.to_string();
            }
            if bone.id_bone_induk.as_deref() == Some(id_lama) {
                bone.id_bone_induk = Some(id_baru.to_string());
            }
        }
        for mesh in self.peta_mesh.values_mut() {
            for vertex in &mut mesh.daftar_vertex {
                if let Some(bobot) = vertex.bobot_tulang.remove(id_lama) {
                    vertex.bobot_tulang.insert(id_baru.to_string(), bobot);
                }
            }
        }
        for track in &mut self.dopesheet.daftar_track {
            if track.id_target == id_lama {
                track.id_target = id_baru.to_string();
            }
        }
        if self.id_terpilih.as_deref() == Some(id_lama) {
            self.id_terpilih = Some(id_baru.to_string());
        }
        Ok(())
    }

    /// Menyelaraskan `DataBone::id_bone_induk` dengan struktur tree `folder_bone`.
    ///
    /// Dipanggil setelah drag-and-drop Hierarchy: bone yang berada di dalam
    /// subtree Bone lain otomatis menjadi child-nya, dan bone di level root
    /// folder mendapat `None`.
    pub fn sinkronkan_induk_bone(&mut self) {
        fn jelajah(
            node: &NodeHierarki,
            induk_bone: Option<&str>,
            hasil: &mut Vec<(String, Option<String>)>,
        ) {
            for anak in &node.daftar_anak {
                if anak.tipe == TipeNode::Bone {
                    hasil.push((
                        anak.id_unik.clone(),
                        induk_bone.map(|s| s.to_string()),
                    ));
                }
                let induk_baru = if anak.tipe == TipeNode::Bone {
                    Some(anak.id_unik.as_str())
                } else {
                    induk_bone
                };
                jelajah(anak, induk_baru, hasil);
            }
        }

        let mut pemetaan: Vec<(String, Option<String>)> = Vec::new();
        jelajah(&self.folder_bone, None, &mut pemetaan);
        for (id, induk) in pemetaan {
            if let Some(bone) = self.daftar_bone.iter_mut().find(|b| b.id_unik == id) {
                bone.id_bone_induk = induk;
            }
        }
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

    /// Memindahkan node `id_sumber` relatif terhadap `id_target` di Hierarchy.
    ///
    /// Menggabungkan ketiga root folder (Character / Bone / Warp Deformer) menjadi satu
    /// daftar root lalu memanggil `NodeHierarki::pindahkan_node`. Mengembalikan `true`
    /// bila tree berubah.
    pub fn pindahkan_node_hierarki(
        &mut self,
        id_sumber: &str,
        id_target: &str,
        posisi: crate::model::PosisiDropHierarki,
    ) -> bool {
        let mut daftar_root = [
            self.folder_character.clone(),
            self.folder_bone.clone(),
            self.folder_warp_deformer.clone(),
        ];
        let berubah = NodeHierarki::pindahkan_node(&mut daftar_root, id_sumber, id_target, posisi);
        if berubah {
            self.folder_character = daftar_root[0].clone();
            self.folder_bone = daftar_root[1].clone();
            self.folder_warp_deformer = daftar_root[2].clone();
            // Parent-child Bone mengikuti struktur tree setelah reorder.
            self.sinkronkan_induk_bone();
        }
        berubah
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

    /// Menghapus seluruh Spline Deformer Pin milik sebuah layer, baik data pin
    /// (`daftar_spline_deformer`) maupun node-nya di Hierarchy.
    /// Mengembalikan jumlah pin yang dihapus.
    pub fn hapus_semua_spline_pin_layer(&mut self, id_layer: &str) -> usize {
        let jumlah = self
            .daftar_spline_deformer
            .iter()
            .find(|s| s.id_layer_mesh == id_layer)
            .map(|s| s.daftar_pin.len())
            .unwrap_or(0);
        self.daftar_spline_deformer
            .retain(|s| s.id_layer_mesh != id_layer);
        if let Some(node_layer) = self.folder_character.cari_node_mut(id_layer) {
            node_layer
                .daftar_anak
                .retain(|n| n.tipe != TipeNode::SplineDeformerPin);
        }
        jumlah
    }

    /// Menghapus satu Spline Deformer Pin (dipanggil saat node pin dihapus dari Hierarchy),
    /// lalu menormalkan kembali penomoran pin yang tersisa.
    /// Mengembalikan `true` jika pin ditemukan.
    pub fn hapus_spline_pin(&mut self, id_pin: &str) -> bool {
        let Some(indeks) = self
            .daftar_spline_deformer
            .iter()
            .position(|s| s.daftar_pin.iter().any(|p| p.id_unik == id_pin))
        else {
            return false;
        };

        let id_layer = self.daftar_spline_deformer[indeks].id_layer_mesh.clone();
        self.daftar_spline_deformer[indeks]
            .daftar_pin
            .retain(|p| p.id_unik != id_pin);

        if let Some(node_layer) = self.folder_character.cari_node_mut(&id_layer) {
            node_layer.daftar_anak.retain(|n| n.id_unik != id_pin);
        }

        if self.id_terpilih.as_deref() == Some(id_pin) {
            self.id_terpilih = None;
        }

        if self.daftar_spline_deformer[indeks].daftar_pin.is_empty() {
            self.daftar_spline_deformer.remove(indeks);
        } else {
            self.nomori_ulang_pin(indeks);
        }
        true
    }

    /// Menghapus sebuah node Hierarchy beserta data turunannya.
    ///
    /// Untuk node Spline Deformer Pin, data kurvanya ikut dihapus lewat
    /// [`Self::hapus_spline_pin`] yang sekaligus menomori ulang pin yang tersisa
    /// dan menghapus node-nya. Node lain (layer/group) juga membersihkan seluruh
    /// Spline Deformer milik subtree-nya supaya tidak tersisa pin yang hanya
    /// tampil di viewport tanpa node di Hierarchy.
    pub fn hapus_node_hierarki(&mut self, id_node: &str) {
        if self.hapus_spline_pin(id_node) {
            return;
        }

        let mut id_terhapus = HashSet::new();
        if let Some(node) = self.cari_node(id_node) {
            node.kumpulkan_semua_id(&mut id_terhapus);
        }
        id_terhapus.insert(id_node.to_string());

        self.folder_character.hapus_node(id_node);
        self.folder_bone.hapus_node(id_node);
        self.folder_warp_deformer.hapus_node(id_node);
        self.daftar_spline_deformer
            .retain(|s| !id_terhapus.contains(&s.id_layer_mesh));
        self.daftar_bone.retain(|b| !id_terhapus.contains(&b.id_unik));
        self.daftar_warp_deformer
            .retain(|w| !id_terhapus.contains(&w.id_unik));
        // Bersihkan referensi Spline Mesh Linker yang menunjuk ke layer/node yang dihapus.
        for mesh in self.peta_mesh.values_mut() {
            if id_terhapus.contains(mesh.spline_mesh_linker_ke.as_deref().unwrap_or("")) {
                mesh.spline_mesh_linker_ke = None;
            }
        }
        if self
            .id_terpilih
            .as_ref()
            .map_or(false, |id| id_terhapus.contains(id))
        {
            self.id_terpilih = None;
        }
    }

    /// Menormalkan penomoran pin milik satu Spline Deformer supaya bersambung
    /// (`Spline Deformer Pin 1..N`) setelah ada pin yang dihapus.
    fn nomori_ulang_pin(&mut self, indeks_spline: usize) {
        let id_layer = self.daftar_spline_deformer[indeks_spline]
            .id_layer_mesh
            .clone();
        let jumlah = self.daftar_spline_deformer[indeks_spline]
            .daftar_pin
            .len();

        // ID di luar pin layer ini agar nomor baru tidak bentrok dengan objek lain
        let mut id_terpakai = self.kumpulkan_semua_id();
        for pin in &self.daftar_spline_deformer[indeks_spline].daftar_pin {
            id_terpakai.remove(&pin.id_unik);
        }

        let mut pemetaan: Vec<(String, String)> = Vec::new();
        for i in 0..jumlah {
            let id_baru = buat_id_otomatis(
                JenisAutoPrefix::SplineDeformerPin(i + 1),
                &id_layer,
                &id_terpakai,
            );
            id_terpakai.insert(id_baru.clone());
            let id_lama = self.daftar_spline_deformer[indeks_spline].daftar_pin[i]
                .id_unik
                .clone();
            if id_lama != id_baru {
                self.daftar_spline_deformer[indeks_spline].daftar_pin[i].id_unik =
                    id_baru.clone();
                pemetaan.push((id_lama, id_baru));
            }
        }

        if pemetaan.is_empty() {
            return;
        }

        if let Some(node_layer) = self.folder_character.cari_node_mut(&id_layer) {
            for anak in &mut node_layer.daftar_anak {
                if anak.tipe != TipeNode::SplineDeformerPin {
                    continue;
                }
                if let Some((_, baru)) = pemetaan.iter().find(|(lama, _)| lama == &anak.id_unik) {
                    anak.id_unik = baru.clone();
                }
            }
        }

        if let Some(id_terpilih) = self.id_terpilih.clone() {
            if let Some((_, baru)) = pemetaan.iter().find(|(lama, _)| lama == &id_terpilih) {
                self.id_terpilih = Some(baru.clone());
            }
        }
    }

    /// Hapus Mesh milik sebuah layer sekaligus mengembalikan seluruh deformasinya
    /// (transformasi layer, Warp Deformer, Spline Deformer) ke Original State.
    /// Semua Spline Deformer Pin milik layer ikut dihapus. Mengembalikan
    /// `(jumlah_titik, jumlah_segitiga, jumlah_pin)` yang dihapus, atau `None`
    /// jika layer tersebut memang tidak memiliki Mesh.
    pub fn hapus_mesh_layer(&mut self, id_layer: &str) -> Option<(usize, usize, usize)> {
        let mesh = self.peta_mesh.remove(id_layer)?;
        let jumlah_titik = mesh.jumlah_titik();
        let jumlah_segitiga = mesh.jumlah_segitiga();

        let jumlah_pin = self.hapus_semua_spline_pin_layer(id_layer);
        let jumlah = (jumlah_titik, jumlah_segitiga, jumlah_pin);

        self.kembalikan_ke_state_awal(id_layer);
        // Bersihkan referensi Spline Mesh Linker yang menunjuk ke layer yang mesh-nya dihapus.
        for mesh in self.peta_mesh.values_mut() {
            if mesh.spline_mesh_linker_ke.as_deref() == Some(id_layer) {
                mesh.spline_mesh_linker_ke = None;
            }
        }
        for wd in self
            .daftar_warp_deformer
            .iter_mut()
            .filter(|w| w.daftar_layer_terikat.iter().any(|l| l == id_layer))
        {
            wd.kembalikan_ke_state_awal();
        }

        Some(jumlah)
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

    /// Mengevaluasi Driver dan menerapkan seluruh `ParameterBlendShape` secara additive dari Original State.
    pub fn terapkan_blend_shape(&mut self) {
        evaluasi_driver_parameter(&mut self.daftar_blend_shape);
        terapkan_semua_blend_shape(
            &self.daftar_blend_shape,
            &mut self.folder_character,
            &mut self.peta_mesh,
            &mut self.daftar_bone,
            &mut self.daftar_warp_deformer,
        );
    }

    /// Menambah parameter Blend Shape 1D baru dengan ID unik.
    pub fn tambah_parameter_blend_shape_1d(
        &mut self,
        nama: &str,
        min: f32,
        max: f32,
        default: f32,
    ) -> String {
        let himpunan: HashSet<String> = self
            .daftar_blend_shape
            .iter()
            .map(|p| p.id_unik.clone())
            .collect();
        let mut id = nama.to_string();
        let mut n = 2usize;
        while !validasi_nama_unik(&id, &himpunan) {
            id = format!("{} {}", nama, n);
            n += 1;
        }
        let param = ParameterBlendShape::baru_1d(id.clone(), nama.to_string(), min, max, default);
        self.daftar_blend_shape.push(param);
        id
    }

    /// Menambah parameter Blend Shape 2D Grid baru (mis. `3x3`).
    pub fn tambah_parameter_blend_shape_2d(
        &mut self,
        nama: &str,
        kolom: usize,
        baris: usize,
    ) -> String {
        let himpunan: HashSet<String> = self
            .daftar_blend_shape
            .iter()
            .map(|p| p.id_unik.clone())
            .collect();
        let mut id = nama.to_string();
        let mut n = 2usize;
        while !validasi_nama_unik(&id, &himpunan) {
            id = format!("{} {}", nama, n);
            n += 1;
        }
        let param = ParameterBlendShape::baru_2d(id.clone(), nama.to_string(), kolom, baris);
        self.daftar_blend_shape.push(param);
        id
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
            dopesheet: self.dopesheet.clone(),
            daftar_blend_shape: self.daftar_blend_shape.clone(),
            layout_bento_blend_shape: self.layout_bento_blend_shape.clone(),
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
        self.dopesheet = data.dopesheet;
        self.daftar_blend_shape = data.daftar_blend_shape;
        self.layout_bento_blend_shape = data.layout_bento_blend_shape;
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

/// Men-hash satu field `f32` lewat bit-nya (agar stabil & tidak peduli `NaN`).
fn hash_f32<H: Hasher>(hasher: &mut H, nilai: f32) {
    nilai.to_bits().hash(hasher);
}

fn hash_titik<H: Hasher>(hasher: &mut H, titik: &[f32; 2]) {
    hash_f32(hasher, titik[0]);
    hash_f32(hasher, titik[1]);
}

fn hash_node_hierarki<H: Hasher>(hasher: &mut H, node: &NodeHierarki) {
    node.id_unik.hash(hasher);
    std::mem::discriminant(&node.tipe).hash(hasher);
    node.terlihat.hash(hasher);
    node.terkunci.hash(hasher);
    hash_f32(hasher, node.opasitas_persen);
    hash_titik(hasher, &node.transformasi.posisi);
    hash_f32(hasher, node.transformasi.rotasi_derajat);
    hash_titik(hasher, &node.transformasi.skala);
    if let Some(ref awal) = node.state_awal {
        hash_titik(hasher, &awal.transformasi.posisi);
        hash_f32(hasher, awal.transformasi.rotasi_derajat);
        hash_titik(hasher, &awal.transformasi.skala);
        for titik in &awal.titik_vertex_awal {
            hash_titik(hasher, titik);
        }
        for titik in &awal.titik_kontrol_warp_awal {
            hash_titik(hasher, titik);
        }
    }
    for id_mask in &node.daftar_clipping_mask {
        id_mask.hash(hasher);
    }
    if let Some(ref gambar) = node.data_gambar {
        gambar.lebar.hash(hasher);
        gambar.tinggi.hash(hasher);
    }
    for anak in &node.daftar_anak {
        hash_node_hierarki(hasher, anak);
    }
}

#[cfg(test)]
mod tests {
    use super::ProyekAnimus;
    use crate::model::{DataGambarLayer, DataMesh, DataSplineDeformer, NodeHierarki, PinSpline, TipeNode};

    fn gambar_uji(lebar: u32, tinggi: u32) -> DataGambarLayer {
        let mut rgba = vec![0u8; (lebar * tinggi * 4) as usize];
        for y in 0..tinggi {
            for x in 0..lebar {
                let idx = ((y * lebar + x) * 4) as usize;
                rgba[idx] = (x * 3) as u8;
                rgba[idx + 1] = (y * 5) as u8;
                rgba[idx + 2] = 90;
                rgba[idx + 3] = if (x + y) % 7 == 0 { 0 } else { 255 };
            }
        }
        DataGambarLayer::baru(lebar, tinggi, rgba)
    }

    #[test]
    fn uji_simpan_dan_muat_rig_memulihkan_gambar_dan_file_kecil() {
        let akar = std::env::temp_dir().join(format!(
            "fikifow_uji_rig_{}_{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        std::fs::create_dir_all(&akar).unwrap();
        let jalur = akar.join("uji.animus_rig");

        let mut proyek = ProyekAnimus::baru("Uji Simpan");
        let mut node = NodeHierarki::buat_node_baru("Head".to_string(), TipeNode::RasterLayer);
        node.data_gambar = Some(gambar_uji(64, 64));
        proyek.folder_character.daftar_anak.push(node);

        // Save pertama: meng-encode PNG dan menyimpan cache byte terkompresi.
        proyek.simpan_rig_ke_file(&jalur).expect("Save harus berhasil");
        let ukuran = std::fs::metadata(&jalur).unwrap().len();
        let node_disk = proyek.folder_character.cari_node("Head").unwrap();
        let gambar_disk = node_disk.data_gambar.as_ref().unwrap();
        assert!(
            gambar_disk.punya_cache_png(),
            "Save pertama harus mengisi cache PNG"
        );

        // File harus jauh lebih kecil dari array RGBA mentah (64*64*4 byte ≈ 16 KB).
        assert!(
            ukuran < 16 * 1024,
            "file .animus_rig harus terkompresi, ukuran aktual {ukuran} byte"
        );
        let isi = std::fs::read_to_string(&jalur).unwrap();
        assert!(
            isi.contains("png_base64") && !isi.contains("piksel_rgba"),
            "layer harus disimpan sebagai PNG Base64, bukan array integer mentah"
        );
        assert!(
            !isi.contains("mask_alfa"),
            "mask_alfa tidak perlu disimpan (dibangun ulang saat Load)"
        );

        // Save kedua harus memakai cache (byte PNG sama) dan tetap kecil.
        proyek.simpan_rig_ke_file(&jalur).expect("Save kedua harus berhasil");
        assert!(gambar_disk.punya_cache_png());

        let mut dimuat = ProyekAnimus::baru("Kosong");
        dimuat.muat_rig_dari_file(&jalur).expect("Load harus berhasil");

        let gambar_baru = dimuat
            .folder_character
            .cari_node("Head")
            .and_then(|n| n.data_gambar.as_ref())
            .expect("gambar layer harus pulih setelah Load");
        assert_eq!((gambar_baru.lebar, gambar_baru.tinggi), (64, 64));
        assert_eq!(
            gambar_baru.piksel_rgba.as_deref(),
            gambar_disk.piksel_rgba.as_deref(),
            "piksel RGBA harus identik setelah Save & Load"
        );
        assert_eq!(
            gambar_baru.mask_alfa.as_ref().map(|m| m.alfa.clone()),
            gambar_disk.mask_alfa.as_ref().map(|m| m.alfa.clone()),
            "mask_alfa harus dibangun ulang identik saat Load"
        );
        assert!(
            gambar_baru.punya_cache_png(),
            "file yang dimuat harus membawa cache PNG agar Save berikutnya instan"
        );

        std::fs::remove_dir_all(&akar).ok();
    }

    #[test]
    fn uji_sidik_berubah_saat_proyek_diedit() {
        let mut proyek = ProyekAnimus::baru("Sidik");
        let mut node = NodeHierarki::buat_node_baru("Head".to_string(), TipeNode::RasterLayer);
        node.data_gambar = Some(gambar_uji(8, 8));
        proyek.folder_character.daftar_anak.push(node);

        let sidik_awal = proyek.sidik_keadaan();
        assert_eq!(sidik_awal, proyek.sidik_keadaan(), "sidik harus stabil");

        proyek
            .folder_character
            .cari_node_mut("Head")
            .unwrap()
            .opasitas_persen = 42.0;
        assert_ne!(sidik_awal, proyek.sidik_keadaan(), "edit harus menandai dirty");
    }

    #[test]
    fn uji_bone_god_point_long_dan_create_empty_bone() {
        let mut proyek = ProyekAnimus::baru("Bone God");

        let point = proyek.buat_bone_god([10.0, 20.0], 0.0, 0.0);
        assert_eq!(point, "B - Bone 1");
        assert_eq!(proyek.daftar_bone[0].panjang, 0.0);
        assert_eq!(proyek.id_terpilih.as_deref(), Some("B - Bone 1"));

        let long = proyek.buat_bone_god([0.0, 0.0], 60.0, -45.0);
        assert_eq!(long, "B - Bone 2");
        assert!((proyek.daftar_bone[1].panjang - 60.0).abs() < 1e-4);
        assert!((proyek.daftar_bone[1].rotasi_palsu_derajat + 45.0).abs() < 1e-4);
        assert!((proyek.daftar_bone[1].rotasi_lokal_derajat).abs() < 1e-4);
        // Node Hierarchy ikut dibuat di folder Bone.
        assert!(proyek.folder_bone.cari_node("B - Bone 2").is_some());

        assert_eq!(proyek.buat_bone_kosong(), "B - Empty");
        assert_eq!(proyek.buat_bone_kosong(), "B - Empty (1)");
        assert_eq!(proyek.buat_bone_kosong(), "B - Empty (2)");
        // Bone kosong berdiri di pusat kanvas & Point Bone.
        let kosong = proyek
            .daftar_bone
            .iter()
            .find(|b| b.id_unik == "B - Empty (2)")
            .unwrap();
        assert_eq!(kosong.posisi_pangkal, [0.0, 0.0]);
        assert_eq!(kosong.panjang, 0.0);
    }

    #[test]
    fn uji_rename_bone_prefix_dan_referensi_child() {
        let mut proyek = ProyekAnimus::baru("Rename Bone");
        let induk = proyek.buat_bone_god([0.0, 0.0], 100.0, 0.0);
        let anak = proyek.buat_bone_god([0.0, 0.0], 50.0, 0.0);
        // Simulasikan drag Bone 2 ke dalam Bone 1 di Hierarchy.
        assert!(proyek.pindahkan_node_hierarki(
            &anak,
            &induk,
            crate::model::PosisiDropHierarki::KeDalamFolder
        ));
        assert_eq!(
            proyek.daftar_bone[1].id_bone_induk.as_deref(),
            Some(induk.as_str()),
            "drag ke dalam Bone harus menyinkronkan id_bone_induk"
        );

        // Pilih induk agar rename juga menguji pembaruan `id_terpilih`.
        proyek.id_terpilih = Some(induk.clone());
        proyek
            .ganti_nama_bone(&induk, "B - Hair Front")
            .expect("rename harus berhasil");

        assert!(proyek.folder_bone.cari_node("B - Hair Front").is_some());
        assert!(proyek.folder_bone.cari_node(&induk).is_none());
        assert_eq!(
            proyek.daftar_bone[1].id_bone_induk.as_deref(),
            Some("B - Hair Front")
        );
        assert_eq!(proyek.id_terpilih.as_deref(), Some("B - Hair Front"));

        // Nama yang sudah dipakai bone lain ditolak.
        assert!(proyek.ganti_nama_bone(&anak, "B - Hair Front").is_err());
        // Nama kosong ditolak.
        assert!(proyek.ganti_nama_bone(&anak, "").is_err());
    }

    #[test]
    fn uji_cari_spline_efektif_layer_linker() {
        let mut proyek = ProyekAnimus::baru("Linker Test");

        // Layer sumber dengan mesh + spline pin.
        let mut node_base = NodeHierarki::buat_node_baru("Hair Base".to_string(), TipeNode::RasterLayer);
        proyek.folder_character.daftar_anak.push(node_base);
        proyek.peta_mesh.insert(
            "Hair Base".to_string(),
            DataMesh {
                id_layer: "Hair Base".to_string(),
                lebar_layer: 10.0,
                tinggi_layer: 10.0,
                parameter: crate::model::ParameterAutoMesh::default(),
                daftar_vertex: Vec::new(),
                daftar_segitiga: Vec::new(),
                spline_mesh_linker_ke: None,
            },
        );
        let mut spline_base = DataSplineDeformer::baru("Hair Base".to_string());
        spline_base.daftar_pin.push(PinSpline {
            id_unik: "pin1".to_string(),
            posisi_awal: [0.0, 0.0],
            posisi_saat_ini: [0.0, 0.0],
        });
        proyek.daftar_spline_deformer.push(spline_base);

        // Layer target dengan mesh yang ditautkan.
        let mut node_outline = NodeHierarki::buat_node_baru("Hair Outline".to_string(), TipeNode::RasterLayer);
        proyek.folder_character.daftar_anak.push(node_outline);
        proyek.peta_mesh.insert(
            "Hair Outline".to_string(),
            DataMesh {
                id_layer: "Hair Outline".to_string(),
                lebar_layer: 10.0,
                tinggi_layer: 10.0,
                parameter: crate::model::ParameterAutoMesh::default(),
                daftar_vertex: Vec::new(),
                daftar_segitiga: Vec::new(),
                spline_mesh_linker_ke: Some("Hair Base".to_string()),
            },
        );

        // Resolusi: mengembalikan spline milik Hair Base.
        let efektif = proyek.cari_spline_efektif_layer("Hair Outline");
        assert!(efektif.is_some());
        assert_eq!(efektif.unwrap().id_layer_mesh, "Hair Base");

        // Lepas link -> None (tidak ada spline sendiri).
        proyek
            .peta_mesh
            .get_mut("Hair Outline")
            .unwrap()
            .spline_mesh_linker_ke = None;
        assert!(proyek.cari_spline_efektif_layer("Hair Outline").is_none());

        // Layer sumber tidak ada -> None.
        proyek
            .peta_mesh
            .get_mut("Hair Outline")
            .unwrap()
            .spline_mesh_linker_ke = Some("TidakAda".to_string());
        assert!(proyek.cari_spline_efektif_layer("Hair Outline").is_none());

        // Self-link ditolak.
        proyek
            .peta_mesh
            .get_mut("Hair Outline")
            .unwrap()
            .spline_mesh_linker_ke = Some("Hair Outline".to_string());
        assert!(proyek.cari_spline_efektif_layer("Hair Outline").is_none());
    }
}
