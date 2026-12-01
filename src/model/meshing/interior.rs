//! Pembangkit titik interior mesh.
//!
//! Titik interior dibangkitkan sebagai kisi heksagonal (staggered/equilateral)
//! yang hanya dipertahankan bila berada di dalam kontur dan cukup jauh dari tepi.
//!
//! Titik improvisasi yang disengaja dipisah ke konstanta di bawah:
//! - `RASIO_BARIS_HEKSAGONAL` — jarak antar baris; `sqrt(3)/2` menghasilkan segitiga sama sisi.
//! - `MARGIN_TEPI_RASIO` — jarak minimum titik interior ke garis kontur (× step).
//! - `JITTER_RASIO` — besaran acak-acakan saat `Mesh Neatness` diturunkan.
//! - `DIV_MIN` / `DIV_MAX` — batas aman `Mesh Density`.

use super::geometri::{jarak_ke_poligon, titik_di_dalam_poligon};
use crate::model::ParameterAutoMesh;

const RASIO_BARIS_HEKSAGONAL: f32 = 0.866_025_4;
const MARGIN_TEPI_RASIO: f32 = 0.42;
const JITTER_RASIO: f32 = 0.18;
const BENTANG_MINIMUM: f32 = 16.0;
const STEP_MINIMUM: f32 = 6.0;
const DIV_MIN: f32 = 2.0;
const DIV_MAX: f32 = 32.0;

/// Menghitung kotak pembatas (bounds) sebuah polygon.
pub fn batas_poligon(poligon: &[[f32; 2]]) -> (f32, f32, f32, f32) {
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for &[x, y] in poligon {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    (min_x, max_x, min_y, max_y)
}

/// Membangkitkan titik interior di dalam `kontur` sesuai `mesh_density` dan `mesh_neatness`.
pub fn bangkitkan_titik_interior(
    kontur: &[[f32; 2]],
    parameter: &ParameterAutoMesh,
) -> Vec<[f32; 2]> {
    let mut hasil: Vec<[f32; 2]> = Vec::new();
    if kontur.len() < 3 {
        return hasil;
    }

    let (min_x, max_x, min_y, max_y) = batas_poligon(kontur);
    let bentang = (max_x - min_x).max(max_y - min_y).max(BENTANG_MINIMUM);
    let div = parameter.mesh_density.clamp(DIV_MIN, DIV_MAX);
    let step_x = (bentang / div).max(STEP_MINIMUM);
    let step_y = step_x * RASIO_BARIS_HEKSAGONAL;
    let margin_tepi = step_x * MARGIN_TEPI_RASIO;
    let faktor_kerapian = parameter.mesh_neatness.clamp(0.0, 1.0);
    let jitter_maks = (1.0 - faktor_kerapian) * step_x * JITTER_RASIO;

    let mut iy = 0usize;
    let mut y = min_y + step_y * 0.5;
    while y < max_y {
        let offset_x = if iy % 2 == 1 { step_x * 0.5 } else { 0.0 };
        let mut ix = 0usize;
        let mut x = min_x + step_x * 0.5 + offset_x;
        while x < max_x {
            let jitter = jitter_maks;
            let px = x + if (ix + iy) % 2 == 0 { jitter } else { -jitter };
            let py = y + if iy % 2 == 0 { -jitter } else { jitter };

            if titik_di_dalam_poligon([px, py], kontur)
                && jarak_ke_poligon([px, py], kontur) >= margin_tepi
            {
                hasil.push([px, py]);
            }
            x += step_x;
            ix += 1;
        }
        y += step_y;
        iy += 1;
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::meshing::geometri::bangkitkan_kontur_persegi;

    #[test]
    fn uji_kepadatan_dan_kerapian_memengaruhi_jumlah_titik() {
        let persegi = bangkitkan_kontur_persegi(400.0, 400.0, 0.0);

        let mut padat = ParameterAutoMesh::default();
        padat.mesh_density = 24.0;
        let titik_padat = bangkitkan_titik_interior(&persegi, &padat);

        let mut jarang = ParameterAutoMesh::default();
        jarang.mesh_density = 6.0;
        let titik_jarang = bangkitkan_titik_interior(&persegi, &jarang);

        assert!(!titik_jarang.is_empty());
        assert!(
            titik_padat.len() > titik_jarang.len(),
            "density lebih tinggi harus menghasilkan lebih banyak titik"
        );
        // Semua titik interior wajib di dalam kontur.
        for p in &titik_padat {
            assert!(titik_di_dalam_poligon(*p, &persegi));
        }
    }

    #[test]
    fn uji_neatness_menggeser_posisi_titik() {
        let persegi = bangkitkan_kontur_persegi(240.0, 240.0, 0.0);
        let mut param = ParameterAutoMesh::default();
        param.mesh_density = 10.0;
        param.mesh_neatness = 1.0;
        let rapi = bangkitkan_titik_interior(&persegi, &param);

        let mut acak = param.clone();
        acak.mesh_neatness = 0.0;
        let kurang_rapi = bangkitkan_titik_interior(&persegi, &acak);

        assert!(!rapi.is_empty() && !kurang_rapi.is_empty());
        // `neatness < 1` menggeser titik keluar dari kisi rapi, sehingga posisi (dan
        // jumlah titik yang lolos uji margin tepi) ikut berubah.
        assert_ne!(
            rapi.first(),
            kurang_rapi.first(),
            "neatness < 1 harus menggeser posisi titik"
        );
    }
}
