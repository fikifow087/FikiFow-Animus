use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Kategori folder utama yang tidak dapat dihapus (Immutable Root Folders).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KategoriRoot {
    Character,
    Bone,
    WarpDeformer,
}

impl KategoriRoot {
    pub fn nama_tampilan(&self) -> &'static str {
        match self {
            KategoriRoot::Character => "Character",
            KategoriRoot::Bone => "Bone",
            KategoriRoot::WarpDeformer => "Warp Deformer",
        }
    }

    pub fn boleh_buat_subfolder(&self) -> bool {
        matches!(self, KategoriRoot::Character)
    }
}

/// Jenis node di dalam Hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipeNode {
    FolderRoot(KategoriRoot),
    Group,
    RasterLayer,
    Bone,
    WarpDeformer,
    SplineDeformerPin,
}

/// Transformasi 2D dasar untuk setiap node.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transformasi2D {
    pub posisi: [f32; 2],
    pub rotasi_derajat: f32,
    pub skala: [f32; 2],
}

impl Default for Transformasi2D {
    fn default() -> Self {
        Self {
            posisi: [0.0, 0.0],
            rotasi_derajat: 0.0,
            skala: [1.0, 1.0],
        }
    }
}

/// Snapshot kondisi awal untuk fitur Revert To Original State & Update As Original State.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateAwal {
    pub transformasi: Transformasi2D,
    pub titik_vertex_awal: Vec<[f32; 2]>,
    pub titik_kontrol_warp_awal: Vec<[f32; 2]>,
}

/// Mask alpha terkompresi (maks 128x128) untuk tracing kontur Auto Mesh tanpa menahan buffer RGBA penuh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaskAlfa {
    pub lebar: u32,
    pub tinggi: u32,
    pub alfa: Vec<u8>,
}

impl MaskAlfa {
    /// Membuat `MaskAlfa` dari buffer RGBA8 dengan downscale otomatis ke maks 128 px per sisi.
    pub fn dari_rgba(rgba: &[u8], lebar_asli: u32, tinggi_asli: u32) -> Self {
        const MAKS_DIM: u32 = 128;
        if lebar_asli == 0 || tinggi_asli == 0 || rgba.is_empty() {
            return Self {
                lebar: 0,
                tinggi: 0,
                alfa: Vec::new(),
            };
        }
        let skala = (lebar_asli.max(tinggi_asli) as f32 / MAKS_DIM as f32).max(1.0);
        let lebar = ((lebar_asli as f32 / skala).round() as u32).clamp(1, MAKS_DIM);
        let tinggi = ((tinggi_asli as f32 / skala).round() as u32).clamp(1, MAKS_DIM);
        let mut alfa = vec![0u8; (lebar * tinggi) as usize];

        for y in 0..tinggi {
            let sy0 = ((y as f32 / tinggi as f32) * tinggi_asli as f32) as u32;
            let sy1 = ((((y + 1) as f32 / tinggi as f32) * tinggi_asli as f32).ceil() as u32)
                .min(tinggi_asli)
                .max(sy0 + 1);
            for x in 0..lebar {
                let sx0 = ((x as f32 / lebar as f32) * lebar_asli as f32) as u32;
                let sx1 = ((((x + 1) as f32 / lebar as f32) * lebar_asli as f32).ceil() as u32)
                    .min(lebar_asli)
                    .max(sx0 + 1);
                let mut maks_a = 0u8;
                for sy in sy0..sy1 {
                    let row = (sy * lebar_asli) as usize;
                    for sx in sx0..sx1 {
                        let idx = (row + sx as usize) * 4 + 3;
                        if idx < rgba.len() {
                            maks_a = maks_a.max(rgba[idx]);
                        }
                    }
                }
                alfa[(y * lebar + x) as usize] = maks_a;
            }
        }
        Self { lebar, tinggi, alfa }
    }
}

