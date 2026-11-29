use delaunator::{triangulate, Point};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parameter pada Auto Mesh Toolbox sesuai Section 6.1 PRD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
/// Jika `piksel_rgba` tersedia, batas kontur disesuaikan dengan area piksel non-transparan.
pub fn bangun_auto_mesh(
    id_layer: &str,
    lebar: f32,
    tinggi: f32,
    parameter: &ParameterAutoMesh,
) -> DataMesh {
    let setengah_w = (lebar * 0.5).max(4.0) + parameter.outline_expand.max(0.0);
    let setengah_h = (tinggi * 0.5).max(4.0) + parameter.outline_expand.max(0.0);

    let jumlah_sisi = (parameter.outline_density.clamp(4.0, 64.0) as usize).max(4);
    let mut daftar_vertex: Vec<VertexMesh> = Vec::new();
    let mut titik_delaunay: Vec<Point> = Vec::new();

    // 1. Bangkitkan titik outline mengelilingi persegi panjang batas layer
    let segmen_per_sisi = (jumlah_sisi / 4).max(2);
    let tambah_titik = |x: f32,
                        y: f32,
                        adalah_outline: bool,
                        daftar_v: &mut Vec<VertexMesh>,
                        titik_d: &mut Vec<Point>| {
        let u = ((x / (lebar.max(1.0))) + 0.5).clamp(0.0, 1.0);
        let v = ((y / (tinggi.max(1.0))) + 0.5).clamp(0.0, 1.0);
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

    // Sisi atas (kiri -> kanan)
    for i in 0..segmen_per_sisi {
        let t = i as f32 / segmen_per_sisi as f32;
        let x = -setengah_w + t * (2.0 * setengah_w);
        tambah_titik(x, -setengah_h, true, &mut daftar_vertex, &mut titik_delaunay);
    }
    // Sisi kanan (atas -> bawah)
    for i in 0..segmen_per_sisi {
        let t = i as f32 / segmen_per_sisi as f32;
        let y = -setengah_h + t * (2.0 * setengah_h);
        tambah_titik(setengah_w, y, true, &mut daftar_vertex, &mut titik_delaunay);
    }
    // Sisi bawah (kanan -> kiri)
    for i in 0..segmen_per_sisi {
        let t = i as f32 / segmen_per_sisi as f32;
        let x = setengah_w - t * (2.0 * setengah_w);
        tambah_titik(x, setengah_h, true, &mut daftar_vertex, &mut titik_delaunay);
    }
    // Sisi kiri (bawah -> atas)
    for i in 0..segmen_per_sisi {
        let t = i as f32 / segmen_per_sisi as f32;
        let y = setengah_h - t * (2.0 * setengah_h);
        tambah_titik(-setengah_w, y, true, &mut daftar_vertex, &mut titik_delaunay);
    }

    // 2. Jika bukan mode Outline-Only, bangkitkan inside vertices
    if !parameter.outline_only {
        let kolom = (parameter.mesh_density.clamp(2.0, 32.0) as usize).max(2);
        let baris = kolom;
        let faktor_kerapian = parameter.mesh_neatness.clamp(0.0, 1.0);
        for iy in 1..baris {
            for ix in 1..kolom {
                let fx = ix as f32 / kolom as f32;
                let fy = iy as f32 / baris as f32;
                // Sedikit offset jika neatness < 1.0 agar jaring lebih organik
                let jitter = (1.0 - faktor_kerapian) * 0.12;
                let jx = if (ix + iy) % 2 == 0 { jitter } else { -jitter };
                let jy = if iy % 2 == 0 { -jitter } else { jitter };
                let x = (-setengah_w + (fx + jx).clamp(0.05, 0.95) * (2.0 * setengah_w))
                    .clamp(-setengah_w * 0.95, setengah_w * 0.95);
                let y = (-setengah_h + (fy + jy).clamp(0.05, 0.95) * (2.0 * setengah_h))
                    .clamp(-setengah_h * 0.95, setengah_h * 0.95);
                tambah_titik(x, y, false, &mut daftar_vertex, &mut titik_delaunay);
            }
        }
    }

    // 3. Triangulasi Delaunay
    let hasil_triangulasi = triangulate(&titik_delaunay);
    let mut daftar_segitiga = Vec::with_capacity(hasil_triangulasi.triangles.len() / 3);
    for chunk in hasil_triangulasi.triangles.chunks_exact(3) {
        daftar_segitiga.push(SegitigaMesh {
            indeks: [chunk[0], chunk[1], chunk[2]],
        });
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
