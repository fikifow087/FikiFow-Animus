//! Dialog UI **Manual Keyform** (terinspirasi dialog *Edit keyform* Live2D Cubism).

use crate::model::{
    bulatkan_nilai_keyform, format_nilai_keyform, hapus_semua_key, hapus_titik_di_indeks,
    hitung_pose_terhapus_saat_terapkan, nilai_dari_x_layar, normalisasi_daftar_key, preset_2_key,
    preset_3_key, tambah_titik_key, terapkan_manual_keyform_ke_parameter, x_layar_dari_nilai,
    ManualKeyformDialog, ProyekAnimus, RiwayatAksi, TOL_DUPLIKAT_KEYFORM,
};
use crate::ui::StateAntarmuka;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};

/// Hasil interaksi dialog Manual Keyform per frame.
pub enum HasilDialogManualKeyform {
    TetapTerbuka,
    Batal,
    TerapkanBaru {
        nama: String,
        id_sel_tujuan: String,
        batas_min: f32,
        batas_max: f32,
        nilai_neutral: f32,
        titik_key: Vec<f32>,
    },
    TerapkanEdit {
        id_parameter: String,
        titik_key: Vec<f32>,
    },
}

/// Merender dialog **Manual Keyform** jika `state_ui.dialog_manual_keyform` sedang `Some`.
pub fn gambar_dialog_manual_keyform(
    ctx: &egui::Context,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    riwayat: &mut RiwayatAksi,
) -> Option<HasilDialogManualKeyform> {
    let mut hasil_akhir = None;
    let mut dialog = state_ui.dialog_manual_keyform.take()?;

    let judul = if dialog.mode_buat_baru {
        format!("Manual Keyform - New ({})", dialog.nama_parameter)
    } else {
        format!("Manual Keyform - {}", dialog.nama_parameter)
    };

    let mut terbuka = true;
    let mut sedang_edit_cell = dialog.input_baris_edit.is_some();

    egui::Window::new(judul)
        .id(egui::Id::new("dialog_manual_keyform"))
        .open(&mut terbuka)
        .collapsible(false)
        .resizable(true)
        .default_size([460.0, 380.0])
        .min_width(380.0)
        .min_height(320.0)
        .max_height(520.0)
        .show(ctx, |ui| {
            let dark_mode = ui.visuals().dark_mode;
            let warna_bg_ruler = if dark_mode {
                Color32::from_rgb(38, 41, 48)
            } else {
                Color32::WHITE
            };
            let warna_teks = if dark_mode {
                Color32::from_gray(230)
            } else {
                Color32::from_rgb(30, 35, 45)
            };
            let warna_border = if dark_mode {
                Color32::from_rgb(72, 78, 90)
            } else {
                Color32::from_rgb(200, 206, 216)
            };
            let warna_dot_key = Color32::from_rgb(235, 86, 118); // merah muda/merah khas Live2D

            // Input nama opsional saat mode buat baru dari Shape Parameter Library
            if dialog.mode_buat_baru {
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.nama_parameter)
                            .desired_width(180.0)
                            .hint_text("Parameter name..."),
                    );
                    ui.label("Min:");
                    ui.add(egui::DragValue::new(&mut dialog.batas_min).speed(0.05));
                    ui.label("Max:");
                    ui.add(egui::DragValue::new(&mut dialog.batas_max).speed(0.05));
                    if dialog.batas_max <= dialog.batas_min + 0.01 {
                        dialog.batas_max = dialog.batas_min + 0.1;
                    }
                    dialog.nilai_neutral = dialog
                        .nilai_neutral
                        .clamp(dialog.batas_min, dialog.batas_max);
                });
                ui.add_space(4.0);
            }

            // ─── A. Bagian Atas: Penggaris / Scale Bar Interaktif ───
            egui::Frame::none()
                .fill(warna_bg_ruler)
                .stroke(Stroke::new(1.0_f32, warna_border))
                .rounding(Rounding::same(3.0))
                .inner_margin(Vec2::new(8.0, 6.0))
                .show(ui, |ui| {
                    gambar_penggaris_keyform(ui, &mut dialog, warna_teks, warna_dot_key);
                });

            ui.add_space(6.0);

            // ─── B. Bagian Tengah: Toolbar Aksi Cepat & Checkbox Snap ───
            ui.horizontal(|ui| {
                if tombol_ikon_toolbar(ui, IkonToolbarKeyform::Tambah2, "Add 2 Keyforms (min, max)")
                    .clicked()
                {
                    dialog.draft_nilai = preset_2_key(dialog.batas_min, dialog.batas_max);
                    dialog.indeks_baris_terpilih = None;
                    dialog.input_baris_edit = None;
                }
                if tombol_ikon_toolbar(
                    ui,
                    IkonToolbarKeyform::Tambah3,
                    "Add 3 Keyforms (min, neutral, max)",
                )
                .clicked()
                {
                    dialog.draft_nilai = preset_3_key(
                        dialog.batas_min,
                        dialog.nilai_neutral,
                        dialog.batas_max,
                    );
                    dialog.indeks_baris_terpilih = None;
                    dialog.input_baris_edit = None;
                }
                if tombol_ikon_toolbar(
                    ui,
                    IkonToolbarKeyform::HapusSemua,
                    "Delete All Keyforms",
                )
                .clicked()
                {
                    dialog.draft_nilai = hapus_semua_key();
                    dialog.indeks_baris_terpilih = None;
                    dialog.input_baris_edit = None;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut dialog.snap_ke_bulat, "Snap to Rounded Number");
                });
            });

            ui.add_space(4.0);

            // ─── C. Bagian Bawah: Tabel Daftar Keyform ("No" | "Value") ───
            let ada_hapus_pose = dialog.tampilkan_konfirmasi_hapus_pose;
            if ada_hapus_pose {
                let jumlah_hapus = proyek
                    .daftar_blend_shape
                    .iter()
                    .find(|p| p.id_unik == dialog.id_parameter)
                    .map(|p| hitung_pose_terhapus_saat_terapkan(p, &dialog.draft_nilai))
                    .unwrap_or(0);
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(234, 179, 8, 35))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(234, 179, 8)))
                    .rounding(Rounding::same(4.0))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Warning: {jumlah_hapus} recorded pose(s) will be discarded."
                                ))
                                .size(11.0),
                            );
                            if ui.small_button("Confirm Discard").clicked() {
                                hasil_akhir = Some(HasilDialogManualKeyform::TerapkanEdit {
                                    id_parameter: dialog.id_parameter.clone(),
                                    titik_key: dialog.draft_nilai.clone(),
                                });
                            }
                            if ui.small_button("Back").clicked() {
                                dialog.tampilkan_konfirmasi_hapus_pose = false;
                            }
                        });
                    });
                ui.add_space(4.0);
            }

            let tinggi_tabel = 180.0_f32;
            egui::Frame::none()
                .fill(warna_bg_ruler)
                .stroke(Stroke::new(1.0_f32, warna_border))
                .show(ui, |ui| {
                    // Header Tabel
                    let (rect_hdr, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                    let bg_hdr = if dark_mode {
                        Color32::from_rgb(48, 52, 60)
                    } else {
                        Color32::from_rgb(243, 245, 248)
                    };
                    ui.painter().rect_filled(rect_hdr, Rounding::ZERO, bg_hdr);
                    ui.painter().line_segment(
                        [
                            Pos2::new(rect_hdr.min.x, rect_hdr.max.y),
                            Pos2::new(rect_hdr.max.x, rect_hdr.max.y),
                        ],
                        Stroke::new(1.0_f32, warna_border),
                    );
                    let lebar_no = 48.0_f32;
                    ui.painter().line_segment(
                        [
                            Pos2::new(rect_hdr.min.x + lebar_no, rect_hdr.min.y),
                            Pos2::new(rect_hdr.min.x + lebar_no, rect_hdr.max.y),
                        ],
                        Stroke::new(1.0_f32, warna_border),
                    );
                    ui.painter().text(
                        Pos2::new(rect_hdr.min.x + lebar_no * 0.5, rect_hdr.center().y),
                        Align2::CENTER_CENTER,
                        "No",
                        FontId::proportional(12.0),
                        warna_teks,
                    );
                    ui.painter().text(
                        Pos2::new(rect_hdr.center().x, rect_hdr.center().y),
                        Align2::CENTER_CENTER,
                        "Value",
                        FontId::proportional(12.0),
                        warna_teks,
                    );

                    // Tombol ikon kecil di kanan header: Add Row (+) dan Delete Selected Row (-)
                    let rect_btn_del = Rect::from_center_size(
                        Pos2::new(rect_hdr.max.x - 16.0, rect_hdr.center().y),
                        Vec2::splat(18.0),
                    );
                    let rect_btn_add = Rect::from_center_size(
                        Pos2::new(rect_hdr.max.x - 38.0, rect_hdr.center().y),
                        Vec2::splat(18.0),
                    );

                    let resp_add = ui
                        .interact(
                            rect_btn_add,
                            ui.id().with("mk_add_row"),
                            Sense::click(),
                        )
                        .on_hover_text("Add Keyform Row");
                    gambar_ikon_add_row(ui.painter(), rect_btn_add.center());
                    if resp_add.clicked() {
                        let default_val = dialog
                            .nilai_hover_terakhir
                            .unwrap_or_else(|| {
                                if !dialog
                                    .draft_nilai
                                    .iter()
                                    .any(|&v| (v - 0.0).abs() < TOL_DUPLIKAT_KEYFORM)
                                    && 0.0 >= dialog.batas_min
                                    && 0.0 <= dialog.batas_max
                                {
                                    0.0
                                } else {
                                    bulatkan_nilai_keyform(
                                        (dialog.batas_min + dialog.batas_max) * 0.5,
                                        dialog.snap_ke_bulat,
                                    )
                                }
                            });
                        let mut kandidat = default_val;
                        if !tambah_titik_key(
                            &mut dialog.draft_nilai,
                            kandidat,
                            dialog.batas_min,
                            dialog.batas_max,
                        ) {
                            let step = if dialog.snap_ke_bulat { 0.1 } else { 0.01 };
                            for k in 1..25 {
                                let c1 = (default_val + step * k as f32)
                                    .clamp(dialog.batas_min, dialog.batas_max);
                                if tambah_titik_key(
                                    &mut dialog.draft_nilai,
                                    c1,
                                    dialog.batas_min,
                                    dialog.batas_max,
                                ) {
                                    kandidat = c1;
                                    break;
                                }
                                let c2 = (default_val - step * k as f32)
                                    .clamp(dialog.batas_min, dialog.batas_max);
                                if tambah_titik_key(
                                    &mut dialog.draft_nilai,
                                    c2,
                                    dialog.batas_min,
                                    dialog.batas_max,
                                ) {
                                    kandidat = c2;
                                    break;
                                }
                            }
                        }
                        if let Some(pos) = dialog
                            .draft_nilai
                            .iter()
                            .position(|&v| (v - kandidat).abs() < TOL_DUPLIKAT_KEYFORM)
                        {
                            dialog.indeks_baris_terpilih = Some(pos);
                            dialog.input_baris_edit = Some((pos, format_nilai_keyform(kandidat)));
                        }
                    }

                    let bisa_hapus = dialog.indeks_baris_terpilih.is_some();
                    let resp_del = ui
                        .interact(
                            rect_btn_del,
                            ui.id().with("mk_del_row"),
                            if bisa_hapus { Sense::click() } else { Sense::hover() },
                        )
                        .on_hover_text("Delete Selected Keyform Row");
                    gambar_ikon_del_row(ui.painter(), rect_btn_del.center(), bisa_hapus);
                    if bisa_hapus && resp_del.clicked() {
                        if let Some(idx) = dialog.indeks_baris_terpilih {
                            hapus_titik_di_indeks(&mut dialog.draft_nilai, idx);
                            dialog.indeks_baris_terpilih = None;
                            dialog.input_baris_edit = None;
                        }
                    }

                    // Isi tabel scrollable
                    egui::ScrollArea::vertical()
                        .id_salt("scroll_tabel_manual_keyform")
                        .max_height(tinggi_tabel)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let jumlah = dialog.draft_nilai.len();
                            let mut commit_edit: Option<(usize, String)> = None;
                            for idx in 0..jumlah {
                                let nilai = dialog.draft_nilai[idx];
                                let terpilih = dialog.indeks_baris_terpilih == Some(idx);
                                let bg_baris = if terpilih {
                                    Color32::from_rgba_unmultiplied(37, 99, 235, 45)
                                } else if idx % 2 == 1 {
                                    if dark_mode {
                                        Color32::from_rgb(42, 46, 54)
                                    } else {
                                        Color32::from_rgb(249, 250, 252)
                                    }
                                } else {
                                    Color32::TRANSPARENT
                                };

                                let (rect_row, resp_row) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 22.0),
                                    Sense::click(),
                                );
                                ui.painter().rect_filled(rect_row, Rounding::ZERO, bg_baris);
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(rect_row.min.x, rect_row.max.y),
                                        Pos2::new(rect_row.max.x, rect_row.max.y),
                                    ],
                                    Stroke::new(0.5_f32, warna_border),
                                );
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(rect_row.min.x + lebar_no, rect_row.min.y),
                                        Pos2::new(rect_row.min.x + lebar_no, rect_row.max.y),
                                    ],
                                    Stroke::new(0.5_f32, warna_border),
                                );
                                ui.painter().text(
                                    Pos2::new(rect_row.min.x + lebar_no * 0.5, rect_row.center().y),
                                    Align2::CENTER_CENTER,
                                    format!("{}", idx + 1),
                                    FontId::proportional(11.5),
                                    warna_teks,
                                );

                                let rect_val = Rect::from_min_max(
                                    Pos2::new(rect_row.min.x + lebar_no + 2.0, rect_row.min.y + 1.0),
                                    Pos2::new(rect_row.max.x - 4.0, rect_row.max.y - 1.0),
                                );

                                let sedang_edit_baris_ini = matches!(
                                    dialog.input_baris_edit.as_ref(),
                                    Some((i, _)) if *i == idx
                                );
                                if sedang_edit_baris_ini {
                                    if let Some((_, ref mut buf)) = dialog.input_baris_edit {
                                        let resp_te = ui.put(
                                            rect_val,
                                            egui::TextEdit::singleline(buf)
                                                .horizontal_align(egui::Align::Center),
                                        );
                                        if resp_te.lost_focus()
                                            || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        {
                                            commit_edit = Some((idx, buf.clone()));
                                        }
                                    }
                                } else {
                                    ui.painter().text(
                                        rect_val.center(),
                                        Align2::CENTER_CENTER,
                                        format_nilai_keyform(nilai),
                                        FontId::monospace(11.5),
                                        warna_teks,
                                    );
                                    if resp_row.double_clicked() {
                                        dialog.indeks_baris_terpilih = Some(idx);
                                        dialog.input_baris_edit =
                                            Some((idx, format_nilai_keyform(nilai)));
                                    } else if resp_row.clicked() {
                                        if terpilih {
                                            dialog.input_baris_edit =
                                                Some((idx, format_nilai_keyform(nilai)));
                                        } else {
                                            dialog.indeks_baris_terpilih = Some(idx);
                                            dialog.input_baris_edit = None;
                                        }
                                    }
                                }
                            }

                            if let Some((idx_edit, teks)) = commit_edit {
                                dialog.input_baris_edit = None;
                                if let Ok(v) = teks.trim().parse::<f32>() {
                                    let clamped = v.clamp(dialog.batas_min, dialog.batas_max);
                                    if idx_edit < dialog.draft_nilai.len() {
                                        dialog.draft_nilai[idx_edit] = clamped;
                                        normalisasi_daftar_key(
                                            &mut dialog.draft_nilai,
                                            dialog.batas_min,
                                            dialog.batas_max,
                                        );
                                        dialog.indeks_baris_terpilih = dialog
                                            .draft_nilai
                                            .iter()
                                            .position(|&x| (x - clamped).abs() < TOL_DUPLIKAT_KEYFORM);
                                    }
                                }
                            }
                        });
                });

            ui.add_space(8.0);

            // ─── D. Footer Tombol: OK / Create (biru) & Cancel ───
            sedang_edit_cell = dialog.input_baris_edit.is_some();
            ui.horizontal(|ui| {
                let lebar_grup = 172.0_f32;
                let pad_kiri = ((ui.available_width() - lebar_grup) * 0.5).max(0.0);
                ui.add_space(pad_kiri);

                let label_ok = if dialog.mode_buat_baru {
                    "  Create  "
                } else {
                    "    OK    "
                };
                let btn_ok = ui.add(
                    egui::Button::new(RichText::new(label_ok).strong().color(Color32::WHITE))
                        .fill(Color32::from_rgb(37, 99, 235))
                        .min_size(Vec2::new(80.0, 26.0)),
                );
                let btn_cancel =
                    ui.add(egui::Button::new("  Cancel  ").min_size(Vec2::new(80.0, 26.0)));

                let tekan_enter =
                    !sedang_edit_cell && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let tekan_esc = ui.input(|i| i.key_pressed(egui::Key::Escape));

                if btn_ok.clicked() || tekan_enter {
                    if dialog.mode_buat_baru {
                        let nama = if dialog.nama_parameter.trim().is_empty() {
                            format!("Param {}", proyek.daftar_blend_shape.len() + 1)
                        } else {
                            dialog.nama_parameter.trim().to_string()
                        };
                        hasil_akhir = Some(HasilDialogManualKeyform::TerapkanBaru {
                            nama,
                            id_sel_tujuan: dialog.id_sel_tujuan.clone().unwrap_or_default(),
                            batas_min: dialog.batas_min,
                            batas_max: dialog.batas_max,
                            nilai_neutral: dialog.nilai_neutral,
                            titik_key: dialog.draft_nilai.clone(),
                        });
                    } else {
                        let jumlah_hapus = proyek
                            .daftar_blend_shape
                            .iter()
                            .find(|p| p.id_unik == dialog.id_parameter)
                            .map(|p| hitung_pose_terhapus_saat_terapkan(p, &dialog.draft_nilai))
                            .unwrap_or(0);
                        if jumlah_hapus > 0 && !dialog.tampilkan_konfirmasi_hapus_pose {
                            dialog.tampilkan_konfirmasi_hapus_pose = true;
                        } else {
                            hasil_akhir = Some(HasilDialogManualKeyform::TerapkanEdit {
                                id_parameter: dialog.id_parameter.clone(),
                                titik_key: dialog.draft_nilai.clone(),
                            });
                        }
                    }
                } else if btn_cancel.clicked() || tekan_esc {
                    hasil_akhir = Some(HasilDialogManualKeyform::Batal);
                }
            });
        });

    if !terbuka {
        hasil_akhir = Some(HasilDialogManualKeyform::Batal);
    }

    match &hasil_akhir {
        Some(HasilDialogManualKeyform::Batal) => {
            state_ui.dialog_manual_keyform = None;
        }
        Some(HasilDialogManualKeyform::TerapkanEdit {
            id_parameter,
            titik_key,
        }) => {
            riwayat.catat_undo_sebelum_aksi(proyek, "manual keyform");
            if let Some(param) = proyek
                .daftar_blend_shape
                .iter_mut()
                .find(|p| p.id_unik == *id_parameter)
            {
                let (dipertahankan, terhapus) =
                    terapkan_manual_keyform_ke_parameter(param, titik_key);
                state_ui.tambah_log(
                    "BLEND",
                    format!(
                        "Manual Keyform applied to '{}' ({} keys, {} poses kept, {} discarded)",
                        id_parameter,
                        titik_key.len(),
                        dipertahankan,
                        terhapus
                    ),
                );
            }
            proyek.terapkan_blend_shape();
            state_ui.dialog_manual_keyform = None;
        }
        Some(HasilDialogManualKeyform::TerapkanBaru { .. }) => {
            // Pembuatan parameter & pendaftaran ke sel Bento ditangani pemanggil
            // (blend_shape_window.rs) agar akses helper `daftarkan_param_ke_sel` terpusat.
            state_ui.dialog_manual_keyform = None;
        }
        None | Some(HasilDialogManualKeyform::TetapTerbuka) => {
            state_ui.dialog_manual_keyform = Some(dialog);
        }
    }

    hasil_akhir
}

