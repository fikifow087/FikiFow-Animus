use crate::model::{
    bangun_auto_mesh_dengan_mask, bone_target_weight_paint, normalisasi_sudut_derajat,
    pisahkan_prefix_bone, ModeKinematika, ProyekAnimus, TipeBezier, TipeNode, PANJANG_BONE_MAKS,
};
use crate::ui::viewport::warna_bobot;
use crate::ui::{AlatViewport, StateAntarmuka};
use egui::{Color32, RichText, Ui};

/// Menggambar panel Inspector di sisi kanan.
pub fn gambar_panel_inspector(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    ui.heading("Inspector");
    ui.separator();

    let id_terpilih = match proyek.id_terpilih.clone() {
        Some(id) => id,
        None => {
            ui.label("Select a Layer, Bone, or Warp Deformer in Hierarchy.");
            return;
        }
    };

    let tipe_node = proyek.cari_node(&id_terpilih).map(|n| n.tipe);
    let tipe = match tipe_node {
        Some(t) => t,
        None => {
            ui.label("Selected node not found.");
            return;
        }
    };

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(RichText::new(format!("ID: {}", id_terpilih)).strong());
        ui.add_space(4.0);

        // Tombol Original State
        ui.horizontal(|ui| {
            if ui.button("Revert To Original State").clicked() {
                proyek.kembalikan_ke_state_awal(&id_terpilih);
                state_ui.tambah_log("STATE", format!("Reverted '{}' to Original State", id_terpilih));
            }
            if ui.button("Update As Original State").clicked() {
                proyek.perbarui_sebagai_state_awal(&id_terpilih);
                state_ui.tambah_log("STATE", format!("Updated '{}' as Original State", id_terpilih));
            }
        });
        ui.separator();

        match tipe {
            TipeNode::RasterLayer | TipeNode::Group => {
                gambar_inspector_layer(ui, proyek, state_ui, &id_terpilih);
            }
            TipeNode::Bone => {
                gambar_inspector_bone(ui, proyek, state_ui, &id_terpilih);
            }
            TipeNode::WarpDeformer => {
                gambar_inspector_warp_deformer(ui, proyek, state_ui, &id_terpilih);
            }
            TipeNode::SplineDeformerPin => {
                gambar_inspector_spline_pin(ui, proyek, &id_terpilih);
            }
            _ => {
                ui.label("No additional inspector properties for this node.");
            }
        }
    });
}

