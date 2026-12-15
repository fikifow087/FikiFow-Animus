//! # Pemilihan Layer Akurat Piksel (Viewport Picking)
//!
//! Kalkulasi murni untuk fitur *Pixel-Accurate Layer Selection*: mengubah titik
//! dunia hasil klik di Viewport menjadi koordinat tekstur `(u, v)` milik sebuah
//! layer, lalu menguji alpha piksel pada koordinat tersebut.
//!
//! Dipisah dari `src/ui/viewport.rs` supaya bisa diuji tanpa GUI, dan sengaja
//! memakai rumus transformasi yang sama dengan renderer (skala → rotasi →
//! posisi, lalu deformasi Spline → Warp) agar hasil klik selalu cocok dengan
//! gambar yang terlihat.

use crate::model::{
    bangun_pose_skinning, deformasi_titik_oleh_bone, DataGambarLayer, DataMesh, DataSplineDeformer,
    DataWarpDeformer, NodeHierarki, PoseBoneSkinning, ProyekAnimus, TipeNode,
};
use std::collections::HashMap;

/// Ambang alpha (0..=255) di atas mana piksel dianggap solid untuk seleksi.
/// Piksel yang lebih transparan menembus ke layer di bawahnya.
pub const AMBANG_ALFA_PICK: u8 = 5;

/// Jumlah divisi grid deformasi saat layer hanya punya Spline/Warp Deformer
/// (tanpa Mesh). Harus sama dengan `div` pada renderer Viewport.
const DIVISI_GRID_PICK: usize = 8;

/// Transformasi lokal → dunia: skala, rotasi di sekitar titik pusat layer, lalu posisi.
pub fn posisi_lokal_ke_dunia(node: &NodeHierarki, lokal: [f32; 2]) -> [f32; 2] {
    let t = &node.transformasi;
    // Skala nol membuat inversi tidak terdefinisi; perlakukan sebagai 1.
    let skala = [
        if t.skala[0].abs() < 1e-6 { 1.0 } else { t.skala[0] },
        if t.skala[1].abs() < 1e-6 { 1.0 } else { t.skala[1] },
    ];
    let mut p = [lokal[0] * skala[0], lokal[1] * skala[1]];
    if t.rotasi_derajat.abs() > 1e-4 {
        let rad = t.rotasi_derajat.to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        p = [
            p[0] * cos_r - p[1] * sin_r,
            p[0] * sin_r + p[1] * cos_r,
        ];
    }
    [p[0] + t.posisi[0], p[1] + t.posisi[1]]
}

/// Invers dari [`posisi_lokal_ke_dunia`]: dunia → koordinat lokal layer.
pub fn dunia_ke_lokal(node: &NodeHierarki, dunia: [f32; 2]) -> [f32; 2] {
    let t = &node.transformasi;
    let skala = [
        if t.skala[0].abs() < 1e-6 { 1.0 } else { t.skala[0] },
        if t.skala[1].abs() < 1e-6 { 1.0 } else { t.skala[1] },
    ];
    let mut p = [dunia[0] - t.posisi[0], dunia[1] - t.posisi[1]];
    if t.rotasi_derajat.abs() > 1e-4 {
        let rad = -t.rotasi_derajat.to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        p = [
            p[0] * cos_r - p[1] * sin_r,
            p[0] * sin_r + p[1] * cos_r,
        ];
    }
    [p[0] / skala[0], p[1] / skala[1]]
}

/// Titik lokal → dunia lengkap dengan deformasi Spline lalu Warp (urutan sama
/// dengan `hitung_posisi_vertex` di Viewport).
fn titik_dunia_terdeformasi(
    node: &NodeHierarki,
    spline: Option<&DataSplineDeformer>,
    warp: Option<&DataWarpDeformer>,
    lokal: [f32; 2],
    bobot: &HashMap<String, f32>,
    daftar_pose_bone: &[PoseBoneSkinning],
) -> [f32; 2] {
    let mut p = posisi_lokal_ke_dunia(node, lokal);
    p = deformasi_titik_oleh_bone(p, bobot, daftar_pose_bone);
    if let Some(sp) = spline {
        p = sp.deformasi_titik_spline(p);
    }
    if let Some(wd) = warp {
        p = wd.deformasi_titik(p);
    }
    p
}