/// Menggambar penggaris interaktif lengkap dengan tick marks, hover marker merah,
/// titik keyform merah muda/merah, serta interaksi klik/drag.
fn gambar_penggaris_keyform(
    ui: &mut egui::Ui,
    dialog: &mut ManualKeyformDialog,
    warna_teks: Color32,
    warna_dot_key: Color32,
) {
    let lebar = ui.available_width().max(220.0);
    let tinggi = 68.0_f32;
    let (rect_area, resp) = ui.allocate_exact_size(Vec2::new(lebar, tinggi), Sense::click_and_drag());
    let pad_x = 18.0_f32;
    let x_kiri = rect_area.min.x + pad_x;
    let x_kanan = rect_area.max.x - pad_x;
    let w_garis = (x_kanan - x_kiri).max(10.0);
    let y_sumbu = rect_area.min.y + 38.0;

    let min = dialog.batas_min;
    let max = dialog.batas_max;
    let span = (max - min).max(1e-6);

    // Garis sumbu horizontal
    ui.painter().line_segment(
        [Pos2::new(x_kiri, y_sumbu), Pos2::new(x_kanan, y_sumbu)],
        Stroke::new(1.2_f32, warna_teks),
    );

    // Tick marks proporsional (10 atau 20 pembagian agar rapi di segala rentang)
    let jumlah_sub = if span >= 1.5 { 20usize } else { 10usize };
    for i in 0..=jumlah_sub {
        let t = i as f32 / jumlah_sub as f32;
        let x = x_kiri + w_garis * t;
        let tinggi_tick = if i == 0 || i == jumlah_sub || (jumlah_sub == 20 && i == 10) {
            14.0_f32
        } else if i % 5 == 0 {
            9.0_f32
        } else {
            5.0_f32
        };
        ui.painter().line_segment(
            [Pos2::new(x, y_sumbu - tinggi_tick), Pos2::new(x, y_sumbu)],
            Stroke::new(1.0_f32, warna_teks),
        );
    }

    // Label angka permanen di bawah min, 0.0 (bila di dalam rentang), dan max
    let mut label_tetap: Vec<f32> = vec![min, max];
    if min < -TOL_DUPLIKAT_KEYFORM && max > TOL_DUPLIKAT_KEYFORM {
        label_tetap.push(0.0);
    }
    let mut x_label_terpakai: Vec<f32> = Vec::new();
    for v in &label_tetap {
        let x = x_layar_dari_nilai(*v, x_kiri, w_garis, min, max);
        ui.painter().text(
            Pos2::new(x, y_sumbu + 16.0),
            Align2::CENTER_CENTER,
            format_nilai_keyform(*v),
            FontId::proportional(11.0),
            warna_teks,
        );
        x_label_terpakai.push(x);
    }

    // Interaksi pointer (drag dot / klik dot hapus / klik area kosong tambah)
    let (ptr_pos, primary_pressed, primary_down) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });

    if !primary_down {
        dialog.indeks_drag = None;
    }

    if let Some(pos) = resp.hover_pos() {
        let val_hover = nilai_dari_x_layar(pos.x, x_kiri, w_garis, min, max, dialog.snap_ke_bulat);
        dialog.nilai_hover_terakhir = Some(val_hover);
        let x_hover = x_layar_dari_nilai(val_hover, x_kiri, w_garis, min, max);
        let warna_merah = Color32::from_rgb(220, 38, 38);
        ui.painter().line_segment(
            [Pos2::new(x_hover, y_sumbu - 15.0), Pos2::new(x_hover, y_sumbu)],
            Stroke::new(1.5_f32, warna_merah),
        );
        ui.painter().text(
            Pos2::new(x_hover, y_sumbu - 23.0),
            Align2::CENTER_CENTER,
            format_nilai_keyform(val_hover),
            FontId::proportional(11.0),
            warna_merah,
        );
    }

    // Hit-test titik yang ada
    if primary_pressed && resp.hovered() {
        if let Some(pos) = ptr_pos {
            let mut ketemu: Option<usize> = None;
            for (i, &v) in dialog.draft_nilai.iter().enumerate() {
                let dx = (pos.x - x_layar_dari_nilai(v, x_kiri, w_garis, min, max)).abs();
                let dy = (pos.y - y_sumbu).abs();
                if dx <= 8.0 && dy <= 10.0 {
                    ketemu = Some(i);
                    break;
                }
            }
            if let Some(i) = ketemu {
                dialog.indeks_drag = Some(i);
                dialog.indeks_baris_terpilih = Some(i);
            }
        }
    }

    // Drag dot memindahkan nilai secara real-time
    if resp.dragged() {
        if let (Some(idx_d), Some(pos)) = (dialog.indeks_drag, ptr_pos) {
            let v_baru =
                nilai_dari_x_layar(pos.x, x_kiri, w_garis, min, max, dialog.snap_ke_bulat);
            if idx_d < dialog.draft_nilai.len() {
                let tidak_tabrakan = dialog
                    .draft_nilai
                    .iter()
                    .enumerate()
                    .all(|(i, &x)| i == idx_d || (x - v_baru).abs() >= TOL_DUPLIKAT_KEYFORM);
                if tidak_tabrakan {
                    dialog.draft_nilai[idx_d] = v_baru;
                    dialog
                        .draft_nilai
                        .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if let Some(idx_baru) = dialog
                        .draft_nilai
                        .iter()
                        .position(|&x| (x - v_baru).abs() < TOL_DUPLIKAT_KEYFORM)
                    {
                        dialog.indeks_drag = Some(idx_baru);
                        dialog.indeks_baris_terpilih = Some(idx_baru);
                    }
                }
            }
        }
    }

    // Klik biasa: pada dot = hapus; pada area kosong = tambah
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let mut ketemu_hapus: Option<usize> = None;
            for (i, &v) in dialog.draft_nilai.iter().enumerate() {
                let dx = (pos.x - x_layar_dari_nilai(v, x_kiri, w_garis, min, max)).abs();
                let dy = (pos.y - y_sumbu).abs();
                if dx <= 8.0 && dy <= 10.0 {
                    ketemu_hapus = Some(i);
                    break;
                }
            }
            if let Some(idx) = ketemu_hapus {
                hapus_titik_di_indeks(&mut dialog.draft_nilai, idx);
                dialog.indeks_baris_terpilih = None;
                dialog.input_baris_edit = None;
            } else {
                let val_baru =
                    nilai_dari_x_layar(pos.x, x_kiri, w_garis, min, max, dialog.snap_ke_bulat);
                if tambah_titik_key(&mut dialog.draft_nilai, val_baru, min, max) {
                    dialog.indeks_baris_terpilih = dialog
                        .draft_nilai
                        .iter()
                        .position(|&x| (x - val_baru).abs() < TOL_DUPLIKAT_KEYFORM);
                }
            }
        }
    }

    // Gambar titik keyform merah muda/merah & label nilainya (tanpa bertumpuk dengan label tetap)
    for (i, &v) in dialog.draft_nilai.iter().enumerate() {
        let x = x_layar_dari_nilai(v, x_kiri, w_garis, min, max);
        let pusat = Pos2::new(x, y_sumbu);
        let terpilih = dialog.indeks_baris_terpilih == Some(i);
        ui.painter()
            .circle_filled(pusat, if terpilih { 6.0 } else { 5.0 }, warna_dot_key);
        if terpilih {
            ui.painter().circle_stroke(
                pusat,
                6.5,
                Stroke::new(1.5_f32, Color32::from_rgb(37, 99, 235)),
            );
        }

        let dekat_label_lain = x_label_terpakai.iter().any(|&lx| (lx - x).abs() < 26.0);
        if !dekat_label_lain {
            ui.painter().text(
                Pos2::new(x, y_sumbu + 16.0),
                Align2::CENTER_CENTER,
                format_nilai_keyform(v),
                FontId::proportional(10.5),
                warna_teks,
            );
            x_label_terpakai.push(x);
        }
    }
}

