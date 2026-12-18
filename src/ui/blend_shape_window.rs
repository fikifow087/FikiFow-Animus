use crate::model::{
    daftar_indeks_1d_untuk_sel, nama_parameter_sudah_dipakai, rekam_pose_saat_ini_ke_parameter,
    DriverParameter, IsiSelBento, KurvaDriver, LayoutBentoBlendShape, ParameterBlendShape,
    ProyekAnimus, SumbuDriver,
    TipeInterpolasi, TipeParameterBlendShape,
};
use crate::ui::StateAntarmuka;
use egui::{Color32, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};

/// Menampilkan jendela **Blend Shape Parameters** (Separate OS Window untuk multi-monitor
/// atau floating window di dalam aplikasi utama).
pub fn gambar_jendela_blend_shape(
    ctx: &egui::Context,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    if !state_ui.tampilkan_jendela_blend_shape {
        return;
    }

    if state_ui.blend_shape_popout_os_window {
        let viewport_id = egui::ViewportId::from_hash_of("fikifow_blend_shape_parameters_window");
        let builder = egui::ViewportBuilder::default()
            .with_title("Blend Shape Parameters - FIKIFOW Animus")
            .with_inner_size([860.0, 580.0])
            .with_min_inner_size([480.0, 340.0]);

        let visuals_utama = ctx.style().visuals.clone();
        ctx.show_viewport_immediate(viewport_id, builder, |vp_ctx, _class| {
            if vp_ctx.input(|i| i.viewport().close_requested()) {
                state_ui.tampilkan_jendela_blend_shape = false;
                return;
            }
            vp_ctx.set_visuals(visuals_utama.clone());
            egui::CentralPanel::default().show(vp_ctx, |ui| {
                isi_jendela_blend_shape(ui, proyek, state_ui);
            });
        });
    } else {
        let mut terbuka = state_ui.tampilkan_jendela_blend_shape;
        egui::Window::new("Blend Shape Parameters")
            .open(&mut terbuka)
            .default_size([780.0, 520.0])
            .min_width(460.0)
            .min_height(320.0)
            .resizable(true)
            .show(ctx, |ui| {
                isi_jendela_blend_shape(ui, proyek, state_ui);
            });
        state_ui.tampilkan_jendela_blend_shape = terbuka;
    }
}

fn isi_jendela_blend_shape(
    ui: &mut egui::Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    // Pastikan ada pilihan default jika daftar tidak kosong
    if state_ui.blend_shape_terpilih.is_none() && !proyek.daftar_blend_shape.is_empty() {
        state_ui.blend_shape_terpilih = Some(proyek.daftar_blend_shape[0].id_unik.clone());
    }

    // Header Bar bersih: Toggle Library + Edit Grid Mode + Pop-out/Dock
    ui.horizontal_wrapped(|ui| {
        let lib_aktif = state_ui.tampilkan_library_blend_shape;
        let teks_lib = if lib_aktif {
            RichText::new("Shape Parameter Library").color(Color32::WHITE)
        } else {
            RichText::new("Shape Parameter Library")
        };
        if ui.selectable_label(lib_aktif, teks_lib).clicked() {
            state_ui.tampilkan_library_blend_shape = !lib_aktif;
        }

        ui.separator();

        let mode_edit = proyek.layout_bento_blend_shape.mode_edit_grid;
        let lbl_edit = if mode_edit { "Done Grid" } else { "Edit Grid" };
        let teks_edit = if mode_edit {
            RichText::new(lbl_edit).color(Color32::WHITE)
        } else {
            RichText::new(lbl_edit)
        };
        if ui.selectable_label(mode_edit, teks_edit).clicked() {
            proyek.layout_bento_blend_shape.mode_edit_grid = !mode_edit;
            state_ui.bento_drag_splitter = None;
        }

        if proyek.layout_bento_blend_shape.mode_edit_grid {
            if let Some(sel_id) = proyek.layout_bento_blend_shape.sel_terpilih.clone() {
                if ui.button("Split V").clicked() {
                    proyek.layout_bento_blend_shape.split_sel(&sel_id, true);
                }
                if ui.button("Split H").clicked() {
                    proyek.layout_bento_blend_shape.split_sel(&sel_id, false);
                }
                if ui.button("Merge").clicked() {
                    proyek.layout_bento_blend_shape.gabung_ke_tetangga(&sel_id);
                }
            }
            if ui.button("Reset Grid").clicked() {
                proyek.layout_bento_blend_shape = LayoutBentoBlendShape::default();
                proyek.layout_bento_blend_shape.mode_edit_grid = true;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label_win = if state_ui.blend_shape_popout_os_window {
                "Dock Inside App"
            } else {
                "Pop-out Window"
            };
            if ui.button(label_win).clicked() {
                state_ui.blend_shape_popout_os_window = !state_ui.blend_shape_popout_os_window;
            }
        });
    });

    ui.separator();

    // Area utama: Panel Shape Parameter Library (kiri) + Bento Grid (kanan)
    let avail = ui.available_size();
    ui.allocate_ui_with_layout(
        Vec2::new(avail.x.max(200.0), avail.y.max(200.0)),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            if state_ui.tampilkan_library_blend_shape {
                let lib_w = 195.0_f32.min(avail.x * 0.35);
                ui.allocate_ui_with_layout(
                    Vec2::new(lib_w, avail.y.max(200.0)),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        gambar_shape_parameter_library(ui, proyek, state_ui);
                    },
                );
                ui.separator();
            }

            let sisa = ui.available_size();
            let grid_size = Vec2::new(sisa.x.max(180.0), sisa.y.max(200.0));
            let (rect_grid, _) = ui.allocate_exact_size(grid_size, Sense::hover());
            gambar_bento_grid(ui, rect_grid, proyek, state_ui);
        },
    );
}

/// Tampilkan peringatan penambahan parameter (banner Library + log WARN).
fn peringatan_blend(state_ui: &mut StateAntarmuka, pesan: String) {
    state_ui.tambah_log("WARN", pesan.clone());
    state_ui.peringatan_blend_shape = Some(pesan);
}

/// Nama jenis isi sel untuk pesan peringatan.
fn nama_jenis_sel(isi: &IsiSelBento) -> &'static str {
    match isi {
        IsiSelBento::DaftarParameter1D(_) => "1D Sliders",
        IsiSelBento::PadParameter2D(_) => "2D Pad",
        IsiSelBento::InspectorBinding => "Bindings",
    }
}

