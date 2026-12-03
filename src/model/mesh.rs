//! Struktur data Mesh (data-only).
//!
//! Seluruh kalkulasi dan algoritma generate meshing berada di modul
//! [`crate::model::meshing`] supaya bisa diimprovisasi tanpa menyentuh model data
//! maupun file `.animus_rig`.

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
            outline_expand: 8.0,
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
    /// Menandai cincin terluar Auto Outline (garis biru tua).
    pub adalah_outline: bool,
    /// Menandai cincin Batas Siluet asli gambar (poin kuning).
    #[serde(default)]
    pub adalah_batas_siluet: bool,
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
    /// ID layer sumber yang Spline Deformer-nya ditautkan untuk ikut mendeformasi mesh ini.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spline_mesh_linker_ke: Option<String>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            param.outline_density,
            ParameterAutoMesh::default().outline_density
        );

        // Round-trip penuh: parameter yang melekat pada mesh ikut tersimpan saat Save Rig
        // (.animus_rig) dan pulih identik saat Load.
        let mesh = crate::model::bangun_auto_mesh("Rambut", 100.0, 100.0, &param);
        let json_mesh = serde_json::to_string(&mesh).expect("mesh harus bisa diserialisasi");
        assert!(json_mesh.contains("\"outline_only\":true"));
        let pulih: DataMesh =
            serde_json::from_str(&json_mesh).expect("mesh hasil save harus terbaca");
        assert_eq!(pulih.parameter, param);
    }

    #[test]
    fn uji_vertex_lama_tanpa_batas_siluet_tetap_terbaca() {
        let json_vertex = r#"{
            "posisi_awal": [10.0, -20.0],
            "posisi_saat_ini": [10.0, -20.0],
            "uv": [0.6, 0.3],
            "adalah_outline": true,
            "bobot_tulang": {}
        }"#;
        let v: VertexMesh =
            serde_json::from_str(json_vertex).expect("VertexMesh lama harus tetap terbaca");
        assert!(v.adalah_outline);
        assert!(!v.adalah_batas_siluet);
    }

    #[test]
    fn uji_spline_mesh_linker_kompatibilitas_lama() {
        // DataMesh lama tanpa field spline_mesh_linker_ke harus menghasilkan None.
        let json = r#"{
            "id_layer": "Rambut",
            "lebar_layer": 128.0,
            "tinggi_layer": 128.0,
            "daftar_vertex": [],
            "daftar_segitiga": []
        }"#;
        let mesh: DataMesh = serde_json::from_str(json).expect("mesh lama harus terbaca");
        assert_eq!(mesh.spline_mesh_linker_ke, None);

        // Round-trip: nilai Some("Hair Base") dipertahankan.
        let mut mesh2 = mesh.clone();
        mesh2.spline_mesh_linker_ke = Some("Hair Base".to_string());
        let json2 = serde_json::to_string(&mesh2).expect("mesh harus bisa diserialisasi");
        assert!(json2.contains("\"spline_mesh_linker_ke\":\"Hair Base\""));
        let pulih: DataMesh =
            serde_json::from_str(&json2).expect("mesh hasil save harus terbaca");
        assert_eq!(pulih.spline_mesh_linker_ke, Some("Hair Base".to_string()));
    }
}
