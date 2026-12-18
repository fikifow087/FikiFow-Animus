use crate::importer::DataHasilImporPsd;
use crate::model::ParameterAutoMesh;
use crate::preferensi::AksiKeybind;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub mod app;
pub mod blend_shape_window;
pub mod dopesheet_panel;
pub mod gl_renderer;
pub mod hierarki_panel;
pub mod inspector_panel;
pub mod jendela_khusus;
pub mod manual_keyform;
pub mod preferensi_panel;
pub mod viewport;
pub mod wgpu_renderer;

pub use app::*;

/// Alat aktif di dalam Viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlatViewport {
    Select,
    WeightPaint,
    SplinePin,
}

/// Satu entri log pada Console & Debugger (F1).
#[derive(Debug, Clone)]
pub struct EntriLogKonsol {
    pub waktu: String,
    pub tingkat: String,
    pub pesan: String,
}

/// Mode alat Viewport ToolBox (toolbar vertikal di pojok kiri atas kanvas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeToolBoxViewport {
    /// Memindahkan, memutar, dan mengubah posisi/rotasi node terpilih.
    UniversalTransformGizmo,
    /// Edit vertex mesh (deformasi / edit topologi + UV).
    VertexGod,
    /// Kontrol visual Spline Deformer (toggle visibilitas pin/kurva).
    SplineGod,
    /// Membuat Bone baru langsung di Viewport (Point Bone / Long Bone).
    BoneGod,
}

impl ModeToolBoxViewport {
    /// Label judul untuk tooltip ToolBox.
    pub fn judul_tooltip(&self) -> &'static str {
        match self {
            Self::UniversalTransformGizmo => "ToolBox: Universal Transform Gizmo",
            Self::VertexGod => "ToolBox: Vertex God (E)",
            Self::SplineGod => "ToolBox: Spline God",
            Self::BoneGod => "ToolBox: Bone God",
        }
    }

    /// Keterangan singkat fungsi untuk tooltip ToolBox.
    pub fn deskripsi_tooltip(&self) -> &'static str {
        match self {
            Self::UniversalTransformGizmo => "Move, rotate, and transform the selected layer/deformer.",
            Self::VertexGod => "Click & Drag to deform mesh | Ctrl + Click & Drag to edit vertex position & UV without deforming the image.",
            Self::SplineGod => "Show & control Spline Deformer.",
            Self::BoneGod => {
                "Click empty canvas to create a Point Bone | Click & Drag to create a Long Bone\nAlt + drag the rotation ring to edit Fake Rotation, otherwise True Rotation."
            }
        }
    }

    /// Teks tooltip gabungan (judul + deskripsi).
    pub fn tooltip_lengkap(&self) -> String {
        format!("{}\n{}", self.judul_tooltip(), self.deskripsi_tooltip())
    }
}

