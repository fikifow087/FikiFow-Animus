use crate::importer::DataHasilImporPsd;
use crate::preferensi::AksiKeybind;
use std::sync::{Arc, Mutex};

pub mod app;
pub mod dopesheet_panel;
pub mod gl_renderer;
pub mod hierarki_panel;
pub mod inspector_panel;
pub mod jendela_khusus;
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
}

impl Default for StateAntarmuka {
    fn default() -> Self {
        Self {
            alat_aktif: AlatViewport::Select,
            radius_kuas_weight: 35.0,
            kekuatan_kuas_weight: 0.35,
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
}
