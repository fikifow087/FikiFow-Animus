use crate::mcp::mulai_listener_mcp_tcp;
use crate::model::{ModeKerja, ProyekAnimus};
use crate::preferensi::{
    inisialisasi_folder_preferensi, JenisTema, KonfigurasiTema, PengaturanAplikasi,
    PenyaringTampilan,
};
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
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Aplikasi utama FIKIFOW Animus (v0.1 Prototype).
pub struct AplikasiAnimus {
    pub proyek_bersama: Arc<Mutex<ProyekAnimus>>,
    pub state_vp: StateViewport,
    pub state_ui: StateAntarmuka,
    pub pengaturan: PengaturanAplikasi,
    pub tema_dark: KonfigurasiTema,
    pub tema_light: KonfigurasiTema,
    pub akar_proyek: PathBuf,
    /// Tema yang visualnya terakhir dipasang ke egui (deteksi perubahan tema).
    tema_terpasang: Option<JenisTema>,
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

        // Jalankan server MCP TCP latar belakang
        mulai_listener_mcp_tcp(Arc::clone(&proyek_bersama), pengaturan.port_mcp);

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

        Self {
            proyek_bersama,
            state_vp,
            state_ui,
            pengaturan,
            tema_dark,
            tema_light,
            akar_proyek,
            // Sengaja `None` agar frame pertama memasang ulang tema setelah eframe selesai
            // menyiapkan context (mencegah sisa visual tema sistem).
            tema_terpasang: None,
        }
    }

    fn tema_aktif(&self) -> &KonfigurasiTema {
        match self.pengaturan.tema_aktif {
            JenisTema::Dark => &self.tema_dark,
            JenisTema::Light => &self.tema_light,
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

        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let mut proyek = self.proyek_bersama.lock().unwrap();

        // Top Toolbar: Menu + Persona Capsule Buttons (Rigging & Animating) bergaya Affinity v3
        egui::TopBottomPanel::top("top_toolbar")
            .exact_height(38.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("New Project").clicked() {
                            *proyek = ProyekAnimus::baru("Untitled Project - FIKIFOW");
                            self.state_vp.tekstur_cache.clear();
                            self.state_ui.tambah_log("FILE", "Created new blank project.");
                            ui.close_menu();
                        }
                        if ui.button("Import PSD...").clicked() {
                            self.state_ui.tampilkan_dialog_psd = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Save Rig (.animus_rig)").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Animus Rig", &["animus_rig"])
                                .save_file()
                            {
                                match proyek.simpan_rig_ke_file(&p) {
                                    Ok(_) => self
                                        .state_ui
                                        .tambah_log("SAVE", format!("Saved Rig to {:?}", p)),
                                    Err(e) => self.state_ui.tambah_log("ERROR", e),
                                }
                            }
                            ui.close_menu();
                        }
                        if ui.button("Load Rig (.animus_rig)").clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Animus Rig", &["animus_rig"])
                                .pick_file()
                            {
                                match proyek.muat_rig_dari_file(&p) {
                                    Ok(_) => {
                                        // Reset dirty flag tekstur (cache GPU + `semua_tekstur_siap`) lalu
                                        // minta repaint, supaya layer terbaru dari file ikut di-upload & dirender.
                                        self.state_ui.perlu_reset_cache_tekstur = true;
                                        self.state_ui
                                            .tambah_log("LOAD", format!("Loaded Rig from {:?}", p));
                                    }
                                    Err(e) => self.state_ui.tambah_log("ERROR", e),
                                }
                                ctx.request_repaint();
                            }
                            ui.close_menu();
                        }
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
                        ui.label(
                            RichText::new(format!("MCP :{}", self.pengaturan.port_mcp))
                                .small()
                                .color(Color32::from_rgb(90, 210, 125)),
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
                gambar_panel_hierarki(ui, &mut proyek, &mut self.state_ui);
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
                );
            });

        // Jendela mengambang (Clipping Mask, Bind To Layer, PSD Import, Console F1)
        gambar_jendela_khusus(ctx, &mut proyek, &mut self.state_ui);

        // Jendela Preferences (Graphics API / Version)
        gambar_jendela_preferensi(
            ctx,
            &mut self.state_ui,
            &mut self.pengaturan,
            &self.akar_proyek,
        );

        if proyek.dopesheet.sedang_diputar {
            ctx.request_repaint();
        }
    }
}