fn gambar_inspector_layer(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    id_layer: &str,
) {
    if let Some(node) = proyek.folder_character.cari_node_mut(id_layer) {
        egui::CollapsingHeader::new("Transform & Opacity")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Pos X:");
                    ui.add(egui::DragValue::new(&mut node.transformasi.posisi[0]).speed(1.0));
                    ui.label("Y:");
                    ui.add(egui::DragValue::new(&mut node.transformasi.posisi[1]).speed(1.0));
                });
                ui.horizontal(|ui| {
                    ui.label("Rotation:");
                    ui.add(
                        egui::DragValue::new(&mut node.transformasi.rotasi_derajat)
                            .speed(0.5)
                            .suffix("°"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Opacity:");
                    ui.add(egui::Slider::new(&mut node.opasitas_persen, 0.0..=100.0).suffix("%"));
                });
            });
    }

    // Auto Mesh Toolbox (Section 6.1)
    egui::CollapsingHeader::new("Auto Mesh Toolbox")
        .default_open(true)
        .show(ui, |ui| {
            let (lebar, tinggi, mask_alfa) = proyek
                .folder_character
                .cari_node(id_layer)
                .and_then(|n| n.data_gambar.as_ref())
                .map(|g| (g.lebar as f32, g.tinggi as f32, g.mask_alfa.clone()))
                .unwrap_or((180.0, 180.0, None));

            // Mesh yang sudah ada menyimpan parameternya sendiri; layer tanpa Mesh memakai
            // state editor per-layer agar checkbox/slider tidak kembali ke default tiap frame.
            let mut param = proyek
                .peta_mesh
                .get(id_layer)
                .map(|m| m.parameter.clone())
                .unwrap_or_else(|| state_ui.parameter_auto_mesh_untuk(id_layer));

            if let Some(mesh) = proyek.peta_mesh.get(id_layer) {
                ui.horizontal(|ui| {
                    ui.label(format!("Point Count: {}", mesh.jumlah_titik()));
                    ui.separator();
                    ui.label(format!("Triangle Count: {}", mesh.jumlah_segitiga()));
                });
            } else {
                ui.label("Point Count: 0 | Triangle Count: 0 (No Mesh yet)");
            }

            let mut berubah = false;
            berubah |= ui
                .checkbox(&mut param.auto_outline, "Auto Outline")
                .on_hover_text("Trace the alpha silhouette as the outline (unchecked = rectangle bounds)")
                .changed();
            berubah |= ui
                .add(egui::Slider::new(&mut param.outline_density, 4.0..=64.0).text("Outline Density"))
                .changed();
            berubah |= ui
                .add(egui::Slider::new(&mut param.outline_expand, 0.0..=32.0).text("Outline Expand"))
                .changed();

            // Outline-Only Mode mematikan titik interior, jadi `Auto Mesh` ditampilkan
            // nonaktif selama mode itu aktif (nilainya tidak diubah diam-diam).
            berubah |= ui
                .add_enabled(
                    !param.outline_only,
                    egui::Checkbox::new(&mut param.auto_mesh, "Auto Mesh"),
                )
                .on_disabled_hover_text("Disabled while Outline-Only Mode is enabled")
                .on_hover_text("Build interior mesh points (unchecked = outline points only)")
                .changed();
            berubah |= ui
                .checkbox(&mut param.outline_only, "Outline-Only Mode")
                .on_hover_text("Only the outline contour is generated — no interior mesh points")
                .changed();

            if !param.outline_only {
                berubah |= ui
                    .add(egui::Slider::new(&mut param.mesh_density, 2.0..=24.0).text("Mesh Density"))
                    .changed();
                berubah |= ui
                    .add(egui::Slider::new(&mut param.mesh_neatness, 0.0..=1.0).text("Mesh Neatness"))
                    .changed();
            }

            let mut hapus_mesh = false;
            if berubah {
                if let Some(mesh_lama) = proyek.peta_mesh.get_mut(id_layer) {
                    mesh_lama.parameter = param.clone();
                }
                state_ui.atur_parameter_auto_mesh(id_layer, param.clone());
            }
            ui.horizontal(|ui| {
                if ui.button("Generate / Rebuild Mesh").clicked() {
                    // Pakai parameter yang sedang aktif di UI (termasuk perubahan frame ini).
                    let mesh_baru = bangun_auto_mesh_dengan_mask(
                        id_layer,
                        lebar,
                        tinggi,
                        &param,
                        mask_alfa.as_deref(),
                    );
                    state_ui.atur_parameter_auto_mesh(id_layer, param.clone());
                    state_ui.tambah_log(
                        "MESH",
                        format!(
                            "Generated Mesh '{}': {} points, {} triangles",
                            id_layer,
                            mesh_baru.jumlah_titik(),
                            mesh_baru.jumlah_segitiga()
                        ),
                    );
                    proyek.peta_mesh.insert(id_layer.to_string(), mesh_baru);
                }
                if proyek.peta_mesh.contains_key(id_layer)
                    && ui
                        .button("Remove Mesh")
                        .on_hover_text(
                            "Delete the mesh and revert this layer (transform, warp, spline) \
                             to its Original State",
                        )
                        .clicked()
                {
                    hapus_mesh = true;
                }
            });

            if hapus_mesh {
                if let Some((titik, segitiga, pin)) = proyek.hapus_mesh_layer(id_layer) {
                    state_ui.tambah_log(
                        "MESH",
                        format!(
                            "Removed Mesh '{}': {} points, {} triangles, {} spline pins — \
                             reverted to Original State",
                            id_layer, titik, segitiga, pin
                        ),
                    );
                }
            }

            // ── Symmetrical X Mesh (cerminkan mesh terhadap sumbu X tengah kanvas) ──
            let mut daftar_raster: Vec<String> = Vec::new();
            kumpulkan_id_raster(&proyek.folder_character, &mut daftar_raster);
            let daftar_sumber: Vec<String> = daftar_raster
                .iter()
                .filter(|id| proyek.peta_mesh.contains_key(id.as_str()))
                .cloned()
                .collect();

            if !daftar_sumber.is_empty() && daftar_raster.len() >= 2 {
                ui.separator();
                ui.label(egui::RichText::new("Symmetrical X Mesh").strong());

                let sumber_aktif = state_ui
                    .simetri_mesh_sumber
                    .as_ref()
                    .filter(|id| daftar_sumber.contains(id))
                    .cloned()
                    .unwrap_or_else(|| {
                        if proyek.peta_mesh.contains_key(id_layer) {
                            id_layer.to_string()
                        } else {
                            daftar_sumber[0].clone()
                        }
                    });
                state_ui.simetri_mesh_sumber = Some(sumber_aktif.clone());

                let target_aktif = state_ui
                    .simetri_mesh_target
                    .as_ref()
                    .filter(|id| daftar_raster.contains(id) && *id != &sumber_aktif)
                    .cloned()
                    .unwrap_or_else(|| {
                        if id_layer != sumber_aktif {
                            id_layer.to_string()
                        } else {
                            daftar_raster
                                .iter()
                                .find(|id| *id != &sumber_aktif)
                                .cloned()
                                .unwrap_or_else(|| sumber_aktif.clone())
                        }
                    });
                state_ui.simetri_mesh_target = Some(target_aktif.clone());

                egui::Grid::new("grid_symmetrical_x_mesh")
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("Source Mesh:");
                        egui::ComboBox::from_id_salt("combo_simetri_sumber")
                            .selected_text(&sumber_aktif)
                            .show_ui(ui, |ui| {
                                for id in &daftar_sumber {
                                    ui.selectable_value(
                                        &mut state_ui.simetri_mesh_sumber,
                                        Some(id.clone()),
                                        id,
                                    );
                                }
                            });
                        ui.end_row();

                        ui.label("Target Layer:");
                        egui::ComboBox::from_id_salt("combo_simetri_target")
                            .selected_text(&target_aktif)
                            .show_ui(ui, |ui| {
                                for id in &daftar_raster {
                                    if id != &sumber_aktif {
                                        ui.selectable_value(
                                            &mut state_ui.simetri_mesh_target,
                                            Some(id.clone()),
                                            id,
                                        );
                                    }
                                }
                            });
                        ui.end_row();
                    });

                if sumber_aktif != target_aktif
                    && ui
                        .button("Apply Symmetrical X Mesh")
                        .on_hover_text(
                            "Mirror the Source Mesh across the canvas center X axis (x = 0) \
                             and apply it to Target Layer",
                        )
                        .clicked()
                {
                    if let (Some(mesh_sumber), Some(node_sumber), Some(node_target)) = (
                        proyek.peta_mesh.get(&sumber_aktif).cloned(),
                        proyek.cari_node(&sumber_aktif).cloned(),
                        proyek.cari_node(&target_aktif).cloned(),
                    ) {
                        let (lebar_t, tinggi_t) = node_target
                            .data_gambar
                            .as_ref()
                            .map(|g| (g.lebar as f32, g.tinggi as f32))
                            .unwrap_or((mesh_sumber.lebar_layer, mesh_sumber.tinggi_layer));

                        let mesh_mirror = crate::model::meshing::cerminkan_mesh_simetri_x(
                            &mesh_sumber,
                            node_sumber.transformasi.posisi,
                            node_sumber.transformasi.skala,
                            &target_aktif,
                            lebar_t,
                            tinggi_t,
                            node_target.transformasi.posisi,
                            node_target.transformasi.skala,
                        );
                        let jml_titik = mesh_mirror.jumlah_titik();
                        let jml_segitiga = mesh_mirror.jumlah_segitiga();
                        proyek.peta_mesh.insert(target_aktif.clone(), mesh_mirror);
                        state_ui.belum_disimpan = true;
                        state_ui.tambah_log(
                            "MESH",
                            format!(
                                "Symmetrical X Mesh applied: '{}' -> '{}' ({} points, {} triangles)",
                                sumber_aktif, target_aktif, jml_titik, jml_segitiga
                            ),
                        );
                    }
                }
            }
        });

    // ── Spline Mesh Linker (transfer deformasi spline antar-layer) ──
    egui::CollapsingHeader::new("Spline Mesh Linker")
        .default_open(true)
        .show(ui, |ui| {
            if !proyek.peta_mesh.contains_key(id_layer) {
                ui.label("Spline Mesh Linker: Generate Mesh first to link spline deformation");
                return;
            }

            let link_sekarang = proyek
                .peta_mesh
                .get(id_layer)
                .and_then(|m| m.spline_mesh_linker_ke.clone());

            let mut daftar_raster: Vec<String> = Vec::new();
            kumpulkan_id_raster(&proyek.folder_character, &mut daftar_raster);
            let daftar_sumber: Vec<String> = daftar_raster
                .into_iter()
                .filter(|id| id != id_layer && proyek.peta_mesh.contains_key(id))
                .collect();

            let mut pilihan_baru: Option<Option<String>> = None;
            let teks = link_sekarang
                .clone()
                .unwrap_or_else(|| "None (Unlinked)".to_string());
            egui::ComboBox::from_id_salt("combo_spline_mesh_linker")
                .selected_text(&teks)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(link_sekarang.is_none(), "None (Unlinked)")
                        .clicked()
                    {
                        pilihan_baru = Some(None);
                    }
                    for id in &daftar_sumber {
                        if ui
                            .selectable_label(
                                link_sekarang.as_deref() == Some(id.as_str()),
                                id,
                            )
                            .clicked()
                        {
                            pilihan_baru = Some(Some(id.clone()));
                        }
                    }
                });

            if ui.button("Unlink").clicked() {
                pilihan_baru = Some(None);
            }

            if let Some(val) = pilihan_baru {
                if val != link_sekarang {
                    if let Some(mesh) = proyek.peta_mesh.get_mut(id_layer) {
                        mesh.spline_mesh_linker_ke = val;
                    }
                    state_ui.belum_disimpan = true;
                }
            }

            let link_aktif = proyek
                .peta_mesh
                .get(id_layer)
                .and_then(|m| m.spline_mesh_linker_ke.clone());
            if let Some(src) = link_aktif {
                let has_spline = proyek
                    .daftar_spline_deformer
                    .iter()
                    .any(|s| s.id_layer_mesh == src);
                if has_spline {
                    let warna_link = if ui.visuals().dark_mode {
                        Color32::from_rgb(70, 210, 110)
                    } else {
                        Color32::from_rgb(20, 115, 55)
                    };
                    ui.label(
                        RichText::new(format!("🔗 Linked to Spline: {}", src))
                            .color(warna_link),
                    );
                } else {
                    let warna_peri = if ui.visuals().dark_mode {
                        Color32::from_rgb(255, 180, 80)
                    } else {
                        Color32::from_rgb(165, 95, 0)
                    };
                    ui.colored_label(
                        warna_peri,
                        format!("🔗 Linked to Spline: {} (source has no active spline pins)", src),
                    );
                }
            }
        });

    // Kontrol kurva Spline Deformer milik layer ini (Deform Path Width & Hardness)
    gambar_kontrol_kurva_spline(ui, proyek, id_layer);

    // Alat Weight Paint & Spline Mesh Deformer
    if proyek.peta_mesh.contains_key(id_layer) {
        egui::CollapsingHeader::new("Deformation Tools")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let teks_select =
                        teks_tombol_alat(ui, "Select", state_ui.alat_aktif == AlatViewport::Select);
                    ui.selectable_value(
                        &mut state_ui.alat_aktif,
                        AlatViewport::Select,
                        teks_select,
                    );
                    let teks_weight = teks_tombol_alat(
                        ui,
                        "Weight Paint",
                        state_ui.alat_aktif == AlatViewport::WeightPaint,
                    );
                    ui.selectable_value(
                        &mut state_ui.alat_aktif,
                        AlatViewport::WeightPaint,
                        teks_weight,
                    );
                    let teks_spline = teks_tombol_alat(
                        ui,
                        "Spline Pin",
                        state_ui.alat_aktif == AlatViewport::SplinePin,
                    );
                    ui.selectable_value(
                        &mut state_ui.alat_aktif,
                        AlatViewport::SplinePin,
                        teks_spline,
                    );
                });
                if state_ui.alat_aktif == AlatViewport::WeightPaint {
                    ui.add(
                        egui::Slider::new(&mut state_ui.radius_kuas_weight, 5.0..=120.0)
                            .text("Brush Radius"),
                    );
                    ui.add(
                        egui::Slider::new(&mut state_ui.kekuatan_kuas_weight, 0.05..=1.0)
                            .text("Strength"),
                    );
                    ui.checkbox(&mut state_ui.tambah_bobot_weight, "Add Weight (unchecked = Subtract)");

                    // Bone yang sedang dilukis: pilihan eksplisit > bone terpilih >
                    // bone terikat layer ini > bone pertama.
                    let target_otomatis = bone_target_weight_paint(
                        &proyek.daftar_bone,
                        id_layer,
                        proyek.id_terpilih.as_deref(),
                        state_ui.bone_weight_paint_terpilih.as_deref(),
                    );
                    let teks_target = match &state_ui.bone_weight_paint_terpilih {
                        Some(id) if proyek.daftar_bone.iter().any(|b| &b.id_unik == id) => {
                            id.clone()
                        }
                        _ => target_otomatis
                            .clone()
                            .map(|id| format!("{id} (auto)"))
                            .unwrap_or_else(|| "No bone yet".to_string()),
                    };
                    let mut pilihan_bone: Option<Option<String>> = None;
                    egui::ComboBox::from_id_salt("combo_bone_weight_paint")
                        .selected_text(teks_target)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    state_ui.bone_weight_paint_terpilih.is_none(),
                                    "Auto (selected / bound bone)",
                                )
                                .clicked()
                            {
                                pilihan_bone = Some(None);
                            }
                            for bone in &proyek.daftar_bone {
                                let terikat = bone
                                    .daftar_layer_terikat
                                    .iter()
                                    .any(|l| l == id_layer);
                                let label = if terikat {
                                    format!("{} (bound)", bone.id_unik)
                                } else {
                                    bone.id_unik.clone()
                                };
                                if ui
                                    .selectable_label(
                                        state_ui.bone_weight_paint_terpilih.as_deref()
                                            == Some(bone.id_unik.as_str()),
                                        label,
                                    )
                                    .clicked()
                                {
                                    pilihan_bone = Some(Some(bone.id_unik.clone()));
                                }
                            }
                        });
                    if let Some(pilihan) = pilihan_bone {
                        state_ui.bone_weight_paint_terpilih = pilihan;
                    }
                    // Legenda ramp bobot: biru 0.0 -> merah murni 1.0 (sama seperti
                    // warna titik vertex & ramp di Viewport).
                    ui.label("Weight at vertex:");
                    let (rect_legenda, _) = ui.allocate_exact_size(
                        egui::Vec2::new(190.0, 10.0),
                        egui::Sense::hover(),
                    );
                    let painter_legenda = ui.painter();
                    let langkah = 40;
                    for i in 0..langkah {
                        let t0 = i as f32 / langkah as f32;
                        let t1 = (i + 1) as f32 / langkah as f32;
                        let x0 = rect_legenda.min.x + t0 * rect_legenda.width();
                        let x1 = rect_legenda.min.x + t1 * rect_legenda.width();
                        painter_legenda.rect_filled(
                            egui::Rect::from_min_max(
                                egui::Pos2::new(x0, rect_legenda.min.y),
                                egui::Pos2::new(x1, rect_legenda.max.y),
                            ),
                            0.0,
                            warna_bobot((t0 + t1) * 0.5),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.label("0.0");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label("1.0 (pure red)");
                        });
                    });

                    if target_otomatis.is_none() {
                        ui.label("Create a Bone first, then paint its weights here.");
                    }
                }
            });
    }

    // Clipping Mask Section (Section 8)
    egui::CollapsingHeader::new("Clipping Mask")
        .default_open(true)
        .show(ui, |ui| {
            let daftar_mask = proyek
                .folder_character
                .cari_node(id_layer)
                .map(|n| n.daftar_clipping_mask.clone())
                .unwrap_or_default();

            if daftar_mask.is_empty() {
                ui.label("No clipping mask assigned.");
            } else {
                for id_mask in &daftar_mask {
                    let valid = proyek.apakah_layer_ada_di_character(id_mask);
                    let warna = if valid {
                        Color32::from_rgb(70, 210, 110)
                    } else {
                        Color32::from_rgb(230, 75, 75)
                    };
                    ui.horizontal(|ui| {
                        ui.colored_label(warna, "●");
                        ui.label(id_mask);
                    });
                }
            }

            // Drop target langsung dari Hierarchy
            if let Some(ref drag_id) = state_ui.id_drag_hierarki.clone() {
                if drag_id != id_layer {
                    let btn_drop = ui.button(format!("Drop '{}' here as Mask", drag_id));
                    if btn_drop.clicked()
                        || (btn_drop.hovered() && ui.input(|i| i.pointer.any_released()))
                    {
                        if let Some(node) = proyek.folder_character.cari_node_mut(id_layer) {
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

            if ui.button("Open / Show More").clicked() {
                state_ui.jendela_clipping_mask_untuk = Some(id_layer.to_string());
            }
        });
}

fn gambar_inspector_bone(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    id_bone: &str,
) {
    // === Edit Name: prefix `B - ` dikunci, user hanya mengedit bagian nama ===
    // Saat rename dibuka dari Hierarchy untuk bone lain, buffer itu tidak diganggu.
    if !state_ui.bone_rename_aktif_hierarki && state_ui.bone_rename_target.as_deref() != Some(id_bone)
    {
        state_ui.mulai_rename_bone(id_bone);
    }
    let (prefix, _) = pisahkan_prefix_bone(id_bone);
    let target_ini = state_ui.bone_rename_target.as_deref() == Some(id_bone);
    let mut terapkan_rename = false;
    ui.horizontal(|ui| {
        ui.label("Name:");
        if !prefix.is_empty() {
            ui.label(RichText::new(prefix).strong());
        }
        if target_ini {
            let teks = ui.add(
                egui::TextEdit::singleline(&mut state_ui.bone_rename_input)
                    .desired_width(140.0)
                    .hint_text("Bone name"),
            );
            if teks.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                terapkan_rename = true;
            }
        } else {
            ui.label(RichText::new(id_bone.strip_prefix(prefix).unwrap_or(id_bone)));
        }
    });
    if terapkan_rename {
        let suffix = state_ui.bone_rename_input.trim().to_string();
        let kandidat = format!("{}{}", prefix, suffix);
        match proyek.ganti_nama_bone(id_bone, &kandidat) {
            Ok(()) => {
                state_ui.tambah_log("BONE", format!("Renamed '{}' to '{}'", id_bone, kandidat));
                state_ui.bone_rename_target = Some(kandidat.clone());
                state_ui.bone_rename_input = suffix;
            }
            Err(pesan) => {
                state_ui.tambah_log("WARN", pesan);
                state_ui.mulai_rename_bone(id_bone);
            }
        }
    }
    ui.separator();

    if let Some(bone) = proyek.daftar_bone.iter_mut().find(|b| b.id_unik == id_bone) {
        ui.horizontal(|ui| {
            ui.label("Kinematics:");
            // Tombol aktif berlatar biru → teks putih; tombol non-aktif memakai warna
            // teks tema (hitam di tema Light, seperti tombol IK pada desain).
            let warna_biasa = ui.visuals().text_color();
            let aktif_fk = bone.mode_kinematika == ModeKinematika::FK;
            let aktif_ik = bone.mode_kinematika == ModeKinematika::IK;
            ui.selectable_value(
                &mut bone.mode_kinematika,
                ModeKinematika::FK,
                RichText::new("FK").color(if aktif_fk {
                    Color32::WHITE
                } else {
                    warna_biasa
                }),
            );
            ui.selectable_value(
                &mut bone.mode_kinematika,
                ModeKinematika::IK,
                RichText::new("IK").color(if aktif_ik {
                    Color32::WHITE
                } else {
                    warna_biasa
                }),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Length:");
            // 0.0 = Point Bone (crosshair), bukan batas minimum 10 px lagi.
            ui.add(
                egui::DragValue::new(&mut bone.panjang)
                    .speed(0.5)
                    .range(0.0..=PANJANG_BONE_MAKS),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Fake Rotation:");
            let mut derajat = bone.rotasi_palsu_derajat;
            if ui
                .add(
                    egui::DragValue::new(&mut derajat)
                        .speed(0.5)
                        .range(-180.0..=180.0)
                        .suffix("°"),
                )
                .on_hover_text("Visual-only rest orientation. Does not move child bones or bound layers.")
                .changed()
            {
                bone.rotasi_palsu_derajat = normalisasi_sudut_derajat(derajat);
            }
        });
        ui.horizontal(|ui| {
            ui.label("True Rotation:");
            let mut derajat = bone.rotasi_lokal_derajat;
            if ui
                .add(
                    egui::DragValue::new(&mut derajat)
                        .speed(0.5)
                        .range(-180.0..=180.0)
                        .suffix("°"),
                )
                .on_hover_text("Kinematic rotation: drives child bones (FK) and deforms bound layers.")
                .changed()
            {
                bone.rotasi_lokal_derajat = normalisasi_sudut_derajat(derajat);
            }
        });
        if bone.mode_kinematika == ModeKinematika::IK {
            ui.horizontal(|ui| {
                ui.label("IK Target X:");
                ui.add(egui::DragValue::new(&mut bone.target_ik.posisi_target[0]));
                ui.label("Y:");
                ui.add(egui::DragValue::new(&mut bone.target_ik.posisi_target[1]));
            });
            ui.checkbox(&mut bone.target_ik.balik_tekukan, "Flip Bend Direction");
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Bind To Layer:");
            if ui.button("Open").clicked() {
                state_ui.jendela_bind_to_layer_untuk = Some(id_bone.to_string());
            }
        });
    }
}

fn gambar_inspector_warp_deformer(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    id_wd: &str,
) {
    if let Some(wd) = proyek
        .daftar_warp_deformer
        .iter_mut()
        .find(|w| w.id_unik == id_wd)
    {
        let mut parent_teks = wd.parent_deformer.clone().unwrap_or_else(|| "None".to_string());
        ui.horizontal(|ui| {
            ui.label("Parent Deformer:");
            if ui.text_edit_singleline(&mut parent_teks).changed() {
                wd.parent_deformer = if parent_teks == "None" || parent_teks.trim().is_empty() {
                    None
                } else {
                    Some(parent_teks)
                };
            }
        });

        ui.add(egui::Slider::new(&mut wd.opasitas_persen, 0.0..=100.0).text("Opacity (%)"));

        ui.horizontal(|ui| {
            ui.label("Multiply Color:");
            ui.color_edit_button_rgba_unmultiplied(&mut wd.multiply_color);
        });
        ui.horizontal(|ui| {
            ui.label("Screen Color:");
            ui.color_edit_button_rgba_unmultiplied(&mut wd.screen_color);
        });

        ui.separator();
        let mut div_w = wd.warp_division_w;
        let mut div_h = wd.warp_division_h;
        ui.horizontal(|ui| {
            ui.label("Warp Division (W × H):");
            ui.add(egui::DragValue::new(&mut div_w).range(1..=8));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut div_h).range(1..=8));
        });
        if div_w != wd.warp_division_w || div_h != wd.warp_division_h {
            wd.atur_divisi(div_w, div_h);
        }

        ui.horizontal(|ui| {
            ui.label("Bezier Division (W × H):");
            ui.add(egui::DragValue::new(&mut wd.bezier_division_w).range(1..=8));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut wd.bezier_division_h).range(1..=8));
        });

        egui::ComboBox::from_label("Bezier Type")
            .selected_text(wd.bezier_type.nama_tampilan())
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut wd.bezier_type,
                    TipeBezier::RetainControlStructure,
                    TipeBezier::RetainControlStructure.nama_tampilan(),
                );
                ui.selectable_value(
                    &mut wd.bezier_type,
                    TipeBezier::Smooth,
                    TipeBezier::Smooth.nama_tampilan(),
                );
            });

        if ui.button("Reset bezier controllers").clicked() {
            wd.reset_bezier_controllers();
        }

        ui.separator();
        if let Some(pertama) = wd.titik_kontrol.first() {
            ui.label(format!(
                "Vertices Info (X, Y): ({:.1}, {:.1}) | Total: {}",
                pertama[0],
                pertama[1],
                wd.titik_kontrol.len()
            ));
        }

        ui.horizontal(|ui| {
            ui.label("Original Shape:");
            ui.checkbox(&mut wd.auto_update_original_shape, "Auto Update");
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Bind To Layer:");
            if ui.button("Open").clicked() {
                state_ui.jendela_bind_to_layer_untuk = Some(id_wd.to_string());
            }
        });
    }
}