/// State UI bersama antar panel (drag-and-drop, jendela mengambang, dll).
#[derive(Debug, Clone)]
pub struct StateAntarmuka {
    pub alat_aktif: AlatViewport,
    pub radius_kuas_weight: f32,
    pub kekuatan_kuas_weight: f32,
    pub tambah_bobot_weight: bool,
    pub jendela_clipping_mask_untuk: Option<String>,
    pub jendela_bind_to_layer_untuk: Option<String>,
    pub tampilkan_dialog_psd: bool,
    /// Jendela mengambang Preferences (Graphics API / Version).
    pub tampilkan_preferensi: bool,
    pub randomize_duplicated_layer_name: bool,
    pub tampilkan_konsol_f1: bool,
    pub input_perintah_konsol: String,
    pub daftar_log: Vec<EntriLogKonsol>,
    pub id_drag_hierarki: Option<String>,
    /// Alias eksplisit untuk drag-and-drop reorder Hierarchy (spec: id_node_sedang_didrag).
    pub id_node_sedang_didrag: Option<String>,
    /// Target drop Hierarchy yang sedang di-hover: (id_target, posisi_drop).
    pub target_drop_hierarki: Option<(String, crate::model::PosisiDropHierarki)>,
    pub nama_folder_baru: String,
    pub tampilkan_popup_folder_baru: bool,
    pub sedang_impor_psd: bool,
    pub progres_impor_psd: Arc<Mutex<(usize, usize)>>,
    pub hasil_impor_psd_async: Arc<Mutex<Option<Result<DataHasilImporPsd, String>>>>,
    /// Flag: set ke true setelah PSD berhasil diimpor agar viewport mereset dirty flag tekstur.
    pub perlu_reset_cache_tekstur: bool,
    /// Indikator Unsaved Changes: true selama isi proyek berbeda dari versi tersimpan.
    pub belum_disimpan: bool,
    /// Flag: PSD baru selesai diimpor → path file rig aktif harus dilepas (proyek baru).
    pub reset_jalur_rig: bool,
    /// Tab aktif di jendela Preferences (`false` = General, `true` = Keybinds).
    pub tab_keybind_preferensi: bool,
    /// Slot keybind yang sedang menunggu rekaman tombol: (aksi, indeks slot).
    pub keybind_merekam: Option<(AksiKeybind, usize)>,
    /// Status modifier frame sebelumnya, dipakai mendeteksi penekanan Ctrl/Shift/Alt.
    pub keybind_modifier_sebelum: (bool, bool, bool),
    /// ID layer yang baru saja dipilih langsung dari Viewport (pixel picking).
    /// Dipakai panel Hierarchy sekali untuk auto-scroll (`scroll_to_me`) lalu dikosongkan.
    pub id_baru_dipilih_viewport: Option<String>,
    /// Mode ToolBox Viewport yang sedang dipilih.
    pub mode_toolbox_viewport: ModeToolBoxViewport,
    /// Universal Transform Gizmo di Viewport (posisi & rotasi node terpilih).
    /// Aktif secara bawaan; di-toggle lewat toolbar vertikal Viewport atau keybind.
    pub tampilkan_gizmo_transform: bool,
    /// Tampilkan & kendalikan Spline Deformer (kurva/pin) di Viewport.
    /// Saat OFF, deformasi mesh tetap berlaku tetapi gizmo spline disembunyikan.
    pub tampilkan_spline_god: bool,
    /// Bone target Weight Paint pilihan user (Inspector); `None` = otomatis
    /// (bone terpilih / bone terikat layer / bone pertama).
    pub bone_weight_paint_terpilih: Option<String>,
    /// Indeks vertex yang sedang di-hover (mode Vertex God).
    pub vertex_hover_mesh: Option<usize>,
    /// Indeks vertex yang sedang di-drag (mode Vertex God).
    pub vertex_drag_mesh: Option<usize>,
    /// Drag Ctrl+Left Vertex God: edit posisi awal + UV tanpa mendeformasi gambar.
    pub vertex_drag_edit_topologi: bool,
    /// Snapshot posisi awal drag vertex (posisi_awal, posisi_saat_ini, uv) untuk hitung delta/UV.
    pub vertex_drag_snapshot: Option<VertexDragSnapshot>,
    /// Parameter Auto Mesh Toolbox per layer untuk layer yang **belum** punya Mesh.
    /// Mesh yang sudah ada menyimpan parameternya sendiri di `DataMesh.parameter`.
    pub parameter_auto_mesh: HashMap<String, ParameterAutoMesh>,
    /// Pilihan dropdown Source Mesh untuk fitur Symmetrical X Mesh di Inspector.
    pub simetri_mesh_sumber: Option<String>,
    /// Pilihan dropdown Target Layer untuk fitur Symmetrical X Mesh di Inspector.
    pub simetri_mesh_target: Option<String>,
    /// Snapping Universal Transform Gizmo (checkbox `Snap (Tab)` di toolbar Viewport).
    pub snapping_aktif: bool,
    /// Kelipatan snap posisi (layar, px) — default 5.0.
    pub snap_pixel: f32,
    /// Kelipatan snap rotasi (derajat) — default 5.0.
    pub snap_derajat: f32,
    /// ID Bone yang sedang di-rename (baris editor di panel Hierarchy / Inspector).
    pub bone_rename_target: Option<String>,
    /// Bagian nama Bone (tanpa prefix `B - `) yang sedang diketik user.
    pub bone_rename_input: String,
    /// `true` bila editor rename dibuka lewat context menu Hierarchy
    /// (bar rename di atas panel ikut tampil).
    pub bone_rename_aktif_hierarki: bool,
    /// Jendela Blend Shape Parameters aktif (bisa separate OS window atau docked).
    pub tampilkan_jendela_blend_shape: bool,
    /// `true` = jendela terpisah OS (multi-monitor), `false` = floating window di dalam app.
    pub blend_shape_popout_os_window: bool,
    /// ID parameter Blend Shape yang sedang aktif dipilih.
    pub blend_shape_terpilih: Option<String>,
    /// Titik key `(id_param, ix, iy)` yang sedang aktif untuk preview/perekaman pose.
    pub blend_shape_key_aktif: Option<(String, usize, usize)>,
    /// Input nama saat membuat parameter Blend Shape baru.
    pub nama_param_blend_baru: String,
    /// Splitter Bento Grid yang sedang di-drag (`(vertikal, koordinat_awal_norm)`).
    pub bento_drag_splitter: Option<(bool, f32)>,
    /// Konfirmasi sebelum mengubah parameter 3pt -> 2pt jika ada pose terekam di `-1.0`.
    pub konfirmasi_ubah_2pt_param: Option<String>,
    /// Tampilkan panel Shape Parameter Library di jendela Blend Shape Parameters.
    pub tampilkan_library_blend_shape: bool,
    /// Peringatan terakhir saat menambah parameter Blend Shape (sel salah tipe,
    /// sel sudah terisi, atau nama duplikat); tampil sebagai banner di Library.
    pub peringatan_blend_shape: Option<String>,
    /// Dialog **Manual Keyform** yang sedang aktif (edit / buat baru).
    pub dialog_manual_keyform: Option<crate::model::ManualKeyformDialog>,
}

