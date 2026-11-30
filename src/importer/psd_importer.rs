use crate::debug_log::tulis_log_file;
use crate::model::{
    DataGambarLayer, MaskAlfa, NodeHierarki, ProyekAnimus, StateAwal, TipeNode, Transformasi2D,
};
use psd::Psd;
use rand::distributions::Alphanumeric;
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Batas maksimum dimensi tekstur per layer agar RAM & VRAM tetap ringan di Intel HD 3000/4000.
const BATAS_MAKS_TEKSTUR_PX: u32 = 1024;

/// Opsi dialog impor file `.psd` sesuai Section 3.2 PRD.
#[derive(Debug, Clone)]
pub struct OpsiImporPsd {
    pub randomize_duplicated_layer_name: bool,
}

impl Default for OpsiImporPsd {
    fn default() -> Self {
        Self {
            randomize_duplicated_layer_name: true,
        }
    }
}

/// Hasil ringkasan proses impor `.psd`.
#[derive(Debug, Clone)]
pub struct HasilImporPsd {
    pub lebar_kanvas: u32,
    pub tinggi_kanvas: u32,
    pub jumlah_layer_diimpor: usize,
    pub jumlah_layer_diabaikan: usize,
    pub daftar_peringatan: Vec<String>,
}

/// Hasil parsing PSD di background thread sebelum digabungkan ke `ProyekAnimus`.
#[derive(Debug, Clone)]
pub struct DataHasilImporPsd {
    pub nama_dokumen_baru: Option<String>,
    pub daftar_node: Vec<NodeHierarki>,
    pub ringkasan: HasilImporPsd,
}

/// Menghasilkan nama acak format `Layer_<HurufAcak>` (contoh: `Layer_12fgh`)
/// saat opsi `Randomize duplicated layer name` aktif.
pub fn acak_nama_duplikat(id_terpakai: &HashSet<String>) -> String {
    let mut rng = rand::thread_rng();
    loop {
        let sufiks: String = (0..5)
            .map(|_| {
                let c = rng.sample(Alphanumeric) as char;
                c.to_ascii_lowercase()
            })
            .collect();
        let kandidat = format!("Layer_{}", sufiks);
        if !id_terpakai.contains(&kandidat) {
            return kandidat;
        }
    }
}

/// Memeriksa apakah sebuah layer PSD masuk dalam Ignore List (Adjustment, FX, Filter) sesuai Section 3.2.
fn apakah_layer_diabaikan(nama: &str) -> bool {
    let n = nama.to_ascii_lowercase();
    const KATA_KUNCI_ABAI: &[&str] = &[
        "adjustment",
        "hue/saturation",
        "hue / saturation",
        "levels",
        "curves",
        "brightness",
        "vibrance",
        "color balance",
        "gradient map",
        "selective color",
        "channel mixer",
        "black & white",
        "photo filter",
        "color lookup",
        "exposure",
        "posterize",
        "threshold",
        "invert",
        "fx ",
        " fx",
        "fx1",
        "fx2",
        "fx3",
        "fx4",
        "fx5",
        "filter",
    ];
    KATA_KUNCI_ABAI.iter().any(|k| n.contains(k))
}

/// Menjamin nama node unik di seluruh proyek.
fn pastikan_nama_unik(
    nama_asli: &str,
    id_terpakai: &mut HashSet<String>,
    randomize: bool,
    daftar_peringatan: &mut Vec<String>,
) -> String {
    let hasil = if id_terpakai.contains(nama_asli) {
        if randomize {
            let acak = acak_nama_duplikat(id_terpakai);
            daftar_peringatan.push(format!(
                "Duplicated layer '{}' randomized to '{}'",
                nama_asli, acak
            ));
            acak
        } else {
            let mut indeks = 2;
            loop {
                let kandidat = format!("{}_{}", nama_asli, indeks);
                if !id_terpakai.contains(&kandidat) {
                    daftar_peringatan.push(format!(
                        "Duplicated layer '{}' renamed to '{}' for unique ID",
                        nama_asli, kandidat
                    ));
                    break kandidat;
                }
                indeks += 1;
            }
        }
    } else {
        nama_asli.to_string()
    };
    id_terpakai.insert(hasil.clone());
    hasil
}