/// Tentukan sel tujuan penambahan parameter baru berdasarkan sel yang sedang
/// dipilih user. Mengembalikan ID sel tujuan, atau pesan peringatan bila sel
/// yang dipilih salah tipe / sudah terisi / tidak ada sel kosong yang cocok —
/// pemanggil TIDAK boleh membuat parameter apa pun pada kasus Err.
fn target_sel_untuk_param_baru(proyek: &ProyekAnimus, diminta_2d: bool) -> Result<String, String> {
    let layout = &proyek.layout_bento_blend_shape;
    if let Some(sel) = layout.sel_terpilih_obj() {
        return match (&sel.isi, diminta_2d) {
            (IsiSelBento::DaftarParameter1D(_), false) => Ok(sel.id.clone()),
            (IsiSelBento::PadParameter2D(None), true) => Ok(sel.id.clone()),
            (IsiSelBento::PadParameter2D(Some(id_lama)), true) => Err(format!(
                "Cell {} already contains '{}'. Clear or pick another 2D Pad cell — nothing was added.",
                sel.label, id_lama
            )),
            _ => Err(format!(
                "Selected cell {} is a {} cell, but this parameter is {}. Select a {} cell first — nothing was added.",
                sel.label,
                nama_jenis_sel(&sel.isi),
                if diminta_2d { "2D" } else { "1D" },
                if diminta_2d { "2D Pad" } else { "1D Sliders" },
            )),
        };
    }
    // Tidak ada sel terpilih: pakai sel kosong pertama yang cocok.
    if diminta_2d {
        layout.id_sel_pad_kosong_pertama().ok_or_else(|| {
            "No empty 2D Pad cell available. Split the grid or change a cell type to 2D Pad in Edit Grid mode — nothing was added.".to_string()
        })
    } else {
        layout.id_sel_1d_pertama().ok_or_else(|| {
            "No 1D Sliders cell in the grid. Change a cell type to 1D Sliders in Edit Grid mode — nothing was added.".to_string()
        })
    }
}

/// Daftarkan parameter baru ke sel tujuannya (1D: masuk daftar ID sel;
/// 2D: mengisi slot pad sel).
fn daftarkan_param_ke_sel(proyek: &mut ProyekAnimus, id_sel: &str, id_param: &str) {
    if let Some(sel) = proyek
        .layout_bento_blend_shape
        .daftar_sel
        .iter_mut()
        .find(|s| s.id == id_sel)
    {
        match &mut sel.isi {
            IsiSelBento::DaftarParameter1D(ids) => {
                if !ids.iter().any(|x| x == id_param) {
                    ids.push(id_param.to_string());
                }
            }
            IsiSelBento::PadParameter2D(opt) => {
                *opt = Some(id_param.to_string());
            }
            IsiSelBento::InspectorBinding => {}
        }
    }
}

fn gambar_shape_parameter_library(
    ui: &mut egui::Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    ui.label(RichText::new("Shape Parameter Library").strong());
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut state_ui.nama_param_blend_baru)
            .desired_width(ui.available_width() - 4.0)
            .hint_text("Parameter name..."),
    );
    ui.add_space(6.0);

    // Banner peringatan dari percobaan tambah parameter yang ditolak.
    if let Some(pesan) = state_ui.peringatan_blend_shape.clone() {
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(234, 179, 8, 35))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(234, 179, 8)))
            .rounding(Rounding::same(4.0))
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(pesan).size(11.0));
                    if ui.small_button("Dismiss").clicked() {
                        state_ui.peringatan_blend_shape = None;
                    }
                });
            });
        ui.add_space(6.0);
    }

    ui.label(RichText::new("1D Sliders").size(11.0).strong());
    if ui
        .add_sized([ui.available_width() - 4.0, 24.0], egui::Button::new("+ 1D (2pt: 0..1)"))
        .clicked()
    {
        let nama = if state_ui.nama_param_blend_baru.trim().is_empty() {
            format!("Param {}", proyek.daftar_blend_shape.len() + 1)
        } else {
            state_ui.nama_param_blend_baru.trim().to_string()
        };
        match target_sel_untuk_param_baru(proyek, false) {
            Err(pesan) => peringatan_blend(state_ui, pesan),
            Ok(id_sel) if nama_parameter_sudah_dipakai(
                &proyek.daftar_blend_shape,
                &nama,
                TipeParameterBlendShape::SatuDimensi,
            ) => {
                peringatan_blend(state_ui, format!("Parameter '{nama}' already exists as a 1D parameter. Choose another name — nothing was added."));
            }
            Ok(id_sel) => {
                let id = proyek.tambah_parameter_blend_shape_1d(&nama, 0.0, 1.0, 0.0);
                if let Some(p) = proyek
                    .daftar_blend_shape
                    .iter_mut()
                    .find(|p| p.id_unik == id)
                {
                    p.titik_key_1d = vec![0.0, 1.0];
                }
                daftarkan_param_ke_sel(proyek, &id_sel, &id);
                state_ui.peringatan_blend_shape = None;
                state_ui.blend_shape_terpilih = Some(id.clone());
                state_ui.nama_param_blend_baru.clear();
                state_ui.tambah_log("BLEND", format!("Created 1D (2pt) parameter '{}'", id));
            }
        }
    }

    if ui
        .add_sized([ui.available_width() - 4.0, 24.0], egui::Button::new("+ 1D (3pt: -1..1)"))
        .clicked()
    {
        let nama = if state_ui.nama_param_blend_baru.trim().is_empty() {
            format!("Param {}", proyek.daftar_blend_shape.len() + 1)
        } else {
            state_ui.nama_param_blend_baru.trim().to_string()
        };
        match target_sel_untuk_param_baru(proyek, false) {
            Err(pesan) => peringatan_blend(state_ui, pesan),
            Ok(id_sel) if nama_parameter_sudah_dipakai(
                &proyek.daftar_blend_shape,
                &nama,
                TipeParameterBlendShape::SatuDimensi,
            ) => {
                peringatan_blend(state_ui, format!("Parameter '{nama}' already exists as a 1D parameter. Choose another name — nothing was added."));
            }
            Ok(id_sel) => {
                let id = proyek.tambah_parameter_blend_shape_1d(&nama, -1.0, 1.0, 0.0);
                if let Some(p) = proyek
                    .daftar_blend_shape
                    .iter_mut()
                    .find(|p| p.id_unik == id)
                {
                    p.titik_key_1d = vec![-1.0, 0.0, 1.0];
                }
                daftarkan_param_ke_sel(proyek, &id_sel, &id);
                state_ui.peringatan_blend_shape = None;
                state_ui.blend_shape_terpilih = Some(id.clone());
                state_ui.nama_param_blend_baru.clear();
                state_ui.tambah_log("BLEND", format!("Created 1D (3pt) parameter '{}'", id));
            }
        }
    }

    ui.add_space(8.0);
    ui.label(RichText::new("2D Presets").size(11.0).strong());
    if ui
        .add_sized([ui.available_width() - 4.0, 24.0], egui::Button::new("+ Mouth AIUEO"))
        .on_hover_text("Create 3x3 2D Pad preset (I - NEUTRAL - U / E - A - O)")
        .clicked()
    {
        let nama = if state_ui.nama_param_blend_baru.trim().is_empty() {
            "Mouth AIUEO".to_string()
        } else {
            state_ui.nama_param_blend_baru.trim().to_string()
        };
        match target_sel_untuk_param_baru(proyek, true) {
            Err(pesan) => peringatan_blend(state_ui, pesan),
            Ok(id_sel) if nama_parameter_sudah_dipakai(
                &proyek.daftar_blend_shape,
                &nama,
                TipeParameterBlendShape::DuaDimensi,
            ) => {
                peringatan_blend(state_ui, format!("Parameter '{nama}' already exists as a 2D parameter. Choose another name or select that parameter instead — nothing was added."));
            }
            Ok(id_sel) => {
                let id = proyek.tambah_parameter_blend_shape_2d(&nama, 3, 3);
                daftarkan_param_ke_sel(proyek, &id_sel, &id);
                state_ui.peringatan_blend_shape = None;
                state_ui.blend_shape_terpilih = Some(id.clone());
                state_ui.nama_param_blend_baru.clear();
                state_ui.tambah_log("BLEND", format!("Created Mouth AIUEO parameter '{}'", id));
            }
        }
    }
}