/// Snapshot kondisi vertex saat drag Vertex God dimulai.
#[derive(Debug, Clone)]
pub struct VertexDragSnapshot {
    pub id_layer: String,
    pub indeks_vertex: usize,
    pub posisi_awal_vertex: [f32; 2],
    pub posisi_saat_ini_vertex: [f32; 2],
    pub uv_awal: [f32; 2],
    pub pointer_dunia_awal: [f32; 2],
}

impl Default for StateAntarmuka {
    fn default() -> Self {
        Self {
            alat_aktif: AlatViewport::Select,
            radius_kuas_weight: 35.0,
            kekuatan_kuas_weight: 0.35,
            bone_weight_paint_terpilih: None,
            tambah_bobot_weight: true,
            jendela_clipping_mask_untuk: None,
            jendela_bind_to_layer_untuk: None,
            tampilkan_dialog_psd: false,
            tampilkan_preferensi: false,
            randomize_duplicated_layer_name: true,
            tampilkan_konsol_f1: false,
            input_perintah_konsol: String::new(),
            daftar_log: vec![EntriLogKonsol {
                waktu: chrono::Local::now().format("%H:%M:%S").to_string(),
                tingkat: "INFO".to_string(),
                pesan: "FIKIFOW Animus v0.1 Prototype initialized.".to_string(),
            }],
            id_drag_hierarki: None,
            id_node_sedang_didrag: None,
            target_drop_hierarki: None,
            nama_folder_baru: String::new(),
            tampilkan_popup_folder_baru: false,
            sedang_impor_psd: false,
            progres_impor_psd: Arc::new(Mutex::new((0, 0))),
            hasil_impor_psd_async: Arc::new(Mutex::new(None)),
            perlu_reset_cache_tekstur: false,
            belum_disimpan: false,
            reset_jalur_rig: false,
            tab_keybind_preferensi: false,
            keybind_merekam: None,
            keybind_modifier_sebelum: (false, false, false),
            parameter_auto_mesh: HashMap::new(),
            id_baru_dipilih_viewport: None,
            mode_toolbox_viewport: ModeToolBoxViewport::UniversalTransformGizmo,
            tampilkan_gizmo_transform: true,
            tampilkan_spline_god: true,
            vertex_hover_mesh: None,
            vertex_drag_mesh: None,
            vertex_drag_edit_topologi: false,
            vertex_drag_snapshot: None,
            simetri_mesh_sumber: None,
            simetri_mesh_target: None,
            snapping_aktif: false,
            snap_pixel: 5.0,
            snap_derajat: 5.0,
            bone_rename_target: None,
            bone_rename_input: String::new(),
            bone_rename_aktif_hierarki: false,
            tampilkan_jendela_blend_shape: false,
            blend_shape_popout_os_window: true,
            blend_shape_terpilih: None,
            blend_shape_key_aktif: None,
            nama_param_blend_baru: String::new(),
            bento_drag_splitter: None,
            konfirmasi_ubah_2pt_param: None,
            tampilkan_library_blend_shape: true,
            peringatan_blend_shape: None,
            dialog_manual_keyform: None,
        }
    }
}

