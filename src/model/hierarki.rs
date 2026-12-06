use crate::model::kompresi_gambar::{dari_base64, decode_png, encode_png, ke_base64};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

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
///
/// Serialisasi disesuaikan agar file `.animus_rig` kecil: piksel di-encode PNG lalu
/// ditulis sebagai Base64 (`png_base64`) dan `mask_alfa` tidak ikut disimpan (dibangun
/// ulang dari piksel saat Load). `cache_png` menyimpan byte PNG terkompresi agar Save
/// kedua dan seterusnya tidak perlu meng-encode ulang layer yang gambarnya tidak berubah.
#[derive(Debug)]
pub struct DataGambarLayer {
    pub lebar: u32,
    pub tinggi: u32,
    /// Piksel RGBA8 (opsional; ditahan agar `View > Smoothing` bisa membangun ulang tekstur).
    /// Dibagi lewat `Arc` agar snapshot Undo/Redo tidak menggandakan buffer gambar.
    pub piksel_rgba: Option<Arc<Vec<u8>>>,
    /// Mask alpha kecil (<=128x128) yang tetap disimpan di RAM untuk Auto Mesh contour tracing.
    /// Dibagi lewat `Arc` agar clone node (snapshot Undo/Redo) tetap murah.
    pub mask_alfa: Option<Arc<MaskAlfa>>,
    /// Cache byte PNG terkompresi (tidak diserialisasi, dibagi antar clone).
    cache_png: Arc<Mutex<Option<Arc<Vec<u8>>>>>,
}

impl Clone for DataGambarLayer {
    fn clone(&self) -> Self {
        Self {
            lebar: self.lebar,
            tinggi: self.tinggi,
            piksel_rgba: self.piksel_rgba.clone(),
            mask_alfa: self.mask_alfa.clone(),
            // Cache dibagi, bukan disalin: clone tidak memaksa encode PNG ulang.
            cache_png: Arc::clone(&self.cache_png),
        }
    }
}

impl DataGambarLayer {
    /// Membuat data gambar baru dan langsung menyiapkan `mask_alfa` (<=128x128).
    pub fn baru(lebar: u32, tinggi: u32, piksel_rgba: Vec<u8>) -> Self {
        let mask_alfa = Some(Arc::new(MaskAlfa::dari_rgba(&piksel_rgba, lebar, tinggi)));
        Self {
            lebar,
            tinggi,
            piksel_rgba: Some(Arc::new(piksel_rgba)),
            mask_alfa,
            cache_png: Arc::new(Mutex::new(None)),
        }
    }

    /// Byte PNG terkompresi milik layer ini (di-cache setelah encode pertama).
    /// `Ok(None)` bila layer memang tidak menyimpan buffer piksel.
    pub fn png_terkompresi(&self) -> Result<Option<Arc<Vec<u8>>>, String> {
        let Some(ref piksel) = self.piksel_rgba else {
            return Ok(None);
        };
        if let Some(cache) = self.cache_png.lock().unwrap().as_ref() {
            return Ok(Some(Arc::clone(cache)));
        }
        let png = Arc::new(encode_png(piksel, self.lebar, self.tinggi)?);
        *self.cache_png.lock().unwrap() = Some(Arc::clone(&png));
        Ok(Some(png))
    }

    /// `true` bila byte PNG sudah tersedia di cache (Save ulang selesai instan).
    pub fn punya_cache_png(&self) -> bool {
        self.cache_png.lock().unwrap().is_some()
    }
}

impl Serialize for DataGambarLayer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let png = self.png_terkompresi().map_err(serde::ser::Error::custom)?;
        let mut state = serializer.serialize_struct("DataGambarLayer", 3)?;
        state.serialize_field("lebar", &self.lebar)?;
        state.serialize_field("tinggi", &self.tinggi)?;
        if let Some(png) = png {
            state.serialize_field("png_base64", &ke_base64(&png))?;
        }
        state.end()
    }
}

