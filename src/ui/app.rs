use crate::mcp::{mulai_listener_mcp_tcp, JembatanMcp};
use crate::model::{ModeKerja, ProyekAnimus, RiwayatAksi};
use crate::preferensi::{
    baca_tombol, inisialisasi_folder_preferensi, simpan_pengaturan, JenisTema, KonfigurasiTema,
    PengaturanAplikasi, PenyaringTampilan,
};
use crate::ui::blend_shape_window::gambar_jendela_blend_shape;
use crate::ui::dopesheet_panel::gambar_panel_dopesheet;
use crate::ui::gl_renderer::RendererKanvasGl;
use crate::ui::hierarki_panel::gambar_panel_hierarki;
use crate::ui::inspector_panel::gambar_panel_inspector;
use crate::ui::jendela_khusus::gambar_jendela_khusus;
use crate::ui::preferensi_panel::gambar_jendela_preferensi;
use crate::ui::viewport::{gambar_viewport, StateViewport};
use crate::ui::wgpu_renderer::RendererKanvasWgpu;
use crate::ui::StateAntarmuka;
use egui::{Color32, RichText, Rounding, Stroke};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Aplikasi utama FIKIFOW Animus (v0.1 Prototype).
pub struct AplikasiAnimus {
    pub proyek_bersama: Arc<Mutex<ProyekAnimus>>,
    pub state_vp: StateViewport,
    pub state_ui: StateAntarmuka,
    /// Riwayat Undo / Redo (snapshot ringan proyek, buffer piksel dibagi lewat `Arc`).
    pub riwayat: RiwayatAksi,
    /// Jembatan info & tangkapan layar untuk server MCP (port dari Preferences).
    pub jembatan_mcp: JembatanMcp,
    pub pengaturan: PengaturanAplikasi,
    pub tema_dark: KonfigurasiTema,
    pub tema_light: KonfigurasiTema,
    pub akar_proyek: PathBuf,
    /// Tema yang visualnya terakhir dipasang ke egui (deteksi perubahan tema).
    tema_terpasang: Option<JenisTema>,
    /// Path file `.animus_rig` aktif: `Save` menimpa file ini tanpa membuka File Explorer.
    jalur_file_rig_aktif: Option<PathBuf>,
    /// Sidik isi proyek saat terakhir disimpan / dimuat (baseline indikator Unsaved).
    sidik_tersimpan: u64,
    /// Judul window terakhir yang dikirim ke OS (agar tidak di-set setiap frame).
    judul_terakhir: Option<String>,
}

impl AplikasiAnimus {
    pub fn baru(cc: &eframe::CreationContext<'_>, proyek_bersama: Arc<Mutex<ProyekAnimus>>) -> Self {
        let akar_proyek = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let (pengaturan, tema_dark, tema_light) = inisialisasi_folder_preferensi(&akar_proyek);

        let tema_aktif = match pengaturan.tema_aktif {
            JenisTema::Dark => &tema_dark,
            JenisTema::Light => &tema_light,
        };
        tema_aktif.terapkan_ke_egui(&cc.egui_ctx);

        // Jalankan server MCP TCP latar belakang (dengan jembatan GUI untuk info spasial & screenshot)
        let jembatan_mcp = JembatanMcp::baru(cc.egui_ctx.clone());
        mulai_listener_mcp_tcp(
            Arc::clone(&proyek_bersama),
            pengaturan.port_mcp,
            jembatan_mcp.clone(),
        );

        let mut state_ui = StateAntarmuka::default();
        state_ui.tambah_log(
            "GFX",
            format!(
                "Graphics API: {} ({})",
                pengaturan.ringkasan(),
                pengaturan.api_grafis.deskripsi_backend()
            ),
        );
        state_ui.tambah_log(
            "MCP",
            format!("MCP Server listening on 127.0.0.1:{}", pengaturan.port_mcp),
        );

        let mut state_vp = StateViewport::default();
        if let Some(ref gl) = cc.gl {
            match RendererKanvasGl::baru(gl) {
                Ok(renderer) => {
                    state_vp.renderer_gl = Some(Arc::new(Mutex::new(renderer)));
                    state_ui.tambah_log(
                        "GFX",
                        "OpenGL straight-alpha canvas renderer initialized.".to_string(),
                    );
                }
                Err(err) => {
                    state_ui.tambah_log(
                        "GFX",
                        format!("Fallback to egui renderer (GL init error: {err})"),
                    );
                }
            }
        } else if let Some(ref wgpu_state) = cc.wgpu_render_state {
            let renderer = RendererKanvasWgpu::baru(&wgpu_state.device, wgpu_state.target_format);
            wgpu_state
                .renderer
                .write()
                .callback_resources
                .insert(renderer);
            state_vp.pakai_wgpu_kanvas = true;
            state_ui.tambah_log(
                "GFX",
                "WGPU straight-alpha canvas renderer initialized (DX12 / Vulkan).".to_string(),
            );
        }

        let sidik_awal = proyek_bersama.lock().unwrap().sidik_keadaan();

        Self {
            proyek_bersama,
            state_vp,
            state_ui,
            riwayat: RiwayatAksi::default(),
            jembatan_mcp,
            pengaturan,
            tema_dark,
            tema_light,
            akar_proyek,
            // Sengaja `None` agar frame pertama memasang ulang tema setelah eframe selesai
            // menyiapkan context (mencegah sisa visual tema sistem).
            tema_terpasang: None,
            jalur_file_rig_aktif: None,
            sidik_tersimpan: sidik_awal,
            judul_terakhir: None,
        }
    }