/// Warna teks tombol alat: putih bersih saat aktif (latar biru solid) agar kontras.
fn teks_tombol_alat(ui: &Ui, label: &str, aktif: bool) -> RichText {
    if aktif {
        RichText::new(label).color(Color32::WHITE)
    } else {
        RichText::new(label).color(ui.visuals().text_color())
    }
}

/// Kontrol `Deform Path Width` & `Deform Path Hardness` milik Spline Deformer layer ini.
fn gambar_kontrol_kurva_spline(ui: &mut Ui, proyek: &mut ProyekAnimus, id_layer_mesh: &str) {
    let Some(spline) = proyek
        .daftar_spline_deformer
        .iter_mut()
        .find(|s| s.id_layer_mesh == id_layer_mesh)
    else {
        return;
    };

    egui::CollapsingHeader::new("Spline Curve")
        .default_open(true)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(&mut spline.lebar_pengaruh, 10.0..=2000.0).text("Deform Path Width"))
                .on_hover_text(
                    "Total width of the curve influence area (Live2D Deform Path Width)",
                );
            let mut persen = spline.kekerasan * 100.0;
            if ui
                .add(
                    egui::Slider::new(&mut persen, 0.0..=100.0)
                        .suffix("%")
                        .text("Deform Path Hardness"),
                )
                .on_hover_text(
                    "Inner area that moves fully before the weight falls off (Live2D Deform Path Hardness)",
                )
                .changed()
            {
                spline.kekerasan = (persen / 100.0).clamp(0.0, 1.0);
            }
        });
}