impl<'de> Deserialize<'de> for DataGambarLayer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Mentah {
            #[serde(default)]
            lebar: u32,
            #[serde(default)]
            tinggi: u32,
            /// Format baru: PNG terkompresi dalam Base64.
            #[serde(default)]
            png_base64: Option<String>,
            /// Kompatibilitas mundur: array RGBA mentah di JSON (file `.animus_rig` lama).
            #[serde(default)]
            piksel_rgba: Option<Vec<u8>>,
            #[serde(default)]
            mask_alfa: Option<MaskAlfa>,
        }

        let mentah = Mentah::deserialize(deserializer)?;
        let mut data = Self {
            lebar: mentah.lebar,
            tinggi: mentah.tinggi,
            piksel_rgba: None,
            mask_alfa: mentah.mask_alfa.map(Arc::new),
            cache_png: Arc::new(Mutex::new(None)),
        };

        if let Some(teks) = mentah.png_base64 {
            let bytes = dari_base64(&teks)
                .ok_or_else(|| serde::de::Error::custom("Layer image has invalid Base64 data"))?;
            let (lebar, tinggi, piksel) =
                decode_png(&bytes).map_err(serde::de::Error::custom)?;
            data.lebar = lebar;
            data.tinggi = tinggi;
            data.piksel_rgba = Some(Arc::new(piksel));
            *data.cache_png.lock().unwrap() = Some(Arc::new(bytes));
        } else if let Some(piksel) = mentah.piksel_rgba {
            data.piksel_rgba = Some(Arc::new(piksel));
        }

        // `mask_alfa` tidak ikut disimpan; bangun ulang dari piksel agar Auto Mesh tetap bekerja.
        if data.mask_alfa.is_none() {
            if let Some(ref piksel) = data.piksel_rgba {
                data.mask_alfa = Some(Arc::new(MaskAlfa::dari_rgba(
                    piksel,
                    data.lebar,
                    data.tinggi,
                )));
            }
        }
        Ok(data)
    }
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

    /// Membuka seluruh folder induk di sepanjang jalur menuju `target_id`
    /// (mis. `Character` -> `FIKIFOW` -> `Model` -> `Head` -> `Ear Group R`).
    ///
    /// Mengembalikan `true` bila `target_id` ditemukan di dalam subtree ini.
    /// Node target sendiri tidak diubah status buka/tutupnya, dan cabang folder
    /// lain tetap tertutup seperti sebelumnya. Dipakai saat layer dipilih langsung
    /// dari Viewport agar hasilnya langsung terlihat di panel Hierarchy.
    pub fn buka_jalur_ke_node(&mut self, target_id: &str) -> bool {
        if self.id_unik == target_id {
            return true;
        }
        for anak in &mut self.daftar_anak {
            if anak.buka_jalur_ke_node(target_id) {
                self.terbuka_di_ui = true;
                return true;
            }
        }
        false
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

    /// Mengembalikan `true` bila subtree node ini berisi `id_target` (termasuk diri sendiri).
    pub fn berisi_id(&self, id_target: &str) -> bool {
        self.cari_node(id_target).is_some()
    }

    /// Mengembalikan kategori root (`FolderRoot`) bila node ini sendiri adalah root.
    pub fn kategori_root_node(&self) -> Option<KategoriRoot> {
        match self.tipe {
            TipeNode::FolderRoot(kategori) => Some(kategori),
            _ => None,
        }
    }
}

/// Posisi drop saat memindahkan node di Hierarchy (drag-and-drop / Move Up-Down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosisiDropHierarki {
    /// Sisipkan node sumber tepat sebelum node target (di level saudara yang sama).
    SebelumTarget,
    /// Sisipkan node sumber tepat sesudah node target (di level saudara yang sama).
    SesudahTarget,
    /// Masukkan node sumber ke dalam folder/group target sebagai anak.
    KeDalamFolder,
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

