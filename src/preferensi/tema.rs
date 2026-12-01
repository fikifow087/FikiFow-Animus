use crate::preferensi::{ApiGrafis, PetaKeybind, PenyaringTampilan};
use egui::{Color32, Visuals};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Pilihan tema tampilan aplikasi sesuai Section 2 & Section 10 PRD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JenisTema {
    Dark,
    Light,
}

/// Skrip/konfigurasi tema yang disimpan di `<NamaProjectKita>/Preferences/Themes/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KonfigurasiTema {
    pub nama_tema: String,
    pub jenis: JenisTema,
    pub warna_latar_panel: [u8; 3],
    pub warna_latar_viewport: [u8; 3],
    pub warna_aksen_utama: [u8; 3],
    pub warna_teks: [u8; 3],
    pub warna_tulang: [u8; 3],
    pub warna_warp_grid: [u8; 3],
}

impl KonfigurasiTema {
    pub fn tema_dark_bawaan() -> Self {
        Self {
            nama_tema: "Affinity Dark".to_string(),
            jenis: JenisTema::Dark,
            warna_latar_panel: [36, 36, 38],
            warna_latar_viewport: [24, 24, 26],
            warna_aksen_utama: [68, 138, 255],
            warna_teks: [230, 232, 236],
            warna_tulang: [255, 196, 64],
            warna_warp_grid: [80, 210, 160],
        }
    }

    pub fn tema_light_bawaan() -> Self {
        Self {
            nama_tema: "Affinity Light".to_string(),
            jenis: JenisTema::Light,
            warna_latar_panel: [235, 237, 240],
            warna_latar_viewport: [212, 215, 220],
            warna_aksen_utama: [35, 105, 220],
            warna_teks: [28, 30, 34],
            warna_tulang: [210, 120, 20],
            warna_warp_grid: [20, 145, 105],
        }
    }

    pub fn terapkan_ke_egui(&self, ctx: &egui::Context) {
        // Paksa preferensi tema aplikasi; jika dibiarkan "System", tema Windows bisa
        // menimpa visual widget saat startup sehingga tampilan jadi campuran
        // (widget light + viewport dark).
        let (tema, preferensi) = match self.jenis {
            JenisTema::Dark => (egui::Theme::Dark, egui::ThemePreference::Dark),
            JenisTema::Light => (egui::Theme::Light, egui::ThemePreference::Light),
        };
        ctx.set_theme(preferensi);

        let mut visuals = match self.jenis {
            JenisTema::Dark => Visuals::dark(),
            JenisTema::Light => Visuals::light(),
        };
        let panel = Color32::from_rgb(
            self.warna_latar_panel[0],
            self.warna_latar_panel[1],
            self.warna_latar_panel[2],
        );
        let aksen = Color32::from_rgb(
            self.warna_aksen_utama[0],
            self.warna_aksen_utama[1],
            self.warna_aksen_utama[2],
        );
        visuals.panel_fill = panel;
        visuals.window_fill = panel;
        visuals.selection.bg_fill = aksen;
        ctx.set_visuals_of(tema, visuals);
    }
}

/// Pengaturan umum aplikasi di `<NamaProjectKita>/Preferences/settings.json`.
/// `#[serde(default)]` membuat `settings.json` versi lama (tanpa field Graphics API) tetap terbaca.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PengaturanAplikasi {
    pub tema_aktif: JenisTema,
    pub tampilkan_rulers: bool,
    pub tampilkan_sumbu_tengah: bool,
    /// Filter sampling tekstur layer di Viewport (`View > Smoothing`).
    pub penyaring_tampilan: PenyaringTampilan,
    pub port_mcp: u16,
    /// Graphics API aktif; diterapkan saat aplikasi dibuka kembali.
    pub api_grafis: ApiGrafis,
    /// Versi API aktif (`2.0`, `12.0`, `1.1`, `1.2`).
    pub versi_api: String,
    /// Kombinasi tombol untuk aksi Save / Save As / Load (Preferences → Keybinds).
    pub keybinds: PetaKeybind,
}

