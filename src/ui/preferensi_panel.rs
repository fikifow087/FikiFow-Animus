use crate::preferensi::{simpan_pengaturan, ApiGrafis, PengaturanAplikasi};
use crate::ui::StateAntarmuka;
use egui::Color32;
use std::path::Path;

/// Jendela mengambang `Preferences` (Graphics API + Version) sesuai Section 2 & Section 4 PRD.
/// Setiap perubahan langsung disimpan ke `Preferences/settings.json` dan baru aktif setelah restart.
pub fn gambar_jendela_preferensi(
    ctx: &egui::Context,
    state_ui: &mut StateAntarmuka,
    pengaturan: &mut PengaturanAplikasi,
    akar_proyek: &Path,
) {
    if !state_ui.tampilkan_preferensi {
        return;
    }

    let mut terbuka = state_ui.tampilkan_preferensi;
    let jalur_settings = crate::preferensi::jalur_settings(akar_proyek);

    egui::Window::new("Preferences")
        .open(&mut terbuka)
        .resizable(false)
        .collapsible(false)
        .default_width(360.0)
        .show(ctx, |ui| {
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
                if ui
                    .selectable_label(
                        pengaturan.tema_aktif == crate::preferensi::JenisTema::Dark,
                        "Dark",
                    )
                    .clicked()
                {
                    pengaturan.tema_aktif = crate::preferensi::JenisTema::Dark;
                    let _ = simpan_pengaturan(akar_proyek, pengaturan);
                }
                if ui
                    .selectable_label(
                        pengaturan.tema_aktif == crate::preferensi::JenisTema::Light,
                        "Light",
                    )
                    .clicked()
                {
                    pengaturan.tema_aktif = crate::preferensi::JenisTema::Light;
                    let _ = simpan_pengaturan(akar_proyek, pengaturan);
                }
            });
        });

    state_ui.tampilkan_preferensi = terbuka;
}