/// Prefix ID tetap untuk setiap Bone (`B - <nama>`).
/// Konstanta ini dikunci saat rename: user hanya mengedit bagian nama di belakangnya.
pub const PREFIX_ID_BONE: &str = "B - ";

/// Memisahkan ID Bone menjadi `(prefix tetap, bagian nama yang bisa diedit)`.
/// ID tanpa prefix Bone dikembalikan apa adanya sebagai bagian nama.
pub fn pisahkan_prefix_bone(id: &str) -> (&'static str, &str) {
    match id.strip_prefix(PREFIX_ID_BONE) {
        Some(sisa) => (PREFIX_ID_BONE, sisa),
        None => ("", id),
    }
}

/// Memvalidasi apakah sebuah nama layer unik terhadap himpunan ID yang sudah ada.
pub fn validasi_nama_unik(kandidat: &str, id_terpakai: &HashSet<String>) -> bool {
    !kandidat.trim().is_empty() && !id_terpakai.contains(kandidat)
}

impl NodeHierarki {
    /// Mencari kategori root yang menaungi `id_node` di dalam daftar root.
    fn cari_kategori_di_daftar(daftar_root: &[NodeHierarki], id_node: &str) -> Option<KategoriRoot> {
        for root in daftar_root {
            if root.berisi_id(id_node) {
                return root.kategori_root_node();
            }
        }
        None
    }

    /// Mengambil (lepas) node dengan `id_sumber` dari subtree ini.
    fn ambil_node(&mut self, id_sumber: &str) -> Option<NodeHierarki> {
        if let Some(pos) = self.daftar_anak.iter().position(|n| n.id_unik == id_sumber) {
            return Some(self.daftar_anak.remove(pos));
        }
        for anak in &mut self.daftar_anak {
            if let Some(ditemukan) = anak.ambil_node(id_sumber) {
                return Some(ditemukan);
            }
        }
        None
    }

    /// Menyisipkan `node_sisip` relatif terhadap `id_target` di dalam subtree ini.
    fn sisipkan_relatif(
        &mut self,
        id_target: &str,
        node_sisip: NodeHierarki,
        posisi: PosisiDropHierarki,
    ) -> Result<(), NodeHierarki> {
        if self.id_unik == id_target {
            match posisi {
                PosisiDropHierarki::KeDalamFolder => {
                    self.terbuka_di_ui = true;
                    self.daftar_anak.push(node_sisip);
                    return Ok(());
                }
                PosisiDropHierarki::SebelumTarget | PosisiDropHierarki::SesudahTarget => {
                    self.terbuka_di_ui = true;
                    let idx = if posisi == PosisiDropHierarki::SebelumTarget {
                        0
                    } else {
                        self.daftar_anak.len()
                    };
                    self.daftar_anak.insert(idx, node_sisip);
                    return Ok(());
                }
            }
        }

        if let Some(pos_target) = self.daftar_anak.iter().position(|n| n.id_unik == id_target) {
            match posisi {
                PosisiDropHierarki::KeDalamFolder => {
                    let target = &mut self.daftar_anak[pos_target];
                    target.terbuka_di_ui = true;
                    target.daftar_anak.push(node_sisip);
                    return Ok(());
                }
                PosisiDropHierarki::SebelumTarget => {
                    self.daftar_anak.insert(pos_target, node_sisip);
                    return Ok(());
                }
                PosisiDropHierarki::SesudahTarget => {
                    self.daftar_anak.insert(pos_target + 1, node_sisip);
                    return Ok(());
                }
            }
        }

        let mut node = node_sisip;
        for anak in &mut self.daftar_anak {
            match anak.sisipkan_relatif(id_target, node, posisi) {
                Ok(()) => return Ok(()),
                Err(kembali) => node = kembali,
            }
        }
        Err(node)
    }

