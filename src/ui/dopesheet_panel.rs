use crate::model::{ProyekAnimus, TipeInterpolasi, TrackAnimasi};
use egui::{Color32, Pos2, RichText, Stroke, Ui};

/// Menggambar panel Dopesheet & kontrol playback di bagian bawah layar (hanya pada Animating Mode).
pub fn gambar_panel_dopesheet(ui: &mut Ui, proyek: &mut ProyekAnimus, dt: f32) {
    // Update pemutaran animasi jika sedang diputar
    if proyek.dopesheet.sedang_diputar {
        proyek.dopesheet.frame_saat_ini += dt * proyek.dopesheet.fps;
        if proyek.dopesheet.frame_saat_ini > proyek.dopesheet.total_frame as f32 {
            if proyek.dopesheet.ulangi_loop {
                proyek.dopesheet.frame_saat_ini = 0.0;
            } else {
                proyek.dopesheet.frame_saat_ini = proyek.dopesheet.total_frame as f32;
                proyek.dopesheet.sedang_diputar = false;
            }
        }

        // Terapkan evaluasi track ke Bone & Blend Shape Parameters
        let mut ada_blend_shape = false;
        for track in &proyek.dopesheet.daftar_track {
            if let Some(nilai) = track.evaluasi(proyek.dopesheet.frame_saat_ini) {
                if track.nama_properti == "blend_x" || track.nama_properti == "blend_y" {
                    if let Some(param) = proyek
                        .daftar_blend_shape
                        .iter_mut()
                        .find(|p| p.id_unik == track.id_target)
                    {
                        if track.nama_properti == "blend_x" {
                            param.nilai_x = nilai.clamp(param.rentang_x[0], param.rentang_x[1]);
                        } else {
                            param.nilai_y = nilai.clamp(param.rentang_y[0], param.rentang_y[1]);
                        }
                        ada_blend_shape = true;
                    }
                } else if let Some(bone) = proyek
                    .daftar_bone
                    .iter_mut()
                    .find(|b| b.id_unik == track.id_target)
                {
                    if track.nama_properti == "rotation" {
                        bone.rotasi_lokal_derajat = nilai;
                    }
                }
            }
        }
        if ada_blend_shape {
            proyek.terapkan_blend_shape();
        }
    }

    ui.horizontal(|ui| {
        ui.heading("Dopesheet");
        ui.separator();

        let label_play = if proyek.dopesheet.sedang_diputar {
            "⏸ Pause"
        } else {
            "▶ Play"
        };
        if ui.button(label_play).clicked() {
            proyek.dopesheet.sedang_diputar = !proyek.dopesheet.sedang_diputar;
        }
        if ui.button("⏹ Stop").clicked() {
            proyek.dopesheet.sedang_diputar = false;
            proyek.dopesheet.frame_saat_ini = 0.0;
        }
        ui.checkbox(&mut proyek.dopesheet.ulangi_loop, "Loop");

        ui.separator();
        ui.label("Frame:");
        ui.add(
            egui::DragValue::new(&mut proyek.dopesheet.frame_saat_ini)
                .range(0.0..=proyek.dopesheet.total_frame as f32),
        );
        ui.label(format!("/ {} ({} FPS)", proyek.dopesheet.total_frame, proyek.dopesheet.fps as i32));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("+ Keyframe Selected").clicked() {
                if let Some(ref id_terpilih) = proyek.id_terpilih {
                    let frame = proyek.dopesheet.frame_saat_ini.round() as u32;
                    let nilai = proyek
                        .daftar_bone
                        .iter()
                        .find(|b| &b.id_unik == id_terpilih)
                        .map(|b| b.rotasi_lokal_derajat)
                        .unwrap_or(0.0);

                    if let Some(track) = proyek
                        .dopesheet
                        .daftar_track
                        .iter_mut()
                        .find(|t| &t.id_target == id_terpilih && t.nama_properti == "rotation")
                    {
                        track.tambah_atau_perbarui_keyframe(frame, nilai, TipeInterpolasi::EaseInOut);
                    } else {
                        let mut track = TrackAnimasi {
                            id_target: id_terpilih.clone(),
                            nama_properti: "rotation".to_string(),
                            daftar_keyframe: Vec::new(),
                        };
                        track.tambah_atau_perbarui_keyframe(frame, nilai, TipeInterpolasi::EaseInOut);
                        proyek.dopesheet.daftar_track.push(track);
                    }
                }
            }
        });
    });

    ui.separator();

    // Scrubber Timeline + Track Keyframes
    let mut frame_slider = proyek.dopesheet.frame_saat_ini;
    if ui
        .add(
            egui::Slider::new(&mut frame_slider, 0.0..=proyek.dopesheet.total_frame as f32)
                .show_value(false),
        )
        .changed()
    {
        proyek.dopesheet.frame_saat_ini = frame_slider;
    }

    egui::ScrollArea::vertical().max_height(100.0).show(ui, |ui| {
        if proyek.dopesheet.daftar_track.is_empty() {
            ui.label(
                RichText::new("No keyframes yet. Select a Bone and click '+ Keyframe Selected'.")
                    .italics(),
            );
        } else {
            for track in &proyek.dopesheet.daftar_track {
                ui.horizontal(|ui| {
                    ui.label(format!("{} ({})", track.id_target, track.nama_properti));
                    let (rect, _) = ui.allocate_exact_size(
                        egui::Vec2::new(ui.available_width().max(120.0), 18.0),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 2.0, Color32::from_gray(30));
                    for kf in &track.daftar_keyframe {
                        let t = kf.frame as f32 / proyek.dopesheet.total_frame.max(1) as f32;
                        let x = rect.min.x + t * rect.width();
                        let y = rect.center().y;
                        painter.circle_filled(Pos2::new(x, y), 4.0, Color32::from_rgb(255, 200, 70));
                    }
                    let t_now = proyek.dopesheet.frame_saat_ini
                        / proyek.dopesheet.total_frame.max(1) as f32;
                    let x_now = rect.min.x + t_now * rect.width();
                    painter.line_segment(
                        [Pos2::new(x_now, rect.min.y), Pos2::new(x_now, rect.max.y)],
                        Stroke::new(1.5, Color32::from_rgb(90, 175, 255)),
                    );
                });
            }
        }
    });
}