/// Koordinat barisentrik titik `p` terhadap segitiga `(a, b, c)`.
/// `None` bila titik berada di luar segitiga (toleransi kecil untuk tepi).
fn barisentrik(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> Option<[f32; 3]> {
    let denom = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if denom.abs() < 1e-9 {
        return None;
    }
    let w_a = ((b[1] - c[1]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[1])) / denom;
    let w_b = ((c[1] - a[1]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[1])) / denom;
    let w_c = 1.0 - w_a - w_b;
    const TOLERANSI: f32 = 1e-4;
    if w_a >= -TOLERANSI && w_b >= -TOLERANSI && w_c >= -TOLERANSI {
        Some([w_a, w_b, w_c])
    } else {
        None
    }
}

/// Apakah Mesh layer ini sedang bergerak dari bentuk awalnya
/// (syarat yang sama dengan renderer saat memilih jalur tekstur terdeformasi).
pub fn mesh_sedang_terdeformasi(
    mesh: &DataMesh,
    node: &NodeHierarki,
    daftar_pose_bone: &[PoseBoneSkinning],
) -> bool {
    mesh.daftar_vertex.iter().any(|v| {
        (v.posisi_saat_ini[0] - v.posisi_awal[0]).abs() > 1e-3
            || (v.posisi_saat_ini[1] - v.posisi_awal[1]).abs() > 1e-3
            || {
                // Bobot bone hanya menghitung bila skinning benar-benar
                // menggeser titik dari rest (sama seperti jalur render).
                let p_rest = posisi_lokal_ke_dunia(node, v.posisi_awal);
                let p_skin = deformasi_titik_oleh_bone(
                    posisi_lokal_ke_dunia(node, v.posisi_saat_ini),
                    &v.bobot_tulang,
                    daftar_pose_bone,
                );
                (p_skin[0] - p_rest[0]).abs() > 1e-3 || (p_skin[1] - p_rest[1]).abs() > 1e-3
            }
    })
}

/// Koordinat tekstur `(u, v)` pada layer untuk titik dunia tertentu.
///
/// - Layer dengan Mesh terdeformasi: uji barisentrik pada segitiga mesh (akurat
///   walau mesh sudah dibengkokkan).
/// - Layer dengan Spline/Warp Deformer tanpa Mesh: uji barisentrik pada grid
///   deformasi 8x8 yang sama dengan yang digambar Viewport.
/// - Layer statis: transformasi balik dunia → lokal → `(u, v)`.
///
/// `None` bila titik dunia tidak mengenai permukaan layer.
#[allow(clippy::too_many_arguments)]
pub fn uv_di_layer(
    node: &NodeHierarki,
    mesh: Option<&DataMesh>,
    spline: Option<&DataSplineDeformer>,
    warp: Option<&DataWarpDeformer>,
    lebar: f32,
    tinggi: f32,
    titik_dunia: [f32; 2],
    daftar_pose_bone: &[PoseBoneSkinning],
) -> Option<[f32; 2]> {
    let lebar = lebar.max(1.0);
    let tinggi = tinggi.max(1.0);

    // ── Kasus 1: Mesh sedang terdeformasi → segitiga mesh jadi acuan permukaan ──
    if let Some(mesh) = mesh {
        if mesh_sedang_terdeformasi(mesh, node, daftar_pose_bone) {
            for tri in &mesh.daftar_segitiga {
                if tri
                    .indeks
                    .iter()
                    .any(|i| *i >= mesh.daftar_vertex.len())
                {
                    continue;
                }
                let v0 = &mesh.daftar_vertex[tri.indeks[0]];
                let v1 = &mesh.daftar_vertex[tri.indeks[1]];
                let v2 = &mesh.daftar_vertex[tri.indeks[2]];
                let p0 = titik_dunia_terdeformasi(node, spline, warp, v0.posisi_saat_ini, &v0.bobot_tulang, daftar_pose_bone);
                let p1 = titik_dunia_terdeformasi(node, spline, warp, v1.posisi_saat_ini, &v1.bobot_tulang, daftar_pose_bone);
                let p2 = titik_dunia_terdeformasi(node, spline, warp, v2.posisi_saat_ini, &v2.bobot_tulang, daftar_pose_bone);
                if let Some([w0, w1, w2]) = barisentrik(titik_dunia, p0, p1, p2) {
                    return Some([
                        v0.uv[0] * w0 + v1.uv[0] * w1 + v2.uv[0] * w2,
                        v0.uv[1] * w0 + v1.uv[1] * w1 + v2.uv[1] * w2,
                    ]);
                }
            }
            // Titik di luar seluruh segitiga mesh: bukan permukaan layer ini.
            return None;
        }
    }

    // ── Kasus 2: Spline / Warp Deformer tanpa Mesh terdeformasi → grid deformasi ──
    if spline.is_some() || warp.is_some() {
        let bobot_kosong: HashMap<String, f32> = HashMap::new();
        for iy in 0..DIVISI_GRID_PICK {
            let fy0 = iy as f32 / DIVISI_GRID_PICK as f32;
            let fy1 = (iy + 1) as f32 / DIVISI_GRID_PICK as f32;
            for ix in 0..DIVISI_GRID_PICK {
                let fx0 = ix as f32 / DIVISI_GRID_PICK as f32;
                let fx1 = (ix + 1) as f32 / DIVISI_GRID_PICK as f32;
                let lokal = |fx: f32, fy: f32| [(fx - 0.5) * lebar, (fy - 0.5) * tinggi];
                let p00 = titik_dunia_terdeformasi(node, spline, warp, lokal(fx0, fy0), &bobot_kosong, daftar_pose_bone);
                let p10 = titik_dunia_terdeformasi(node, spline, warp, lokal(fx1, fy0), &bobot_kosong, daftar_pose_bone);
                let p11 = titik_dunia_terdeformasi(node, spline, warp, lokal(fx1, fy1), &bobot_kosong, daftar_pose_bone);
                let p01 = titik_dunia_terdeformasi(node, spline, warp, lokal(fx0, fy1), &bobot_kosong, daftar_pose_bone);

                // Dua segitiga per sel, sama seperti triangulasi renderer.
                for (a, b, c, uv_a, uv_b, uv_c) in [
                    (p00, p10, p11, [fx0, fy0], [fx1, fy0], [fx1, fy1]),
                    (p00, p11, p01, [fx0, fy0], [fx1, fy1], [fx0, fy1]),
                ] {
                    if let Some([w0, w1, w2]) = barisentrik(titik_dunia, a, b, c) {
                        return Some([
                            uv_a[0] * w0 + uv_b[0] * w1 + uv_c[0] * w2,
                            uv_a[1] * w0 + uv_b[1] * w1 + uv_c[1] * w2,
                        ]);
                    }
                }
            }
        }
        // Jatuh ke uji planar bila deformasi tidak menutupi titik klik.
    }

    // ── Kasus 3: Layer statis → transformasi balik ──
    let lokal = dunia_ke_lokal(node, titik_dunia);
    let u = lokal[0] / lebar + 0.5;
    let v = lokal[1] / tinggi + 0.5;
    if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
        Some([u, v])
    } else {
        None
    }
}

