use crate::model::MaskAlfa;
use delaunator::{triangulate, Point};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parameter pada Auto Mesh Toolbox sesuai Section 6.1 PRD.
/// `#[serde(default)]` menjaga file `.animus_rig` lama yang belum punya field ini tetap terbaca.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParameterAutoMesh {
    pub outline_density: f32,
    pub outline_expand: f32,
    pub auto_outline: bool,
    pub mesh_density: f32,
    pub mesh_neatness: f32,
    pub auto_mesh: bool,
    pub outline_only: bool,
}

impl Default for ParameterAutoMesh {
    fn default() -> Self {
        Self {
            outline_density: 16.0,
            outline_expand: 4.0,
            auto_outline: true,
            mesh_density: 12.0,
            mesh_neatness: 0.75,
            auto_mesh: true,
            outline_only: false,
        }
    }
}

/// Satu titik vertex pada Mesh 2D.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexMesh {
    pub posisi_awal: [f32; 2],
    pub posisi_saat_ini: [f32; 2],
    pub uv: [f32; 2],
    pub adalah_outline: bool,
    /// Bobot pengaruh (influence weight) per ID Bone.
    pub bobot_tulang: HashMap<String, f32>,
}

/// Indeks segitiga (3 indeks vertex).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegitigaMesh {
    pub indeks: [usize; 3],
}

/// Data Mesh lengkap milik sebuah Raster Layer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataMesh {
    pub id_layer: String,
    pub lebar_layer: f32,
    pub tinggi_layer: f32,
    /// Konfigurasi Auto Mesh Toolbox milik layer ini; ikut tersimpan saat Save Rig.
    #[serde(default)]
    pub parameter: ParameterAutoMesh,
    pub daftar_vertex: Vec<VertexMesh>,
    pub daftar_segitiga: Vec<SegitigaMesh>,
}

impl DataMesh {
    pub fn jumlah_titik(&self) -> usize {
        self.daftar_vertex.len()
    }

    pub fn jumlah_segitiga(&self) -> usize {
        self.daftar_segitiga.len()
    }

    /// Mereset posisi vertex saat ini kembali ke posisi_awal.
    pub fn reset_ke_awal(&mut self) {
        for v in &mut self.daftar_vertex {
            v.posisi_saat_ini = v.posisi_awal;
        }
    }

    /// Menjadikan posisi_saat_ini sebagai posisi_awal baru (Update As Original State).
    pub fn perbarui_posisi_awal(&mut self) {
        for v in &mut self.daftar_vertex {
            v.posisi_awal = v.posisi_saat_ini;
        }
    }
}

/// Membangun Mesh poligon secara otomatis dari dimensi layer dan parameter Auto Mesh.
pub fn bangun_auto_mesh(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
) -> DataMesh {
    bangun_auto_mesh_dengan_mask(id_layer, lebar, tinggi, parameter, None)
}