/// Memotong buffer RGBA kanvas penuh ke bounding box paling ketat dari piksel non-transparan (`alpha > 0`),
/// dan melakukan downscale ringan jika melebihi `BATAS_MAKS_TEKSTUR_PX` agar RAM & VRAM tetap hemat.
/// Mengembalikan `(x_min, y_min, lebar_asli_trim, tinggi_asli_trim, lebar_tex, tinggi_tex, piksel_tex)`.
fn potong_trim_dan_skala_rgba(
    rgba_penuh: &[u8],
    lebar_kanvas: u32,
    kiri: u32,
    atas: u32,
    kanan: u32,
    bawah: u32,
) -> Option<(u32, u32, u32, u32, u32, u32, Vec<u8>)> {
    let stride_sumber = (lebar_kanvas * 4) as usize;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;

    for y in atas..bawah {
        let awal_baris = (y as usize) * stride_sumber;
        for x in kiri..kanan {
            let idx_alpha = awal_baris + (x as usize) * 4 + 3;
            if idx_alpha < rgba_penuh.len() && rgba_penuh[idx_alpha] > 0 {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    if min_x > max_x || min_y > max_y {
        return None;
    }

    let lebar_trim = max_x - min_x + 1;
    let tinggi_trim = max_y - min_y + 1;

    // Hitung faktor downscale integer (1, 2, 3, ...) jika melebihi BATAS_MAKS_TEKSTUR_PX
    let sisi_maks = lebar_trim.max(tinggi_trim);
    let langkah = ((sisi_maks + BATAS_MAKS_TEKSTUR_PX - 1) / BATAS_MAKS_TEKSTUR_PX).max(1);

    let lebar_tex = (lebar_trim / langkah).max(1);
    let tinggi_tex = (tinggi_trim / langkah).max(1);
    let mut hasil = vec![0u8; (lebar_tex * tinggi_tex * 4) as usize];

    for ty in 0..tinggi_tex {
        let sy = (min_y + ty * langkah) as usize;
        let baris_sumber = sy * stride_sumber;
        let baris_tujuan = (ty * lebar_tex * 4) as usize;
        for tx in 0..lebar_tex {
            let sx = (min_x + tx * langkah) as usize;
            let idx_s = baris_sumber + sx * 4;
            let idx_t = baris_tujuan + (tx * 4) as usize;
            if idx_s + 4 <= rgba_penuh.len() {
                hasil[idx_t..idx_t + 4].copy_from_slice(&rgba_penuh[idx_s..idx_s + 4]);
            }
        }
    }

    Some((min_x, min_y, lebar_trim, tinggi_trim, lebar_tex, tinggi_tex, hasil))
}

/// Mem-parse file `.psd` secara aman:
/// - Membangun struktur Group/Folder & Raster Layer sesuai Affinity/PSD
/// - Mengabaikan Adjustment, FX, Filter, dan Clipping Mask bawaan PSD
/// - Auto-trim piksel transparan + downscale tekstur besar agar RAM tetap < 500 MB
pub fn parse_file_psd(
    jalur: &Path,
    opsi: &OpsiImporPsd,
    id_sudah_ada: &HashSet<String>,
    progres: Option<Arc<Mutex<(usize, usize)>>>,
) -> Result<DataHasilImporPsd, String> {
    tulis_log_file("PSD", &format!("Mulai membaca file: {:?}", jalur));
    let bytes = std::fs::read(jalur).map_err(|e| format!("Failed to read PSD file: {}", e))?;
    let psd = Psd::from_bytes(&bytes).map_err(|e| format!("Failed to parse PSD: {:?}", e))?;
    drop(bytes);

    let lebar_kanvas = psd.width();
    let tinggi_kanvas = psd.height();
    let total_layer = psd.layers().len();
    tulis_log_file(
        "PSD",
        &format!(
            "Header PSD terbaca: {}x{}, total {} layer, {} grup",
            lebar_kanvas,
            tinggi_kanvas,
            total_layer,
            psd.groups().len()
        ),
    );

    if let Some(ref p) = progres {
        *p.lock().unwrap() = (0, total_layer);
    }

    let nama_dokumen_baru = jalur
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|stem| format!("{} - FIKIFOW", stem));

    let mut id_terpakai = id_sudah_ada.clone();
    let mut jumlah_layer_diimpor = 0usize;
    let mut jumlah_layer_diabaikan = 0usize;
    let mut daftar_peringatan = Vec::new();
    let mut total_byte_piksel: usize = 0;

    // Siapkan peta Group (ID grup PSD -> (NodeHierarki Group, urutan_teratas))
    let mut peta_grup: HashMap<u32, NodeHierarki> = HashMap::new();
    let mut induk_grup: HashMap<u32, Option<u32>> = HashMap::new();
    let mut indeks_teratas_grup: HashMap<u32, usize> = HashMap::new();

    for (&gid, grup) in psd.groups() {
        let nama_grup = pastikan_nama_unik(
            grup.name(),
            &mut id_terpakai,
            opsi.randomize_duplicated_layer_name,
            &mut daftar_peringatan,
        );
        let mut node_grup = NodeHierarki::buat_node_baru(nama_grup, TipeNode::Group);
        // Catatan: crate `psd` 0.3.5 membalik bit visibilitas PSD (bit 1 = hidden di spek Adobe)
        node_grup.terlihat = !grup.visible();
        node_grup.opasitas_persen = (grup.opacity() as f32 / 255.0) * 100.0;
        peta_grup.insert(gid, node_grup);
        induk_grup.insert(gid, grup.parent_id());
        indeks_teratas_grup.insert(gid, usize::MAX);
    }

    let mut indeks_node_peta: HashMap<String, usize> = HashMap::new();
    let mut daftar_root_character: Vec<NodeHierarki> = Vec::new();

    // Iterasi dari atas ke bawah: di crate `psd` 0.3.5, `psd.layers()` sudah berurutan dari atas ke bawah
    // (indeks 0 = layer paling atas di Photoshop).
    for (indeks_psd_asli, layer) in psd.layers().iter().enumerate() {
        if let Some(ref p) = progres {
            *p.lock().unwrap() = (indeks_psd_asli + 1, total_layer);
        }

        let nama_asli = layer.name().to_string();

        if apakah_layer_diabaikan(&nama_asli) {
            jumlah_layer_diabaikan += 1;
            daftar_peringatan.push(format!("Ignored PSD layer (Ignore List): '{}'", nama_asli));
            continue;
        }

        let nama_final = pastikan_nama_unik(
            &nama_asli,
            &mut id_terpakai,
            opsi.randomize_duplicated_layer_name,
            &mut daftar_peringatan,
        );

        let kiri = layer.layer_left().max(0) as u32;
        let atas = layer.layer_top().max(0) as u32;
        let kanan = layer.layer_right().max(0).min(lebar_kanvas as i32) as u32;
        let bawah = layer.layer_bottom().max(0).min(tinggi_kanvas as i32) as u32;
        let lebar_bounds = kanan.saturating_sub(kiri);
        let tinggi_bounds = bawah.saturating_sub(atas);

        let mut pusat_x = (kiri as f32 + lebar_bounds as f32 * 0.5) - (lebar_kanvas as f32 * 0.5);
        let mut pusat_y = (atas as f32 + tinggi_bounds as f32 * 0.5) - (tinggi_kanvas as f32 * 0.5);
        let mut skala = [1.0f32, 1.0f32];
        let mut data_gambar = None;
        let mut tutupi_kanvas = false;

        if lebar_bounds > 0 && tinggi_bounds > 0 {
            let rgba_penuh = layer.rgba();
            if !rgba_penuh.is_empty() {
                if let Some((tx, ty, tw_asli, th_asli, tw_tex, th_tex, piksel_tex)) =
                    potong_trim_dan_skala_rgba(&rgba_penuh, lebar_kanvas, kiri, atas, kanan, bawah)
                {
                    pusat_x = (tx as f32 + tw_asli as f32 * 0.5) - (lebar_kanvas as f32 * 0.5);
                    pusat_y = (ty as f32 + th_asli as f32 * 0.5) - (tinggi_kanvas as f32 * 0.5);
                    skala = [
                        tw_asli as f32 / tw_tex as f32,
                        th_asli as f32 / th_tex as f32,
                    ];
                    tutupi_kanvas =
                        tw_asli > (lebar_kanvas * 3 / 4) && th_asli > (tinggi_kanvas * 3 / 4);
                    total_byte_piksel += piksel_tex.len();
                    let mask_alfa = Some(MaskAlfa::dari_rgba(&piksel_tex, tw_tex, th_tex));
                    data_gambar = Some(DataGambarLayer {
                        lebar: tw_tex,
                        tinggi: th_tex,
                        piksel_rgba: Some(piksel_tex),
                        mask_alfa,
                    });
                }
            }
            drop(rgba_penuh);
        }

        let transformasi = Transformasi2D {
            posisi: [pusat_x, pusat_y],
            rotasi_derajat: 0.0,
            skala,
        };

        let mut node = NodeHierarki::buat_node_baru(nama_final.clone(), TipeNode::RasterLayer);
        // Crate `psd` 0.3.5 membalik bit visible & clipping_mask
        let terlihat_psd = !layer.visible();
        let adalah_clipping_psd = !layer.is_clipping_mask();
        node.terlihat = if adalah_clipping_psd && tutupi_kanvas {
            daftar_peringatan.push(format!(
                "Hidden full-canvas PSD clipping layer '{}' (re-assign Clipping Mask manually in Animus)",
                nama_final
            ));
            false
        } else {
            terlihat_psd
        };
        node.opasitas_persen = (layer.opacity() as f32 / 255.0) * 100.0;
        node.transformasi = transformasi;
        node.state_awal = Some(StateAwal {
            transformasi,
            titik_vertex_awal: Vec::new(),
            titik_kontrol_warp_awal: Vec::new(),
        });
        node.data_gambar = data_gambar;

        indeks_node_peta.insert(node.id_unik.clone(), indeks_psd_asli);
        jumlah_layer_diimpor += 1;

        if let Some(gid) = layer.parent_id() {
            if let Some(grup_node) = peta_grup.get_mut(&gid) {
                grup_node.daftar_anak.push(node);
                // Perbarui indeks teratas (angka terkecil) untuk grup dan seluruh leluhurnya
                let mut cur_gid = Some(gid);
                while let Some(g) = cur_gid {
                    let entry = indeks_teratas_grup.entry(g).or_insert(usize::MAX);
                    if indeks_psd_asli < *entry {
                        *entry = indeks_psd_asli;
                    }
                    cur_gid = induk_grup.get(&g).copied().flatten();
                }
                continue;
            }
        }
        daftar_root_character.push(node);
    }

    // Hitung kedalaman tiap grup agar grup terdalam digabungkan ke induknya terlebih dahulu
    let mut daftar_gid_kedalaman: Vec<(usize, u32)> = peta_grup
        .keys()
        .map(|&gid| {
            let mut depth = 0usize;
            let mut cur = induk_grup.get(&gid).copied().flatten();
            while let Some(p) = cur {
                depth += 1;
                if depth > 64 {
                    break;
                }
                cur = induk_grup.get(&p).copied().flatten();
            }
            (depth, gid)
        })
        .collect();
    daftar_gid_kedalaman.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, gid) in daftar_gid_kedalaman {
        if let Some(grup_node) = peta_grup.remove(&gid) {
            let idx_top = indeks_teratas_grup.get(&gid).copied().unwrap_or(usize::MAX);
            indeks_node_peta.insert(grup_node.id_unik.clone(), idx_top);
            if let Some(Some(parent_gid)) = induk_grup.get(&gid) {
                if let Some(induk) = peta_grup.get_mut(parent_gid) {
                    induk.daftar_anak.push(grup_node);
                    continue;
                }
            }
            daftar_root_character.push(grup_node);
        }
    }

    // Urutkan seluruh node di setiap level dari atas ke bawah berdasarkan indeks PSD asli (ascending: 0 = paling atas)
    fn urutkan_anak_atas_ke_bawah(
        daftar: &mut Vec<NodeHierarki>,
        indeks_peta: &HashMap<String, usize>,
    ) {
        daftar.sort_by(|a, b| {
            let ia = indeks_peta.get(&a.id_unik).copied().unwrap_or(usize::MAX);
            let ib = indeks_peta.get(&b.id_unik).copied().unwrap_or(usize::MAX);
            ia.cmp(&ib)
        });
        for anak in daftar.iter_mut() {
            urutkan_anak_atas_ke_bawah(&mut anak.daftar_anak, indeks_peta);
        }
    }
    urutkan_anak_atas_ke_bawah(&mut daftar_root_character, &indeks_node_peta);

    tulis_log_file(
        "PSD",
        &format!(
            "Selesai parsing: {} layer diimpor, {} diabaikan, total memori piksel = {:.2} MB",
            jumlah_layer_diimpor,
            jumlah_layer_diabaikan,
            total_byte_piksel as f64 / (1024.0 * 1024.0)
        ),
    );

    Ok(DataHasilImporPsd {
        nama_dokumen_baru,
        daftar_node: daftar_root_character,
        ringkasan: HasilImporPsd {
            lebar_kanvas,
            tinggi_kanvas,
            jumlah_layer_diimpor,
            jumlah_layer_diabaikan,
            daftar_peringatan,
        },
    })
}

/// Menggabungkan hasil parsing PSD ke dalam `ProyekAnimus`.
pub fn terapkan_hasil_impor_psd(proyek: &mut ProyekAnimus, hasil: DataHasilImporPsd) -> HasilImporPsd {
    proyek.lebar_kanvas = hasil.ringkasan.lebar_kanvas;
    proyek.tinggi_kanvas = hasil.ringkasan.tinggi_kanvas;
    if let Some(nama) = hasil.nama_dokumen_baru {
        proyek.nama_dokumen = nama;
    }
    proyek.folder_character.daftar_anak.extend(hasil.daftar_node);
    hasil.ringkasan
}

/// Fungsi sinkron untuk keperluan CLI/test.
#[allow(dead_code)]
pub fn impor_file_psd(
    proyek: &mut ProyekAnimus,
    jalur: &Path,
    opsi: &OpsiImporPsd,
) -> Result<HasilImporPsd, String> {
    let id_ada = proyek.kumpulkan_semua_id();
    let hasil = parse_file_psd(jalur, opsi, &id_ada, None)?;
    Ok(terapkan_hasil_impor_psd(proyek, hasil))
}