    /// Memindahkan node `id_sumber` relatif terhadap `id_target` di dalam daftar root.
    pub fn pindahkan_node(
        daftar_root: &mut [NodeHierarki],
        id_sumber: &str,
        id_target: &str,
        posisi: PosisiDropHierarki,
    ) -> bool {
        if id_sumber == id_target {
            return false;
        }

        let kategori_sumber = Self::cari_kategori_di_daftar(daftar_root, id_sumber);
        let kategori_target = Self::cari_kategori_di_daftar(daftar_root, id_target);
        let (Some(kat_s), Some(kat_t)) = (kategori_sumber, kategori_target) else {
            return false;
        };
        if kat_s != kat_t {
            return false;
        }

        let sumber_adalah_root = daftar_root.iter().any(|r| r.id_unik == id_sumber);
        if sumber_adalah_root {
            return false;
        }
        if let Some(node_sumber) = daftar_root.iter().find_map(|r| r.cari_node(id_sumber)) {
            if matches!(node_sumber.tipe, TipeNode::FolderRoot(_)) {
                return false;
            }
            if node_sumber.berisi_id(id_target) {
                return false;
            }
        } else {
            return false;
        }

        // Tipe node sumber dipakai untuk mengizinkan hierarki parent-child antar-Bone.
        let tipe_sumber = daftar_root
            .iter()
            .find_map(|r| r.cari_node(id_sumber))
            .map(|n| n.tipe);

        let mut posisi_akhir = posisi;
        if posisi_akhir == PosisiDropHierarki::KeDalamFolder {
            if let Some(node_target) = daftar_root.iter().find_map(|r| r.cari_node(id_target)) {
                // Folder biasa selalu bisa jadi induk. Bone bisa menjadi induk Bone
                // (rantai FK bertingkat tanpa batas), tetapi bukan layer/Group.
                let bisa_folder = match node_target.tipe {
                    TipeNode::Group | TipeNode::FolderRoot(_) => true,
                    TipeNode::Bone => tipe_sumber == Some(TipeNode::Bone),
                    _ => false,
                };
                if !bisa_folder {
                    posisi_akhir = PosisiDropHierarki::SesudahTarget;
                }
            } else {
                return false;
            }
        }

        let mut node_sumber: Option<NodeHierarki> = None;
        for root in daftar_root.iter_mut() {
            if let Some(n) = root.ambil_node(id_sumber) {
                node_sumber = Some(n);
                break;
            }
        }
        let Some(node_sumber) = node_sumber else {
            return false;
        };

        let mut node = Some(node_sumber);
        let mut tersisip = false;
        for root in daftar_root.iter_mut() {
            if let Some(n) = node.take() {
                match root.sisipkan_relatif(id_target, n, posisi_akhir) {
                    Ok(()) => {
                        tersisip = true;
                        break;
                    }
                    Err(kembali) => {
                        node = Some(kembali);
                    }
                }
            }
        }
        if !tersisip {
            if let Some(n) = node.take() {
                for root in daftar_root.iter_mut() {
                    if root.kategori_root_node() == Some(kat_s) {
                        root.daftar_anak.push(n);
                        break;
                    }
                }
            }
            return false;
        }
        true
    }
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
    fn buka_jalur_ke_node_membuka_hanya_folder_induk_target() {
        // Character -> FIKIFOW -> Model -> Head -> Ear Group R
        let mut root = NodeHierarki::buat_folder_root(KategoriRoot::Character);
        let mut fikifow = NodeHierarki::buat_node_baru("FIKIFOW".to_string(), TipeNode::Group);
        let mut model = NodeHierarki::buat_node_baru("Model".to_string(), TipeNode::Group);
        let mut head = NodeHierarki::buat_node_baru("Head".to_string(), TipeNode::Group);
        let mut ear = NodeHierarki::buat_node_baru("Ear Group R".to_string(), TipeNode::Group);
        ear.daftar_anak.push(NodeHierarki::buat_node_baru(
            "Ear R".to_string(),
            TipeNode::RasterLayer,
        ));
        head.daftar_anak.push(ear);
        // Cabang lain yang harus tetap tertutup.
        let mut body = NodeHierarki::buat_node_baru("Body".to_string(), TipeNode::Group);
        body.daftar_anak.push(NodeHierarki::buat_node_baru(
            "Torso".to_string(),
            TipeNode::RasterLayer,
        ));
        model.daftar_anak.push(head);
        fikifow.daftar_anak.push(model);
        fikifow.daftar_anak.push(body);
        root.daftar_anak.push(fikifow);
        root.atur_terbuka_rekursif(false);

        assert!(root.buka_jalur_ke_node("Ear R"));

        // Seluruh folder induk di jalur target terbuka.
        assert!(root.terbuka_di_ui);
        let fikifow = &root.daftar_anak[0];
        assert!(fikifow.terbuka_di_ui, "FIKIFOW harus terbuka");
        let model = &fikifow.daftar_anak[0];
        assert!(model.terbuka_di_ui, "Model harus terbuka");
        let head = &model.daftar_anak[0];
        assert!(head.terbuka_di_ui, "Head harus terbuka");
        assert!(head.daftar_anak[0].terbuka_di_ui, "Ear Group R harus terbuka");
        // Cabang folder lain tetap tertutup.
        assert!(
            !fikifow.daftar_anak[1].terbuka_di_ui,
            "Body tidak boleh ikut terbuka"
        );

        // ID yang tidak ada: tidak mengubah apa pun.
        assert!(!root.buka_jalur_ke_node("Tidak Ada"));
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

    // ======= Unit test Drag-and-Drop Reorder Hierarchy =======

    fn buat_proyek_hierarki_uji() -> Vec<super::NodeHierarki> {
        let mut char_root = NodeHierarki::buat_folder_root(KategoriRoot::Character);
        char_root.terbuka_di_ui = true;
        char_root.daftar_anak.push(NodeHierarki::buat_node_baru("Layer A".to_string(), TipeNode::RasterLayer));
        char_root.daftar_anak.push(NodeHierarki::buat_node_baru("Layer B".to_string(), TipeNode::RasterLayer));
        let mut grup = NodeHierarki::buat_node_baru("Group 1".to_string(), TipeNode::Group);
        grup.daftar_anak.push(NodeHierarki::buat_node_baru("Child 1".to_string(), TipeNode::RasterLayer));
        char_root.daftar_anak.push(grup);

        let mut bone_root = NodeHierarki::buat_folder_root(KategoriRoot::Bone);
        bone_root.terbuka_di_ui = true;
        bone_root.daftar_anak.push(NodeHierarki::buat_node_baru("B - Arm".to_string(), TipeNode::Bone));

        let warp_root = NodeHierarki::buat_folder_root(KategoriRoot::WarpDeformer);

        vec![char_root, bone_root, warp_root]
    }

    fn id_anak(root: &NodeHierarki) -> Vec<String> {
        root.daftar_anak.iter().map(|n| n.id_unik.clone()).collect()
    }

    #[test]
    fn uji_pindah_node_move_up() {
        let mut roots = buat_proyek_hierarki_uji();
        // Move "Layer B" sebelum "Layer A" (Move Up).
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Layer B",
            "Layer A",
            super::PosisiDropHierarki::SebelumTarget,
        );
        assert!(ok);
        assert_eq!(id_anak(&roots[0]), vec!["Layer B", "Layer A", "Group 1"]);
    }