/// Alpha efektif (0..=255) piksel pada koordinat tekstur `(u, v)`, sudah
/// dikalikan opasitas efektif layer (termasuk opasitas induk).
pub fn alfa_efektif_piksel(
    gambar: &DataGambarLayer,
    uv: [f32; 2],
    opasitas_efektif: f32,
) -> u8 {
    let Some(piksel) = gambar.piksel_rgba.as_ref() else {
        return 0;
    };
    if gambar.lebar == 0 || gambar.tinggi == 0 {
        return 0;
    }
    if !uv[0].is_finite() || !uv[1].is_finite() {
        return 0;
    }
    let px = ((uv[0] * gambar.lebar as f32).floor() as i64)
        .clamp(0, gambar.lebar as i64 - 1) as u32;
    let py = ((uv[1] * gambar.tinggi as f32).floor() as i64)
        .clamp(0, gambar.tinggi as i64 - 1) as u32;
    let indeks = ((py * gambar.lebar + px) as usize) * 4 + 3;
    let alfa = piksel.get(indeks).copied().unwrap_or(0) as f32;
    (alfa * opasitas_efektif.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Mengumpulkan RasterLayer yang terlihat (beserta seluruh induknya terlihat)
/// dalam urutan render Hierarchy **atas-ke-bawah** = depan ke belakang.
fn kumpulkan_kandidat<'a>(
    node: &'a NodeHierarki,
    opasitas_induk: f32,
    hasil: &mut Vec<(&'a NodeHierarki, f32)>,
) {
    if !node.terlihat {
        return;
    }
    let opasitas = opasitas_induk * (node.opasitas_persen / 100.0).clamp(0.0, 1.0);
    match node.tipe {
        TipeNode::RasterLayer => hasil.push((node, opasitas)),
        TipeNode::FolderRoot(_) | TipeNode::Group => {
            for anak in &node.daftar_anak {
                kumpulkan_kandidat(anak, opasitas, hasil);
            }
        }
        _ => {}
    }
}

/// Mencari layer teratas yang pikselnya tidak transparan pada titik dunia ini.
///
/// Penelusuran berjalan dari layer paling depan ke paling belakang; layer yang
/// terkunci (`terkunci == true`) tidak bisa dipilih di kanvas. Layer yang
/// pikselnya transparan (atau tidak menyimpan buffer piksel) dilewati sehingga
/// klik menembus ke layer di bawahnya. `None` berarti klik mengenai area kosong.
pub fn pilih_layer_di_titik(proyek: &ProyekAnimus, titik_dunia: [f32; 2]) -> Option<String> {
    let mut kandidat: Vec<(&NodeHierarki, f32)> = Vec::new();
    kumpulkan_kandidat(&proyek.folder_character, 1.0, &mut kandidat);
    let daftar_pose_bone = bangun_pose_skinning(&proyek.daftar_bone);

    for (node, opasitas_efektif) in kandidat {
        if node.terkunci {
            continue;
        }
        let Some(ref gambar) = node.data_gambar else {
            continue;
        };
        if gambar.piksel_rgba.is_none() {
            continue;
        }
        let mesh = proyek.peta_mesh.get(&node.id_unik);
        let spline = proyek.cari_spline_efektif_layer(&node.id_unik);
        let warp = proyek
            .daftar_warp_deformer
            .iter()
            .find(|w| w.daftar_layer_terikat.contains(&node.id_unik));

        let Some(uv) = uv_di_layer(
            node,
            mesh,
            spline,
            warp,
            gambar.lebar as f32,
            gambar.tinggi as f32,
            titik_dunia,
            &daftar_pose_bone,
        ) else {
            continue;
        };

        if alfa_efektif_piksel(gambar, uv, opasitas_efektif) > AMBANG_ALFA_PICK {
            return Some(node.id_unik.clone());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::{alfa_efektif_piksel, pilih_layer_di_titik, uv_di_layer};
    use crate::model::{
        bangun_auto_mesh, DataGambarLayer, DataMesh, DataSplineDeformer, NodeHierarki, ParameterAutoMesh,
        PinSpline, ProyekAnimus, TipeNode,
    };

    /// Layer 10x10 dengan alpha per piksel sesuai `pola(x, y)`.
    fn layer_dengan_alpha(id: &str, pola: impl Fn(u32, u32) -> u8) -> NodeHierarki {
        let (lebar, tinggi) = (10u32, 10u32);
        let mut piksel = Vec::with_capacity((lebar * tinggi * 4) as usize);
        for y in 0..tinggi {
            for x in 0..lebar {
                piksel.extend_from_slice(&[255, 40, 40, pola(x, y)]);
            }
        }
        let mut node = NodeHierarki::buat_node_baru(id.to_string(), TipeNode::RasterLayer);
        node.data_gambar = Some(DataGambarLayer::baru(lebar, tinggi, piksel));
        node
    }

    /// Dua layer bertumpuk di titik pusat yang sama: layer atas hanya solid di
    /// separuh kiri (px < 5), layer bawah solid penuh.
    fn proyek_dua_layer_bertumpuk() -> ProyekAnimus {
        let mut proyek = ProyekAnimus::baru("Picking Test");
        let atas = layer_dengan_alpha("Atas", |x, _| if x < 5 { 255 } else { 0 });
        let bawah = layer_dengan_alpha("Bawah", |_, _| 255);
        // Indeks 0 = layer paling depan (urutan Hierarchy atas-ke-bawah).
        proyek.folder_character.daftar_anak.push(atas);
        proyek.folder_character.daftar_anak.push(bawah);
        proyek
    }

    #[test]
    fn klik_area_transparan_layer_atas_menembus_ke_layer_bawah() {
        let proyek = proyek_dua_layer_bertumpuk();
        // x dunia 2.0 → u 0.7 → px 7 (transparan di layer atas),
        // y dunia 0.0 → v 0.5 → py 5 (solid di layer bawah).
        assert_eq!(
            pilih_layer_di_titik(&proyek, [2.0, 0.0]).as_deref(),
            Some("Bawah")
        );
    }

    #[test]
    fn klik_piksel_solid_layer_atas_memilih_layer_atas() {
        let proyek = proyek_dua_layer_bertumpuk();
        // x dunia -2.0 → u 0.3 → px 3 (solid di layer atas).
        assert_eq!(
            pilih_layer_di_titik(&proyek, [-2.0, 0.0]).as_deref(),
            Some("Atas")
        );
    }

    #[test]
    fn klik_di_luar_semua_piksel_tidak_memilih_apa_pun() {
        let proyek = proyek_dua_layer_bertumpuk();
        assert_eq!(pilih_layer_di_titik(&proyek, [100.0, 100.0]), None);
    }

    #[test]
    fn layer_terkunci_dan_tersembunyi_tidak_terpilih() {
        let mut proyek = proyek_dua_layer_bertumpuk();
        proyek.folder_character.daftar_anak[0].terkunci = true;
        // Layer atas terkunci → klik di piksel solid-nya menembus ke layer bawah.
        assert_eq!(
            pilih_layer_di_titik(&proyek, [-2.0, 0.0]).as_deref(),
            Some("Bawah")
        );

        proyek.folder_character.daftar_anak[1].terlihat = false;
        assert_eq!(pilih_layer_di_titik(&proyek, [-2.0, 0.0]), None);
    }

    #[test]
    fn uv_statistis_mengikuti_posisi_dan_skala() {
        let proyek = proyek_dua_layer_bertumpuk();
        let node = &proyek.folder_character.daftar_anak[0];
        // Pindah ke (50, 20), skala 2x: titik pusat tetap u=v=0.5.
        let mut node_bergerak = node.clone();
        node_bergerak.transformasi.posisi = [50.0, 20.0];
        node_bergerak.transformasi.skala = [2.0, 2.0];
        let uv = uv_di_layer(&node_bergerak, None, None, None, 10.0, 10.0, [50.0, 20.0], &[])
            .expect("titik pusat harus di dalam layer");
        assert!((uv[0] - 0.5).abs() < 1e-5 && (uv[1] - 0.5).abs() < 1e-5);

        // Tepi kanan-bawah bidang gambar (20 px * 2 = 40) → u, v mendekati 1.0.
        let uv_tepi = uv_di_layer(&node_bergerak, None, None, None, 10.0, 10.0, [59.0, 29.0], &[])
            .expect("titik di tepi harus di dalam layer");
        assert!(uv_tepi[0] > 0.9 && uv_tepi[1] > 0.9);
    }

    #[test]
    fn alpha_efektif_dikalikan_opasitas_layer() {
        let proyek = proyek_dua_layer_bertumpuk();
        let gambar = proyek.folder_character.daftar_anak[0]
            .data_gambar
            .as_ref()
            .expect("layer punya gambar");
        // px 3 = solid 255.
        assert_eq!(alfa_efektif_piksel(gambar, [0.3, 0.5], 1.0), 255);
        assert!(alfa_efektif_piksel(gambar, [0.3, 0.5], 0.01) <= super::AMBANG_ALFA_PICK);
        // px 7 = transparan.
        assert_eq!(alfa_efektif_piksel(gambar, [0.7, 0.5], 1.0), 0);
    }

    #[test]
    fn picking_terhubung_spline_mendeteksi_layer_terdeformasi() {
        let mut proyek = ProyekAnimus::baru("Picking Linker");
        let outline = layer_dengan_alpha("Hair Outline", |_, _| 255);
        let base = layer_dengan_alpha("Hair Base", |_, _| 0);
        // Hair Outline di depan.
        proyek.folder_character.daftar_anak.push(outline);
        proyek.folder_character.daftar_anak.push(base);

        proyek.peta_mesh.insert(
            "Hair Outline".to_string(),
            bangun_auto_mesh("Hair Outline", 10.0, 10.0, &ParameterAutoMesh::default()),
        );
        proyek.peta_mesh.insert(
            "Hair Base".to_string(),
            bangun_auto_mesh("Hair Base", 10.0, 10.0, &ParameterAutoMesh::default()),
        );
        proyek
            .peta_mesh
            .get_mut("Hair Outline")
            .unwrap()
            .spline_mesh_linker_ke = Some("Hair Base".to_string());

        let mut spline = DataSplineDeformer::baru("Hair Base".to_string());
        spline.daftar_pin.push(PinSpline {
            id_unik: "p1".to_string(),
            posisi_awal: [-5.0, 0.0],
            posisi_saat_ini: [45.0, 0.0],
        });
        spline.daftar_pin.push(PinSpline {
            id_unik: "p2".to_string(),
            posisi_awal: [5.0, 0.0],
            posisi_saat_ini: [55.0, 0.0],
        });
        proyek.daftar_spline_deformer.push(spline);

        assert_eq!(
            pilih_layer_di_titik(&proyek, [50.0, 0.0]).as_deref(),
            Some("Hair Outline")
        );
    }
}
