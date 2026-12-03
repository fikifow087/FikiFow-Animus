use crate::importer::{parse_file_psd, terapkan_hasil_impor_psd, OpsiImporPsd};
use crate::model::ProyekAnimus;
use crate::ui::StateAntarmuka;
use egui::{Color32, RichText};
use std::sync::Arc;

/// Menggambar seluruh jendela mengambang (Clipping Mask, Bind To Layer, PSD Import Dialog, Console F1).
pub fn gambar_jendela_khusus(
    ctx: &egui::Context,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    // 1. Window: Clipping Mask — <Layer>
    if let Some(id_layer) = state_ui.jendela_clipping_mask_untuk.clone() {
        let mut terbuka = true;
        egui::Window::new(format!("Clipping Mask — {}", id_layer))
            .open(&mut terbuka)
            .resizable(true)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.label("Registered Mask Layers (Multi-Target):");
                ui.separator();

                let mut indeks_hapus: Option<usize> = None;
                let daftar_mask = proyek
                    .folder_character
                    .cari_node(&id_layer)
                    .map(|n| n.daftar_clipping_mask.clone())
                    .unwrap_or_default();

                if daftar_mask.is_empty() {
                    ui.label("No mask layers added yet.");
                } else {
                    for (idx, id_mask) in daftar_mask.iter().enumerate() {
                        let valid = proyek.apakah_layer_ada_di_character(id_mask);
                        ui.horizontal(|ui| {
                            ui.label(format!("[{}]", id_mask));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("✖").clicked() {
                                        indeks_hapus = Some(idx);
                                    }
                                    if valid {
                                        ui.colored_label(
                                            Color32::from_rgb(70, 210, 110),
                                            "(INDICATOR: GREEN)",
                                        );
                                    } else {
                                        ui.colored_label(
                                            Color32::from_rgb(230, 75, 75),
                                            "(INDICATOR: RED)",
                                        );
                                    }
                                },
                            );
                        });
                    }
                }

                if let Some(idx) = indeks_hapus {
                    if let Some(node) = proyek.folder_character.cari_node_mut(&id_layer) {
                        if idx < node.daftar_clipping_mask.len() {
                            node.daftar_clipping_mask.remove(idx);
                        }
                    }
                }

                ui.separator();
                ui.label(
                    RichText::new("* Drag & drop a layer from Hierarchy here to add a mask.")
                        .italics()
                        .small(),
                );

                if let Some(ref drag_id) = state_ui.id_drag_hierarki.clone() {
                    if drag_id != &id_layer {
                        let btn = ui.button(format!("+ Drop '{}' as Mask", drag_id));
                        if btn.clicked()
                            || (btn.hovered() && ui.input(|i| i.pointer.any_released()))
                        {
                            if let Some(node) = proyek.folder_character.cari_node_mut(&id_layer) {
                                if !node.daftar_clipping_mask.contains(drag_id) {
                                    node.daftar_clipping_mask.push(drag_id.clone());
                                }
                            }
                            state_ui.id_drag_hierarki = None;
                            state_ui.id_node_sedang_didrag = None;
                            state_ui.target_drop_hierarki = None;
                        }
                    }
                }
            });
        if !terbuka {
            state_ui.jendela_clipping_mask_untuk = None;
        }
    }

    // 2. Window: Bind To Layer For '<Node>' (Section 9.2)
    if let Some(id_node) = state_ui.jendela_bind_to_layer_untuk.clone() {
        let mut terbuka = true;
        egui::Window::new(format!("Bind To Layer For '{}'", id_node))
            .open(&mut terbuka)
            .resizable(true)
            .default_width(400.0)
            .show(ctx, |ui| {
                ui.label("Bound Layer IDs (Auto Re-Binding on matching Character ID):");
                ui.separator();

                let mut daftar_ikatan: Vec<String> = if let Some(b) =
                    proyek.daftar_bone.iter().find(|b| b.id_unik == id_node)
                {
                    b.daftar_layer_terikat.clone()
                } else if let Some(wd) = proyek
                    .daftar_warp_deformer
                    .iter()
                    .find(|w| w.id_unik == id_node)
                {
                    wd.daftar_layer_terikat.clone()
                } else {
                    Vec::new()
                };

                let mut geser_naik: Option<usize> = None;
                let mut geser_turun: Option<usize> = None;
                let mut hapus_idx: Option<usize> = None;

                if daftar_ikatan.is_empty() {
                    ui.label("No layers bound yet.");
                } else {
                    for (idx, id_target) in daftar_ikatan.iter().enumerate() {
                        let cocok = proyek.apakah_layer_ada_di_character(id_target);
                        ui.horizontal(|ui| {
                            if idx > 0 && ui.small_button("⬆").clicked() {
                                geser_naik = Some(idx);
                            }
                            if idx + 1 < daftar_ikatan.len() && ui.small_button("⬇").clicked() {
                                geser_turun = Some(idx);
                            }
                            ui.label(format!("[{}]", id_target));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("✖").clicked() {
                                        hapus_idx = Some(idx);
                                    }
                                    if cocok {
                                        ui.colored_label(
                                            Color32::from_rgb(70, 210, 110),
                                            "(INDICATOR: GREEN)",
                                        );
                                    } else {
                                        ui.colored_label(
                                            Color32::from_rgb(230, 75, 75),
                                            "(INDICATOR: RED)",
                                        );
                                    }
                                },
                            );
                        });
                    }
                }

                let mut berubah = false;
                if let Some(i) = geser_naik {
                    daftar_ikatan.swap(i, i - 1);
                    berubah = true;
                }
                if let Some(i) = geser_turun {
                    daftar_ikatan.swap(i, i + 1);
                    berubah = true;
                }
                if let Some(i) = hapus_idx {
                    daftar_ikatan.remove(i);
                    berubah = true;
                }

                ui.separator();
                ui.label(
                    RichText::new("* Drag a layer from Hierarchy here to bind, or use arrows to reorder.")
                        .italics()
                        .small(),
                );

                if let Some(ref drag_id) = state_ui.id_drag_hierarki.clone() {
                    let btn = ui.button(format!("+ Drop '{}' to Bind", drag_id));
                    if btn.clicked()
                        || (btn.hovered() && ui.input(|i| i.pointer.any_released()))
                    {
                        if !daftar_ikatan.contains(drag_id) {
                            daftar_ikatan.push(drag_id.clone());
                            berubah = true;
                        }
                        state_ui.id_drag_hierarki = None;
                            state_ui.id_node_sedang_didrag = None;
                            state_ui.target_drop_hierarki = None;
                    }
                }

                if berubah {
                    if let Some(b) = proyek.daftar_bone.iter_mut().find(|b| b.id_unik == id_node) {
                        b.daftar_layer_terikat = daftar_ikatan;
                    } else if let Some(wd) = proyek
                        .daftar_warp_deformer
                        .iter_mut()
                        .find(|w| w.id_unik == id_node)
                    {
                        wd.daftar_layer_terikat = daftar_ikatan;
                    }
                }
            });
        if !terbuka {
            state_ui.jendela_bind_to_layer_untuk = None;
        }
    }

    // Cek apakah hasil impor PSD background thread sudah selesai
    if state_ui.sedang_impor_psd {
        let hasil_siap = {
            let mut slot = state_ui.hasil_impor_psd_async.lock().unwrap();
            slot.take()
        };
        if let Some(hasil_res) = hasil_siap {
            state_ui.sedang_impor_psd = false;
            match hasil_res {
                Ok(data_hasil) => {
                    let ringkasan = terapkan_hasil_impor_psd(proyek, data_hasil);
                    state_ui.perlu_reset_cache_tekstur = true;
                    // Impor PSD = dokumen baru: lepas file `.animus_rig` aktif agar Save
                    // berikutnya membuka File Explorer, bukan menimpa proyek lama.
                    state_ui.reset_jalur_rig = true;
                    state_ui.tambah_log(
                        "PSD",
                        format!(
                            "Imported {} layers ({}x{}), ignored {} layers.",
                            ringkasan.jumlah_layer_diimpor,
                            ringkasan.lebar_kanvas,
                            ringkasan.tinggi_kanvas,
                            ringkasan.jumlah_layer_diabaikan
                        ),
                    );
                    for p in ringkasan.daftar_peringatan {
                        state_ui.tambah_log("PSD", p);
                    }
                    state_ui.tampilkan_dialog_psd = false;
                }
                Err(err) => {
                    state_ui.tambah_log("ERROR", err);
                }
            }
        } else {
            ctx.request_repaint();
        }
    }

    // 3. Dialog Impor PSD (Section 3.2)
    if state_ui.tampilkan_dialog_psd {
        let mut terbuka = true;
        egui::Window::new("Import PSD (Affinity v3 Pipeline)")
            .open(&mut terbuka)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Allowed: Group / Folder & Raster Layers");
                ui.label("Ignored: Adjustment, FX, Filter & PSD Clipping Masks");
                ui.separator();
                ui.checkbox(
                    &mut state_ui.randomize_duplicated_layer_name,
                    "Randomize duplicated layer name",
                );
                ui.add_space(6.0);
                if state_ui.sedang_impor_psd {
                    let (selesai, total) = *state_ui.progres_impor_psd.lock().unwrap();
                    ui.horizontal(|ui| {
                        ui.spinner();
                        if total > 0 {
                            ui.label(format!("Importing PSD layer {} / {}...", selesai, total));
                        } else {
                            ui.label("Reading PSD header in background...");
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui.button("Choose .psd File...").clicked() {
                            if let Some(jalur) = rfd::FileDialog::new()
                                .add_filter("Photoshop / Affinity PSD", &["psd"])
                                .pick_file()
                            {
                                let opsi = OpsiImporPsd {
                                    randomize_duplicated_layer_name: state_ui
                                        .randomize_duplicated_layer_name,
                                };
                                let id_ada = proyek.kumpulkan_semua_id();
                                let slot_async = Arc::clone(&state_ui.hasil_impor_psd_async);
                                let progres_klon = Arc::clone(&state_ui.progres_impor_psd);
                                *progres_klon.lock().unwrap() = (0, 0);
                                let ctx_klon = ctx.clone();
                                state_ui.sedang_impor_psd = true;
                                state_ui.tambah_log("PSD", format!("Parsing {:?}...", jalur));
                                std::thread::spawn(move || {
                                    let res = parse_file_psd(&jalur, &opsi, &id_ada, Some(progres_klon));
                                    *slot_async.lock().unwrap() = Some(res);
                                    ctx_klon.request_repaint();
                                });
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            state_ui.tampilkan_dialog_psd = false;
                        }
                    });
                }
            });
        if !terbuka && !state_ui.sedang_impor_psd {
            state_ui.tampilkan_dialog_psd = false;
        }
    }

    // 4. Console & Debugger (F1) (Section 2 & 10)
    if state_ui.tampilkan_konsol_f1 {
        let mut terbuka = true;
        egui::Window::new("Console & Debugger (F1)")
            .open(&mut terbuka)
            .resizable(true)
            .default_size([720.0, 400.0])
            .min_size([420.0, 180.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "Canvas: {}x{} | Meshes: {} | Bones: {} | Warp: {}",
                        proyek.lebar_kanvas,
                        proyek.tinggi_kanvas,
                        proyek.peta_mesh.len(),
                        proyek.daftar_bone.len(),
                        proyek.daftar_warp_deformer.len()
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Clear").clicked() {
                            state_ui.daftar_log.clear();
                        }
                    });
                });
                ui.separator();

                // Area log mengikuti tinggi jendela, jadi Console ikut membesar saat di-expand.
                let sisa = ui.available_height();
                let tinggi_log = if sisa.is_finite() && sisa > 80.0 {
                    sisa - 44.0
                } else {
                    220.0
                };
                egui::ScrollArea::vertical()
                    .max_height(tinggi_log)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let tema_gelap = ui.visuals().dark_mode;
                        let warna_teks = ui.visuals().text_color();
                        for log in &state_ui.daftar_log {
                            let warna = match log.tingkat.as_str() {
                                "ERROR" if tema_gelap => Color32::from_rgb(240, 85, 85),
                                "ERROR" => Color32::from_rgb(180, 30, 30),
                                "WARN" if tema_gelap => Color32::from_rgb(240, 190, 70),
                                "WARN" => Color32::from_rgb(150, 95, 0),
                                _ => warna_teks,
                            };
                            ui.colored_label(
                                warna,
                                format!("[{}] [{}] {}", log.waktu, log.tingkat, log.pesan),
                            );
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    let resp = ui.text_edit_singleline(&mut state_ui.input_perintah_konsol);
                    if ui.button("Run").clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        let cmd = state_ui.input_perintah_konsol.trim().to_string();
                        if !cmd.is_empty() {
                            state_ui.tambah_log("CMD", format!("> {}", cmd));
                            if cmd == "help" {
                                state_ui.tambah_log(
                                    "INFO",
                                    "Commands: help, stats, clear, list_ids",
                                );
                            } else if cmd == "clear" {
                                state_ui.daftar_log.clear();
                            } else if cmd == "list_ids" {
                                let ids: Vec<String> =
                                    proyek.kumpulkan_semua_id().into_iter().collect();
                                state_ui.tambah_log("INFO", format!("IDs: {:?}", ids));
                            } else if cmd == "stats" {
                                state_ui.tambah_log(
                                    "INFO",
                                    format!(
                                        "Doc='{}' Mode={:?}",
                                        proyek.nama_dokumen, proyek.mode_kerja
                                    ),
                                );
                            } else {
                                state_ui.tambah_log("WARN", format!("Unknown command: {}", cmd));
                            }
                            state_ui.input_perintah_konsol.clear();
                        }
                    }
                });
            });
        if !terbuka {
            state_ui.tampilkan_konsol_f1 = false;
        }
    }
}