fn gambar_bento_grid(
    ui: &mut egui::Ui,
    rect_grid: Rect,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    let mode_edit = proyek.layout_bento_blend_shape.mode_edit_grid;
    let daftar_sel = proyek.layout_bento_blend_shape.daftar_sel.clone();
    let sel_terpilih = proyek.layout_bento_blend_shape.sel_terpilih.clone();

    let dark_mode = ui.visuals().dark_mode;
    let bg_grid = if dark_mode {
        Color32::from_rgb(30, 32, 38)
    } else {
        Color32::from_rgb(236, 239, 244)
    };
    let bg_sel = if dark_mode {
        Color32::from_rgb(38, 41, 48)
    } else {
        Color32::from_rgb(252, 253, 255)
    };
    let border_sel_idle = if dark_mode {
        Color32::from_rgb(65, 70, 82)
    } else {
        Color32::from_rgb(203, 213, 225)
    };
    let teks_sekunder = if dark_mode {
        Color32::from_gray(155)
    } else {
        Color32::from_gray(100)
    };

    let painter = ui.painter();
    painter.rect_filled(rect_grid, Rounding::same(4.0), bg_grid);

    for sel in &daftar_sel {
        let cell_rect = Rect::from_min_max(
            Pos2::new(
                rect_grid.min.x + sel.x * rect_grid.width(),
                rect_grid.min.y + sel.y * rect_grid.height(),
            ),
            Pos2::new(
                rect_grid.min.x + (sel.x + sel.w) * rect_grid.width(),
                rect_grid.min.y + (sel.y + sel.h) * rect_grid.height(),
            ),
        )
        .shrink(2.0);

        let aktif = sel_terpilih.as_deref() == Some(sel.id.as_str());
        let border_color = if aktif && mode_edit {
            Color32::from_rgb(37, 99, 235)
        } else {
            border_sel_idle
        };
        let border_w = if aktif && mode_edit { 2.0_f32 } else { 1.0_f32 };

        ui.painter()
            .rect_filled(cell_rect, Rounding::same(4.0), bg_sel);
        ui.painter()
            .rect_stroke(cell_rect, Rounding::same(4.0), Stroke::new(border_w, border_color));

        let inner_rect = cell_rect.shrink(6.0);
        if inner_rect.width() < 20.0 || inner_rect.height() < 20.0 {
            continue;
        }

        let mut child_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT))
                .id_salt(format!("bento_cell_{}", sel.id)),
        );

        // Header kecil sel (badge + pengubah tipe isi saat Edit Grid Mode)
        child_ui.horizontal(|ui| {
            let badge = ui.add(
                egui::Button::new(
                    RichText::new(&sel.label)
                        .size(10.5)
                        .color(Color32::WHITE),
                )
                .fill(if aktif {
                    Color32::from_rgb(37, 99, 235)
                } else {
                    Color32::from_rgb(55, 62, 75)
                }),
            );
            if badge.clicked() {
                proyek.layout_bento_blend_shape.sel_terpilih = Some(sel.id.clone());
            }

            // Spec sheet ringkas selalu tampil: porsi ruang sel ini dari grid.
            ui.label(
                RichText::new(format!(
                    "{:.0}% x {:.0}%",
                    sel.w * 100.0,
                    sel.h * 100.0
                ))
                .size(10.0)
                .color(teks_sekunder),
            )
            .on_hover_text(format!(
                "Cell {} occupies {:.0}% of grid width x {:.0}% of grid height.",
                sel.label,
                sel.w * 100.0,
                sel.h * 100.0
            ));

            if mode_edit {
                let mut tipe_idx = match sel.isi {
                    IsiSelBento::DaftarParameter1D(_) => 0,
                    IsiSelBento::PadParameter2D(_) => 1,
                    IsiSelBento::InspectorBinding => 2,
                };
                egui::ComboBox::from_id_salt(format!("isi_sel_{}", sel.id))
                    .width(95.0)
                    .selected_text(match tipe_idx {
                        0 => "1D Sliders",
                        1 => "2D Pad",
                        _ => "Bindings",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut tipe_idx, 0, "1D Sliders");
                        ui.selectable_value(&mut tipe_idx, 1, "2D Pad");
                        ui.selectable_value(&mut tipe_idx, 2, "Bindings");
                    });
                if let Some(target_sel) = proyek
                    .layout_bento_blend_shape
                    .daftar_sel
                    .iter_mut()
                    .find(|s| s.id == sel.id)
                {
                    let cur_idx = match target_sel.isi {
                        IsiSelBento::DaftarParameter1D(_) => 0,
                        IsiSelBento::PadParameter2D(_) => 1,
                        IsiSelBento::InspectorBinding => 2,
                    };
                    if tipe_idx != cur_idx {
                        target_sel.isi = match tipe_idx {
                            0 => IsiSelBento::DaftarParameter1D(Vec::new()),
                            1 => IsiSelBento::PadParameter2D(None),
                            _ => IsiSelBento::InspectorBinding,
                        };
                    }
                }
            }
        });

        child_ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .id_salt(format!("scroll_sel_{}", sel.id))
            .auto_shrink([false, false])
            .show(&mut child_ui, |ui| match &sel.isi {
                IsiSelBento::DaftarParameter1D(_) => {
                    gambar_isi_1d_sliders(ui, proyek, state_ui, &sel.id);
                }
                IsiSelBento::PadParameter2D(opt_id) => {
                    gambar_isi_2d_pad(ui, &sel.id, opt_id.as_deref(), proyek, state_ui);
                }
                IsiSelBento::InspectorBinding => {
                    gambar_isi_inspector_binding(ui, proyek, state_ui);
                }
            });
    }

    // Interaksi Splitter Bento Grid hanya aktif pada Edit Grid Mode
    if mode_edit {
        tangani_splitter_bento(ui, rect_grid, proyek, state_ui);
    }
}

