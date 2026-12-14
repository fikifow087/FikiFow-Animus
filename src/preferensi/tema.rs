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

    /// Warna label status koneksi MCP di toolbar atas. Varian Light dibuat lebih
    /// gelap agar tetap terbaca di atas panel terang.
    pub fn warna_status_mcp(&self) -> Color32 {
        match self.jenis {
            JenisTema::Dark => Color32::from_rgb(90, 210, 125),
            JenisTema::Light => Color32::from_rgb(20, 110, 60),
        }
    }

    /// Warna badge `Unsaved*` (ada perubahan belum disimpan).
    pub fn warna_status_belum_disimpan(&self) -> Color32 {
        match self.jenis {
            JenisTema::Dark => Color32::from_rgb(240, 190, 70),
            JenisTema::Light => Color32::from_rgb(150, 90, 0),
        }
    }

    /// Warna badge `Saved`.
    pub fn warna_status_tersimpan(&self) -> Color32 {
        match self.jenis {
            JenisTema::Dark => Color32::from_rgb(120, 200, 140),
            JenisTema::Light => Color32::from_rgb(25, 105, 55),
        }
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
    /// Warna titik simpul mesh internal & batas siluet (Mesh Inline Pin).
    #[serde(default = "default_warna_mesh_inline_pin")]
    pub warna_mesh_inline_pin: [u8; 4],
    /// Warna garis jaring segitiga internal mesh (Mesh Inline Point Color).
    #[serde(default = "default_warna_mesh_inline_point")]
    pub warna_mesh_inline_point: [u8; 4],
    /// Warna garis keliling luar Auto Outline (Mesh Outline Color).
    #[serde(default = "default_warna_mesh_outline")]
    pub warna_mesh_outline: [u8; 4],
    /// Warna titik simpul pada garis keliling luar Auto Outline (Mesh Outline Pin Color).
    #[serde(default = "default_warna_mesh_outline_pin")]
    pub warna_mesh_outline_pin: [u8; 4],
    /// Warna RGB garis bantu/guides di Viewport.
    #[serde(default = "default_warna_guides")]
    pub warna_guides: [u8; 3],
    /// Opasitas garis guides (0.0..=1.0).
    #[serde(default = "default_opasitas_guides")]
    pub opasitas_guides: f32,
    /// Daftar path `.animus_rig` terakhir yang dibuka / disimpan (menu `Load Recent Rig`).
    #[serde(default)]
    pub recent_rig_files: Vec<String>,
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
            warna_mesh_inline_pin: default_warna_mesh_inline_pin(),
            warna_mesh_inline_point: default_warna_mesh_inline_point(),
            warna_mesh_outline: default_warna_mesh_outline(),
            warna_mesh_outline_pin: default_warna_mesh_outline_pin(),
            warna_guides: default_warna_guides(),
            opasitas_guides: default_opasitas_guides(),
            recent_rig_files: Vec::new(),
        }
    }
}

impl PengaturanAplikasi {
    /// Batas jumlah file Rig terbaru yang disimpan untuk menu `Load Recent Rig`.
    pub const BATAS_RIG_TERBARU: usize = 10;

    /// Ringkasan pilihan grafis untuk UI & log, mis. `DirectX 12.0`.
    pub fn ringkasan(&self) -> String {
        format!("{} {}", self.api_grafis.label(), self.versi_api)
    }

    /// Catat file Rig yang baru dibuka / disimpan ke urutan paling depan.
    ///
    /// Path yang sudah ada dipindah ke depan (tanpa duplikat) dan daftar dipotong
    /// ke [`Self::BATAS_RIG_TERBARU`] entri.
    pub fn catat_rig_terbaru(&mut self, jalur: &Path) {
        let teks = jalur.to_string_lossy().to_string();
        self.recent_rig_files.retain(|p| p != &teks);
        self.recent_rig_files.insert(0, teks);
        self.recent_rig_files.truncate(Self::BATAS_RIG_TERBARU);
    }