    /// Melepas drag titik kontrol yang sedang berjalan di Viewport.
    ///
    /// Setelah Undo/Redo indeks pin / titik warp / bone bisa menunjuk objek lain,
    /// jadi drag aktif harus dibatalkan agar tidak menulis ke target yang salah.
    fn hentikan_drag_viewport(&mut self) {
        self.state_vp.titik_warp_sedang_diseret = None;
        self.state_vp.pin_spline_sedang_diseret = None;
        self.state_vp.bone_sedang_diseret = None;
        self.state_vp.drag_reposisi_pin = None;
        self.state_vp.drag_gizmo = None;
        self.state_vp.drag_rotasi_bone = None;
        self.state_vp.bone_god_mulai = None;
        self.state_vp.bone_god_layar_mulai = None;
        self.state_vp.bone_god_pratinjau = None;
    }

    /// Mengambil snapshot **sebelum** gesture baru dimulai (klik, awal drag, atau ketikan).
    ///
    /// Aman dipanggil setiap frame: selama gesture masih terbuka snapshot tidak diambil
    /// lagi, sehingga satu kali geser mouse = satu langkah Undo.
    fn mulai_drag_undo(&mut self, proyek: &ProyekAnimus) {
        self.riwayat.mulai_drag_undo(proyek, "interaction");
    }

    /// Menutup gesture; snapshot hanya masuk stack bila isi proyek berubah.
    fn selesaikan_interaksi_undo(&mut self, proyek: &ProyekAnimus) {
        self.riwayat.selesaikan_drag(proyek);
    }

    /// `Edit > Undo` dan shortcut Undo.
    fn jalankan_undo(&mut self, ctx: &egui::Context, proyek: &mut ProyekAnimus) {
        if self.riwayat.jalankan_undo(proyek) {
            self.hentikan_drag_viewport();
            self.state_ui.perlu_reset_cache_tekstur = true;
            self.state_ui.tambah_log("UNDO", "Undo: previous state restored.");
            ctx.request_repaint();
        }
    }

    /// `Edit > Redo` dan shortcut Redo.
    fn jalankan_redo(&mut self, ctx: &egui::Context, proyek: &mut ProyekAnimus) {
        if self.riwayat.jalankan_redo(proyek) {
            self.hentikan_drag_viewport();
            self.state_ui.perlu_reset_cache_tekstur = true;
            self.state_ui.tambah_log("REDO", "Redo: change re-applied.");
            ctx.request_repaint();
        }
    }

    fn tema_aktif(&self) -> &KonfigurasiTema {
        match self.pengaturan.tema_aktif {
            JenisTema::Dark => &self.tema_dark,
            JenisTema::Light => &self.tema_light,
        }
    }

    /// Menandai proyek sebagai tersimpan (baseline indikator Unsaved Changes).
    fn tandai_tersimpan(&mut self, proyek: &ProyekAnimus) {
        self.sidik_tersimpan = proyek.sidik_keadaan();
        self.state_ui.belum_disimpan = false;
    }