fn tangani_splitter_bento(
    ui: &mut egui::Ui,
    rect_grid: Rect,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    // Kumpulkan segmen splitter unik beserta rentang span-nya (y0..y1 untuk V, x0..x1 untuk H)
    // agar garis hanya muncul di perbatasan sel yang bertetangga (tidak tembus ke sel lain).
    let mut segmen_v: Vec<(f32, f32, f32)> = Vec::new(); // (x, y_min, y_max)
    let mut segmen_h: Vec<(f32, f32, f32)> = Vec::new(); // (y, x_min, x_max)
    for s in &proyek.layout_bento_blend_shape.daftar_sel {
        let rx = s.x + s.w;
        if rx > 0.01 && rx < 0.99 {
            if let Some(seg) = segmen_v.iter_mut().find(|v| (v.0 - rx).abs() < 0.008) {
                seg.1 = seg.1.min(s.y);
                seg.2 = seg.2.max(s.y + s.h);
            } else {
                segmen_v.push((rx, s.y, s.y + s.h));
            }
        }
        let by = s.y + s.h;
        if by > 0.01 && by < 0.99 {
            if let Some(seg) = segmen_h.iter_mut().find(|h| (h.0 - by).abs() < 0.008) {
                seg.1 = seg.1.min(s.x);
                seg.2 = seg.2.max(s.x + s.w);
            } else {
                segmen_h.push((by, s.x, s.x + s.w));
            }
        }
    }

    let (pointer_pos, primary_pressed, primary_down) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });

    if !primary_down {
        state_ui.bento_drag_splitter = None;
    }

    // Mulai drag splitter baru bila klik mengenai salah satu segmen V atau H
    if primary_pressed {
        if let Some(ptr) = pointer_pos {
            let mut terpilih_drag: Option<(bool, f32)> = None;
            for &(vx, y0, y1) in &segmen_v {
                let sx = rect_grid.min.x + vx * rect_grid.width();
                let sy0 = rect_grid.min.y + y0 * rect_grid.height();
                let sy1 = rect_grid.min.y + y1 * rect_grid.height();
                if (ptr.x - sx).abs() <= 7.0 && ptr.y >= sy0 - 4.0 && ptr.y <= sy1 + 4.0 {
                    terpilih_drag = Some((true, vx));
                    break;
                }
            }
            if terpilih_drag.is_none() {
                for &(hy, x0, x1) in &segmen_h {
                    let sy = rect_grid.min.y + hy * rect_grid.height();
                    let sx0 = rect_grid.min.x + x0 * rect_grid.width();
                    let sx1 = rect_grid.min.x + x1 * rect_grid.width();
                    if (ptr.y - sy).abs() <= 7.0 && ptr.x >= sx0 - 4.0 && ptr.x <= sx1 + 4.0 {
                        terpilih_drag = Some((false, hy));
                        break;
                    }
                }
            }
            state_ui.bento_drag_splitter = terpilih_drag;
        }
    }

    // Proses drag aktif (pakai pointer_pos langsung tanpa bergantung ID widget per-frame)
    if primary_down {
        if let (Some((vertikal, prev_val)), Some(ptr)) = (state_ui.bento_drag_splitter, pointer_pos) {
            if vertikal {
                let norm_x = ((ptr.x - rect_grid.min.x) / rect_grid.width().max(1.0)).clamp(0.05, 0.95);
                let hasil = proyek
                    .layout_bento_blend_shape
                    .geser_splitter_vertikal(prev_val, norm_x);
                state_ui.bento_drag_splitter = Some((true, hasil));
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            } else {
                let norm_y = ((ptr.y - rect_grid.min.y) / rect_grid.height().max(1.0)).clamp(0.05, 0.95);
                let hasil = proyek
                    .layout_bento_blend_shape
                    .geser_splitter_horizontal(prev_val, norm_y);
                state_ui.bento_drag_splitter = Some((false, hasil));
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
        }
    }

    // Gambar garis visual & cursor hover untuk semua segmen splitter
    for (vx, y0, y1) in segmen_v {
        let sx = rect_grid.min.x + vx * rect_grid.width();
        let sy0 = rect_grid.min.y + y0 * rect_grid.height();
        let sy1 = rect_grid.min.y + y1 * rect_grid.height();
        let hovered = pointer_pos
            .map(|p| (p.x - sx).abs() <= 7.0 && p.y >= sy0 - 4.0 && p.y <= sy1 + 4.0)
            .unwrap_or(false);
        let aktif_drag = matches!(state_ui.bento_drag_splitter, Some((true, v)) if (v - vx).abs() < 0.008);
        let warna = if hovered || aktif_drag {
            Color32::from_rgb(37, 99, 235)
        } else {
            Color32::from_rgba_unmultiplied(37, 99, 235, 110)
        };
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        ui.painter().line_segment(
            [Pos2::new(sx, sy0), Pos2::new(sx, sy1)],
            Stroke::new(2.5_f32, warna),
        );
    }

    for (hy, x0, x1) in segmen_h {
        let sy = rect_grid.min.y + hy * rect_grid.height();
        let sx0 = rect_grid.min.x + x0 * rect_grid.width();
        let sx1 = rect_grid.min.x + x1 * rect_grid.width();
        let hovered = pointer_pos
            .map(|p| (p.y - sy).abs() <= 7.0 && p.x >= sx0 - 4.0 && p.x <= sx1 + 4.0)
            .unwrap_or(false);
        let aktif_drag = matches!(state_ui.bento_drag_splitter, Some((false, h)) if (h - hy).abs() < 0.008);
        let warna = if hovered || aktif_drag {
            Color32::from_rgb(249, 115, 22)
        } else {
            Color32::from_rgba_unmultiplied(249, 115, 22, 110)
        };
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        ui.painter().line_segment(
            [Pos2::new(sx0, sy), Pos2::new(sx1, sy)],
            Stroke::new(2.5_f32, warna),
        );
    }
}