/// Membangun Mesh poligon bergaya Live2D:
/// 1. Jika `mask_alfa` tersedia, lakukan dilasi (`outline_expand`) + Marching Squares contour tracing + arc-length resampling (`outline_density`).
/// 2. Bangkitkan interior points berbentuk kisi heksagonal (staggered equilateral) yang hanya berada di dalam kontur.
/// 3. Triangulasi Delaunay + buang segitiga di luar kontur + Laplacian smoothing (`mesh_neatness`).
pub fn bangun_auto_mesh_dengan_mask(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
    mask_alfa: Option<&MaskAlfa>,
) -> DataMesh {
    let lebar = lebar.max(4.0);
    let tinggi = tinggi.max(4.0);
    let mut daftar_vertex: Vec<VertexMesh> = Vec::new();
    let mut titik_delaunay: Vec<Point> = Vec::new();

    let tambah_titik = |x: f32,
                        y: f32,
                        adalah_outline: bool,
                        daftar_v: &mut Vec<VertexMesh>,
                        titik_d: &mut Vec<Point>| {
        let u = ((x / lebar) + 0.5).clamp(0.0, 1.0);
        let v = ((y / tinggi) + 0.5).clamp(0.0, 1.0);
        daftar_v.push(VertexMesh {
            posisi_awal: [x, y],
            posisi_saat_ini: [x, y],
            uv: [u, v],
            adalah_outline,
            bobot_tulang: HashMap::new(),
        });
        titik_d.push(Point {
            x: x as f64,
            y: y as f64,
        });
    };

    // 1. Bangkitkan titik outline (dari alpha contour jika ada, atau persegi panjang jika tidak)
    let mut poligon_outline: Vec<[f32; 2]> = if parameter.auto_outline {
        mask_alfa
            .and_then(|m| lacak_kontur_alfa(m, lebar, tinggi, parameter.outline_expand))
            .unwrap_or_else(|| bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand))
    } else {
        bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand)
    };

    if poligon_outline.len() < 3 {
        poligon_outline = bangkitkan_kontur_persegi(lebar, tinggi, parameter.outline_expand);
    }

    let jumlah_outline = (parameter.outline_density.clamp(4.0, 64.0) * 2.0).round() as usize;
    let outline_terresample = resample_poligon_tertutup(&poligon_outline, jumlah_outline.max(8));

    for &pt in &outline_terresample {
        tambah_titik(pt[0], pt[1], true, &mut daftar_vertex, &mut titik_delaunay);
    }

    // 2. Jika bukan mode Outline-Only dan `Auto Mesh` aktif, bangkitkan titik interior
    //    kisi heksagonal di dalam kontur. `Auto Mesh` yang dimatikan berarti hanya
    //    outline yang dibangun (gambar tetap terender lewat segitiga outline).
    if !parameter.outline_only && parameter.auto_mesh {
        let (mut min_x, mut max_x, mut min_y, mut max_y) =
            (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for &[x, y] in &outline_terresample {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let bentang = (max_x - min_x).max(max_y - min_y).max(16.0);
        let div = parameter.mesh_density.clamp(2.0, 32.0);
        let step_x = (bentang / div).max(6.0);
        let step_y = step_x * 0.866_025_4; // sqrt(3)/2 untuk segitiga sama sisi
        let margin_tepi = step_x * 0.42;
        let faktor_kerapian = parameter.mesh_neatness.clamp(0.0, 1.0);

        let mut iy = 0usize;
        let mut y = min_y + step_y * 0.5;
        while y < max_y {
            let offset_x = if iy % 2 == 1 { step_x * 0.5 } else { 0.0 };
            let mut ix = 0usize;
            let mut x = min_x + step_x * 0.5 + offset_x;
            while x < max_x {
                let jitter = (1.0 - faktor_kerapian) * step_x * 0.18;
                let px = x + if (ix + iy) % 2 == 0 { jitter } else { -jitter };
                let py = y + if iy % 2 == 0 { -jitter } else { jitter };

                if titik_di_dalam_poligon([px, py], &outline_terresample)
                    && jarak_ke_poligon([px, py], &outline_terresample) >= margin_tepi
                {
                    tambah_titik(px, py, false, &mut daftar_vertex, &mut titik_delaunay);
                }
                x += step_x;
                ix += 1;
            }
            y += step_y;
            iy += 1;
        }
    }

    // 3. Triangulasi Delaunay + buang segitiga yang pusatnya di luar kontur
    let hasil_triangulasi = triangulate(&titik_delaunay);
    let mut daftar_segitiga = Vec::with_capacity(hasil_triangulasi.triangles.len() / 3);
    for chunk in hasil_triangulasi.triangles.chunks_exact(3) {
        let p0 = daftar_vertex[chunk[0]].posisi_awal;
        let p1 = daftar_vertex[chunk[1]].posisi_awal;
        let p2 = daftar_vertex[chunk[2]].posisi_awal;
        let pusat = [(p0[0] + p1[0] + p2[0]) / 3.0, (p0[1] + p1[1] + p2[1]) / 3.0];
        if titik_di_dalam_poligon(pusat, &outline_terresample) {
            daftar_segitiga.push(SegitigaMesh {
                indeks: [chunk[0], chunk[1], chunk[2]],
            });
        }
    }

    // 4. Laplacian smoothing ringan pada titik interior agar segitiga makin rapi (berbasis mesh_neatness)
    let jumlah_pass = (parameter.mesh_neatness.clamp(0.0, 1.0) * 3.0).round() as usize;
    if jumlah_pass > 0 && !daftar_segitiga.is_empty() {
        let n_vert = daftar_vertex.len();
        let mut tetangga: Vec<Vec<usize>> = vec![Vec::new(); n_vert];
        for tri in &daftar_segitiga {
            for &(a, b) in &[
                (tri.indeks[0], tri.indeks[1]),
                (tri.indeks[1], tri.indeks[2]),
                (tri.indeks[2], tri.indeks[0]),
            ] {
                if !tetangga[a].contains(&b) {
                    tetangga[a].push(b);
                }
                if !tetangga[b].contains(&a) {
                    tetangga[b].push(a);
                }
            }
        }
        for _ in 0..jumlah_pass {
            let posisi_lama: Vec<[f32; 2]> = daftar_vertex.iter().map(|v| v.posisi_awal).collect();
            for i in 0..n_vert {
                if daftar_vertex[i].adalah_outline || tetangga[i].is_empty() {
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
                if titik_di_dalam_poligon([nx, ny], &outline_terresample) {
                    daftar_vertex[i].posisi_awal = [nx, ny];
                    daftar_vertex[i].posisi_saat_ini = [nx, ny];
                    daftar_vertex[i].uv = [
                        ((nx / lebar) + 0.5).clamp(0.0, 1.0),
                        ((ny / tinggi) + 0.5).clamp(0.0, 1.0),
                    ];
                }
            }
        }
    }

    DataMesh {
        id_layer: id_layer.to_string(),
        lebar_layer: lebar,
        tinggi_layer: tinggi,
        parameter: parameter.clone(),
        daftar_vertex,
        daftar_segitiga,
    }
}

fn bangkitkan_kontur_persegi(lebar: f32, tinggi: f32, expand: f32) -> Vec<[f32; 2]> {
    let sw = (lebar * 0.5).max(4.0) + expand.max(0.0);
    let sh = (tinggi * 0.5).max(4.0) + expand.max(0.0);
    vec![[-sw, -sh], [sw, -sh], [sw, sh], [-sw, sh]]
}

/// Melacak kontur siluet piksel non-transparan menggunakan dilasi morfologi + Marching Squares.
fn lacak_kontur_alfa(
    mask: &MaskAlfa,
    lebar_layer: f32,
    tinggi_layer: f32,
    expand_px: f32,
) -> Option<Vec<[f32; 2]>> {
    if mask.lebar < 2 || mask.tinggi < 2 || mask.alfa.is_empty() {
        return None;
    }
    let mw = mask.lebar as usize;
    let mh = mask.tinggi as usize;

    let rx = ((expand_px.max(0.0) / lebar_layer.max(1.0)) * mw as f32).max(0.5);
    let ry = ((expand_px.max(0.0) / tinggi_layer.max(1.0)) * mh as f32).max(0.5);
    let pad = (rx.max(ry).ceil() as usize).clamp(2, 16);
    let pw = mw + 2 * pad;
    let ph = mh + 2 * pad;

    let mut solid = vec![false; pw * ph];
    let mut ada_piksel = false;
    for y in 0..mh {
        for x in 0..mw {
            if mask.alfa[y * mw + x] > 12 {
                solid[(y + pad) * pw + (x + pad)] = true;
                ada_piksel = true;
            }
        }
    }
    if !ada_piksel {
        return None;
    }

    // Dilasi elips sesuai Outline Expand
    let irx = rx.ceil() as isize;
    let iry = ry.ceil() as isize;
    let mut dilasi = solid.clone();
    for y in 0..ph as isize {
        for x in 0..pw as isize {
            if !solid[y as usize * pw + x as usize] {
                continue;
            }
            for dy in -iry..=iry {
                let ny = y + dy;
                if ny < 1 || ny >= (ph as isize - 1) {
                    continue;
                }
                for dx in -irx..=irx {
                    let nx = x + dx;
                    if nx < 1 || nx >= (pw as isize - 1) {
                        continue;
                    }
                    let dist = (dx as f32 / rx).powi(2) + (dy as f32 / ry).powi(2);
                    if dist <= 1.05 {
                        dilasi[ny as usize * pw + nx as usize] = true;
                    }
                }
            }
        }
    }

    // Marching Squares: kumpulkan segmen batas (pakai koordinat grid dikali 2 agar integer hash tepat)
    let mut segmen: Vec<([i32; 2], [i32; 2])> = Vec::new();
    for y in 0..(ph - 1) {
        for x in 0..(pw - 1) {
            let tl = dilasi[y * pw + x] as u8;
            let tr = dilasi[y * pw + (x + 1)] as u8;
            let br = dilasi[(y + 1) * pw + (x + 1)] as u8;
            let bl = dilasi[(y + 1) * pw + x] as u8;
            let kode = (tl << 3) | (tr << 2) | (br << 1) | bl;
            if kode == 0 || kode == 15 {
                continue;
            }
            let cx = (x as i32) * 2;
            let cy = (y as i32) * 2;
            let top = [cx + 1, cy];
            let right = [cx + 2, cy + 1];
            let bottom = [cx + 1, cy + 2];
            let left = [cx, cy + 1];
            match kode {
                1 | 14 => segmen.push((left, bottom)),
                2 | 13 => segmen.push((bottom, right)),
                3 | 12 => segmen.push((left, right)),
                4 | 11 => segmen.push((top, right)),
                5 => {
                    segmen.push((left, top));
                    segmen.push((bottom, right));
                }
                6 | 9 => segmen.push((top, bottom)),
                7 | 8 => segmen.push((left, top)),
                10 => {
                    segmen.push((top, right));
                    segmen.push((left, bottom));
                }
                _ => {}
            }
        }
    }
    if segmen.is_empty() {
        return None;
    }

    // Rangkai segmen menjadi loop tertutup dan pilih loop terpanjang
    let mut adj: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
    for (idx, &(a, b)) in segmen.iter().enumerate() {
        adj.entry(a).or_default().push(idx);
        adj.entry(b).or_default().push(idx);
    }
    let mut terpakai = vec![false; segmen.len()];
    let mut loop_terbaik: Vec<[i32; 2]> = Vec::new();

    for i in 0..segmen.len() {
        if terpakai[i] {
            continue;
        }
        terpakai[i] = true;
        let awal = segmen[i].0;
        let mut cur = segmen[i].1;
        let mut loop_pts = vec![awal, cur];
        while cur != awal {
            let mut ketemu = false;
            if let Some(kandidat) = adj.get(&cur) {
                for &s_idx in kandidat {
                    if terpakai[s_idx] {
                        continue;
                    }
                    terpakai[s_idx] = true;
                    let (a, b) = segmen[s_idx];
                    cur = if a == cur { b } else { a };
                    if cur != awal {
                        loop_pts.push(cur);
                    }
                    ketemu = true;
                    break;
                }
            }
            if !ketemu {
                break;
            }
        }
        if loop_pts.len() > loop_terbaik.len() {
            loop_terbaik = loop_pts;
        }
    }

    if loop_terbaik.len() < 4 {
        return None;
    }

    // Konversi ke koordinat lokal layer + 2 pass Chaikin/Laplacian smoothing agar kurva halus
    let mut poligon: Vec<[f32; 2]> = loop_terbaik
        .into_iter()
        .map(|[gx2, gy2]| {
            let gx = gx2 as f32 * 0.5 - pad as f32;
            let gy = gy2 as f32 * 0.5 - pad as f32;
            [
                ((gx / mw as f32) - 0.5) * lebar_layer,
                ((gy / mh as f32) - 0.5) * tinggi_layer,
            ]
        })
        .collect();

    for _ in 0..2 {
        let n = poligon.len();
        let mut halus = Vec::with_capacity(n);
        for i in 0..n {
            let prev = poligon[(i + n - 1) % n];
            let curr = poligon[i];
            let next = poligon[(i + 1) % n];
            halus.push([
                prev[0] * 0.25 + curr[0] * 0.5 + next[0] * 0.25,
                prev[1] * 0.25 + curr[1] * 0.5 + next[1] * 0.25,
            ]);
        }
        poligon = halus;
    }

    Some(poligon)
}

fn resample_poligon_tertutup(poligon: &[[f32; 2]], jumlah: usize) -> Vec<[f32; 2]> {
    let n = poligon.len();
    if n < 3 || jumlah < 3 {
        return poligon.to_vec();
    }
    let mut kumulatif = Vec::with_capacity(n + 1);
    kumulatif.push(0.0f32);
    let mut total = 0.0f32;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        total += d;
        kumulatif.push(total);
    }
    if total <= 1e-4 {
        return poligon.to_vec();
    }

    let mut hasil = Vec::with_capacity(jumlah);
    let langkah = total / jumlah as f32;
    let mut seg = 0usize;
    for k in 0..jumlah {
        let target = k as f32 * langkah;
        while seg + 1 < n && kumulatif[seg + 1] < target {
            seg += 1;
        }
        let s0 = kumulatif[seg];
        let s1 = kumulatif[seg + 1];
        let t = if (s1 - s0) > 1e-6 {
            ((target - s0) / (s1 - s0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = poligon[seg];
        let b = poligon[(seg + 1) % n];
        hasil.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    hasil
}

fn titik_di_dalam_poligon(p: [f32; 2], poligon: &[[f32; 2]]) -> bool {
    let n = poligon.len();
    let mut di_dalam = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poligon[i];
        let pj = poligon[j];
        if ((pi[1] > p[1]) != (pj[1] > p[1]))
            && (p[0] < (pj[0] - pi[0]) * (p[1] - pi[1]) / ((pj[1] - pi[1]) + 1e-9) + pi[0])
        {
            di_dalam = !di_dalam;
        }
        j = i;
    }
    di_dalam
}

fn jarak_ke_poligon(p: [f32; 2], poligon: &[[f32; 2]]) -> f32 {
    let n = poligon.len();
    let mut min_d2 = f32::MAX;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        let abx = b[0] - a[0];
        let aby = b[1] - a[1];
        let len2 = abx * abx + aby * aby;
        let t = if len2 > 1e-6 {
            (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = a[0] + abx * t;
        let cy = a[1] + aby * t;
        let d2 = (p[0] - cx).powi(2) + (p[1] - cy).powi(2);
        if d2 < min_d2 {
            min_d2 = d2;
        }
    }
    min_d2.sqrt()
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
    fn uji_parameter_lama_tanpa_field_baru_tetap_terbaca() {
        // DataMesh lama (sebelum ada `parameter`) harus diisi default, bukan gagal deserialize.
        let json = r#"{
            "id_layer": "Rambut",
            "lebar_layer": 128.0,
            "tinggi_layer": 128.0,
            "daftar_vertex": [],
            "daftar_segitiga": []
        }"#;
        let mesh: DataMesh = serde_json::from_str(json).expect("mesh lama harus tetap terbaca");
        assert_eq!(mesh.parameter, ParameterAutoMesh::default());

        // Sebagian field parameter hilang → field tersebut memakai nilai default.
        let json_param = r#"{"auto_outline": false, "outline_only": true}"#;
        let param: ParameterAutoMesh =
            serde_json::from_str(json_param).expect("parameter lama harus tetap terbaca");
        assert!(!param.auto_outline);
        assert!(param.outline_only);
        assert_eq!(param.outline_density, ParameterAutoMesh::default().outline_density);

        // Round-trip penuh: parameter yang melekat pada mesh ikut tersimpan saat Save Rig
        // (.animus_rig) dan pulih identik saat Load.
        let mesh = bangun_auto_mesh("Rambut", 100.0, 100.0, &param);
        let json_mesh = serde_json::to_string(&mesh).expect("mesh harus bisa diserialisasi");
        assert!(json_mesh.contains("\"outline_only\":true"));
        let pulih: DataMesh = serde_json::from_str(&json_mesh).expect("mesh hasil save harus terbaca");
        assert_eq!(pulih.parameter, param);
    }
}