    /// Kembalikan seluruh warna mesh & guides ke nilai bawaan.
    pub fn reset_warna_viewport(&mut self) {
        self.reset_warna_mesh();
        self.reset_warna_guides();
    }

    /// Kembalikan keempat warna mesh ke nilai bawaan.
    pub fn reset_warna_mesh(&mut self) {
        self.warna_mesh_inline_pin = default_warna_mesh_inline_pin();
        self.warna_mesh_inline_point = default_warna_mesh_inline_point();
        self.warna_mesh_outline = default_warna_mesh_outline();
        self.warna_mesh_outline_pin = default_warna_mesh_outline_pin();
    }

    /// Kembalikan warna & opasitas guides ke nilai bawaan.
    pub fn reset_warna_guides(&mut self) {
        self.warna_guides = default_warna_guides();
        self.opasitas_guides = default_opasitas_guides();
    }

    /// Konversi warna guides (+ opasitas) ke `egui::Color32`.
    pub fn warna_guides_color32(&self) -> egui::Color32 {
        let alpha = (self.opasitas_guides.clamp(0.0, 1.0) * 255.0).round() as u8;
        egui::Color32::from_rgba_unmultiplied(
            self.warna_guides[0],
            self.warna_guides[1],
            self.warna_guides[2],
            alpha,
        )
    }