fn gambar_isi_1d_sliders(
    ui: &mut egui::Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    id_sel: &str,
) {
    // Scope per-sel: hanya parameter yang terdaftar di sel ini yang tampil
    // (parameter lama yang belum terdaftar muncul di sel 1D pertama).
    let daftar_1d: Vec<usize> = daftar_indeks_1d_untuk_sel(
        &proyek.layout_bento_blend_shape,
        &proyek.daftar_blend_shape,
        id_sel,
    );

    if daftar_1d.is_empty() {
        ui.label(
            RichText::new("No 1D parameters yet. Click '+ 1D Slider' above.")
                .size(11.0)
                .color(Color32::from_gray(150)),
        );
        return;
    }

    let mut perlu_evaluasi = false;
    let shift_aktif = ui.input(|i| i.modifiers.shift);
    for idx in daftar_1d {
        let p_id = proyek.daftar_blend_shape[idx].id_unik.clone();
        let p_nama = proyek.daftar_blend_shape[idx].nama.clone();
        let p_min = proyek.daftar_blend_shape[idx].rentang_x[0];
        let p_max = proyek.daftar_blend_shape[idx].rentang_x[1];
        let mut p_val = proyek.daftar_blend_shape[idx].nilai_x;
        let mut p_neutral = proyek.daftar_blend_shape[idx].default_x;
        let stops = proyek.daftar_blend_shape[idx].titik_key_1d.clone();
        let punya_bound = !proyek.daftar_blend_shape[idx].target_terikat.is_empty();
        let terpilih = state_ui.blend_shape_terpilih.as_deref() == Some(p_id.as_str());

        ui.horizontal_wrapped(|ui| {
            let teks_param = if terpilih {
                RichText::new(&p_nama).strong().color(Color32::WHITE)
            } else {
                RichText::new(&p_nama).strong()
            };
            if ui.selectable_label(terpilih, teks_param).clicked() {
                state_ui.blend_shape_terpilih = Some(p_id.clone());
            }
            ui.label(
                RichText::new(format!("{:.2}", p_val))
                    .monospace()
                    .size(11.0),
            );
            if ui.small_button("Key").on_hover_text("Add Keyframe to Dopesheet").clicked() {
                let frame = proyek.dopesheet.frame_saat_ini.round().max(0.0) as u32;
                proyek.dopesheet.tambah_atau_perbarui_keyframe(
                    &p_id,
                    "blend_x",
                    frame,
                    p_val,
                    TipeInterpolasi::Linear,
                );
                state_ui.tambah_log("KEY", format!("Keyframed '{}' = {:.2} @ f{}", p_id, p_val, frame));
            }

            ui.separator();
            ui.label(RichText::new("Neutral:").size(11.0));
            if ui
                .add(
                    egui::DragValue::new(&mut p_neutral)
                        .speed(0.02)
                        .range(p_min..=p_max),
                )
                .changed()
            {
                proyek.daftar_blend_shape[idx].default_x = p_neutral.clamp(p_min, p_max);
            }

            let is_2pt = stops.len() == 2;
            if ui.selectable_label(is_2pt, if is_2pt {
                RichText::new("2pt").size(10.5).color(Color32::WHITE)
            } else {
                RichText::new("2pt").size(10.5)
            }).clicked() && !is_2pt {
                let ada_pose_neg1 = proyek.daftar_blend_shape[idx]
                    .cari_pose(0, 0)
                    .map(|pose| pose.delta.jumlah_binding() > 0)
                    .unwrap_or(false);
                if ada_pose_neg1 {
                    state_ui.konfirmasi_ubah_2pt_param = Some(p_id.clone());
                } else {
                    ubah_1d_ke_2pt(&mut proyek.daftar_blend_shape[idx]);
                    p_val = proyek.daftar_blend_shape[idx].nilai_x;
                    perlu_evaluasi = true;
                }
            }
            let is_3pt = stops.len() == 3;
            if ui.selectable_label(is_3pt, if is_3pt {
                RichText::new("3pt").size(10.5).color(Color32::WHITE)
            } else {
                RichText::new("3pt").size(10.5)
            }).clicked() && !is_3pt {
                ubah_1d_ke_3pt(&mut proyek.daftar_blend_shape[idx]);
                p_val = proyek.daftar_blend_shape[idx].nilai_x;
                perlu_evaluasi = true;
            }
        });

        // Banner konfirmasi jika user mencoba ubah 3pt -> 2pt padahal ada pose di -1.0
        if state_ui.konfirmasi_ubah_2pt_param.as_deref() == Some(p_id.as_str()) {
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(234, 179, 8, 35))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(234, 179, 8)))
                .rounding(Rounding::same(4.0))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Warning: Pose recorded at -1.0 will be discarded when switching to 2pt (0..1).")
                                .size(11.0),
                        );
                        if ui.small_button("Confirm").clicked() {
                            ubah_1d_ke_2pt(&mut proyek.daftar_blend_shape[idx]);
                            p_val = proyek.daftar_blend_shape[idx].nilai_x;
                            state_ui.konfirmasi_ubah_2pt_param = None;
                            perlu_evaluasi = true;
                        }
                        if ui.small_button("Cancel").clicked() {
                            state_ui.konfirmasi_ubah_2pt_param = None;
                        }
                    });
                });
        }

        let stops = proyek.daftar_blend_shape[idx].titik_key_1d.clone();
        let p_min = proyek.daftar_blend_shape[idx].rentang_x[0];
        let p_max = proyek.daftar_blend_shape[idx].rentang_x[1];
        let p_neutral = proyek.daftar_blend_shape[idx].default_x;

        // Spec sheet per-parameter (tipe, rentang, stops, jumlah key & binding).
        {
            let (jml_key, jml_bound) = {
                let p = &proyek.daftar_blend_shape[idx];
                (p.daftar_key_pose.len(), p.target_terikat.len())
            };
            ui.label(
                RichText::new(format!(
                    "Spec: 1D {} • range {:.2}..{:.2} • stops {} • keys {} • bound targets {}",
                    if stops.len() == 2 { "2pt" } else { "3pt" },
                    p_min,
                    p_max,
                    stops.len(),
                    jml_key,
                    jml_bound
                ))
                .size(10.0)
                .color(Color32::from_gray(140)),
            );
        }

        // Slider custom bergaya Live2D/Blender dengan titik-titik key
        let avail_w = ui.available_width().max(120.0);
        let (track_rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, 20.0), Sense::click_and_drag());
        let pad_x = 8.0;
        let x0 = track_rect.min.x + pad_x;
        let x1 = track_rect.max.x - pad_x;
        let cy = track_rect.center().y;
        let span = (p_max - p_min).max(1e-6);

        let warna_trek = if ui.visuals().dark_mode {
            Color32::from_rgb(20, 22, 26)
        } else {
            Color32::from_rgb(100, 116, 139)
        };
        ui.painter().line_segment(
            [Pos2::new(x0, cy), Pos2::new(x1, cy)],
            Stroke::new(3.0_f32, warna_trek),
        );

        // Titik key stops:
        // - Hijau jika sudah punya pose terekam
        // - Kuning jika parameter punya Bound Target dan titik ini adalah titik Neutral
        // - Abu-abu jika belum ada pose
        for (k_idx, &stop_val) in stops.iter().enumerate() {
            let t = ((stop_val - p_min) / span).clamp(0.0, 1.0);
            let kx = x0 + (x1 - x0) * t;
            let punya_pose = proyek.daftar_blend_shape[idx]
                .cari_pose(k_idx, 0)
                .map(|pose| pose.delta.jumlah_binding() > 0)
                .unwrap_or(false);
            let adalah_neutral = (stop_val - p_neutral).abs() < 1e-3;
            let warna_titik = if punya_pose {
                Color32::from_rgb(34, 197, 94)
            } else if punya_bound && adalah_neutral {
                Color32::from_rgb(234, 179, 8)
            } else {
                Color32::from_rgb(100, 110, 125)
            };
            let dot_rect = Rect::from_center_size(Pos2::new(kx, cy), Vec2::splat(9.0));
            ui.painter().rect_filled(dot_rect, Rounding::same(1.0), warna_titik);
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if (pos.x - kx).abs() <= 7.0 {
                        p_val = stop_val;
                        state_ui.blend_shape_terpilih = Some(p_id.clone());
                        state_ui.blend_shape_key_aktif = Some((p_id.clone(), k_idx, 0));
                        perlu_evaluasi = true;
                    }
                }
            }
        }

        // Thumb nilai aktif
        let t_cur = ((p_val - p_min) / span).clamp(0.0, 1.0);
        let cur_x = x0 + (x1 - x0) * t_cur;
        ui.painter().circle_filled(
            Pos2::new(cur_x, cy),
            5.5,
            Color32::from_rgb(248, 250, 252),
        );
        ui.painter().circle_stroke(
            Pos2::new(cur_x, cy),
            5.5,
            Stroke::new(1.5, Color32::from_rgb(37, 99, 235)),
        );

        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
                let mut val_baru = p_min + span * t;
                if shift_aktif && !stops.is_empty() {
                    let mut terdekat = stops[0];
                    let mut jarak_min = (val_baru - terdekat).abs();
                    for &s in &stops {
                        let d = (val_baru - s).abs();
                        if d < jarak_min {
                            jarak_min = d;
                            terdekat = s;
                        }
                    }
                    val_baru = terdekat;
                }
                p_val = val_baru;
                state_ui.blend_shape_terpilih = Some(p_id.clone());
                perlu_evaluasi = true;
            }
        }

        proyek.daftar_blend_shape[idx].nilai_x = p_val;
        ui.add_space(4.0);
    }

    if perlu_evaluasi {
        proyek.terapkan_blend_shape();
    }
}