/// Data gambar raster (piksel_rgba ditahan di RAM agar tekstur bisa di-upload ulang saat filter Viewport berubah).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataGambarLayer {
    pub lebar: u32,
    pub tinggi: u32,
    /// Piksel RGBA8 (opsional; ditahan agar `View > Smoothing` bisa membangun ulang tekstur)
    pub piksel_rgba: Option<Vec<u8>>,
    /// Mask alpha kecil (<=128x128) yang tetap disimpan di RAM untuk Auto Mesh contour tracing.
    #[serde(default)]
    pub mask_alfa: Option<MaskAlfa>,
}

/// Satu node/layer di dalam sistem Hierarchy.
/// Nama (`id_unik`) diperlakukan sebagai Primary Identifier yang wajib unik.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeHierarki {
    pub id_unik: String,
    pub tipe: TipeNode,
    pub terlihat: bool,
    pub terkunci: bool,
    pub terbuka_di_ui: bool,
    pub opasitas_persen: f32,
    pub transformasi: Transformasi2D,
    pub state_awal: Option<StateAwal>,
    pub daftar_anak: Vec<NodeHierarki>,
    /// Daftar ID layer masker untuk Clipping Mask multi-target.
    pub daftar_clipping_mask: Vec<String>,
    /// Data gambar opsional (untuk RasterLayer).
    /// `default` agar file simpanan lama yang tidak membawa field ini tetap dapat dimuat
    /// (Nilai default-nya `None`); `skip_serializing_if` agar field hanya ditulis ke JSON
    /// saat image (`Some`) tersedia — dipakai untuk menyimpan & memulihkan piksel layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_gambar: Option<DataGambarLayer>,
}

impl NodeHierarki {
    pub fn buat_folder_root(kategori: KategoriRoot) -> Self {
        Self {
            id_unik: kategori.nama_tampilan().to_string(),
            tipe: TipeNode::FolderRoot(kategori),
            terlihat: true,
            terkunci: false,
            // Root folder mulai tertutup agar Hierarchy bersih setelah import PSD.
            terbuka_di_ui: false,
            opasitas_persen: 100.0,
            transformasi: Transformasi2D::default(),
            state_awal: None,
            daftar_anak: Vec::new(),
            daftar_clipping_mask: Vec::new(),
            data_gambar: None,
        }
    }

    pub fn buat_node_baru(id_unik: String, tipe: TipeNode) -> Self {
        let transformasi = Transformasi2D::default();
        let state_awal = Some(StateAwal {
            transformasi,
            titik_vertex_awal: Vec::new(),
            titik_kontrol_warp_awal: Vec::new(),
        });
        Self {
            id_unik,
            tipe,
            terlihat: true,
            terkunci: false,
            // Folder/layer baru mulai tertutup; user yang membuka sesuai kebutuhan.
            terbuka_di_ui: false,
            opasitas_persen: 100.0,
            transformasi,
            state_awal,
            daftar_anak: Vec::new(),
            daftar_clipping_mask: Vec::new(),
            data_gambar: None,
        }
    }

    /// Mengumpulkan seluruh ID unik di dalam subtree node ini.
    pub fn kumpulkan_semua_id(&self, hasil: &mut HashSet<String>) {
        hasil.insert(self.id_unik.clone());
        for anak in &self.daftar_anak {
            anak.kumpulkan_semua_id(hasil);
        }
    }

    /// Mengatur status buka/tutup folder secara rekursif (dipakai saat import PSD
    /// supaya seluruh folder mulai dalam keadaan tertutup dan Hierarchy tetap bersih).
    pub fn atur_terbuka_rekursif(&mut self, terbuka: bool) {
        self.terbuka_di_ui = terbuka;
        for anak in &mut self.daftar_anak {
            anak.atur_terbuka_rekursif(terbuka);
        }
    }

    /// Mencari node secara rekursif berdasarkan ID unik.
    pub fn cari_node(&self, target_id: &str) -> Option<&NodeHierarki> {
        if self.id_unik == target_id {
            return Some(self);
        }
        for anak in &self.daftar_anak {
            if let Some(ditemukan) = anak.cari_node(target_id) {
                return Some(ditemukan);
            }
        }
        None
    }

