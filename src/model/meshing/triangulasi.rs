//! Triangulasi mesh: Constrained Delaunay (`delaunator` + edge-flipping),
//! penyaringan segitiga di luar kontur, dan Laplacian smoothing untuk merapikan sebaran titik interior.
//!
//! Fungsi di sini hanya bekerja pada posisi `[f32; 2]` + indeks segitiga,
//! tidak pada `VertexMesh`.

use super::geometri::titik_di_dalam_poligon;
use delaunator::{triangulate, Point};

/// Triangulasi Delaunay dengan pemaksaan sisi batas (`batas_indeks`), lalu buang
/// segitiga yang pusatnya berada di luar `poligon_batas`.
pub fn triangulasi_terkendala(
    titik: &[[f32; 2]],
    batas_indeks: &[usize],
    poligon_batas: &[[f32; 2]],
) -> Vec<[usize; 3]> {
    if titik.len() < 3 || poligon_batas.len() < 3 {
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

    let mut tris: Vec<[usize; 3]> = hasil
        .triangles
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();

    if batas_indeks.len() >= 3 {
        paksakan_sisi_poligon(&mut tris, titik, batas_indeks);
    }

    let mut segitiga: Vec<[usize; 3]> = Vec::with_capacity(tris.len());
    for tri in tris {
        let p0 = titik[tri[0]];
        let p1 = titik[tri[1]];
        let p2 = titik[tri[2]];
        let pusat = [
            (p0[0] + p1[0] + p2[0]) / 3.0,
            (p0[1] + p1[1] + p2[1]) / 3.0,
        ];
        if titik_di_dalam_poligon(pusat, poligon_batas) {
            segitiga.push(tri);
        }
    }
    segitiga
}

/// Triangulasi Delaunay seluruh titik, lalu buang segitiga yang pusatnya di luar kontur.
pub fn triangulasi_di_dalam_poligon(titik: &[[f32; 2]], kontur: &[[f32; 2]]) -> Vec<[usize; 3]> {
    if titik.len() < 3 || kontur.len() < 3 {
        return Vec::new();
    }
    let batas_indeks: Vec<usize> = if titik.len() >= kontur.len() && titik[0] == kontur[0] {
        (0..kontur.len()).collect()
    } else {
        Vec::new()
    };
    triangulasi_terkendala(titik, &batas_indeks, kontur)
}

/// Memaksa seluruh segmen keliling `batas_indeks` hadir sebagai sisi segitiga melalui edge-flipping.
fn paksakan_sisi_poligon(tris: &mut Vec<[usize; 3]>, titik: &[[f32; 2]], batas_indeks: &[usize]) {
    let n = batas_indeks.len();
    if n < 3 || tris.is_empty() {
        return;
    }

    let max_iter_per_edge = (tris.len() * 2).max(16);
    for i in 0..n {
        let u = batas_indeks[i];
        let v = batas_indeks[(i + 1) % n];
        if u == v {
            continue;
        }

        let mut iter = 0;
        while !ada_sisi(tris, u, v) && iter < max_iter_per_edge {
            iter += 1;
            if !coba_flip_sisi_berpotongan(tris, titik, u, v) {
                break;
            }
        }
    }
}

fn ada_sisi(tris: &[[usize; 3]], u: usize, v: usize) -> bool {
    tris.iter().any(|t| {
        (t[0] == u || t[1] == u || t[2] == u) && (t[0] == v || t[1] == v || t[2] == v)
    })
}

fn coba_flip_sisi_berpotongan(
    tris: &mut [[usize; 3]],
    titik: &[[f32; 2]],
    u: usize,
    v: usize,
) -> bool {
    let pu = titik[u];
    let pv = titik[v];

    // Cari pasangan segitiga (t1_idx, t2_idx) yang berbagi sisi (a, b) yang memotong segmen (u, v)
    let len = tris.len();
    for t1_idx in 0..len {
        let t1 = tris[t1_idx];
        for e in 0..3 {
            let a = t1[e];
            let b = t1[(e + 1) % 3];
            let c = t1[(e + 2) % 3];
            if a == u || a == v || b == u || b == v {
                continue;
            }
            if !segmen_berpotongan_ketat(pu, pv, titik[a], titik[b]) {
                continue;
            }

            // Cari segitiga tetangga t2 yang berbagi sisi (a, b)
            for t2_idx in (t1_idx + 1)..len {
                let t2 = tris[t2_idx];
                if let Some(d) = titik_lawan_jika_berbagi_sisi(t2, a, b) {
                    if d == c {
                        continue;
                    }
                    // Hanya flip bila quad (a, c, b, d) konveks (diagonal baru (c, d) memotong (a, b))
                    if segmen_berpotongan_ketat(titik[a], titik[b], titik[c], titik[d]) {
                        tris[t1_idx] = [c, d, a];
                        tris[t2_idx] = [d, c, b];
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn titik_lawan_jika_berbagi_sisi(t: [usize; 3], a: usize, b: usize) -> Option<usize> {
    let has_a = t[0] == a || t[1] == a || t[2] == a;
    let has_b = t[0] == b || t[1] == b || t[2] == b;
    if has_a && has_b {
        for k in 0..3 {
            if t[k] != a && t[k] != b {
                return Some(t[k]);
            }
        }
    }
    None
}

#[inline]
fn orientasi(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Uji apakah dua segmen (p1, p2) dan (q1, q2) berpotongan di bagian dalam masing-masing.
fn segmen_berpotongan_ketat(p1: [f32; 2], p2: [f32; 2], q1: [f32; 2], q2: [f32; 2]) -> bool {
    let o1 = orientasi(p1, p2, q1);
    let o2 = orientasi(p1, p2, q2);
    let o3 = orientasi(q1, q2, p1);
    let o4 = orientasi(q1, q2, p2);
    const EPS: f32 = 1e-5;
    ((o1 > EPS && o2 < -EPS) || (o1 < -EPS && o2 > EPS))
        && ((o3 > EPS && o4 < -EPS) || (o3 < -EPS && o4 > EPS))
}

/// Laplacian smoothing ringan pada titik interior (titik terkunci/batas tetap di tempat).
///
/// `jumlah_pass` berasal dari `Mesh Neatness`; posisi hasil selalu dijaga di dalam
/// kontur agar segitiga tidak keluar dari siluet layer.
pub fn haluskan_laplacian(
    posisi: &mut [[f32; 2]],
    penanda_terkunci: &[bool],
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
            if penanda_terkunci.get(i).copied().unwrap_or(true) || tetangga[i].is_empty() {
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
    fn uji_triangulasi_terkendala_menjaga_tepi_cekung() {
        // Poligon berbentuk huruf C (cekung di sebelah kanan)
        let poligon_c = vec![
            [-40.0, -40.0],
            [40.0, -40.0],
            [40.0, -20.0],
            [-10.0, -20.0],
            [-10.0, 20.0],
            [40.0, 20.0],
            [40.0, 40.0],
            [-40.0, 40.0],
        ];
        let batas_indeks: Vec<usize> = (0..poligon_c.len()).collect();
        let segitiga = triangulasi_terkendala(&poligon_c, &batas_indeks, &poligon_c);
        assert!(!segitiga.is_empty());
        // Semua segmen keliling C harus hadir dan tidak ada segitiga di lubang kanan [20.0, 0.0]
        for i in 0..poligon_c.len() {
            let u = i;
            let v = (i + 1) % poligon_c.len();
            assert!(
                ada_sisi(&segitiga, u, v),
                "sisi keliling ({u}, {v}) wajib hadir"
            );
        }
        for tri in &segitiga {
            let pusat = [
                (poligon_c[tri[0]][0] + poligon_c[tri[1]][0] + poligon_c[tri[2]][0]) / 3.0,
                (poligon_c[tri[0]][1] + poligon_c[tri[1]][1] + poligon_c[tri[2]][1]) / 3.0,
            ];
            assert!(titik_di_dalam_poligon(pusat, &poligon_c));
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
