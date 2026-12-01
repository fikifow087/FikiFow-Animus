//! # Meshing — kalkulasi & algoritma generate Auto Mesh
//!
//! Semua algoritma meshing sengaja dipisah dari model data (`src/model/mesh.rs`)
//! di folder ini supaya mudah diedit dan diimprovisasi tanpa menyentuh format
//! simpanan `.animus_rig`.
//!
//! Alur pipeline (urutan tetap, tiap tahap punya modul sendiri):
//!
//! | Tahap | Modul | Yang dihitung |
//! |-------|-------|----------------|
//! | 1 | [`kontur`] / [`geometri`] | Kontur siluet dari `MaskAlfa` (dilasi + Marching Squares) atau persegi layer |
//! | 2 | [`geometri`] | Resampling kontur sesuai `Outline Density` |
//! | 3 | [`interior`] | Kisi heksagonal titik interior sesuai `Mesh Density` / `Mesh Neatness` |
//! | 4 | [`triangulasi`] | Delaunay + buang segitiga di luar kontur |
//! | 5 | [`triangulasi`] | Laplacian smoothing titik interior |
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

/// Faktor pengali `Outline Density` → jumlah titik outline.
const FAKTOR_KEPADATAN_OUTLINE: f32 = 2.0;
/// Jumlah titik outline minimum agar mesh tetap bisa terender.
const JUMBEL_OUTLINE_MINIMUM: usize = 8;

/// Membangun Mesh poligon secara otomatis dari dimensi layer dan parameter Auto Mesh.
pub fn bangun_auto_mesh(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
) -> DataMesh {
    bangun_auto_mesh_dengan_mask(id_layer, lebar, tinggi, parameter, None)
}

/// Membangun Mesh poligon bergaya Live2D (lihat dokumentasi modul untuk alur tiap tahap).
pub fn bangun_auto_mesh_dengan_mask(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
    mask_alfa: Option<&MaskAlfa>,
) -> DataMesh {
    let lebar = lebar.max(4.0);
    let tinggi = tinggi.max(4.0);

    // ── Tahap 1 + 2: kontur outline (dilacak dari alpha, atau persegi layer) ──
    let kontur = tentukan_kontur(lebar, tinggi, parameter, mask_alfa);
    let jumlah_outline = (parameter.outline_density.clamp(4.0, 64.0) * FAKTOR_KEPADATAN_OUTLINE)
        .round() as usize;
    let outline = geometri::resample_poligon_tertutup(&kontur, jumlah_outline.max(JUMBEL_OUTLINE_MINIMUM));

    // ── Tahap 3: titik interior (hanya bila bukan Outline-Only dan Auto Mesh aktif) ──
    // `Auto Mesh` mati berarti hanya outline yang dibangun; gambar tetap terender
    // lewat segitiga yang dibentuk dari titik outline.
    let titik_interior = if !parameter.outline_only && parameter.auto_mesh {
        interior::bangkitkan_titik_interior(&outline, parameter)
    } else {
        Vec::new()
    };

    // ── Susun vertex: outline dulu, lalu interior ──
    let mut daftar_vertex: Vec<VertexMesh> =
        Vec::with_capacity(outline.len() + titik_interior.len());
    for &[x, y] in &outline {
        daftar_vertex.push(buat_vertex(x, y, true, lebar, tinggi));
    }
    for &[x, y] in &titik_interior {
        daftar_vertex.push(buat_vertex(x, y, false, lebar, tinggi));
    }

    let mut posisi: Vec<[f32; 2]> = daftar_vertex.iter().map(|v| v.posisi_awal).collect();
    let penanda_outline: Vec<bool> = daftar_vertex.iter().map(|v| v.adalah_outline).collect();

    // ── Tahap 4: triangulasi Delaunay + buang segitiga di luar kontur ──
    let indeks_segitiga = triangulasi::triangulasi_di_dalam_poligon(&posisi, &outline);

    // ── Tahap 5: Laplacian smoothing titik interior (berbasis `Mesh Neatness`) ──
    let jumlah_pass = (parameter.mesh_neatness.clamp(0.0, 1.0) * 3.0).round() as usize;
    triangulasi::haluskan_laplacian(
        &mut posisi,
        &penanda_outline,
        &indeks_segitiga,
        jumlah_pass,
        &outline,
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
    }
}

/// Menentukan polygon kontur sebelum resampling.
fn tentukan_kontur(
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
    mask_alfa: Option<&MaskAlfa>,
) -> Vec<[f32; 2]> {
    let mut kontur = if parameter.auto_outline {
        mask_alfa
            .and_then(|m| kontur::lacak_kontur_alfa(m, lebar, tinggi, parameter.outline_expand))
            .unwrap_or_else(|| {
                geometri::bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand)
            })
    } else {
        geometri::bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand)
    };

    if kontur.len() < 3 {
        kontur = geometri::bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand);
    }
    kontur
}

