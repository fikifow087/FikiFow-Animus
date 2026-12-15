//! # Meshing — kalkulasi & algoritma generate Auto Mesh
//!
//! Semua algoritma meshing sengaja dipisah dari model data (`src/model/mesh.rs`)
//! di folder ini supaya mudah diedit dan diimprovisasi tanpa menyentuh format
//! simpanan `.animus_rig`.
//!
//! Alur pipeline (dua cincin batas: Siluet Kuning + Auto Outline Biru Tua):
//!
//! | Tahap | Modul | Yang dihitung |
//! |-------|-------|----------------|
//! | 1 | [`kontur`] / [`geometri`] | Cincin Batas Siluet (`expand = 0.0`) via Sub-Pixel Marching Squares |
//! | 2 | [`geometri`] | Corner-preserving resampling sesuai `Outline Density` + ekspansi Cincin Auto Outline |
//! | 3 | [`interior`] | Kisi heksagonal titik interior di dalam Batas Siluet (`Mesh Density` / `Mesh Neatness`) |
//! | 4 | [`triangulasi`] | Constrained Delaunay untuk dalam siluet + quad-strip cincin luar |
//! | 5 | [`triangulasi`] | Laplacian smoothing titik interior (mengunci kedua cincin batas) |
//!
//! Titik masuk publik: [`bangun_auto_mesh`] (tanpa mask) dan
//! [`bangun_auto_mesh_dengan_mask`] (memakai alpha layer dari PSD).

pub mod geometri;
pub mod interior;
pub mod kontur;
pub mod triangulasi;

use crate::model::mesh::{DataMesh, ParameterAutoMesh, SegitigaMesh, VertexMesh};
use crate::model::MaskAlfa;
use std::collections::HashMap;

/// Faktor pengali `Outline Density` → jumlah titik per cincin.
const FAKTOR_KEPADATAN_OUTLINE: f32 = 2.0;
/// Jumlah titik cincin minimum agar mesh tetap bisa terender.
const JUMLAH_OUTLINE_MINIMUM: usize = 8;
/// Jarak offset minimum (px) untuk Cincin Auto Outline saat `auto_outline == true` dan `outline_expand <= 0`.
const EKSPANSI_OUTLINE_MINIMUM: f32 = 2.0;

/// Membangun Mesh poligon secara otomatis dari dimensi layer dan parameter Auto Mesh.
pub fn bangun_auto_mesh(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
) -> DataMesh {
    bangun_auto_mesh_dengan_mask(id_layer, lebar, tinggi, parameter, None)
}

