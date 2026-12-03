use crate::preferensi::{
    baca_tombol, simpan_pengaturan, AksiKeybind, ApiGrafis, PetaKeybind, PengaturanAplikasi,
    PresetKeybind, TombolKeybind,
};
use crate::ui::StateAntarmuka;
use egui::Color32;
use std::path::Path;

/// Jendela mengambang `Preferences` dengan dua kategori: General (Graphics API / Theme)
/// dan Keybinds (kombinasi tombol untuk Save / Save As / Load).
/// Setiap perubahan langsung disimpan ke `Preferences/settings.json`.
pub fn gambar_jendela_preferensi(
    ctx: &egui::Context,
    state_ui: &mut StateAntarmuka,
    pengaturan: &mut PengaturanAplikasi,
    akar_proyek: &Path,
) {
    if !state_ui.tampilkan_preferensi {
        state_ui.keybind_merekam = None;
        return;
    }

    let mut terbuka = true;
    let jalur_settings = crate::preferensi::jalur_settings(akar_proyek);

    egui::Window::new("Preferences")
        .open(&mut terbuka)
        .resizable(false)
        .collapsible(false)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if tombol_tab(ui, !state_ui.tab_keybind_preferensi, "General").clicked() {
                    state_ui.tab_keybind_preferensi = false;
                    state_ui.keybind_merekam = None;
                }
                if tombol_tab(ui, state_ui.tab_keybind_preferensi, "Keybinds").clicked() {
                    state_ui.tab_keybind_preferensi = true;
                }
            });
            ui.separator();
            ui.add_space(4.0);

            if state_ui.tab_keybind_preferensi {
                gambar_tab_keybind(ui, ctx, state_ui, pengaturan, akar_proyek, &jalur_settings);
            } else {
                gambar_tab_umum(ui, state_ui, pengaturan, akar_proyek, &jalur_settings);
            }
        });

    state_ui.tampilkan_preferensi = terbuka;
    if !terbuka {
        state_ui.keybind_merekam = None;
    }
}

/// Warna teks yang tetap terbaca di atas `latar` (latar terang → teks gelap, latar
/// gelap → teks putih) agar tab/slot terpilih tidak "ngeblend" di tema Light.
fn warna_teks_kontras(latar: Color32) -> Color32 {
    let kecerahan = latar.r() as f32 * 0.299 + latar.g() as f32 * 0.587 + latar.b() as f32 * 0.114;
    if kecerahan > 150.0 {
        Color32::from_rgb(24, 26, 30)
    } else {
        Color32::WHITE
    }
}

/// Tab kategori Preferences: tab terpilih memakai latar aksen dengan teks kontras,
/// tab lain memakai latar widget biasa sehingga tetap selaras dengan tema aktif.
fn tombol_tab(ui: &mut egui::Ui, terpilih: bool, teks: &str) -> egui::Response {
    let visuals = ui.visuals().clone();
    let (latar, warna_teks) = if terpilih {
        (
            visuals.selection.bg_fill,
            warna_teks_kontras(visuals.selection.bg_fill),
        )
    } else {
        (visuals.widgets.inactive.weak_bg_fill, visuals.text_color())
    };
    let tombol = egui::Button::new(egui::RichText::new(teks).color(warna_teks))
        .fill(latar)
        .min_size(egui::vec2(64.0, 22.0));
    ui.add(tombol)
}