impl Default for PengaturanAplikasi {
    fn default() -> Self {
        Self {
            tema_aktif: JenisTema::Light,
            tampilkan_rulers: true,
            tampilkan_sumbu_tengah: true,
            penyaring_tampilan: PenyaringTampilan::Nearest,
            port_mcp: 7420,
            api_grafis: ApiGrafis::OpenGL,
            versi_api: ApiGrafis::OpenGL.versi_bawaan().to_string(),
            keybinds: PetaKeybind::default(),
        }
    }
}

impl PengaturanAplikasi {
    /// Ringkasan pilihan grafis untuk UI & log, mis. `DirectX 12.0`.
    pub fn ringkasan(&self) -> String {
        format!("{} {}", self.api_grafis.label(), self.versi_api)
    }

    /// Pastikan `versi_api` selalu salah satu opsi yang sah untuk `api_grafis`.
    pub fn normalisasi_grafis(&mut self) {
        if !self
            .api_grafis
            .opsi_versi()
            .contains(&self.versi_api.as_str())
        {
            self.versi_api = self.api_grafis.versi_bawaan().to_string();
        }
    }
}

/// Jalur `<akar_proyek>/Preferences/settings.json`.
pub fn jalur_settings(akar_proyek: &Path) -> PathBuf {
    akar_proyek.join("Preferences").join("settings.json")
}

/// Memuat `Preferences/settings.json`; nilai bawaan dipakai bila file tidak ada / rusak.
pub fn muat_pengaturan(akar_proyek: &Path) -> PengaturanAplikasi {
    let mut pengaturan = std::fs::read_to_string(jalur_settings(akar_proyek))
        .ok()
        .and_then(|isi| serde_json::from_str::<PengaturanAplikasi>(&isi).ok())
        .unwrap_or_default();
    pengaturan.normalisasi_grafis();
    pengaturan
}

/// Menyimpan seluruh pengaturan ke `Preferences/settings.json`.
pub fn simpan_pengaturan(
    akar_proyek: &Path,
    pengaturan: &PengaturanAplikasi,
) -> std::io::Result<()> {
    std::fs::create_dir_all(akar_proyek.join("Preferences"))?;
    let json = serde_json::to_string_pretty(pengaturan)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(jalur_settings(akar_proyek), json)
}

/// Memastikan direktori `Preferences/` dan `Preferences/Themes/` tersedia beserta skrip tema Light & Dark.
pub fn inisialisasi_folder_preferensi(
    akar_proyek: &Path,
) -> (PengaturanAplikasi, KonfigurasiTema, KonfigurasiTema) {
    let dir_pref: PathBuf = akar_proyek.join("Preferences");
    let dir_tema: PathBuf = dir_pref.join("Themes");
    let _ = std::fs::create_dir_all(&dir_tema);

    let jalur_settings_app = jalur_settings(akar_proyek);
    let pengaturan = if jalur_settings_app.exists() {
        muat_pengaturan(akar_proyek)
    } else {
        let def = PengaturanAplikasi::default();
        let _ = simpan_pengaturan(akar_proyek, &def);
        def
    };

    let jalur_dark = dir_tema.join("dark_theme.json");
    let tema_dark = if let Ok(isi) = std::fs::read_to_string(&jalur_dark) {
        serde_json::from_str(&isi).unwrap_or_else(|_| KonfigurasiTema::tema_dark_bawaan())
    } else {
        let def = KonfigurasiTema::tema_dark_bawaan();
        if let Ok(json) = serde_json::to_string_pretty(&def) {
            let _ = std::fs::write(&jalur_dark, json);
        }
        def
    };

    let jalur_light = dir_tema.join("light_theme.json");
    let tema_light = if let Ok(isi) = std::fs::read_to_string(&jalur_light) {
        serde_json::from_str(&isi).unwrap_or_else(|_| KonfigurasiTema::tema_light_bawaan())
    } else {
        let def = KonfigurasiTema::tema_light_bawaan();
        if let Ok(json) = serde_json::to_string_pretty(&def) {
            let _ = std::fs::write(&jalur_light, json);
        }
        def
    };

    (pengaturan, tema_dark, tema_light)
}