    /// `File > Save Rig`: menimpa file aktif tanpa File Explorer; dialog hanya bila belum ada file.
    fn simpan_rig(&mut self, proyek: &ProyekAnimus) {
        match self.jalur_file_rig_aktif.clone() {
            Some(jalur) => self.tulis_rig(proyek, jalur),
            None => self.simpan_rig_sebagai(proyek),
        }
    }

    /// `File > Save Rig As...`: selalu membuka File Explorer untuk memilih file baru.
    fn simpan_rig_sebagai(&mut self, proyek: &ProyekAnimus) {
        let mut dialog = rfd::FileDialog::new().add_filter("Animus Rig", &["animus_rig"]);
        if let Some(induk) = self.jalur_file_rig_aktif.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(induk);
        }
        if let Some(jalur) = dialog.save_file() {
            self.tulis_rig(proyek, jalur);
        }
    }

    /// Menulis file `.animus_rig` (layer yang gambarnya tidak berubah memakai cache PNG).
    fn tulis_rig(&mut self, proyek: &ProyekAnimus, jalur: PathBuf) {
        match proyek.simpan_rig_ke_file(&jalur) {
            Ok(_) => {
                self.state_ui
                    .tambah_log("SAVE", format!("Saved Rig to {:?}", jalur));
                self.catat_rig_terbaru(&jalur);
                self.jalur_file_rig_aktif = Some(jalur);
                self.tandai_tersimpan(proyek);
            }
            Err(e) => self.state_ui.tambah_log("ERROR", e),
        }
    }

    /// Masukkan file Rig ke daftar `Load Recent Rig` lalu simpan ke `settings.json`.
    fn catat_rig_terbaru(&mut self, jalur: &Path) {
        self.pengaturan.catat_rig_terbaru(jalur);
        if let Err(e) = simpan_pengaturan(&self.akar_proyek, &self.pengaturan) {
            self.state_ui
                .tambah_log("ERROR", format!("Failed to save recent rig list: {e}"));
        }
    }

    /// `File > Load Rig...`: memilih file lalu memuatnya.
    fn muat_rig(&mut self, ctx: &egui::Context, proyek: &mut ProyekAnimus) {
        let mut dialog = rfd::FileDialog::new().add_filter("Animus Rig", &["animus_rig"]);
        if let Some(induk) = self.jalur_file_rig_aktif.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(induk);
        }
        if let Some(jalur) = dialog.pick_file() {
            self.muat_rig_dari(&jalur, ctx, proyek);
        }
    }

    /// Memuat proyek dari path tertentu lalu menjadikannya file aktif.
    fn muat_rig_dari(&mut self, jalur: &Path, ctx: &egui::Context, proyek: &mut ProyekAnimus) {
        match proyek.muat_rig_dari_file(jalur) {
            Ok(_) => {
                // Reset dirty flag tekstur (cache GPU + `semua_tekstur_siap`) lalu minta repaint,
                // supaya layer dari file ikut di-upload & dirender.
                self.state_ui.perlu_reset_cache_tekstur = true;
                self.riwayat.bersihkan();
                self.catat_rig_terbaru(jalur);
                self.jalur_file_rig_aktif = Some(jalur.to_path_buf());
                self.tandai_tersimpan(proyek);
                self.state_ui
                    .tambah_log("LOAD", format!("Loaded Rig from {:?}", jalur));
            }
            Err(e) => self.state_ui.tambah_log("ERROR", e),
        }
        ctx.request_repaint();
    }

    /// Menjalankan keybind global (Save / Save As / Load) dari Preferences.
    fn jalankan_keybind(&mut self, ctx: &egui::Context, proyek: &mut ProyekAnimus) {
        // Jangan konsumsi shortcut saat jendela Preferences terbuka (mode rekam keybind),
        // atau saat user sedang mengetik di TextEdit.
        if self.state_ui.tampilkan_preferensi
            || self.state_ui.keybind_merekam.is_some()
            || ctx.wants_keyboard_input()
        {
            return;
        }
        // Undo / Redo memakai `consume_key`: event tombol tidak bocor ke handler lain
        // (mis. Ctrl+X yang juga dibaca sebagai shortcut kanvas).
        if ctx.input_mut(|i| self.pengaturan.keybinds.undo.konsumsi(i)) {
            self.jalankan_undo(ctx, proyek);
            return;
        }
        if ctx.input_mut(|i| self.pengaturan.keybinds.redo.konsumsi(i)) {
            self.jalankan_redo(ctx, proyek);
            return;
        }

        // Shortcut F2: toggle jendela Blend Shape Parameters
        if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            self.state_ui.tampilkan_jendela_blend_shape =
                !self.state_ui.tampilkan_jendela_blend_shape;
        }

        // Snap (Tab): toggle snapping Universal Transform Gizmo.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            self.state_ui.snapping_aktif = !self.state_ui.snapping_aktif;
            self.state_ui.tambah_log(
                "SNAP",
                format!(
                    "Snapping {}",
                    if self.state_ui.snapping_aktif { "ON" } else { "OFF" }
                ),
            );
            return;
        }

        let kandidat = self.pengaturan.keybinds.semua_tombol_terpakai();
        let (ditahan, baru) = baca_tombol(ctx, self.state_ui.keybind_modifier_sebelum, &kandidat);
        if baru.is_empty() {
            return;
        }
        if self.pengaturan.keybinds.simpan_sebagai.cocok(&ditahan, &baru) {
            self.simpan_rig_sebagai(proyek);
        } else if self.pengaturan.keybinds.simpan_rig.cocok(&ditahan, &baru) {
            self.simpan_rig(proyek);
        } else if self.pengaturan.keybinds.muat_rig.cocok(&ditahan, &baru) {
            self.muat_rig(ctx, proyek);
        } else if self
            .pengaturan
            .keybinds
            .toggle_gizmo_transform
            .cocok(&ditahan, &baru)
        {
            self.state_ui.tampilkan_gizmo_transform = !self.state_ui.tampilkan_gizmo_transform;
            if self.state_ui.tampilkan_gizmo_transform {
                self.state_ui.mode_toolbox_viewport = crate::ui::ModeToolBoxViewport::UniversalTransformGizmo;
            }
            self.state_ui.vertex_drag_mesh = None;
            self.state_ui.vertex_hover_mesh = None;
            self.state_ui.vertex_drag_snapshot = None;
        } else if self
            .pengaturan
            .keybinds
            .toggle_vertex_god
            .cocok(&ditahan, &baru)
        {
            if self.state_ui.mode_toolbox_viewport == crate::ui::ModeToolBoxViewport::VertexGod {
                self.state_ui.mode_toolbox_viewport = crate::ui::ModeToolBoxViewport::UniversalTransformGizmo;
                self.state_ui.tampilkan_gizmo_transform = true;
            } else {
                self.state_ui.mode_toolbox_viewport = crate::ui::ModeToolBoxViewport::VertexGod;
                self.state_ui.tampilkan_gizmo_transform = false;
                self.state_vp.drag_gizmo = None;
            }
            self.state_ui.vertex_drag_mesh = None;
            self.state_ui.vertex_hover_mesh = None;
            self.state_ui.vertex_drag_snapshot = None;
        } else if self
            .pengaturan
            .keybinds
            .toggle_spline_god
            .cocok(&ditahan, &baru)
        {
            self.state_ui.tampilkan_spline_god = !self.state_ui.tampilkan_spline_god;
        } else if self
            .pengaturan
            .keybinds
            .toggle_bone_god
            .cocok(&ditahan, &baru)
        {
            if self.state_ui.mode_toolbox_viewport == crate::ui::ModeToolBoxViewport::BoneGod {
                self.state_ui.mode_toolbox_viewport =
                    crate::ui::ModeToolBoxViewport::UniversalTransformGizmo;
                self.state_ui.tampilkan_gizmo_transform = true;
            } else {
                // Gizmo tetap aktif agar cincin rotasi Bone bisa memakai Alt.
                self.state_ui.mode_toolbox_viewport = crate::ui::ModeToolBoxViewport::BoneGod;
                self.state_ui.tampilkan_gizmo_transform = true;
                self.state_vp.drag_gizmo = None;
            }
            self.state_ui.vertex_drag_mesh = None;
            self.state_ui.vertex_hover_mesh = None;
            self.state_ui.vertex_drag_snapshot = None;
        }
    }
}