/// Membangun Mesh poligon dua-cincin (Batas Siluet Kuning + Auto Outline Biru Tua).
pub fn bangun_auto_mesh_dengan_mask(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
    mask_alfa: Option<&MaskAlfa>,
) -> DataMesh {
    let lebar = lebar.max(4.0);
    let tinggi = tinggi.max(4.0);

    // ── Tahap 1 + 2a: Cincin Batas Siluet (Poin Kuning, expand = 0.0) ──
    let kontur_siluet = tentukan_kontur_siluet(lebar, tinggi, mask_alfa);
    let jumlah_cincin = (parameter.outline_density.clamp(4.0, 64.0) * FAKTOR_KEPADATAN_OUTLINE)
        .round() as usize;
    let batas_siluet = geometri::resample_poligon_tertutup(
        &kontur_siluet,
        jumlah_cincin.max(JUMLAH_OUTLINE_MINIMUM),
    );
    let n_siluet = batas_siluet.len();

    // ── Tahap 2b: Cincin Auto Outline (Garis Biru Tua) saat `auto_outline == true` ──
    let outline_luar = if parameter.auto_outline {
        let jarak_ekspansi = if parameter.outline_expand > 0.0 {
            parameter.outline_expand
        } else {
            EKSPANSI_OUTLINE_MINIMUM
        };
        geometri::ekspansi_poligon_keluar(&batas_siluet, jarak_ekspansi)
    } else {
        Vec::new()
    };
    let n_luar = outline_luar.len();

    // ── Tahap 3: Titik Interior di dalam Cincin Batas Siluet ──
    let titik_interior = if !parameter.outline_only && parameter.auto_mesh {
        interior::bangkitkan_titik_interior(&batas_siluet, parameter)
    } else {
        Vec::new()
    };

    // ── Susun vertex: Batas Siluet (kuning), Auto Outline (biru tua), lalu Interior ──
    let mut daftar_vertex: Vec<VertexMesh> =
        Vec::with_capacity(n_siluet + n_luar + titik_interior.len());
    for &[x, y] in &batas_siluet {
        daftar_vertex.push(buat_vertex(x, y, false, true, lebar, tinggi));
    }
    for &[x, y] in &outline_luar {
        daftar_vertex.push(buat_vertex(x, y, true, false, lebar, tinggi));
    }
    for &[x, y] in &titik_interior {
        daftar_vertex.push(buat_vertex(x, y, false, false, lebar, tinggi));
    }

    // ── Tahap 4a: Triangulasi Constrained Delaunay untuk bagian dalam Batas Siluet ──
    let mut posisi_dalam: Vec<[f32; 2]> = Vec::with_capacity(n_siluet + titik_interior.len());
    posisi_dalam.extend_from_slice(&batas_siluet);
    posisi_dalam.extend_from_slice(&titik_interior);
    let indeks_batas_siluet: Vec<usize> = (0..n_siluet).collect();
    let tri_dalam_lokal =
        triangulasi::triangulasi_terkendala(&posisi_dalam, &indeks_batas_siluet, &batas_siluet);

    let peta_ke_global = |idx_lokal: usize| -> usize {
        if idx_lokal < n_siluet {
            idx_lokal
        } else {
            idx_lokal + n_luar
        }
    };

    let mut indeks_segitiga: Vec<[usize; 3]> =
        Vec::with_capacity(tri_dalam_lokal.len() + n_luar * 2);
    for tri in tri_dalam_lokal {
        indeks_segitiga.push([
            peta_ke_global(tri[0]),
            peta_ke_global(tri[1]),
            peta_ke_global(tri[2]),
        ]);
    }

    // ── Tahap 4b: Pita quad-strip rapi antara Batas Siluet (kuning) dan Auto Outline (biru tua) ──
    if n_luar == n_siluet && n_siluet >= 3 {
        for i in 0..n_siluet {
            let j = (i + 1) % n_siluet;
            let s0 = i;
            let s1 = j;
            let o0 = n_siluet + i;
            let o1 = n_siluet + j;

            let d_s0_o1 = jarak_kuadrat(batas_siluet[i], outline_luar[j]);
            let d_s1_o0 = jarak_kuadrat(batas_siluet[j], outline_luar[i]);
            if d_s0_o1 <= d_s1_o0 {
                indeks_segitiga.push([s0, s1, o1]);
                indeks_segitiga.push([s0, o1, o0]);
            } else {
                indeks_segitiga.push([s0, s1, o0]);
                indeks_segitiga.push([s1, o1, o0]);
            }
        }
    }

    // ── Tahap 5: Laplacian smoothing titik interior (keduanya cincin batas terkunci) ──
    let mut posisi: Vec<[f32; 2]> = daftar_vertex.iter().map(|v| v.posisi_awal).collect();
    let penanda_terkunci: Vec<bool> = daftar_vertex
        .iter()
        .map(|v| v.adalah_outline || v.adalah_batas_siluet)
        .collect();
    let jumlah_pass = (parameter.mesh_neatness.clamp(0.0, 1.0) * 3.0).round() as usize;
    triangulasi::haluskan_laplacian(
        &mut posisi,
        &penanda_terkunci,
        &indeks_segitiga,
        jumlah_pass,
        &batas_siluet,
    );
    for (i, v) in daftar_vertex.iter_mut().enumerate() {
        v.posisi_awal = posisi[i];
        v.posisi_saat_ini = posisi[i];
        v.uv = uv_lokal(posisi[i], lebar, tinggi);
    }

    let daftar_segitiga: Vec<SegitigaMesh> = indeks_segitiga
        .into_iter()
        .map(|indeks| SegitigaMesh { indeks })
        .collect();

    DataMesh {
        id_layer: id_layer.to_string(),
        lebar_layer: lebar,
        tinggi_layer: tinggi,
        parameter: parameter.clone(),
        daftar_vertex,
        daftar_segitiga,
        spline_mesh_linker_ke: None,
    }
}