impl StateAntarmuka {
    pub fn tambah_log(&mut self, tingkat: &str, pesan: impl Into<String>) {
        self.daftar_log.push(EntriLogKonsol {
            waktu: chrono::Local::now().format("%H:%M:%S").to_string(),
            tingkat: tingkat.to_string(),
            pesan: pesan.into(),
        });
        if self.daftar_log.len() > 250 {
            self.daftar_log.remove(0);
        }
    }

    /// Parameter Auto Mesh yang terakhir dipakai untuk layer ini (default bila belum pernah diubah).
    pub fn parameter_auto_mesh_untuk(&self, id_layer: &str) -> ParameterAutoMesh {
        self.parameter_auto_mesh
            .get(id_layer)
            .cloned()
            .unwrap_or_default()
    }

    /// Menyimpan parameter Auto Mesh layer ini di state editor per-layer, sehingga
    /// checkbox & slider tidak kembali ke nilai default pada frame berikutnya walau
    /// layer belum memiliki Mesh.
    pub fn atur_parameter_auto_mesh(&mut self, id_layer: &str, parameter: ParameterAutoMesh) {
        self.parameter_auto_mesh
            .insert(id_layer.to_string(), parameter);
    }

    /// Membuka editor rename Bone (prefix `B - ` dikunci di luar input).
    pub fn mulai_rename_bone(&mut self, id_bone: &str) {
        let (_, sisa) = crate::model::pisahkan_prefix_bone(id_bone);
        self.bone_rename_target = Some(id_bone.to_string());
        self.bone_rename_input = sisa.to_string();
    }

    /// Menutup editor rename Bone tanpa menyimpan.
    pub fn batal_rename_bone(&mut self) {
        self.bone_rename_target = None;
        self.bone_rename_input.clear();
        self.bone_rename_aktif_hierarki = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_default_gizmo_transform_aktif() {
        assert!(
            StateAntarmuka::default().tampilkan_gizmo_transform,
            "Universal Transform Gizmo harus aktif secara bawaan"
        );
    }

    #[test]
    fn uji_parameter_auto_mesh_bertahan_antar_frame() {
        let mut state = StateAntarmuka::default();
        assert_eq!(
            state.parameter_auto_mesh_untuk("Rambut"),
            ParameterAutoMesh::default(),
            "layer baru harus memakai nilai default"
        );

        let mut param = state.parameter_auto_mesh_untuk("Rambut");
        param.auto_outline = false;
        param.auto_mesh = false;
        param.outline_only = true;
        param.outline_density = 42.0;
        state.atur_parameter_auto_mesh("Rambut", param.clone());

        // Frame berikutnya (klik berikutnya) harus membaca nilai yang sama, bukan default.
        let terbaca = state.parameter_auto_mesh_untuk("Rambut");
        assert_eq!(terbaca, param);
        assert!(!terbaca.auto_outline);
        assert!(!terbaca.auto_mesh);
        assert!(terbaca.outline_only);
        assert_eq!(terbaca.outline_density, 42.0);

        // Layer lain tidak ikut terpengaruh.
        assert_eq!(
            state.parameter_auto_mesh_untuk("Mata L"),
            ParameterAutoMesh::default()
        );
    }
}