/// Mengubah parameter 1D dari 2pt (`[0.0, 1.0]`) ke 3pt (`[-1.0, 0.0, 1.0]`)
/// dengan menggeser indeks pose `0 -> 1` dan `1 -> 2` sehingga pose di `0..1` tetap di `0..1`.
fn ubah_1d_ke_3pt(p: &mut ParameterBlendShape) {
    p.rentang_x = [-1.0, 1.0];
    p.titik_key_1d = vec![-1.0, 0.0, 1.0];
    p.default_x = 0.0;
    p.nilai_x = p.nilai_x.clamp(-1.0, 1.0);
    for pose in &mut p.daftar_key_pose {
        if pose.indeks_y == 0 {
            pose.indeks_x = pose.indeks_x.saturating_add(1);
        }
    }
}

/// Mengubah parameter 1D dari 3pt (`[-1.0, 0.0, 1.0]`) ke 2pt (`[0.0, 1.0]`),
/// membuang pose di `-1.0` (indeks 0) dan menggeser indeks `1 -> 0`, `2 -> 1`.
fn ubah_1d_ke_2pt(p: &mut ParameterBlendShape) {
    p.rentang_x = [0.0, 1.0];
    p.titik_key_1d = vec![0.0, 1.0];
    p.default_x = 0.0;
    p.nilai_x = p.nilai_x.clamp(0.0, 1.0);
    p.daftar_key_pose.retain(|pose| !(pose.indeks_y == 0 && pose.indeks_x == 0));
    for pose in &mut p.daftar_key_pose {
        if pose.indeks_y == 0 && pose.indeks_x > 0 {
            pose.indeks_x -= 1;
        }
    }
}