/// Mencerminkan `mesh_sumber` terhadap sumbu X tengah kanvas (`x_dunia = 0.0`)
/// dan memetakannya ke koordinat lokal `id_target` (fitur **Symmetrical X Mesh**).
pub fn cerminkan_mesh_simetri_x(
    mesh_sumber: &DataMesh,
    pos_sumber: [f32; 2],
    skala_sumber: [f32; 2],
    id_target: &str,
    lebar_target: f32,
    tinggi_target: f32,
    pos_target: [f32; 2],
    skala_target: [f32; 2],
) -> DataMesh {
    let lebar_t = lebar_target.max(4.0);
    let tinggi_t = tinggi_target.max(4.0);
    let sx_t = if skala_target[0].abs() > 1e-5 {
        skala_target[0]
    } else {
        1.0
    };
    let sy_t = if skala_target[1].abs() > 1e-5 {
        skala_target[1]
    } else {
        1.0
    };

    let daftar_vertex: Vec<VertexMesh> = mesh_sumber
        .daftar_vertex
        .iter()
        .map(|v| {
            let x_dunia = v.posisi_awal[0] * skala_sumber[0] + pos_sumber[0];
            let y_dunia = v.posisi_awal[1] * skala_sumber[1] + pos_sumber[1];
            let x_lokal = (-x_dunia - pos_target[0]) / sx_t;
            let y_lokal = (y_dunia - pos_target[1]) / sy_t;
            VertexMesh {
                posisi_awal: [x_lokal, y_lokal],
                posisi_saat_ini: [x_lokal, y_lokal],
                uv: uv_lokal([x_lokal, y_lokal], lebar_t, tinggi_t),
                adalah_outline: v.adalah_outline,
                adalah_batas_siluet: v.adalah_batas_siluet,
                bobot_tulang: HashMap::new(),
            }
        })
        .collect();

    let daftar_segitiga: Vec<SegitigaMesh> = mesh_sumber
        .daftar_segitiga
        .iter()
        .map(|t| SegitigaMesh {
            indeks: [t.indeks[0], t.indeks[2], t.indeks[1]],
        })
        .collect();

    DataMesh {
        id_layer: id_target.to_string(),
        lebar_layer: lebar_t,
        tinggi_layer: tinggi_t,
        parameter: mesh_sumber.parameter.clone(),
        daftar_vertex,
        daftar_segitiga,
        spline_mesh_linker_ke: None,
    }
}

