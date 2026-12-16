//! Riwayat Undo / Redo yang hemat memori (maksimal [`BATAS_RIWAYAT_BAWAAN`] langkah).
//!
//! Setiap langkah menyimpan **snapshot ringan** isi proyek: struktur Hierarchy, mesh,
//! bone, warp/spline deformer, dan dopesheet. Buffer piksel layer (`piksel_rgba`) serta
//! `mask_alfa` disimpan sebagai `Arc` di [`crate::model::DataGambarLayer`], jadi menyalin
//! node ke snapshot hanya menambah hitungan referensi — puluhan MB gambar tidak
//! digandakan pada setiap langkah Undo.
//!
//! Alur pemakaian (satu gestur = satu langkah Undo):
//! 1. [`RiwayatAksi::mulai_drag_undo`] dipanggil saat interaksi baru dimulai
//!    (klik, awal drag, atau ketikan). Snapshot hanya diambil bila belum ada yang tertunda.
//! 2. [`RiwayatAksi::selesaikan_drag`] dipanggil saat mouse dilepas; snapshot baru
//!    didorong ke stack bila isi proyek benar-benar berubah (tidak ada langkah kosong).
//! 3. [`RiwayatAksi::jalankan_undo`] / [`RiwayatAksi::jalankan_redo`] memindahkan
//!    snapshot antar dua stack.

use crate::model::{
    DataBone, DataDopesheet, DataMesh, DataSplineDeformer, DataWarpDeformer,
    LayoutBentoBlendShape, NodeHierarki, ParameterBlendShape, ProyekAnimus,
};
use std::collections::{HashMap, VecDeque};

/// Batas bawaan jumlah langkah Undo yang disimpan.
pub const BATAS_RIWAYAT_BAWAAN: usize = 50;

/// Snapshot ringan seluruh isi proyek pada satu titik waktu.
///
/// Snapshot tidak menyimpan buffer piksel layer secara terpisah: `DataGambarLayer`
/// memakai `Arc` untuk `piksel_rgba` dan `mask_alfa`, sehingga clone di sini murah.
#[derive(Debug, Clone)]
pub struct SnapshotProyek {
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
    pub dopesheet: DataDopesheet,
    pub daftar_blend_shape: Vec<ParameterBlendShape>,
    pub layout_bento_blend_shape: LayoutBentoBlendShape,
    pub id_terpilih: Option<String>,
}

impl SnapshotProyek {
    /// Mengambil snapshot isi proyek saat ini.
    pub fn dari_proyek(proyek: &ProyekAnimus) -> Self {
        Self {
            nama_dokumen: proyek.nama_dokumen.clone(),
            lebar_kanvas: proyek.lebar_kanvas,
            tinggi_kanvas: proyek.tinggi_kanvas,
            folder_character: proyek.folder_character.clone(),
            folder_bone: proyek.folder_bone.clone(),
            folder_warp_deformer: proyek.folder_warp_deformer.clone(),
            peta_mesh: proyek.peta_mesh.clone(),
            daftar_bone: proyek.daftar_bone.clone(),
            daftar_warp_deformer: proyek.daftar_warp_deformer.clone(),
            daftar_spline_deformer: proyek.daftar_spline_deformer.clone(),
            dopesheet: proyek.dopesheet.clone(),
            daftar_blend_shape: proyek.daftar_blend_shape.clone(),
            layout_bento_blend_shape: proyek.layout_bento_blend_shape.clone(),
            id_terpilih: proyek.id_terpilih.clone(),
        }
    }

    /// Mengembalikan isi proyek ke kondisi snapshot.
    ///
    /// `mode_kerja` (Rigging / Animating) sengaja **tidak** dipulihkan: Undo tidak boleh
    /// memindahkan user ke mode kerja lain hanya karena aksi dilakukan di mode berbeda.
    pub fn terapkan_ke(&self, proyek: &mut ProyekAnimus) {
        proyek.nama_dokumen = self.nama_dokumen.clone();
        proyek.lebar_kanvas = self.lebar_kanvas;
        proyek.tinggi_kanvas = self.tinggi_kanvas;
        proyek.folder_character = self.folder_character.clone();
        proyek.folder_bone = self.folder_bone.clone();
        proyek.folder_warp_deformer = self.folder_warp_deformer.clone();
        proyek.peta_mesh = self.peta_mesh.clone();
        proyek.daftar_bone = self.daftar_bone.clone();
        proyek.daftar_warp_deformer = self.daftar_warp_deformer.clone();
        proyek.daftar_spline_deformer = self.daftar_spline_deformer.clone();
        proyek.dopesheet = self.dopesheet.clone();
        proyek.daftar_blend_shape = self.daftar_blend_shape.clone();
        proyek.layout_bento_blend_shape = self.layout_bento_blend_shape.clone();
        proyek.id_terpilih = self.id_terpilih.clone();
    }
}