/// Membuat satu vertex mesh baru; posisi dalam koordinat lokal layer (0,0 = tengah layer).
fn buat_vertex(x: f32, y: f32, adalah_outline: bool, lebar: f32, tinggi: f32) -> VertexMesh {
    VertexMesh {
        posisi_awal: [x, y],
        posisi_saat_ini: [x, y],
        uv: uv_lokal([x, y], lebar, tinggi),
        adalah_outline,
        bobot_tulang: HashMap::new(),
    }
}

/// Konversi koordinat lokal layer → UV (0..1) untuk sampling tekstur.
fn uv_lokal(p: [f32; 2], lebar: f32, tinggi: f32) -> [f32; 2] {
    [
        ((p[0] / lebar) + 0.5).clamp(0.0, 1.0),
        ((p[1] / tinggi) + 0.5).clamp(0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_toggle_auto_mesh_dan_outline_only_dipakai_bangun_mesh() {
        // Default: outline + titik interior.
        let param_bawaan = ParameterAutoMesh::default();
        let mesh_penuh = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_bawaan);
        assert!(
            mesh_penuh.daftar_vertex.iter().any(|v| !v.adalah_outline),
            "Auto Mesh aktif harus menghasilkan titik interior"
        );
        assert!(!mesh_penuh.daftar_segitiga.is_empty());

        // Auto Mesh dimatikan: hanya titik outline, segitiga outline tetap ada agar
        // gambar tetap terender.
        let mut param_tanpa_interior = ParameterAutoMesh::default();
        param_tanpa_interior.auto_mesh = false;
        let mesh_outline_saja = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_tanpa_interior);
        assert!(mesh_outline_saja
            .daftar_vertex
            .iter()
            .all(|v| v.adalah_outline));
        assert!(!mesh_outline_saja.daftar_segitiga.is_empty());

        // Outline-Only Mode: sama-sama tanpa titik interior, parameternya ikut tersimpan.
        let mut param_outline_only = ParameterAutoMesh::default();
        param_outline_only.outline_only = true;
        let mesh_outline_only = bangun_auto_mesh("Rambut", 200.0, 200.0, &param_outline_only);
        assert!(mesh_outline_only
            .daftar_vertex
            .iter()
            .all(|v| v.adalah_outline));
        assert!(mesh_outline_only.parameter.outline_only);
        assert!(!mesh_outline_only.daftar_segitiga.is_empty());

        // Parameter yang dikembalikan mesh harus sama dengan yang dipakai saat membangun.
        assert_eq!(mesh_outline_only.parameter, param_outline_only);
    }

    #[test]
    fn uji_auto_outline_false_memakai_batas_persegi() {
        // MaskAlfa dengan piksel hanya di kuadran kanan-atas.
        let (mw, mh) = (32u32, 32u32);
        let mut alfa = vec![0u8; (mw * mh) as usize];
        for y in 0..mh / 2 {
            for x in mw / 2..mw {
                alfa[(y * mw + x) as usize] = 255;
            }
        }
        let mask = MaskAlfa {
            lebar: mw,
            tinggi: mh,
            alfa,
        };
        let (lebar, tinggi) = (200.0f32, 200.0f32);

        let mut param = ParameterAutoMesh::default();
        let mesh_kontur =
            bangun_auto_mesh_dengan_mask("Rambut", lebar, tinggi, &param, Some(&mask));
        let outline_kontur: Vec<[f32; 2]> = mesh_kontur
            .daftar_vertex
            .iter()
            .filter(|v| v.adalah_outline)
            .map(|v| v.posisi_awal)
            .collect();
        assert!(outline_kontur
            .iter()
            .all(|p| p[0] > -lebar * 0.1 && p[1] < tinggi * 0.1));

        // Auto Outline dimatikan: kontur memakai persegi penuh layer.
        param.auto_outline = false;
        let mesh_persegi =
            bangun_auto_mesh_dengan_mask("Rambut", lebar, tinggi, &param, Some(&mask));
        assert!(mesh_persegi
            .daftar_vertex
            .iter()
            .any(|v| v.adalah_outline && v.posisi_awal[0] < -lebar * 0.4));
        assert!(!mesh_persegi.daftar_vertex.is_empty());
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

        // Titik outline harus berada tepat di tepi kontur persegi hasil `outline_expand`.
        let batas = 200.0 * 0.5 + param.outline_expand;
        for v in mesh.daftar_vertex.iter().filter(|v| v.adalah_outline) {
            let di_tepi = (v.posisi_awal[0].abs() - batas).abs() < 0.5
                || (v.posisi_awal[1].abs() - batas).abs() < 0.5;
            assert!(di_tepi, "outline bergeser: {:?} (batas {batas})", v.posisi_awal);
        }
    }
}