enum IkonToolbarKeyform {
    Tambah2,
    Tambah3,
    HapusSemua,
}

fn tombol_ikon_toolbar(
    ui: &mut egui::Ui,
    ikon: IkonToolbarKeyform,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 22.0), Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgba_unmultiplied(128, 128, 128, 40)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(3.0), bg);
    let p = ui.painter();
    let cy = rect.center().y;
    let hijau = Color32::from_rgb(34, 197, 94);
    let merah = Color32::from_rgb(220, 38, 38);
    let garis = if ui.visuals().dark_mode {
        Color32::from_gray(210)
    } else {
        Color32::from_gray(70)
    };

    match ikon {
        IkonToolbarKeyform::Tambah2 => {
            let x0 = rect.min.x + 5.0;
            let x1 = rect.max.x - 5.0;
            p.line_segment([Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy - 2.0)], Stroke::new(1.2_f32, garis));
            p.circle_filled(Pos2::new(x0, cy - 2.0), 2.5, hijau);
            p.circle_filled(Pos2::new(x1, cy - 2.0), 2.5, hijau);
            p.text(Pos2::new(x1 - 1.0, cy + 5.5), Align2::CENTER_CENTER, "+", FontId::proportional(10.0), garis);
        }
        IkonToolbarKeyform::Tambah3 => {
            let x0 = rect.min.x + 4.0;
            let xm = rect.center().x;
            let x1 = rect.max.x - 4.0;
            p.line_segment([Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy - 2.0)], Stroke::new(1.2_f32, garis));
            p.circle_filled(Pos2::new(x0, cy - 2.0), 2.2, hijau);
            p.circle_filled(Pos2::new(xm, cy - 2.0), 2.2, hijau);
            p.circle_filled(Pos2::new(x1, cy - 2.0), 2.2, hijau);
            p.text(Pos2::new(x1 - 1.0, cy + 5.5), Align2::CENTER_CENTER, "+", FontId::proportional(10.0), garis);
        }
        IkonToolbarKeyform::HapusSemua => {
            let x0 = rect.min.x + 5.0;
            let x1 = rect.max.x - 5.0;
            p.line_segment([Pos2::new(x0, cy - 2.0), Pos2::new(x1, cy - 2.0)], Stroke::new(2.5_f32, Color32::from_gray(145)));
            p.line_segment([Pos2::new(x0 + 1.0, cy + 4.0), Pos2::new(x1 - 1.0, cy - 7.0)], Stroke::new(1.5_f32, merah));
            p.text(Pos2::new(x1 - 1.0, cy + 5.5), Align2::CENTER_CENTER, "-", FontId::proportional(10.0), garis);
        }
    }
    resp.on_hover_text(tooltip)
}

fn gambar_ikon_add_row(p: &egui::Painter, c: Pos2) {
    p.circle_filled(Pos2::new(c.x - 2.0, c.y - 2.0), 3.0, Color32::from_rgb(34, 197, 94));
    p.text(Pos2::new(c.x + 4.5, c.y + 3.5), Align2::CENTER_CENTER, "+", FontId::proportional(11.0), Color32::from_gray(60));
}

fn gambar_ikon_del_row(p: &egui::Painter, c: Pos2, aktif: bool) {
    let warna_dot = if aktif { Color32::from_gray(120) } else { Color32::from_gray(180) };
    let warna_x = if aktif { Color32::from_rgb(220, 38, 38) } else { Color32::from_gray(190) };
    p.circle_filled(Pos2::new(c.x - 1.5, c.y - 1.5), 3.0, warna_dot);
    p.line_segment([Pos2::new(c.x - 6.0, c.y + 4.0), Pos2::new(c.x + 4.0, c.y - 6.0)], Stroke::new(1.4_f32, warna_x));
    p.text(Pos2::new(c.x + 4.5, c.y + 3.5), Align2::CENTER_CENTER, "-", FontId::proportional(11.0), warna_dot);
}