/// Stack Undo / Redo berisi [`SnapshotProyek`].
#[derive(Debug)]
pub struct RiwayatAksi {
    undo: VecDeque<SnapshotProyek>,
    redo: VecDeque<SnapshotProyek>,
    batas: usize,
    /// Snapshot yang diambil di awal interaksi namun belum diputuskan (belum ada perubahan).
    tertunda: Option<(SnapshotProyek, u64)>,
    /// True selama satu gestur (klik/drag/ketikan) masih berjalan.
    drag_terbuka: bool,
}

impl Default for RiwayatAksi {
    fn default() -> Self {
        Self::baru(BATAS_RIWAYAT_BAWAAN)
    }
}

impl RiwayatAksi {
    pub fn baru(batas: usize) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            batas: batas.max(1),
            tertunda: None,
            drag_terbuka: false,
        }
    }

    /// Jumlah langkah Undo yang tersedia.
    pub fn jumlah_undo(&self) -> usize {
        self.undo.len()
    }

    /// Jumlah langkah Redo yang tersedia.
    pub fn jumlah_redo(&self) -> usize {
        self.redo.len()
    }

    pub fn bisa_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn bisa_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Mengosongkan kedua stack (mis. setelah New Project atau Load Rig).
    pub fn bersihkan(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.tertunda = None;
        self.drag_terbuka = false;
    }

    /// Mencatat snapshot **sebelum** aksi diskrit dikerjakan (tombol/menu, bukan drag),
    /// lalu mengosongkan stack Redo karena cabang riwayat berubah.
    pub fn catat_undo_sebelum_aksi(&mut self, proyek: &ProyekAnimus, _label: &str) {
        self.dorong(SnapshotProyek::dari_proyek(proyek));
        self.tertunda = None;
        self.drag_terbuka = false;
    }

    /// Memulai satu gestur Undo (klik / drag / ketikan).
    ///
    /// Snapshot hanya diambil sekali per gestur: pemanggilan berulang selama mouse
    /// bergerak tidak menambah langkah Undo.
    pub fn mulai_drag_undo(&mut self, proyek: &ProyekAnimus, _label: &str) {
        if self.tertunda.is_some() {
            return;
        }
        self.drag_terbuka = true;
        self.tertunda = Some((SnapshotProyek::dari_proyek(proyek), proyek.sidik_keadaan()));
    }

    /// Menutup gestur. Snapshot didorong ke stack hanya bila isi proyek berubah,
    /// sehingga klik tanpa efek tidak menghasilkan langkah Undo kosong.
    /// Mengembalikan `true` bila ada langkah baru yang dicatat.
    pub fn selesaikan_drag(&mut self, proyek: &ProyekAnimus) -> bool {
        self.drag_terbuka = false;
        match self.tertunda.take() {
            Some((snapshot, sidik_awal)) if proyek.sidik_keadaan() != sidik_awal => {
                self.dorong(snapshot);
                true
            }
            _ => false,
        }
    }

    /// Membuang gestur yang sedang berjalan tanpa mencatat langkah Undo
    /// (dipakai setelah Undo/Redo agar snapshot lama tidak ikut didorong).
    pub fn batalkan_drag(&mut self) {
        self.tertunda = None;
        self.drag_terbuka = false;
    }

    /// Membatalkan aksi terakhir. Snapshot kondisi sekarang dipindahkan ke stack Redo.
    pub fn jalankan_undo(&mut self, proyek: &mut ProyekAnimus) -> bool {
        self.batalkan_drag();
        let Some(snapshot) = self.undo.pop_back() else {
            return false;
        };
        self.dorong_redo(SnapshotProyek::dari_proyek(proyek));
        snapshot.terapkan_ke(proyek);
        true
    }

    /// Mengulang aksi yang dibatalkan terakhir.
    pub fn jalankan_redo(&mut self, proyek: &mut ProyekAnimus) -> bool {
        self.batalkan_drag();
        let Some(snapshot) = self.redo.pop_back() else {
            return false;
        };
        self.dorong(SnapshotProyek::dari_proyek(proyek));
        snapshot.terapkan_ke(proyek);
        true
    }

    fn dorong(&mut self, snapshot: SnapshotProyek) {
        self.redo.clear();
        self.undo.push_back(snapshot);
        while self.undo.len() > self.batas {
            self.undo.pop_front();
        }
    }

    fn dorong_redo(&mut self, snapshot: SnapshotProyek) {
        self.redo.push_back(snapshot);
        while self.redo.len() > self.batas {
            self.redo.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        bangun_auto_mesh, DataBone, DataGambarLayer, NodeHierarki, ParameterAutoMesh, PinSpline,
        TipeNode,
    };
    use std::sync::Arc;

    fn proyek_uji() -> ProyekAnimus {
        let mut proyek = ProyekAnimus::baru("Riwayat Test");
        let mut layer = NodeHierarki::buat_node_baru("Hair".to_string(), TipeNode::RasterLayer);
        layer.data_gambar = Some(DataGambarLayer::baru(4, 4, vec![128u8; 4 * 4 * 4]));
        proyek.folder_character.daftar_anak.push(layer);
        proyek.daftar_bone.push(DataBone::baru(
            "B - Hair".to_string(),
            [0.0, 0.0],
            10.0,
            0.0,
        ));
        proyek
    }

    #[test]
    fn uji_undo_dan_redo_memulihkan_isi_proyek() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();
        assert!(!riwayat.bisa_undo() && !riwayat.bisa_redo());

        // Aksi: geser bone (snapshot diambil sebelum perubahan).
        riwayat.mulai_drag_undo(&proyek, "geser bone");
        proyek.daftar_bone[0].panjang = 42.0;
        assert!(riwayat.selesaikan_drag(&proyek));
        assert_eq!(riwayat.jumlah_undo(), 1);

        // Undo mengembalikan panjang semula dan mengisi stack Redo.
        assert!(riwayat.jalankan_undo(&mut proyek));
        assert_eq!(proyek.daftar_bone[0].panjang, 10.0);
        assert!(!riwayat.bisa_undo() && riwayat.bisa_redo());

        // Redo mengulang perubahan.
        assert!(riwayat.jalankan_redo(&mut proyek));
        assert_eq!(proyek.daftar_bone[0].panjang, 42.0);
        assert!(riwayat.bisa_undo() && !riwayat.bisa_redo());

        // Undo pada stack kosong tidak mengubah apa pun.
        assert!(riwayat.jalankan_undo(&mut proyek));
        assert!(!riwayat.jalankan_undo(&mut proyek));
        assert_eq!(proyek.daftar_bone[0].panjang, 10.0);
    }

    #[test]
    fn uji_satu_drag_hanya_satu_langkah_undo() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();

        riwayat.mulai_drag_undo(&proyek, "drag pin");
        for _ in 0..20 {
            proyek.daftar_bone[0].panjang += 1.0;
            // Frame-frame berikutnya selama mouse ditahan tidak menambah snapshot.
            riwayat.mulai_drag_undo(&proyek, "drag pin");
        }
        assert_eq!(
            riwayat.jumlah_undo(),
            0,
            "snapshot baru didorong saat gestur selesai"
        );
        assert!(riwayat.selesaikan_drag(&proyek));
        assert_eq!(riwayat.jumlah_undo(), 1, "satu geser = satu langkah Undo");

        assert!(riwayat.jalankan_undo(&mut proyek));
        assert_eq!(
            proyek.daftar_bone[0].panjang, 10.0,
            "Undo kembali ke kondisi sebelum drag dimulai"
        );
    }

    #[test]
    fn uji_klik_tanpa_perubahan_tidak_menambah_langkah_undo() {
        let proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();
        riwayat.mulai_drag_undo(&proyek, "klik");
        assert!(!riwayat.selesaikan_drag(&proyek));
        assert_eq!(riwayat.jumlah_undo(), 0);
    }

    #[test]
    fn uji_batas_riwayat_membuang_langkah_tertua() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::baru(3);
        for i in 0..10 {
            riwayat.catat_undo_sebelum_aksi(&proyek, "ubah");
            proyek.daftar_bone[0].panjang = i as f32;
        }
        assert_eq!(riwayat.jumlah_undo(), 3, "stack dibatasi 3 langkah");

        // Undo berulang menyentuh langkah tertua yang masih tersimpan (panjang = 6).
        for _ in 0..3 {
            assert!(riwayat.jalankan_undo(&mut proyek));
        }
        assert_eq!(proyek.daftar_bone[0].panjang, 6.0);
        assert!(!riwayat.bisa_undo());
    }

    #[test]
    fn uji_aksi_baru_menghapus_redo() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();

        riwayat.catat_undo_sebelum_aksi(&proyek, "aksi 1");
        proyek.daftar_bone[0].panjang = 20.0;
        riwayat.catat_undo_sebelum_aksi(&proyek, "aksi 2");
        proyek.daftar_bone[0].panjang = 30.0;

        assert!(riwayat.jalankan_undo(&mut proyek));
        assert_eq!(proyek.daftar_bone[0].panjang, 20.0);
        assert!(riwayat.bisa_redo());

        // Aksi baru setelah Undo harus membuang cabang Redo.
        riwayat.catat_undo_sebelum_aksi(&proyek, "aksi 3");
        proyek.daftar_bone[0].panjang = 99.0;
        assert!(!riwayat.bisa_redo(), "cabang redo dibuang oleh aksi baru");
    }

    #[test]
    fn uji_snapshot_tidak_menggandakan_buffer_piksel() {
        let proyek = proyek_uji();
        let snapshot = SnapshotProyek::dari_proyek(&proyek);

        let asli = proyek
            .folder_character
            .cari_node("Hair")
            .and_then(|n| n.data_gambar.as_ref())
            .and_then(|g| g.piksel_rgba.as_ref())
            .expect("layer uji punya piksel");
        let salinan = snapshot
            .folder_character
            .cari_node("Hair")
            .and_then(|n| n.data_gambar.as_ref())
            .and_then(|g| g.piksel_rgba.as_ref())
            .expect("snapshot membawa layer");

        assert!(
            Arc::ptr_eq(asli, salinan),
            "buffer piksel harus dibagi lewat Arc, bukan disalin per langkah Undo"
        );
    }

    #[test]
    fn uji_snapshot_memulihkan_mesh_dan_spline_pin() {
        let mut proyek = proyek_uji();
        proyek.peta_mesh.insert(
            "Hair".to_string(),
            bangun_auto_mesh("Hair", 4.0, 4.0, &ParameterAutoMesh::default()),
        );
        let mut spline = DataSplineDeformer::baru("Hair".to_string());
        spline.daftar_pin.push(PinSpline {
            id_unik: "Spline Deformer Pin 1".to_string(),
            posisi_awal: [1.0, 2.0],
            posisi_saat_ini: [1.0, 2.0],
        });
        proyek.daftar_spline_deformer.push(spline);

        let mut riwayat = RiwayatAksi::default();
        riwayat.mulai_drag_undo(&proyek, "pin");
        proyek.daftar_spline_deformer[0].daftar_pin[0].posisi_saat_ini = [90.0, 90.0];
        proyek.peta_mesh.remove("Hair");
        assert!(riwayat.selesaikan_drag(&proyek));

        assert!(riwayat.jalankan_undo(&mut proyek));
        assert_eq!(
            proyek.daftar_spline_deformer[0].daftar_pin[0].posisi_saat_ini,
            [1.0, 2.0]
        );
        assert!(proyek.peta_mesh.contains_key("Hair"), "mesh ikut dipulihkan");
    }

    #[test]
    fn uji_undo_tidak_mengubah_mode_kerja() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();
        riwayat.catat_undo_sebelum_aksi(&proyek, "aksi");
        proyek.daftar_bone[0].panjang = 55.0;
        proyek.mode_kerja = crate::model::ModeKerja::Animating;

        assert!(riwayat.jalankan_undo(&mut proyek));
        assert_eq!(proyek.mode_kerja, crate::model::ModeKerja::Animating);
        assert_eq!(proyek.daftar_bone[0].panjang, 10.0);
    }

    #[test]
    fn uji_bersihkan_membuang_kedua_stack() {
        let mut proyek = proyek_uji();
        let mut riwayat = RiwayatAksi::default();
        riwayat.catat_undo_sebelum_aksi(&proyek, "aksi");
        proyek.daftar_bone[0].panjang = 5.0;
        assert!(riwayat.jalankan_undo(&mut proyek));
        riwayat.bersihkan();
        assert!(!riwayat.bisa_undo() && !riwayat.bisa_redo());
    }
}