impl eframe::App for AplikasiAnimus {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Pasang tema aktif pada frame pertama, saat pilihan tema berubah, dan bila
        // tema efektif egui menyimpang (mis. ditimpa tema sistem saat window berubah).
        let tema_egui = match self.pengaturan.tema_aktif {
            JenisTema::Dark => egui::Theme::Dark,
            JenisTema::Light => egui::Theme::Light,
        };
        if self.tema_terpasang != Some(self.pengaturan.tema_aktif) || ctx.theme() != tema_egui {
            let tema = self.tema_aktif().clone();
            tema.terapkan_ke_egui(ctx);
            self.tema_terpasang = Some(self.pengaturan.tema_aktif);
        }

        // Tombol F1 untuk membuka / menutup Console & Debugger
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.state_ui.tampilkan_konsol_f1 = !self.state_ui.tampilkan_konsol_f1;
        }

        // MCP: tangani hasil screenshot frame sebelumnya & minta frame baru bila perlu.
        // Dijalankan sebelum guard proyek dikunci agar tangkapan tidak deadlock.
        self.jembatan_mcp.tangani_frame(ctx);
        // Tangkapan canvas-only harus bersih dari overlay mengambang Viewport.
        self.state_vp.sembunyikan_overlay_mcp = matches!(
            self.jembatan_mcp.mode_menunggu(),
            Some(crate::mcp::jembatan::ModeTangkapan::CanvasOnly)
        );

        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        // Pinjam `Arc` dulu (bukan `self`) agar guard proyek tidak memblokir `&mut self`
        // saat keybind memanggil aksi Save / Load.
        let proyek_bersama = Arc::clone(&self.proyek_bersama);
        let mut proyek = proyek_bersama.lock().unwrap();

        // Rig baru dimuat lewat MCP (`open_rig`): selaraskan state GUI persis
        // seperti File > Load Rig — reset cache tekstur, bersihkan riwayat,
        // jadikan file ini aktif, dan catat ke daftar Load Recent Rig.
        if let Some(jalur) = self.jembatan_mcp.ambil_rig_dimuat_mcp() {
            self.state_ui.perlu_reset_cache_tekstur = true;
            self.state_vp.tekstur_cache.clear();
            self.riwayat.bersihkan();
            self.catat_rig_terbaru(&jalur);
            self.jalur_file_rig_aktif = Some(jalur.clone());
            self.tandai_tersimpan(&proyek);
            self.state_ui
                .tambah_log("LOAD", format!("Loaded Rig via MCP from {:?}", jalur));
            ctx.request_repaint();
        }

        self.jalankan_keybind(ctx, &mut proyek);

        // Undo / Redo: snapshot diambil sekali di awal gesture (klik, drag, atau
        // ketikan) lalu didorong ke stack saat mouse dilepas, sehingga satu gestur
        // hanya menghasilkan satu langkah Undo.
        let ada_input_baru = ctx.input(|i| {
            i.pointer.any_pressed()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                    )
                })
        });
        if ada_input_baru {
            self.mulai_drag_undo(&proyek);
        }

        // Indikator Unsaved Changes: bandingkan isi proyek dengan versi tersimpan.
        self.state_ui.belum_disimpan = proyek.sidik_keadaan() != self.sidik_tersimpan;

        // Judul window: `<Dokumen>*` saat ada perubahan yang belum disimpan.
        let judul_window = format!(
            "{}{} - FIKIFOW Animus",
            proyek.nama_dokumen,
            if self.state_ui.belum_disimpan { "*" } else { "" }
        );
        if self.judul_terakhir.as_deref() != Some(judul_window.as_str()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(judul_window.clone()));
            self.judul_terakhir = Some(judul_window);
        }

        // Warna badge status mengikuti tema aktif agar tetap terbaca di tema Light.
        let tema_status = self.tema_aktif();
        let warna_mcp = tema_status.warna_status_mcp();
        let warna_belum_simpan = tema_status.warna_status_belum_disimpan();
        let warna_tersimpan = tema_status.warna_status_tersimpan();

        // Top Toolbar: Menu + Persona Capsule Buttons (Rigging & Animating) bergaya Affinity v3
        egui::TopBottomPanel::top("top_toolbar")
            .exact_height(38.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("New Project").clicked() {
                            *proyek = ProyekAnimus::baru("Untitled Project - FIKIFOW");
                            self.riwayat.bersihkan();
                            self.jalur_file_rig_aktif = None;
                            self.tandai_tersimpan(&proyek);
                            self.state_vp.tekstur_cache.clear();
                            self.state_ui.perlu_reset_cache_tekstur = true;
                            self.state_ui.tambah_log("FILE", "Created new blank project.");
                            ui.close_menu();
                        }
                        if ui.button("Import PSD...").clicked() {
                            self.state_ui.tampilkan_dialog_psd = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        let petunjuk_simpan = self.pengaturan.keybinds.simpan_rig.ringkasan();
                        let hover_simpan = if petunjuk_simpan.is_empty() {
                            "Save to the active .animus_rig file".to_string()
                        } else {
                            format!(
                                "Save to the active .animus_rig file ({})",
                                petunjuk_simpan
                            )
                        };
                        if ui.button("Save Rig").on_hover_text(hover_simpan).clicked() {
                            self.simpan_rig(&proyek);
                            ui.close_menu();
                        }
                        if ui
                            .button("Save Rig As...")
                            .on_hover_text("Save to a new .animus_rig file (always asks for a location)")
                            .clicked()
                        {
                            self.simpan_rig_sebagai(&proyek);
                            ui.close_menu();
                        }
                        let petunjuk_muat = self.pengaturan.keybinds.muat_rig.ringkasan();
                        let hover_muat = if petunjuk_muat.is_empty() {
                            "Load a .animus_rig file".to_string()
                        } else {
                            format!("Load a .animus_rig file ({})", petunjuk_muat)
                        };
                        if ui.button("Load Rig...").on_hover_text(hover_muat).clicked() {
                            self.muat_rig(ctx, &mut proyek);
                            ui.close_menu();
                        }
                        // Submenu file Rig yang terakhir dibuka / disimpan (tersimpan di
                        // Preferences/settings.json). Entri yang filenya hilang dimatikan.
                        ui.menu_button("Load Recent Rig", |ui| {
                            let daftar = self.pengaturan.recent_rig_files.clone();
                            if daftar.is_empty() {
                                ui.add_enabled(false, egui::Button::new("No recent rigs"));
                            } else {
                                let mut pilihan: Option<PathBuf> = None;
                                for teks in &daftar {
                                    let jalur = PathBuf::from(teks);
                                    let nama = jalur
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| teks.clone());
                                    let ada = jalur.exists();
                                    let respon = ui
                                        .add_enabled(ada, egui::Button::new(nama))
                                        .on_hover_text(if ada {
                                            teks.clone()
                                        } else {
                                            format!("{teks} (file not found)")
                                        });
                                    if respon.clicked() {
                                        pilihan = Some(jalur);
                                    }
                                }
                                ui.separator();
                                if ui.button("Clear Recent Rigs").clicked() {
                                    self.pengaturan.recent_rig_files.clear();
                                    if let Err(e) =
                                        simpan_pengaturan(&self.akar_proyek, &self.pengaturan)
                                    {
                                        self.state_ui.tambah_log(
                                            "ERROR",
                                            format!("Failed to save recent rig list: {e}"),
                                        );
                                    }
                                    ui.close_menu();
                                }
                                if let Some(jalur) = pilihan {
                                    self.muat_rig_dari(&jalur, ctx, &mut proyek);
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        if ui.button("Save Animation (.animus_anim)").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Animus Animation", &["animus_anim"])
                                .save_file()
                            {
                                match proyek.simpan_animasi_ke_file(&p) {
                                    Ok(_) => self
                                        .state_ui
                                        .tambah_log("SAVE", format!("Saved Animation to {:?}", p)),
                                    Err(e) => self.state_ui.tambah_log("ERROR", e),
                                }
                            }
                            ui.close_menu();
                        }
                        if ui.button("Load Animation (.animus_anim)").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Animus Animation", &["animus_anim"])
                                .pick_file()
                            {
                                match proyek.muat_animasi_dari_file(&p) {
                                    Ok(_) => self
                                        .state_ui
                                        .tambah_log("LOAD", format!("Loaded Animation from {:?}", p)),
                                    Err(e) => self.state_ui.tambah_log("ERROR", e),
                                }
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Preferences...").clicked() {
                            self.state_ui.tampilkan_preferensi = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Edit", |ui| {
                        let petunjuk_undo = self.pengaturan.keybinds.undo.ringkasan();
                        if ui
                            .add_enabled(
                                self.riwayat.bisa_undo(),
                                egui::Button::new("Undo").shortcut_text(petunjuk_undo),
                            )
                            .on_hover_text(format!(
                                "{} undo step(s) available",
                                self.riwayat.jumlah_undo()
                            ))
                            .clicked()
                        {
                            self.jalankan_undo(ctx, &mut proyek);
                            ui.close_menu();
                        }
                        let petunjuk_redo = self.pengaturan.keybinds.redo.ringkasan();
                        if ui
                            .add_enabled(
                                self.riwayat.bisa_redo(),
                                egui::Button::new("Redo").shortcut_text(petunjuk_redo),
                            )
                            .on_hover_text(format!(
                                "{} redo step(s) available",
                                self.riwayat.jumlah_redo()
                            ))
                            .clicked()
                        {
                            self.jalankan_redo(ctx, &mut proyek);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("View", |ui| {
                        ui.checkbox(&mut self.pengaturan.tampilkan_rulers, "Show Rulers");
                        ui.checkbox(
                            &mut self.pengaturan.tampilkan_sumbu_tengah,
                            "Show Center Guides",
                        );
                        ui.separator();
                        ui.label("Smoothing:");
                        for opsi in PenyaringTampilan::SEMUA {
                            if ui
                                .radio(self.pengaturan.penyaring_tampilan == opsi, opsi.label())
                                .clicked()
                            {
                                self.pengaturan.penyaring_tampilan = opsi;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label("Theme (Preferences/Themes):");
                        if ui
                            .selectable_label(
                                self.pengaturan.tema_aktif == JenisTema::Dark,
                                "Dark Theme",
                            )
                            .clicked()
                        {
                            self.pengaturan.tema_aktif = JenisTema::Dark;
                            self.tema_dark.terapkan_ke_egui(ctx);
                            ui.close_menu();
                        }
                        if ui
                            .selectable_label(
                                self.pengaturan.tema_aktif == JenisTema::Light,
                                "Light Theme",
                            )
                            .clicked()
                        {
                            self.pengaturan.tema_aktif = JenisTema::Light;
                            self.tema_light.terapkan_ke_egui(ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Blend Shape Parameters (F2)").clicked() {
                            self.state_ui.tampilkan_jendela_blend_shape =
                                !self.state_ui.tampilkan_jendela_blend_shape;
                            ui.close_menu();
                        }
                        if ui.button("Console & Debugger (F1)").clicked() {
                            self.state_ui.tampilkan_konsol_f1 = !self.state_ui.tampilkan_konsol_f1;
                            ui.close_menu();
                        }
                    });

                    ui.separator();

                    // Tombol kapsul terpisah bergaya Affinity v3: Rigging & Animating
                    ui.label(RichText::new("FIKIFOW Animus").strong());
                    ui.add_space(12.0);

                    let rigging_aktif = proyek.mode_kerja == ModeKerja::Rigging;
                    let animating_aktif = proyek.mode_kerja == ModeKerja::Animating;

                    let btn_rigging = egui::Button::new(
                        RichText::new("  Rigging  ")
                            .strong()
                            .color(if rigging_aktif {
                                Color32::WHITE
                            } else {
                                Color32::from_gray(190)
                            }),
                    )
                    .rounding(Rounding::same(14.0))
                    .fill(if rigging_aktif {
                        Color32::from_rgb(52, 120, 230)
                    } else {
                        Color32::from_gray(50)
                    })
                    .stroke(Stroke::new(1.0, Color32::from_gray(85)));

                    if ui.add(btn_rigging).clicked() {
                        proyek.mode_kerja = ModeKerja::Rigging;
                        proyek.dopesheet.sedang_diputar = false;
                    }

                    ui.add_space(4.0);

                    let btn_animating = egui::Button::new(
                        RichText::new("  Animating  ")
                            .strong()
                            .color(if animating_aktif {
                                Color32::WHITE
                            } else {
                                Color32::from_gray(190)
                            }),
                    )
                    .rounding(Rounding::same(14.0))
                    .fill(if animating_aktif {
                        Color32::from_rgb(215, 110, 45)
                    } else {
                        Color32::from_gray(50)
                    })
                    .stroke(Stroke::new(1.0, Color32::from_gray(85)));

                    if ui.add(btn_animating).clicked() {
                        proyek.mode_kerja = ModeKerja::Animating;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Console (F1)").clicked() {
                            self.state_ui.tampilkan_konsol_f1 = !self.state_ui.tampilkan_konsol_f1;
                        }
                        let params_aktif = self.state_ui.tampilkan_jendela_blend_shape;
                        let teks_params = if params_aktif {
                            RichText::new("Parameters (F2)").color(Color32::WHITE)
                        } else {
                            RichText::new("Parameters (F2)")
                        };
                        let btn_params = ui.selectable_label(params_aktif, teks_params);
                        if btn_params.clicked() {
                            self.state_ui.tampilkan_jendela_blend_shape =
                                !self.state_ui.tampilkan_jendela_blend_shape;
                        }
                        // Status badge: apakah proyek punya perubahan yang belum disimpan.
                        let (teks_status, warna_status) = if self.state_ui.belum_disimpan {
                            ("Unsaved*", warna_belum_simpan)
                        } else {
                            ("Saved", warna_tersimpan)
                        };
                        ui.label(
                            RichText::new(teks_status)
                                .small()
                                .strong()
                                .color(warna_status),
                        );
                        ui.label(
                            RichText::new(format!("MCP :{}", self.pengaturan.port_mcp))
                                .small()
                                .color(warna_mcp),
                        );
                    });
                });
            });

        // Hitung lebar panel responsif agar aman pada 1280x1024 (4:3) & 16:10
        let lebar_layar = ctx.screen_rect().width().max(800.0);
        let lebar_panel_samping = (lebar_layar * 0.21).clamp(210.0, 290.0);

        // Panel Kiri: Hierarchy
        egui::SidePanel::left("panel_hierarchy")
            .default_width(lebar_panel_samping)
            .width_range(190.0..=360.0)
            .show(ctx, |ui| {
                gambar_panel_hierarki(ui, &mut proyek, &mut self.state_ui, &mut self.riwayat);
            });

        // Panel Kanan: Inspector
        egui::SidePanel::right("panel_inspector")
            .default_width(lebar_panel_samping)
            .width_range(200.0..=380.0)
            .show(ctx, |ui| {
                gambar_panel_inspector(ui, &mut proyek, &mut self.state_ui);
            });

        // Panel Bawah: Dopesheet (HANYA tampil pada Animating Mode)
        if proyek.mode_kerja == ModeKerja::Animating {
            egui::TopBottomPanel::bottom("panel_dopesheet")
                .default_height(175.0)
                .height_range(130.0..=320.0)
                .show(ctx, |ui| {
                    gambar_panel_dopesheet(ui, &mut proyek, dt);
                });
        }

        // Panel Tengah: Viewport & Canvas
        let tema_klon = self.tema_aktif().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                gambar_viewport(
                    ui,
                    ctx,
                    &mut proyek,
                    &mut self.state_vp,
                    &mut self.state_ui,
                    &tema_klon,
                    &mut self.pengaturan,
                    &mut self.riwayat,
                );
            });

        // Snapshot camera & kursor Viewport untuk MCP (get_canvas_info / capture_viewport).
        self.jembatan_mcp.perbarui_info(ctx, &self.state_vp, &proyek);

        // Jendela mengambang (Clipping Mask, Bind To Layer, PSD Import, Console F1)
        gambar_jendela_khusus(ctx, &mut proyek, &mut self.state_ui);

        // Jendela Blend Shape Parameters (Separate OS Window / Floating)
        gambar_jendela_blend_shape(ctx, &mut proyek, &mut self.state_ui, &mut self.riwayat);

        // Jendela Preferences (Graphics API / Version)
        gambar_jendela_preferensi(
            ctx,
            &mut self.state_ui,
            &mut self.pengaturan,
            &self.akar_proyek,
        );

        // PSD baru selesai diimpor → proyek berstatus dokumen baru (Save berikutnya membuka dialog).
        if self.state_ui.reset_jalur_rig {
            self.state_ui.reset_jalur_rig = false;
            self.jalur_file_rig_aktif = None;
            ctx.request_repaint();
        }

        // Gesture selesai (tombol mouse dilepas): catat langkah Undo bila proyek berubah.
        if ctx.input(|i| i.pointer.any_released()) {
            self.selesaikan_interaksi_undo(&proyek);
        }

        // Status modifier frame ini untuk mendeteksi penekanan Ctrl / Shift / Alt berikutnya.
        self.state_ui.keybind_modifier_sebelum =
            ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift, i.modifiers.alt));

        if proyek.dopesheet.sedang_diputar {
            ctx.request_repaint();
        }
    }
}