#[inline]
fn jarak_kuadrat(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// Melacak kontur batas siluet asli (`expand = 0.0`) dari `MaskAlfa` atau persegi layer.
fn tentukan_kontur_siluet(
    lebar: f32,
    tinggi: f32,
    mask_alfa: Option<&MaskAlfa>,
) -> Vec<[f32; 2]> {
    let mut kontur = mask_alfa
        .and_then(|m| kontur::lacak_kontur_alfa(m, lebar, tinggi, 0.0))
        .unwrap_or_else(|| geometri::bangkitkan_kontur_persegi(lebar, tinggi, 0.0));

    if kontur.len() < 3 {
        kontur = geometri::bangkitkan_kontur_persegi(lebar, tinggi, 0.0);
    }
    kontur
}

/// Membuat satu vertex mesh baru; posisi dalam koordinat lokal layer (0,0 = tengah layer).
fn buat_vertex(
    x: f32,
    y: f32,
    adalah_outline: bool,
    adalah_batas_siluet: bool,
    lebar: f32,
    tinggi: f32,
) -> VertexMesh {
    VertexMesh {
        posisi_awal: [x, y],
        posisi_saat_ini: [x, y],
        uv: uv_lokal([x, y], lebar, tinggi),
        adalah_outline,
        adalah_batas_siluet,
        bobot_tulang: HashMap::new(),
    }
}

/// Konversi koordinat lokal layer → UV (0..1) untuk sampling tekstur.
fn uv_lokal(p: [f32; 2], lebar: f32, tinggi: f32) -> [f32; 2] {
    // Sengaja TANPA clamp 0..=1: vertex cincin batas siluet/outline-expand di
    // luar rect gambar harus mengextrapolasi UV melewati tepi agar sampling
    // jatuh ke margin transparan, bukan melar mengikuti texel tepi ter-clamp.
    [(p[0] / lebar.max(1.0)) + 0.5, (p[1] / tinggi.max(1.0)) + 0.5]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask_head_r(mw: u32, mh: u32) -> MaskAlfa {
        // Setengah elips di sisi kiri (x <= mw * 0.85) dengan potongan vertikal lurus di x = mw * 0.85
        // membentuk sudut lancip di atas dan bawah seperti layer `Head R`.
        let mut alfa = vec![0u8; (mw * mh) as usize];
        let cx = mw as f32 * 0.85;
        let cy = mh as f32 * 0.50;
        let rx = mw as f32 * 0.65;
        let ry = mh as f32 * 0.42;
        for y in 0..mh {
            for x in 0..mw {
                let fx = x as f32 + 0.5;
                let fy = y as f32 + 0.5;
                if fx <= cx {
                    let dx = (fx - cx) / rx;
                    let dy = (fy - cy) / ry;
                    if dx * dx + dy * dy <= 1.0 {
                        alfa[(y * mw + x) as usize] = 255;
                    }
                }
            }
        }
        MaskAlfa {
            lebar: mw,
            tinggi: mh,
            alfa,
        }
    }

    fn mask_huruf_c(mw: u32, mh: u32) -> MaskAlfa {
        let mut alfa = vec![0u8; (mw * mh) as usize];
        for y in 4..(mh - 4) {
            for x in 4..(mw - 4) {
                let di_dalam_lubang = x >= mw / 2 && y >= mh / 3 && y < (mh * 2) / 3;
                if !di_dalam_lubang {
                    alfa[(y * mw + x) as usize] = 255;
                }
            }
        }
        MaskAlfa {
            lebar: mw,
            tinggi: mh,
            alfa,
        }
    }

    #[test]
    fn uji_uv_tidak_di_clamp_untuk_vertex_di_luar_rect() {
        // Regresi fringe: vertex siluet di luar rect (expand) harus punya UV
        // di luar 0..=1 agar sampling jatuh ke margin transparan.
        let uv = uv_lokal([-30.74, -7.44], 60.0, 13.0);
        assert!(uv[0] < 0.0, "u di luar rect harus negatif, dapat {uv:?}");
        assert!(uv[1] < 0.0, "v di luar rect harus negatif, dapat {uv:?}");
        // Titik di dalam & pusat tetap seperti sebelumnya.
        assert_eq!(uv_lokal([0.0, 0.0], 60.0, 13.0), [0.5, 0.5]);
    }

    #[test]
    fn uji_toggle_auto_mesh_dan_outline_only_dipakai_bangun_mesh() {
        let param_bawaan = ParameterAutoMesh::default();
        let mesh_penuh = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_bawaan);
        assert!(
            mesh_penuh
                .daftar_vertex
                .iter()
                .any(|v| !v.adalah_outline && !v.adalah_batas_siluet),
            "Auto Mesh aktif harus menghasilkan titik interior"
        );
        assert!(!mesh_penuh.daftar_segitiga.is_empty());

        // Auto Mesh dimatikan: hanya cincin batas (tanpa interior)
        let mut param_tanpa_interior = ParameterAutoMesh::default();
        param_tanpa_interior.auto_mesh = false;
        let mesh_outline_saja = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_tanpa_interior);
        assert!(mesh_outline_saja
            .daftar_vertex
            .iter()
            .all(|v| v.adalah_outline || v.adalah_batas_siluet));
        assert!(!mesh_outline_saja.daftar_segitiga.is_empty());

        // Outline-Only Mode: tanpa titik interior
        let mut param_outline_only = ParameterAutoMesh::default();
        param_outline_only.outline_only = true;
        let mesh_outline_only = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_outline_only);
        assert!(mesh_outline_only
            .daftar_vertex
            .iter()
            .all(|v| v.adalah_outline || v.adalah_batas_siluet));
        assert!(mesh_outline_only.parameter.outline_only);
        assert!(!mesh_outline_only.daftar_segitiga.is_empty());
        assert_eq!(mesh_outline_only.parameter, param_outline_only);
    }

    #[test]
    fn uji_dua_cincin_auto_outline_on_vs_off() {
        let mask = mask_head_r(64, 64);
        let (lebar, tinggi) = (200.0f32, 300.0f32);

        // 1. Auto Outline ON & outline_expand > 0: harus ada cincin siluet (dalam) & cincin outline (luar)
        let mut param_on = ParameterAutoMesh::default();
        param_on.auto_outline = true;
        param_on.outline_expand = 10.0;
        let mesh_on = bangun_auto_mesh_dengan_mask("Head R", lebar, tinggi, &param_on, Some(&mask));

        let siluet: Vec<[f32; 2]> = mesh_on
            .daftar_vertex
            .iter()
            .filter(|v| v.adalah_batas_siluet)
            .map(|v| v.posisi_awal)
            .collect();
        let luar: Vec<[f32; 2]> = mesh_on
            .daftar_vertex
            .iter()
            .filter(|v| v.adalah_outline)
            .map(|v| v.posisi_awal)
            .collect();

        assert!(!siluet.is_empty(), "Cincin batas siluet (kuning) wajib ada");
        assert_eq!(
            luar.len(),
            siluet.len(),
            "Cincin Auto Outline (biru tua) harus sejajar 1-to-1 dengan batas siluet"
        );

        let pusat_siluet = [
            siluet.iter().map(|p| p[0]).sum::<f32>() / siluet.len() as f32,
            siluet.iter().map(|p| p[1]).sum::<f32>() / siluet.len() as f32,
        ];
        let rata_jarak_siluet = siluet
            .iter()
            .map(|p| ((p[0] - pusat_siluet[0]).powi(2) + (p[1] - pusat_siluet[1]).powi(2)).sqrt())
            .sum::<f32>()
            / siluet.len() as f32;
        let rata_jarak_luar = luar
            .iter()
            .map(|p| ((p[0] - pusat_siluet[0]).powi(2) + (p[1] - pusat_siluet[1]).powi(2)).sqrt())
            .sum::<f32>()
            / luar.len() as f32;
        assert!(
            rata_jarak_luar > rata_jarak_siluet + 5.0,
            "Cincin Auto Outline harus berada di luar Batas Siluet ({rata_jarak_luar} vs {rata_jarak_siluet})"
        );

        // 2. Auto Outline OFF: tidak ada vertex `adalah_outline`, hanya `adalah_batas_siluet`
        let mut param_off = param_on;
        param_off.auto_outline = false;
        let mesh_off =
            bangun_auto_mesh_dengan_mask("Head R", lebar, tinggi, &param_off, Some(&mask));
        assert!(
            mesh_off.daftar_vertex.iter().all(|v| !v.adalah_outline),
            "Saat Auto Outline OFF, tidak boleh ada cincin outline luar"
        );
        assert!(mesh_off
            .daftar_vertex
            .iter()
            .any(|v| v.adalah_batas_siluet));
    }

    #[test]
    fn uji_pelestarian_sudut_tajam_head_r() {
        let mask = mask_head_r(64, 64);
        let (lebar, tinggi) = (200.0f32, 300.0f32);
        let mut param = ParameterAutoMesh::default();
        param.outline_density = 12.0;
        let mesh = bangun_auto_mesh_dengan_mask("Head R", lebar, tinggi, &param, Some(&mask));

        let siluet: Vec<[f32; 2]> = mesh
            .daftar_vertex
            .iter()
            .filter(|v| v.adalah_batas_siluet)
            .map(|v| v.posisi_awal)
            .collect();

        // Ujung kanan-atas dan kanan-bawah dari `mask_head_r`: x sekitar 0.35 * lebar = 70.0,
        // y atas sekitar -0.42 * tinggi = -126.0, y bawah sekitar +126.0.
        let target_x = (0.85 - 0.5) * lebar;
        let target_y_atas = (0.08 - 0.5) * tinggi;
        let target_y_bawah = (0.92 - 0.5) * tinggi;

        let min_dist_atas = siluet
            .iter()
            .map(|p| ((p[0] - target_x).powi(2) + (p[1] - target_y_atas).powi(2)).sqrt())
            .fold(f32::MAX, f32::min);
        let min_dist_bawah = siluet
            .iter()
            .map(|p| ((p[0] - target_x).powi(2) + (p[1] - target_y_bawah).powi(2)).sqrt())
            .fold(f32::MAX, f32::min);

        assert!(
            min_dist_atas < 18.0,
            "Harus ada vertex batas siluet dekat sudut atas (jarak: {min_dist_atas})"
        );
        assert!(
            min_dist_bawah < 18.0,
            "Harus ada vertex batas siluet dekat sudut bawah (jarak: {min_dist_bawah})"
        );
    }

    #[test]
    fn uji_bentuk_cekung_tidak_memotong_lekukan() {
        let mask = mask_huruf_c(48, 48);
        let mut param = ParameterAutoMesh::default();
        param.auto_outline = false;
        param.outline_density = 24.0;
        let mesh = bangun_auto_mesh_dengan_mask("C", 240.0, 240.0, &param, Some(&mask));

        // Pusat lubang cekung berada di sebelah kanan tengah: x ~ +60.0, y ~ 0.0
        for tri in &mesh.daftar_segitiga {
            let p0 = mesh.daftar_vertex[tri.indeks[0]].posisi_awal;
            let p1 = mesh.daftar_vertex[tri.indeks[1]].posisi_awal;
            let p2 = mesh.daftar_vertex[tri.indeks[2]].posisi_awal;
            let cx = (p0[0] + p1[0] + p2[0]) / 3.0;
            let cy = (p0[1] + p1[1] + p2[1]) / 3.0;
            let di_lubang_kanan = cx > 30.0 && cy.abs() < 20.0;
            assert!(
                !di_lubang_kanan,
                "Segitiga tidak boleh melompat ke area cekung lubang C: pusat ({cx}, {cy})"
            );
        }
    }

    #[test]
    fn uji_generate_mesh_idempoten_untuk_parameter_sama() {
        let param = ParameterAutoMesh::default();
        let a = bangun_auto_mesh("Rambut", 180.0, 220.0, &param);
        let b = bangun_auto_mesh("Rambut", 180.0, 220.0, &param);
        assert_eq!(a.jumlah_titik(), b.jumlah_titik());
        assert_eq!(a.jumlah_segitiga(), b.jumlah_segitiga());
        assert_eq!(
            a.daftar_vertex.iter().map(|v| v.posisi_awal).collect::<Vec<_>>(),
            b.daftar_vertex.iter().map(|v| v.posisi_awal).collect::<Vec<_>>()
        );
    }

    #[test]
    fn uji_titik_outline_tidak_ikut_dihaluskan() {
        let mut param = ParameterAutoMesh::default();
        param.mesh_neatness = 1.0;
        let mesh = bangun_auto_mesh("Rambut", 200.0, 200.0, &param);

        // Titik batas siluet di tepi ±100, titik outline luar di tepi ±(100 + outline_expand).
        let batas_siluet = 100.0;
        let batas_luar = 100.0 + param.outline_expand;
        for v in mesh.daftar_vertex.iter().filter(|v| v.adalah_batas_siluet) {
            let di_tepi = (v.posisi_awal[0].abs() - batas_siluet).abs() < 0.5
                || (v.posisi_awal[1].abs() - batas_siluet).abs() < 0.5;
            assert!(di_tepi, "batas siluet bergeser: {:?}", v.posisi_awal);
        }
        for v in mesh.daftar_vertex.iter().filter(|v| v.adalah_outline) {
            let di_tepi = (v.posisi_awal[0].abs() - batas_luar).abs() < 0.5
                || (v.posisi_awal[1].abs() - batas_luar).abs() < 0.5;
            assert!(di_tepi, "outline luar bergeser: {:?}", v.posisi_awal);
        }
    }

    #[test]
    fn uji_symmetrical_x_mesh_mencerminkan_terhadap_tengah_kanvas() {
        let param = ParameterAutoMesh::default();
        let mesh_r = bangun_auto_mesh("Head R", 100.0, 200.0, &param);
        let mesh_l = cerminkan_mesh_simetri_x(
            &mesh_r,
            [-220.0, -100.0],
            [1.0, 1.0],
            "Head L",
            100.0,
            200.0,
            [220.0, -100.0],
            [1.0, 1.0],
        );

        assert_eq!(mesh_l.id_layer, "Head L");
        assert_eq!(mesh_l.jumlah_titik(), mesh_r.jumlah_titik());
        assert_eq!(mesh_l.jumlah_segitiga(), mesh_r.jumlah_segitiga());
        for (vr, vl) in mesh_r.daftar_vertex.iter().zip(mesh_l.daftar_vertex.iter()) {
            let xr_dunia = vr.posisi_awal[0] - 220.0;
            let xl_dunia = vl.posisi_awal[0] + 220.0;
            assert!((xr_dunia + xl_dunia).abs() < 1e-4, "harus simetris di x_dunia=0");
            assert!((vr.posisi_awal[1] - vl.posisi_awal[1]).abs() < 1e-4);
            assert_eq!(vr.adalah_outline, vl.adalah_outline);
            assert_eq!(vr.adalah_batas_siluet, vl.adalah_batas_siluet);
        }
    }
}