fn gambar_inspector_spline_pin(ui: &mut Ui, proyek: &mut ProyekAnimus, id_pin: &str) {
    let Some(id_layer) = proyek
        .daftar_spline_deformer
        .iter()
        .find(|s| s.daftar_pin.iter().any(|p| p.id_unik == id_pin))
        .map(|s| s.id_layer_mesh.clone())
    else {
        ui.label("This spline pin is no longer attached to a Spline Deformer.");
        return;
    };

    ui.label(format!("Spline of layer: {}", id_layer));
    if let Some(pin) = proyek
        .daftar_spline_deformer
        .iter_mut()
        .find(|s| s.id_layer_mesh == id_layer)
        .and_then(|s| s.daftar_pin.iter_mut().find(|p| p.id_unik == id_pin))
    {
        ui.horizontal(|ui| {
            ui.label("Rest X:");
            ui.add(egui::DragValue::new(&mut pin.posisi_awal[0]).speed(0.5));
            ui.label("Y:");
            ui.add(egui::DragValue::new(&mut pin.posisi_awal[1]).speed(0.5));
        });
    }

    gambar_kontrol_kurva_spline(ui, proyek, &id_layer);
}

fn kumpulkan_id_raster(node: &crate::model::NodeHierarki, hasil: &mut Vec<String>) {
    if node.tipe == TipeNode::RasterLayer {
        hasil.push(node.id_unik.clone());
    }
    for anak in &node.daftar_anak {
        kumpulkan_id_raster(anak, hasil);
    }
}