fn gambar_isi_2d_pad(
    ui: &mut egui::Ui,
    id_sel: &str,
    id_param_sel: Option<&str>,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    // Tanpa fallback ke parameter 2D lain: sel kosong harus terlihat kosong,
    // bukan menampilkan parameter milik sel lain.
    let idx_param = id_param_sel.and_then(|id| {
        proyek
            .daftar_blend_shape
            .iter()
            .position(|p| p.id_unik == id && p.tipe == TipeParameterBlendShape::DuaDimensi)
    });

    let Some(idx) = idx_param else {
        ui.label(
            RichText::new("Empty 2D Pad cell. Select this cell, then click '+ Mouth AIUEO' in the Library.")
                .size(11.0)
                .color(Color32::from_gray(150)),
        );
        return;
    };

    let p_id = proyek.daftar_blend_shape[idx].id_unik.clone();
    let p_nama = proyek.daftar_blend_shape[idx].nama.clone();
    let k = proyek.daftar_blend_shape[idx].kolom_2d.max(2);
    let b = proyek.daftar_blend_shape[idx].baris_2d.max(2);
    let rx = proyek.daftar_blend_shape[idx].rentang_x;
    let ry = proyek.daftar_blend_shape[idx].rentang_y;
    let mut vx = proyek.daftar_blend_shape[idx].nilai_x;
    let mut vy = proyek.daftar_blend_shape[idx].nilai_y;
    let labels = proyek.daftar_blend_shape[idx].label_titik_2d.clone();

    ui.horizontal(|ui| {
        let terpilih = state_ui.blend_shape_terpilih.as_deref() == Some(p_id.as_str());
        let teks_param = if terpilih {
            RichText::new(&p_nama).strong().color(Color32::WHITE)
        } else {
            RichText::new(&p_nama).strong()
        };
        if ui.selectable_label(terpilih, teks_param).clicked() {
            state_ui.blend_shape_terpilih = Some(p_id.clone());
        }
        ui.label(
            RichText::new(format!("({:.2}, {:.2})", vx, vy))
                .monospace()
                .size(11.0),
        );
        if ui.small_button("Key XY").clicked() {
            let frame = proyek.dopesheet.frame_saat_ini.round().max(0.0) as u32;
            proyek.dopesheet.tambah_atau_perbarui_keyframe(
                &p_id,
                "blend_x",
                frame,
                vx,
                TipeInterpolasi::Linear,
            );
            proyek.dopesheet.tambah_atau_perbarui_keyframe(
                &p_id,
                "blend_y",
                frame,
                vy,
                TipeInterpolasi::Linear,
            );
            state_ui.tambah_log("KEY", format!("Keyframed 2D '{}' ({:.2}, {:.2}) @ f{}", p_id, vx, vy, frame));
        }
    });

    // Spec sheet: dimensi pad, rentang nilai, jumlah key/binding, dan porsi
    // ruang sel yang diisi penuh oleh pad ini.
    {
        let (label_sel, w_sel, h_sel) = proyek
            .layout_bento_blend_shape
            .daftar_sel
            .iter()
            .find(|s| s.id == id_sel)
            .map(|s| (s.label.clone(), s.w, s.h))
            .unwrap_or_default();
        let (jml_key, jml_bound) = {
            let p = &proyek.daftar_blend_shape[idx];
            (p.daftar_key_pose.len(), p.target_terikat.len())
        };
        ui.label(
            RichText::new(format!(
                "Spec: 2D Pad {}x{} • X {:.1}..{:.1} • Y {:.1}..{:.1} • keys {} • bound targets {} • fills cell {} ({:.0}% x {:.0}%)",
                k, b, rx[0], rx[1], ry[0], ry[1], jml_key, jml_bound, label_sel, w_sel * 100.0, h_sel * 100.0
            ))
            .size(10.0)
            .color(Color32::from_gray(140)),
        );
    }

    let avail = ui.available_size();
    let pad_w = avail.x.max(120.0);
    let pad_h = avail.y.max(110.0);
    let (rect_pad, resp) = ui.allocate_exact_size(Vec2::new(pad_w, pad_h), Sense::click_and_drag());
    let inner = rect_pad.shrink2(Vec2::new(22.0, 18.0));

    let warna_garis_pad = if ui.visuals().dark_mode {
        Color32::from_rgb(20, 22, 26)
    } else {
        Color32::from_rgb(71, 85, 105)
    };
    let warna_label_pad = if ui.visuals().dark_mode {
        Color32::from_gray(220)
    } else {
        Color32::from_rgb(30, 41, 59)
    };

    // Gambar garis grid
    for ix in 0..k {
        let tx = ix as f32 / (k - 1) as f32;
        let x = inner.min.x + inner.width() * tx;
        ui.painter().line_segment(
            [Pos2::new(x, inner.min.y), Pos2::new(x, inner.max.y)],
            Stroke::new(2.0_f32, warna_garis_pad),
        );
    }
    for iy in 0..b {
        let ty = iy as f32 / (b - 1) as f32;
        let y = inner.min.y + inner.height() * ty;
        ui.painter().line_segment(
            [Pos2::new(inner.min.x, y), Pos2::new(inner.max.x, y)],
            Stroke::new(2.0_f32, warna_garis_pad),
        );
    }

    let mut perlu_evaluasi = false;
    for iy in 0..b {
        for ix in 0..k {
            let tx = ix as f32 / (k - 1) as f32;
            let ty = iy as f32 / (b - 1) as f32;
            let pos_node = Pos2::new(
                inner.min.x + inner.width() * tx,
                inner.min.y + inner.height() * ty,
            );
            let punya_pose = proyek.daftar_blend_shape[idx]
                .cari_pose(ix, iy)
                .map(|pose| pose.delta.jumlah_binding() > 0)
                .unwrap_or(false);
            let key_aktif = state_ui
                .blend_shape_key_aktif
                .as_ref()
                .map(|(id, ax, ay)| id == &p_id && *ax == ix && *ay == iy)
                .unwrap_or(false);
            let warna = if key_aktif {
                Color32::from_rgb(59, 130, 246)
            } else if punya_pose {
                Color32::from_rgb(34, 197, 94)
            } else {
                Color32::from_rgb(80, 175, 100)
            };
            ui.painter().rect_filled(
                Rect::from_center_size(pos_node, Vec2::splat(9.0)),
                Rounding::same(1.0),
                warna,
            );

            let lbl_idx = iy * k + ix;
            if let Some(lbl) = labels.get(lbl_idx) {
                if !lbl.is_empty() {
                    let offset_y = if iy == 0 { -12.0 } else { 12.0 };
                    ui.painter().text(
                        Pos2::new(pos_node.x, pos_node.y + offset_y),
                        egui::Align2::CENTER_CENTER,
                        lbl,
                        egui::FontId::proportional(10.0),
                        warna_label_pad,
                    );
                }
            }

            if resp.clicked() {
                if let Some(ptr) = resp.interact_pointer_pos() {
                    if ptr.distance(pos_node) <= 10.0 {
                        let koord = proyek.daftar_blend_shape[idx].koordinat_titik_2d(ix, iy);
                        vx = koord[0];
                        vy = koord[1];
                        state_ui.blend_shape_terpilih = Some(p_id.clone());
                        state_ui.blend_shape_key_aktif = Some((p_id.clone(), ix, iy));
                        perlu_evaluasi = true;
                    }
                }
            }
        }
    }

    if resp.dragged() {
        if let Some(ptr) = resp.interact_pointer_pos() {
            let tx = ((ptr.x - inner.min.x) / inner.width().max(1.0)).clamp(0.0, 1.0);
            let ty = ((ptr.y - inner.min.y) / inner.height().max(1.0)).clamp(0.0, 1.0);
            vx = rx[0] + (rx[1] - rx[0]) * tx;
            vy = ry[0] + (ry[1] - ry[0]) * ty;
            state_ui.blend_shape_terpilih = Some(p_id.clone());
            perlu_evaluasi = true;
        }
    }

    // Cursor dot 2D aktif
    let span_x = (rx[1] - rx[0]).max(1e-6);
    let span_y = (ry[1] - ry[0]).max(1e-6);
    let cx = inner.min.x + inner.width() * ((vx - rx[0]) / span_x).clamp(0.0, 1.0);
    let cy = inner.min.y + inner.height() * ((vy - ry[0]) / span_y).clamp(0.0, 1.0);
    ui.painter()
        .circle_filled(Pos2::new(cx, cy), 6.0, Color32::from_rgb(239, 68, 68));
    ui.painter().circle_stroke(
        Pos2::new(cx, cy),
        6.0,
        Stroke::new(1.5, Color32::WHITE),
    );

    proyek.daftar_blend_shape[idx].nilai_x = vx;
    proyek.daftar_blend_shape[idx].nilai_y = vy;

    if perlu_evaluasi {
        proyek.terapkan_blend_shape();
    }
    let _ = id_sel;
}