/// Tab `General`: Graphics API, Version, dan Theme.
fn gambar_tab_umum(
    ui: &mut egui::Ui,
    state_ui: &mut StateAntarmuka,
    pengaturan: &mut PengaturanAplikasi,
    akar_proyek: &Path,
    jalur_settings: &Path,
) {
    ui.heading("Graphics");
    ui.separator();
    ui.add_space(4.0);

    // Dropdown 1 — Graphics API
    let api_sebelum = pengaturan.api_grafis;
    let mut api_pilihan = pengaturan.api_grafis;
    egui::ComboBox::from_label("Graphics API")
        .selected_text(api_pilihan.label())
        .show_ui(ui, |ui| {
            for opsi in ApiGrafis::SEMUA {
                ui.selectable_value(&mut api_pilihan, opsi, opsi.label());
            }
        });
    if api_pilihan != api_sebelum {
        pengaturan.api_grafis = api_pilihan;
        pengaturan.versi_api = api_pilihan.versi_bawaan().to_string();
        match simpan_pengaturan(akar_proyek, pengaturan) {
            Ok(_) => state_ui.tambah_log(
                "GFX",
                format!(
                    "Graphics API preference saved: {} (restart required).",
                    pengaturan.ringkasan()
                ),
            ),
            Err(e) => state_ui.tambah_log("ERROR", format!("Failed to save preferences: {}", e)),
        }
    }

    // Dropdown 2 — Version (dinamis mengikuti Graphics API)
    let opsi_versi = pengaturan.api_grafis.opsi_versi();
    let mut versi_pilihan = pengaturan.versi_api.clone();
    egui::ComboBox::from_label("Version")
        .selected_text(versi_pilihan.clone())
        .show_ui(ui, |ui| {
            for opsi in opsi_versi {
                ui.selectable_value(&mut versi_pilihan, (*opsi).to_string(), *opsi);
            }
        });
    if versi_pilihan != pengaturan.versi_api {
        pengaturan.versi_api = versi_pilihan;
        match simpan_pengaturan(akar_proyek, pengaturan) {
            Ok(_) => state_ui.tambah_log(
                "GFX",
                format!(
                    "Graphics API preference saved: {} (restart required).",
                    pengaturan.ringkasan()
                ),
            ),
            Err(e) => state_ui.tambah_log("ERROR", format!("Failed to save preferences: {}", e)),
        }
    }

    ui.add_space(8.0);
    ui.colored_label(
        Color32::from_rgb(240, 190, 70),
        "Restart required to apply Graphics API changes.",
    );
    ui.add_space(4.0);
    ui.label(format!(
        "Next launch: {} — {}",
        pengaturan.ringkasan(),
        pengaturan.api_grafis.deskripsi_backend()
    ));
    ui.label(
        egui::RichText::new(format!("Saved to: {}", jalur_settings.display()))
            .small()
            .weak(),
    );

    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Theme:");
        if tombol_tab(
            ui,
            pengaturan.tema_aktif == crate::preferensi::JenisTema::Dark,
            "Dark",
        )
        .clicked()
        {
            pengaturan.tema_aktif = crate::preferensi::JenisTema::Dark;
            let _ = simpan_pengaturan(akar_proyek, pengaturan);
        }
        if tombol_tab(
            ui,
            pengaturan.tema_aktif == crate::preferensi::JenisTema::Light,
            "Light",
        )
        .clicked()
        {
            pengaturan.tema_aktif = crate::preferensi::JenisTema::Light;
            let _ = simpan_pengaturan(akar_proyek, pengaturan);
        }
    });

    ui.add_space(8.0);
    ui.separator();
    ui.heading("Viewport Overlay Colors");
    ui.add_space(4.0);

    ui.label("Mesh Colors");
    let mut ubah_mesh = false;
    ui.horizontal(|ui| {
        ui.label("Mesh Inline Pin");
        if ui
            .color_edit_button_srgba_unmultiplied(&mut pengaturan.warna_mesh_inline_pin)
            .changed()
        {
            ubah_mesh = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Mesh Inline Point Color");
        if ui
            .color_edit_button_srgba_unmultiplied(&mut pengaturan.warna_mesh_inline_point)
            .changed()
        {
            ubah_mesh = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Mesh Outline Color");
        if ui
            .color_edit_button_srgba_unmultiplied(&mut pengaturan.warna_mesh_outline)
            .changed()
        {
            ubah_mesh = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Mesh Outline Pin Color");
        if ui
            .color_edit_button_srgba_unmultiplied(&mut pengaturan.warna_mesh_outline_pin)
            .changed()
        {
            ubah_mesh = true;
        }
    });
    if ubah_mesh {
        let _ = simpan_pengaturan(akar_proyek, pengaturan);
    }
    if ui.button("Reset Mesh Colors").clicked() {
        pengaturan.reset_warna_mesh();
        let _ = simpan_pengaturan(akar_proyek, pengaturan);
    }

    ui.add_space(6.0);
    ui.label("Guides");
    let mut ubah_guides = false;
    ui.horizontal(|ui| {
        ui.label("Guides Color");
        if ui.color_edit_button_srgb(&mut pengaturan.warna_guides).changed() {
            ubah_guides = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Guides Opacity");
        let mut persen = pengaturan.opasitas_guides * 100.0;
        if ui
            .add(egui::Slider::new(&mut persen, 0.0..=100.0).show_value(true).suffix("%"))
            .changed()
        {
            pengaturan.opasitas_guides = (persen / 100.0).clamp(0.0, 1.0);
            ubah_guides = true;
        }
    });
    if ubah_guides {
        let _ = simpan_pengaturan(akar_proyek, pengaturan);
    }
    if ui.button("Reset Guides Color").clicked() {
        pengaturan.reset_warna_guides();
        let _ = simpan_pengaturan(akar_proyek, pengaturan);
    }
}

/// Tab `Keybinds`: satu baris per aksi dengan deretan slot tombol interaktif + `(+)`.
fn gambar_tab_keybind(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state_ui: &mut StateAntarmuka,
    pengaturan: &mut PengaturanAplikasi,
    akar_proyek: &Path,
    jalur_settings: &Path,
) {
    ui.heading("Keybinds");
    ui.separator();
    ui.add_space(4.0);
    ui.label("Click a slot, then press the key you want to assign to it.");
    ui.label(
        egui::RichText::new("Right-click a slot to clear it. (+) appends an empty slot.")
            .small()
            .weak(),
    );
    ui.add_space(8.0);

    let mut peta: PetaKeybind = pengaturan.keybinds.clone();

    // Preset Undo / Redo. `Custom` muncul otomatis saat slot diubah manual.
    ui.horizontal(|ui| {
        ui.label("Preset:");
        let terdeteksi = PresetKeybind::terdeteksi(&peta);
        egui::ComboBox::from_id_salt("combo_preset_keybind")
            .selected_text(terdeteksi.label())
            .show_ui(ui, |ui| {
                for preset in PresetKeybind::SEMUA {
                    if ui
                        .selectable_label(terdeteksi == preset, preset.label())
                        .clicked()
                    {
                        preset.terapkan(&mut peta);
                        state_ui.keybind_merekam = None;
                    }
                }
                if terdeteksi == PresetKeybind::Custom {
                    ui.label("Custom (edited manually)");
                }
            });
        if ui
            .small_button("Reset All to Default")
            .on_hover_text("Restore every action to its factory key combination")
            .clicked()
        {
            peta = PetaKeybind::default();
            state_ui.keybind_merekam = None;
        }
    });
    ui.add_space(8.0);

    // Mode Listening: tombol pertama yang ditekan pada frame ini masuk ke slot aktif.
    // Ctrl / Shift / Alt dideteksi lewat perubahan status modifier (`keybind_modifier_sebelum`).
    if let Some((aksi, slot)) = state_ui.keybind_merekam {
        let (_, baru) = baca_tombol(
            ctx,
            state_ui.keybind_modifier_sebelum,
            TombolKeybind::SEMUA,
        );
        if let Some(tombol) = baru.first().copied() {
            peta.kombinasi_mut(aksi).atur_slot(slot, Some(tombol));
            state_ui.keybind_merekam = None;
        }
    }

    for aksi in AksiKeybind::SEMUA {
        ui.horizontal(|ui| {
            ui.add_sized(
                [104.0, 22.0],
                egui::Label::new(egui::RichText::new(format!("{} :", aksi.label())).strong()),
            );

            let jumlah_slot = peta.kombinasi(aksi).jumlah_slot_tampil();
            for indeks in 0..jumlah_slot {
                if indeks > 0 {
                    ui.label("+");
                }
                let nilai = peta.kombinasi(aksi).nilai_slot(indeks);
                let merekam = state_ui.keybind_merekam == Some((aksi, indeks));
                let teks = if merekam {
                    "...".to_string()
                } else {
                    nilai.map(|t| t.label().to_string()).unwrap_or_default()
                };
                // Warna slot mengikuti tema aktif: latar gelap + teks gelap (bug lama)
                // membuat isi tombol keybind tidak terbaca.
                let visuals = ui.visuals().clone();
                let (isi, warna_teks) = if merekam {
                    let latar = visuals.selection.bg_fill;
                    (latar, warna_teks_kontras(latar))
                } else if nilai.is_some() {
                    (
                        visuals.widgets.inactive.weak_bg_fill,
                        visuals.widgets.inactive.fg_stroke.color,
                    )
                } else {
                    (visuals.extreme_bg_color, visuals.weak_text_color())
                };
                let slot = egui::Button::new(
                    egui::RichText::new(teks).monospace().color(warna_teks),
                )
                .min_size(egui::vec2(60.0, 22.0))
                .fill(isi);
                let resp = ui
                    .add(slot)
                    .on_hover_text("Click to listen for a key — right-click to clear");
                if resp.clicked() {
                    state_ui.keybind_merekam = if merekam {
                        None
                    } else {
                        Some((aksi, indeks))
                    };
                }
                if resp.secondary_clicked() {
                    peta.kombinasi_mut(aksi).atur_slot(indeks, None);
                    if merekam {
                        state_ui.keybind_merekam = None;
                    }
                }
            }

            if ui
                .small_button("+")
                .on_hover_text("Add an empty key slot")
                .clicked()
            {
                peta.kombinasi_mut(aksi).tambah_slot();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("Reset")
                    .on_hover_text("Restore the default key combination for this action")
                    .clicked()
                {
                    peta.reset_bawaan(aksi);
                    state_ui.keybind_merekam = None;
                }
            });
        });
        ui.add_space(4.0);
    }

    if let Some((aksi, _)) = state_ui.keybind_merekam {
        ui.add_space(2.0);
        ui.colored_label(
            Color32::from_rgb(52, 120, 230),
            format!(
                "Listening for a key for '{}'... click the slot again to cancel.",
                aksi.label()
            ),
        );
    }

    if peta != pengaturan.keybinds {
        pengaturan.keybinds = peta;
        match simpan_pengaturan(akar_proyek, pengaturan) {
            Ok(_) => state_ui.tambah_log("PREF", "Keybinds saved to settings.json."),
            Err(e) => state_ui.tambah_log("ERROR", format!("Failed to save preferences: {e}")),
        }
    }

    ui.add_space(6.0);
    ui.separator();
    ui.label(
        egui::RichText::new(format!("Saved to: {}", jalur_settings.display()))
            .small()
            .weak(),
    );
}