    #[test]
    fn uji_pindah_node_move_down() {
        let mut roots = buat_proyek_hierarki_uji();
        // Move "Layer A" sesudah "Layer B" (Move Down).
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Layer A",
            "Layer B",
            super::PosisiDropHierarki::SesudahTarget,
        );
        assert!(ok);
        assert_eq!(id_anak(&roots[0]), vec!["Layer B", "Layer A", "Group 1"]);
    }

    #[test]
    fn uji_pindah_node_masuk_ke_dalam_group() {
        let mut roots = buat_proyek_hierarki_uji();
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Layer A",
            "Group 1",
            super::PosisiDropHierarki::KeDalamFolder,
        );
        assert!(ok);
        // Layer A hilang dari root Character.
        assert_eq!(id_anak(&roots[0]), vec!["Layer B", "Group 1"]);
        // Layer A masuk ke dalam Group 1 dan Group 1 terbuka.
        let grup = roots[0].cari_node("Group 1").unwrap();
        assert!(grup.terbuka_di_ui, "Folder target harus terbuka otomatis");
        assert_eq!(id_anak(grup), vec!["Child 1", "Layer A"]);
    }

    #[test]
    fn uji_pindah_node_tolak_folder_root() {
        let mut roots = buat_proyek_hierarki_uji();
        // Coba drag FolderRoot Character ke dalam Group 1 -> harus ditolak.
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Character",
            "Group 1",
            super::PosisiDropHierarki::KeDalamFolder,
        );
        assert!(!ok, "FolderRoot tidak boleh dipindahkan");
        assert_eq!(roots[0].id_unik, "Character");
        assert_eq!(id_anak(&roots[0]), vec!["Layer A", "Layer B", "Group 1"]);
    }

    #[test]
    fn uji_pindah_node_tolak_lintas_root_character_ke_bone() {
        let mut roots = buat_proyek_hierarki_uji();
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Layer A",
            "B - Arm",
            super::PosisiDropHierarki::SebelumTarget,
        );
        assert!(!ok, "Node tidak boleh pindah lintas KategoriRoot");
        // Pastikan Layer A masih di Character.
        assert_eq!(id_anak(&roots[0]), vec!["Layer A", "Layer B", "Group 1"]);
        assert_eq!(id_anak(&roots[1]), vec!["B - Arm"]);
    }

    #[test]
    fn uji_pindah_bone_ke_dalam_bone_lain() {
        let mut bone_root = NodeHierarki::buat_folder_root(KategoriRoot::Bone);
        bone_root.terbuka_di_ui = true;
        bone_root
            .daftar_anak
            .push(NodeHierarki::buat_node_baru("B - Bone 1".to_string(), TipeNode::Bone));
        bone_root
            .daftar_anak
            .push(NodeHierarki::buat_node_baru("B - Bone 2".to_string(), TipeNode::Bone));
        let mut roots = vec![
            NodeHierarki::buat_folder_root(KategoriRoot::Character),
            bone_root,
            NodeHierarki::buat_folder_root(KategoriRoot::WarpDeformer),
        ];

        // Bone 2 menjadi child Bone 1 (parent-child bertingkat).
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "B - Bone 2",
            "B - Bone 1",
            super::PosisiDropHierarki::KeDalamFolder,
        );
        assert!(ok);
        let induk = roots[1].cari_node("B - Bone 1").unwrap();
        assert!(induk.terbuka_di_ui, "parent Bone harus terbuka otomatis");
        assert_eq!(id_anak(induk), vec!["B - Bone 2"]);

        // Anti-siklus: parent tidak boleh dipindah ke dalam anak/cucunya.
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "B - Bone 1",
            "B - Bone 2",
            super::PosisiDropHierarki::KeDalamFolder,
        );
        assert!(!ok, "Bone tidak boleh di-drop ke subtree-nya sendiri");
        assert!(roots[1].cari_node("B - Bone 1").is_some());
    }

    #[test]
    fn uji_pindah_node_tolak_drop_folder_ke_anaknya_sendiri() {
        let mut roots = buat_proyek_hierarki_uji();
        // Coba drop Group 1 ke dalam Child 1 (anaknya sendiri) -> siklus, harus ditolak.
        let ok = NodeHierarki::pindahkan_node(
            &mut roots,
            "Group 1",
            "Child 1",
            super::PosisiDropHierarki::KeDalamFolder,
        );
        assert!(!ok, "Folder tidak boleh di-drop ke anak/subtree-nya sendiri");
        let grup = roots[0].cari_node("Group 1").unwrap();
        assert_eq!(id_anak(grup), vec!["Child 1"]);
    }
}