fn gambar_isi_inspector_binding(
    ui: &mut egui::Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
) {
    let Some(id_param) = state_ui.blend_shape_terpilih.clone() else {
        ui.label("Select a parameter to inspect bindings, record keys, or configure Drivers.");
        return;
    };
    let Some(idx) = proyek
        .daftar_blend_shape
        .iter()
        .position(|p| p.id_unik == id_param)
    else {
        return;
    };

    let (ix_aktif, iy_aktif) = match &state_ui.blend_shape_key_aktif {
        Some((id, ix, iy)) if id == &id_param => (*ix, *iy),
        _ => (
            if proyek.daftar_blend_shape[idx].tipe == TipeParameterBlendShape::SatuDimensi {
                proyek.daftar_blend_shape[idx]
                    .titik_key_1d
                    .len()
                    .saturating_sub(1)
            } else {
                1
            },
            0,
        ),
    };

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "Active: {}  |  Key: ({}, {})",
                proyek.daftar_blend_shape[idx].nama, ix_aktif, iy_aktif
            ))
            .strong(),
        );

        if ui
            .button("Capture Current Pose to Key")
            .on_hover_text("Records delta from Original State (Layer, Vertices, Bone, Warp Deformer) into the active key")
            .clicked()
        {
            let mut param = proyek.daftar_blend_shape[idx].clone();
            let jumlah = rekam_pose_saat_ini_ke_parameter(
                &mut param,
                ix_aktif,
                iy_aktif,
                &proyek.folder_character,
                &proyek.peta_mesh,
                &proyek.daftar_bone,
                &proyek.daftar_warp_deformer,
            );
            proyek.daftar_blend_shape[idx] = param;
            state_ui.blend_shape_key_aktif = Some((id_param.clone(), ix_aktif, iy_aktif));
            state_ui.tambah_log(
                "BLEND",
                format!(
                    "Captured {} target deltas to '{}' key ({}, {})",
                    jumlah, id_param, ix_aktif, iy_aktif
                ),
            );
        }

        if ui.button("Reset to Neutral").clicked() {
            let def_x = proyek.daftar_blend_shape[idx].default_x;
            let def_y = proyek.daftar_blend_shape[idx].default_y;
            proyek.daftar_blend_shape[idx].nilai_x = def_x;
            proyek.daftar_blend_shape[idx].nilai_y = def_y;
            proyek.terapkan_blend_shape();
        }

        if ui
            .button("Reset to Original")
            .on_hover_text("Revert bound targets (or all modified objects) to Original State so you can capture a clean pose")
            .clicked()
        {
            let targets = proyek.daftar_blend_shape[idx].target_terikat.clone();
            if targets.is_empty() {
                let semua_id: Vec<String> = proyek.kumpulkan_semua_id().into_iter().collect();
                for id in semua_id {
                    proyek.kembalikan_ke_state_awal(&id);
                }
            } else {
                for id in targets {
                    proyek.kembalikan_ke_state_awal(&id);
                }
            }
            state_ui.tambah_log("BLEND", "Reset targets to Original State".to_string());
        }

        if ui
            .button(RichText::new("Delete Parameter").color(Color32::from_rgb(220, 38, 38)))
            .on_hover_text("Delete this Blend Shape parameter")
            .clicked()
        {
            proyek.daftar_blend_shape.remove(idx);
            for sel in &mut proyek.layout_bento_blend_shape.daftar_sel {
                match &mut sel.isi {
                    IsiSelBento::PadParameter2D(opt) => {
                        if opt.as_deref() == Some(id_param.as_str()) {
                            *opt = None;
                        }
                    }
                    IsiSelBento::DaftarParameter1D(ids) => {
                        ids.retain(|x| x != &id_param);
                    }
                    IsiSelBento::InspectorBinding => {}
                }
            }
            state_ui.blend_shape_terpilih = proyek
                .daftar_blend_shape
                .first()
                .map(|p| p.id_unik.clone());
            state_ui.blend_shape_key_aktif = None;
            state_ui.konfirmasi_ubah_2pt_param = None;
            proyek.terapkan_blend_shape();
            state_ui.tambah_log("BLEND", format!("Deleted parameter '{}'", id_param));
            return;
        }
    });

    ui.separator();

    // Binding Target Eksplisit (Layer / Mesh / Bone / Warp Deformer terpilih di Hierarchy)
    ui.horizontal_wrapped(|ui| {
        ui.label("Bound Targets:");
        if let Some(id_sel) = proyek.id_terpilih.clone() {
            let sudah = proyek.daftar_blend_shape[idx]
                .target_terikat
                .contains(&id_sel);
            if !sudah {
                if ui.button(format!("+ Bind '{}'", id_sel)).clicked() {
                    proyek.daftar_blend_shape[idx]
                        .target_terikat
                        .push(id_sel);
                }
            } else if ui.button(format!("Unbind '{}'", id_sel)).clicked() {
                let param = &mut proyek.daftar_blend_shape[idx];
                param.target_terikat.retain(|x| x != &id_sel);
                for pose in &mut param.daftar_key_pose {
                    pose.delta.delta_layer.remove(&id_sel);
                    pose.delta.delta_vertex_mesh.remove(&id_sel);
                    pose.delta.delta_bone.remove(&id_sel);
                    pose.delta.delta_warp.remove(&id_sel);
                }
                proyek.terapkan_blend_shape();
                state_ui.tambah_log("BLEND", format!("Unbound '{}' from '{}'", id_sel, id_param));
            }
        } else {
            ui.label(
                RichText::new("(empty = auto-capture all modified targets)")
                    .size(11.0)
                    .color(Color32::from_gray(150)),
            );
        }
    });

    if !proyek.daftar_blend_shape[idx].target_terikat.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for t in &proyek.daftar_blend_shape[idx].target_terikat {
                ui.label(
                    RichText::new(format!("[{}]", t))
                        .size(11.0)
                        .color(Color32::from_rgb(147, 197, 253)),
                );
            }
        });
    }

    ui.separator();

    // Driver Section (Blender-style)
    let mut punya_driver = proyek.daftar_blend_shape[idx].driver.is_some();
    if ui.checkbox(&mut punya_driver, "Enable Driver (Blender-Style)").changed() {
        if punya_driver {
            proyek.daftar_blend_shape[idx].driver = Some(DriverParameter::default());
        } else {
            proyek.daftar_blend_shape[idx].driver = None;
        }
    }

    let daftar_sumber: Vec<ParameterBlendShape> = proyek
        .daftar_blend_shape
        .iter()
        .filter(|p| p.id_unik != id_param)
        .cloned()
        .collect();

    if let Some(ref mut drv) = proyek.daftar_blend_shape[idx].driver {
        let mut berubah = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Source:");
            egui::ComboBox::from_id_salt("driver_source_param")
                .selected_text(if drv.id_parameter_sumber.is_empty() {
                    "Select..."
                } else {
                    &drv.id_parameter_sumber
                })
                .show_ui(ui, |ui| {
                    for s in &daftar_sumber {
                        if ui
                            .selectable_value(
                                &mut drv.id_parameter_sumber,
                                s.id_unik.clone(),
                                &s.nama,
                            )
                            .changed()
                        {
                            berubah = true;
                        }
                    }
                });

            if ui
                .selectable_label(drv.sumbu_sumber == SumbuDriver::X, "X")
                .clicked()
            {
                drv.sumbu_sumber = SumbuDriver::X;
                berubah = true;
            }
            if ui
                .selectable_label(drv.sumbu_sumber == SumbuDriver::Y, "Y")
                .clicked()
            {
                drv.sumbu_sumber = SumbuDriver::Y;
                berubah = true;
            }

            ui.label("Mult:");
            if ui
                .add(egui::DragValue::new(&mut drv.pengali).speed(0.05))
                .changed()
            {
                berubah = true;
            }
            ui.label("Offset:");
            if ui
                .add(egui::DragValue::new(&mut drv.offset).speed(0.05))
                .changed()
            {
                berubah = true;
            }
            egui::ComboBox::from_id_salt("driver_curve")
                .width(85.0)
                .selected_text(match drv.kurva {
                    KurvaDriver::Linear => "Linear",
                    KurvaDriver::EaseInOut => "EaseInOut",
                    KurvaDriver::Clamp01 => "Clamp 0..1",
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut drv.kurva, KurvaDriver::Linear, "Linear")
                        .changed()
                    {
                        berubah = true;
                    }
                    if ui
                        .selectable_value(&mut drv.kurva, KurvaDriver::EaseInOut, "EaseInOut")
                        .changed()
                    {
                        berubah = true;
                    }
                    if ui
                        .selectable_value(&mut drv.kurva, KurvaDriver::Clamp01, "Clamp 0..1")
                        .changed()
                    {
                        berubah = true;
                    }
                });
        });
        if berubah {
            proyek.terapkan_blend_shape();
        }
    }
}