    /// Menghapus node (beserta subtree-nya) berdasarkan ID unik secara rekursif.
    /// Mengembalikan `true` jika ada node yang dihapus.
    pub fn hapus_node(&mut self, target_id: &str) -> bool {
        let jumlah_awal = self.daftar_anak.len();
        self.daftar_anak.retain(|n| n.id_unik != target_id);
        let mut terhapus = self.daftar_anak.len() != jumlah_awal;
        for anak in &mut self.daftar_anak {
            terhapus |= anak.hapus_node(target_id);
        }
        terhapus
    }

    /// Mencari node secara mutable berdasarkan ID unik.
    pub fn cari_node_mut(&mut self, target_id: &str) -> Option<&mut NodeHierarki> {
        if self.id_unik == target_id {
            return Some(self);
        }
        for anak in &mut self.daftar_anak {
            if let Some(ditemukan) = anak.cari_node_mut(target_id) {
                return Some(ditemukan);
            }
        }
        None
    }
}

/// Jenis objek untuk aturan Auto-Prefix ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JenisAutoPrefix {
    Bone,
    WarpDeformer,
    SplineDeformerPin(usize),
}

/// Menghasilkan format ID otomatis sesuai tabel Section 4.2 PRD:
/// - Bone pada "Head 1" -> "B - Head 1"
/// - Warp Deformer pada "Face 1" -> "WD - Face 1"
/// - Spline Deformer Pin -> "Spline Deformer Pin 1..N"
pub fn buat_id_otomatis(
    jenis: JenisAutoPrefix,
    nama_layer_target: &str,
    id_terpakai: &HashSet<String>,
) -> String {
    let kandidat_dasar = match jenis {
        JenisAutoPrefix::Bone => format!("B - {}", nama_layer_target),
        JenisAutoPrefix::WarpDeformer => format!("WD - {}", nama_layer_target),
        JenisAutoPrefix::SplineDeformerPin(nomor) => format!("Spline Deformer Pin {}", nomor),
    };

    if !id_terpakai.contains(&kandidat_dasar) {
        return kandidat_dasar;
    }

    let mut indeks = 2;
    loop {
        let kandidat = format!("{} ({})", kandidat_dasar, indeks);
        if !id_terpakai.contains(&kandidat) {
            return kandidat;
        }
        indeks += 1;
    }
}

/// Memvalidasi apakah sebuah nama layer unik terhadap himpunan ID yang sudah ada.
pub fn validasi_nama_unik(kandidat: &str, id_terpakai: &HashSet<String>) -> bool {
    !kandidat.trim().is_empty() && !id_terpakai.contains(kandidat)
}

#[cfg(test)]
mod tests {
    use super::{KategoriRoot, NodeHierarki, TipeNode};

    #[test]
    fn folder_baru_mulai_tertutup() {
        let root = NodeHierarki::buat_folder_root(KategoriRoot::Character);
        let grup = NodeHierarki::buat_node_baru("Model".to_string(), TipeNode::Group);
        assert!(!root.terbuka_di_ui, "root folder harus mulai tertutup");
        assert!(!grup.terbuka_di_ui, "folder baru harus mulai tertutup");
    }

    #[test]
    fn atur_terbuka_rekursif_menutup_seluruh_folder() {
        let mut root = NodeHierarki::buat_folder_root(KategoriRoot::Character);
        root.terbuka_di_ui = true;
        let mut grup = NodeHierarki::buat_node_baru("Model".to_string(), TipeNode::Group);
        grup.terbuka_di_ui = true;
        let mut subgrup = NodeHierarki::buat_node_baru("Body".to_string(), TipeNode::Group);
        subgrup.terbuka_di_ui = true;
        subgrup
            .daftar_anak
            .push(NodeHierarki::buat_node_baru("Armor".to_string(), TipeNode::RasterLayer));
        grup.daftar_anak.push(subgrup);
        root.daftar_anak.push(grup);

        root.atur_terbuka_rekursif(false);

        assert!(!root.terbuka_di_ui);
        assert!(!root.daftar_anak[0].terbuka_di_ui);
        assert!(!root.daftar_anak[0].daftar_anak[0].terbuka_di_ui);

        root.atur_terbuka_rekursif(true);
        assert!(root.daftar_anak[0].daftar_anak[0].terbuka_di_ui);
    }
}
