//! Triangulasi mesh: Delaunay (`delaunator`), penyaringan segitiga di luar kontur,
//! dan Laplacian smoothing untuk merapikan sebaran titik interior.
//!
//! Fungsi di sini hanya bekerja pada posisi `[f32; 2]` + indeks segitiga,
//! tidak pada `VertexMesh`, sehingga algoritma bisa diganti (mis. ke constrained
//! Delaunay) tanpa mengubah model data atau penyimpanan `.animus_rig`.

use super::geometri::titik_di_dalam_poligon;
use delaunator::{triangulate, Point};

/// Triangulasi Delaunay seluruh titik, lalu buang segitiga yang pusatnya di luar kontur.
pub fn triangulasi_di_dalam_poligon(titik: &[[f32; 2]], kontur: &[[f32; 2]]) -> Vec<[usize; 3]> {
    if titik.len() < 3 || kontur.len() < 3 {
        return Vec::new();
    }
    let titik_delaunay: Vec<Point> = titik
        .iter()
        .map(|p| Point {
            x: p[0] as f64,
            y: p[1] as f64,
        })
        .collect();
    let hasil = triangulate(&titik_delaunay);

    let mut segitiga: Vec<[usize; 3]> = Vec::with_capacity(hasil.triangles.len() / 3);
    for chunk in hasil.triangles.chunks_exact(3) {
        let p0 = titik[chunk[0]];
        let p1 = titik[chunk[1]];
        let p2 = titik[chunk[2]];
        let pusat = [
            (p0[0] + p1[0] + p2[0]) / 3.0,
            (p0[1] + p1[1] + p2[1]) / 3.0,
        ];
        if titik_di_dalam_poligon(pusat, kontur) {
            segitiga.push([chunk[0], chunk[1], chunk[2]]);
        }
    }
    segitiga
}

/// Laplacian smoothing ringan pada titik interior (titik outline tetap di tempat).
///
/// `jumlah_pass` berasal dari `Mesh Neatness`; posisi hasil selalu dijaga di dalam
/// kontur agar segitiga tidak keluar dari siluet layer.
pub fn haluskan_laplacian(
    posisi: &mut [[f32; 2]],
    penanda_outline: &[bool],
    segitiga: &[[usize; 3]],
    jumlah_pass: usize,
    kontur: &[[f32; 2]],
) {
    let n_vert = posisi.len();
    if jumlah_pass == 0 || segitiga.is_empty() || n_vert == 0 {
        return;
    }

    // 1. Bangun daftar tetangga (satu kali, dipakai semua pass).
    let mut tetangga: Vec<Vec<usize>> = vec![Vec::new(); n_vert];
    for tri in segitiga {
        for &(a, b) in &[
            (tri[0], tri[1]),
            (tri[1], tri[2]),
            (tri[2], tri[0]),
        ] {
            if !tetangga[a].contains(&b) {
                tetangga[a].push(b);
            }
            if !tetangga[b].contains(&a) {
                tetangga[b].push(a);
            }
        }
    }

    // 2. Geser tiap titik interior ke rata-rata tetangganya (bobot 0.45 titik sendiri).
    for _ in 0..jumlah_pass {
        let posisi_lama: Vec<[f32; 2]> = posisi.to_vec();
        for i in 0..n_vert {
            if penanda_outline.get(i).copied().unwrap_or(true) || tetangga[i].is_empty() {
                continue;
            }
            let mut sx = 0.0f32;
            let mut sy = 0.0f32;
            for &t in &tetangga[i] {
                sx += posisi_lama[t][0];
                sy += posisi_lama[t][1];
            }
            let k = tetangga[i].len() as f32;
            let nx = posisi_lama[i][0] * 0.45 + (sx / k) * 0.55;
            let ny = posisi_lama[i][1] * 0.45 + (sy / k) * 0.55;
            if titik_di_dalam_poligon([nx, ny], kontur) {
                posisi[i] = [nx, ny];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::meshing::geometri::bangkitkan_kontur_persegi;

    #[test]
    fn uji_triangulasi_menghasilkan_segitiga_di_dalam_kontur() {
        let kontur = bangkitkan_kontur_persegi(100.0, 100.0, 0.0);
        let titik = vec![
            [-50.0, -50.0],
            [50.0, -50.0],
            [50.0, 50.0],
            [-50.0, 50.0],
            [0.0, 0.0],
        ];
        let segitiga = triangulasi_di_dalam_poligon(&titik, &kontur);
        assert!(!segitiga.is_empty());
        for tri in &segitiga {
            let pusat = [
                (titik[tri[0]][0] + titik[tri[1]][0] + titik[tri[2]][0]) / 3.0,
                (titik[tri[0]][1] + titik[tri[1]][1] + titik[tri[2]][1]) / 3.0,
            ];
            assert!(titik_di_dalam_poligon(pusat, &kontur));
        }
    }

    #[test]
    fn uji_smoothing_tidak_menggeser_outline() {
        let kontur = bangkitkan_kontur_persegi(100.0, 100.0, 0.0);
        let mut posisi = vec![
            [-50.0, -50.0],
            [50.0, -50.0],
            [50.0, 50.0],
            [-50.0, 50.0],
            [0.0, 4.0],
        ];
        let penanda = vec![true, true, true, true, false];
        let segitiga = triangulasi_di_dalam_poligon(&posisi, &kontur);
        let awal_outline: Vec<[f32; 2]> = posisi[..4].to_vec();

        haluskan_laplacian(&mut posisi, &penanda, &segitiga, 2, &kontur);

        assert_eq!(&posisi[..4], awal_outline.as_slice());
        assert_ne!(posisi[4], [0.0, 4.0], "titik interior harus ikut dihaluskan");
    }
}