    // Alias nama alternatif untuk kompatibilitas.
    pub fn color32_guides(&self) -> egui::Color32 {
        self.warna_guides_color32()
    }
    pub fn guides_color32(&self) -> egui::Color32 {
        self.warna_guides_color32()
    }
    pub fn warna_guides_ke_color32(&self) -> egui::Color32 {
        self.warna_guides_color32()
    }
    pub fn konversi_warna_guides(&self) -> egui::Color32 {
        self.warna_guides_color32()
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

fn default_warna_mesh_inline_pin() -> [u8; 4] {
    [80, 200, 255, 255]
}
fn default_warna_mesh_inline_point() -> [u8; 4] {
    [90, 195, 245, 160]
}
fn default_warna_mesh_outline() -> [u8; 4] {
    [20, 65, 195, 255]
}
fn default_warna_mesh_outline_pin() -> [u8; 4] {
    [255, 165, 0, 255]
}
fn default_warna_guides() -> [u8; 3] {
    [0, 180, 255]
}
fn default_opasitas_guides() -> f32 {
    0.65
}

#[cfg(test)]
mod tests_status_tema {
    use super::*;

    fn luminansi(c: Color32) -> f32 {
        c.r() as f32 * 0.299 + c.g() as f32 * 0.587 + c.b() as f32 * 0.114
    }

    #[test]
    fn uji_warna_status_terbaca_di_tema_light() {
        let gelap = KonfigurasiTema::tema_dark_bawaan();
        let terang = KonfigurasiTema::tema_light_bawaan();

        // Nilai lama tema Dark dipertahankan.
        assert_eq!(gelap.warna_status_mcp(), Color32::from_rgb(90, 210, 125));
        assert_eq!(
            gelap.warna_status_belum_disimpan(),
            Color32::from_rgb(240, 190, 70)
        );
        assert_eq!(
            gelap.warna_status_tersimpan(),
            Color32::from_rgb(120, 200, 140)
        );

        // Tema Light memakai varian gelap agar kontras terhadap panel terang.
        let pasangan = [
            (gelap.warna_status_mcp(), terang.warna_status_mcp()),
            (
                gelap.warna_status_belum_disimpan(),
                terang.warna_status_belum_disimpan(),
            ),
            (
                gelap.warna_status_tersimpan(),
                terang.warna_status_tersimpan(),
            ),
        ];
        for (warna_gelap, warna_terang) in pasangan {
            assert!(
                luminansi(warna_terang) < 150.0,
                "warna status tema Light terlalu terang: {:?}",
                warna_terang
            );
            assert!(luminansi(warna_terang) < luminansi(warna_gelap));
        }
    }
}

#[cfg(test)]
mod tests_warna_viewport {
    use super::*;

    #[test]
    fn uji_default_warna_mesh_dan_guides() {
        let p = PengaturanAplikasi::default();
        assert_eq!(p.warna_mesh_inline_pin, [80, 200, 255, 255]);
        assert_eq!(p.warna_mesh_inline_point, [90, 195, 245, 160]);
        assert_eq!(p.warna_mesh_outline, [20, 65, 195, 255]);
        assert_eq!(p.warna_mesh_outline_pin, [255, 165, 0, 255]);
        assert_eq!(p.warna_guides, [0, 180, 255]);
        assert!((p.opasitas_guides - 0.65).abs() < f32::EPSILON);
    }

    #[test]
    fn uji_konversi_guides_opacity() {
        let mut p = PengaturanAplikasi::default();
        p.opasitas_guides = 0.0;
        assert_eq!(p.warna_guides_color32().a(), 0);
        p.opasitas_guides = 1.0;
        assert_eq!(p.warna_guides_color32().a(), 255);
    }

    #[test]
    fn uji_roundtrip_serialisasi() {
        let p = PengaturanAplikasi::default();
        let json = serde_json::to_string(&p).unwrap();
        let q: PengaturanAplikasi = serde_json::from_str(&json).unwrap();
        assert_eq!(q.warna_mesh_inline_pin, p.warna_mesh_inline_pin);
        assert_eq!(q.warna_guides, p.warna_guides);
        assert!((q.opasitas_guides - p.opasitas_guides).abs() < f32::EPSILON);
    }

    #[test]
    fn uji_kompatibilitas_settings_lama() {
        // settings.json lama tanpa field warna → default.
        let json = r#"{ "tema_aktif": "Light" }"#;
        let p: PengaturanAplikasi = serde_json::from_str(json).unwrap();
        assert_eq!(p.warna_mesh_inline_pin, [80, 200, 255, 255]);
        assert_eq!(p.warna_guides, [0, 180, 255]);
        assert!((p.opasitas_guides - 0.65).abs() < f32::EPSILON);
    }

    #[test]
    fn uji_rig_terbaru_dedupe_dan_batas() {
        let mut p = PengaturanAplikasi::default();
        for i in 0..12 {
            p.catat_rig_terbaru(Path::new(&format!("C:/rig/karakter{i}.animus_rig")));
        }
        assert_eq!(p.recent_rig_files.len(), PengaturanAplikasi::BATAS_RIG_TERBARU);
        assert_eq!(p.recent_rig_files[0], "C:/rig/karakter11.animus_rig");

        // Path lama dipindah ke depan, bukan diduplikasi.
        p.catat_rig_terbaru(Path::new("C:/rig/karakter5.animus_rig"));
        assert_eq!(p.recent_rig_files[0], "C:/rig/karakter5.animus_rig");
        assert_eq!(
            p.recent_rig_files
                .iter()
                .filter(|s| *s == "C:/rig/karakter5.animus_rig")
                .count(),
            1
        );
    }

    #[test]
    fn uji_settings_lama_tanpa_daftar_rig_terbaru() {
        let json = r#"{ "tema_aktif": "Light" }"#;
        let p: PengaturanAplikasi = serde_json::from_str(json).unwrap();
        assert!(p.recent_rig_files.is_empty());
    }

    #[test]
    fn uji_reset_warna_viewport() {
        let mut p = PengaturanAplikasi::default();
        p.warna_mesh_inline_pin = [1, 2, 3, 4];
        p.warna_guides = [9, 9, 9];
        p.opasitas_guides = 0.1;
        p.reset_warna_viewport();
        assert_eq!(p.warna_mesh_inline_pin, [80, 200, 255, 255]);
        assert_eq!(p.warna_guides, [0, 180, 255]);
        assert!((p.opasitas_guides - 0.65).abs() < f32::EPSILON);
    }
}
