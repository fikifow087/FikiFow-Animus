use crate::model::{
    bangun_auto_mesh_dengan_mask, validasi_nama_unik, KategoriRoot, NodeHierarki, PosisiDropHierarki,
    ProyekAnimus, RiwayatAksi, TipeNode,
};

use crate::ui::StateAntarmuka;
use egui::{Color32, RichText, Sense, Ui};
use std::collections::{HashMap, HashSet};

/// Merah untuk 3 root folder bawaan sistem (Character / Bone / Warp Deformer) — immutable.
const WARNA_ROOT_SISTEM: Color32 = Color32::from_rgb(220, 60, 60);
/// Emas agak gelap (DarkGoldenrod) untuk folder biasa beserta labelnya.
const WARNA_FOLDER_EMAS: Color32 = Color32::from_rgb(184, 134, 11);
/// Lebar kolom panah buka/tutup. Selalu dialokasikan di setiap baris (termasuk
/// baris tanpa anak) supaya kolom mata, ikon, dan nama sejajar antar baris.
const LEBAR_KOLOM_PANAH: f32 = 18.0;

#[derive(Debug, Clone)]
enum AksiKonteksHierarki {
    TidakAda,
    KembalikanStateAwal(String),
    PerbaruiStateAwal(String),
    BuatAutoMesh(String),
    BuatBone(String),
    BuatBoneKosong,
    BuatWarpDeformer(String),
    HapusNode(String),
        PindahNode(String, String, PosisiDropHierarki),

}

/// Menggambar panel Hierarchy di sisi kiri (standar render dari atas ke bawah).
pub fn gambar_panel_hierarki(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
    riwayat: &mut RiwayatAksi,
) {
    ui.horizontal(|ui| {
        ui.heading("Hierarchy");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("+ Folder").on_hover_text("Create Folder inside Character").clicked() {
                state_ui.tampilkan_popup_folder_baru = !state_ui.tampilkan_popup_folder_baru;
            }
            if ui.small_button("+ Demo Layer").on_hover_text("Add sample Raster Layer for testing").clicked() {
                let id_terpakai = proyek.kumpulkan_semua_id();
                let mut idx = 1;
                let nama_baru = loop {
                    let k = format!("Layer {}", idx);
                    if validasi_nama_unik(&k, &id_terpakai) {
                        break k;
                    }
                    idx += 1;
                };
                let node = NodeHierarki::buat_node_baru(nama_baru.clone(), TipeNode::RasterLayer);
                proyek.folder_character.daftar_anak.insert(0, node);
                // Folder Character dibuka otomatis agar node baru terlihat (folder lain tetap tertutup).
                proyek.folder_character.terbuka_di_ui = true;
                proyek.id_terpilih = Some(nama_baru.clone());
                state_ui.tambah_log("HIERARCHY", format!("Added sample layer '{}'", nama_baru));
            }
        });
    });

    if state_ui.tampilkan_popup_folder_baru {
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut state_ui.nama_folder_baru);
            if ui.button("Create").clicked() {
                let kandidat = state_ui.nama_folder_baru.trim().to_string();
                let id_terpakai = proyek.kumpulkan_semua_id();
                if validasi_nama_unik(&kandidat, &id_terpakai) {
                    proyek
                        .folder_character
                        .daftar_anak
                        .insert(0, NodeHierarki::buat_node_baru(kandidat.clone(), TipeNode::Group));
                    // Folder Character dibuka otomatis agar folder baru terlihat.
                    proyek.folder_character.terbuka_di_ui = true;
                    state_ui.tambah_log("HIERARCHY", format!("Created folder '{}' in Character", kandidat));
                    state_ui.nama_folder_baru.clear();
                    state_ui.tampilkan_popup_folder_baru = false;
                } else {
                    state_ui.tambah_log("WARN", "Layer/Folder name must be unique and non-empty!");
                }
            }
        });
    }

    // Editor rename Bone (dibuka lewat context menu "Rename"). Prefix `B - ` dikunci.
    if state_ui.bone_rename_aktif_hierarki {
        if let Some(id_bone) = state_ui.bone_rename_target.clone() {
            let (prefix, _) = crate::model::pisahkan_prefix_bone(&id_bone);
            let mut terapkan = false;
            let mut batal = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Rename Bone:").strong());
                    if !prefix.is_empty() {
                        ui.label(RichText::new(prefix).strong());
                    }
                    let teks = ui.add(
                        egui::TextEdit::singleline(&mut state_ui.bone_rename_input)
                            .desired_width(150.0)
                            .hint_text("Bone name"),
                    );
                    if ui.button("Rename").clicked()
                        || (teks.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        terapkan = true;
                    }
                    if ui.button("Cancel").clicked() {
                        batal = true;
                    }
                });
            });
            if terapkan {
                let suffix = state_ui.bone_rename_input.trim().to_string();
                let kandidat = format!("{}{}", prefix, suffix);
                match proyek.ganti_nama_bone(&id_bone, &kandidat) {
                    Ok(()) => {
                        state_ui.tambah_log(
                            "BONE",
                            format!("Renamed '{}' to '{}'", id_bone, kandidat),
                        );
                        state_ui.bone_rename_target = Some(kandidat);
                        state_ui.bone_rename_input = suffix;
                        state_ui.bone_rename_aktif_hierarki = false;
                    }
                    Err(pesan) => {
                        state_ui.tambah_log("WARN", pesan);
                    }
                }
            }
            if batal {
                state_ui.batal_rename_bone();
            }
        } else {
            state_ui.bone_rename_aktif_hierarki = false;
        }
    }

    ui.separator();

    let mut aksi = AksiKonteksHierarki::TidakAda;
    let id_terpakai = proyek.kumpulkan_semua_id();

    // Info drag aktif untuk validasi drop target (kategori sumber + subtree sumber).
    let drag_sumber_id = state_ui.id_node_sedang_didrag.clone();
    let (kategori_sumber_drag, subtree_sumber, sumber_adalah_root): (
        Option<KategoriRoot>,
        std::collections::HashSet<String>,
        bool,
    ) = if let Some(ref id_s) = drag_sumber_id {
        let kat = if proyek.folder_character.berisi_id(id_s) {
            Some(KategoriRoot::Character)
        } else if proyek.folder_bone.berisi_id(id_s) {
            Some(KategoriRoot::Bone)
        } else if proyek.folder_warp_deformer.berisi_id(id_s) {
            Some(KategoriRoot::WarpDeformer)
        } else {
            None
        };
        let mut sub = std::collections::HashSet::new();
        if let Some(node_s) = proyek.cari_node(id_s) {
            node_s.kumpulkan_semua_id(&mut sub);
        }
        let adalah_root = proyek.folder_character.id_unik == *id_s
            || proyek.folder_bone.id_unik == *id_s
            || proyek.folder_warp_deformer.id_unik == *id_s;
        (kat, sub, adalah_root)
    } else {
        (None, std::collections::HashSet::new(), false)
    };
    // Reset target drop tiap frame; akan diisi ulang oleh baris yang di-hover.
    state_ui.target_drop_hierarki = None;

    // Peta layer -> layer sumber Spline Mesh Linker (untuk badge di Hierarchy).
    let mut link_map: HashMap<String, String> = HashMap::new();
    for (id, mesh) in &proyek.peta_mesh {
        if let Some(src) = &mesh.spline_mesh_linker_ke {
            link_map.insert(id.clone(), src.clone());
        }
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Character (Immutable Root Folder)
        gambar_root_folder(
            ui,
            &mut proyek.folder_character,
            KategoriRoot::Character,
            &mut proyek.id_terpilih,
            state_ui,
            &id_terpakai,
            &mut aksi,
            &link_map,
            drag_sumber_id.as_deref(),
            kategori_sumber_drag,
            &subtree_sumber,
            sumber_adalah_root,
        );

        ui.add_space(4.0);

        // 2. Bone (Immutable Root Folder — no sub-folders, drag/reorder allowed)
        gambar_root_folder(
            ui,
            &mut proyek.folder_bone,
            KategoriRoot::Bone,
            &mut proyek.id_terpilih,
            state_ui,
            &id_terpakai,
            &mut aksi,
            &link_map,
            drag_sumber_id.as_deref(),
            kategori_sumber_drag,
            &subtree_sumber,
            sumber_adalah_root,
        );

        ui.add_space(4.0);

        // 3. Warp Deformer (Immutable Root Folder — no sub-folders, drag/reorder allowed)
        gambar_root_folder(
            ui,
            &mut proyek.folder_warp_deformer,
            KategoriRoot::WarpDeformer,
            &mut proyek.id_terpilih,
            state_ui,
            &id_terpakai,
            &mut aksi,
            &link_map,
            drag_sumber_id.as_deref(),
            kategori_sumber_drag,
            &subtree_sumber,
            sumber_adalah_root,
        );
    });

    // Auto-scroll hanya sekali per seleksi dari Viewport.
    state_ui.id_baru_dipilih_viewport = None;

    // Ghost label mengikuti kursor saat drag hierarki aktif.
    if let Some(ref id_drag) = state_ui.id_node_sedang_didrag.clone() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let nama_ghost = id_drag.clone();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("hierarki_drag_ghost"),
            ));
            let galley = painter.layout_no_wrap(
                format!("  {}  ", nama_ghost),
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
            let rect = egui::Rect::from_min_size(
                pos + egui::vec2(14.0, 8.0),
                galley.size() + egui::vec2(8.0, 4.0),
            );
            painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(40, 80, 140, 220));
            painter.galley(rect.min + egui::vec2(4.0, 2.0), galley, Color32::WHITE);
        }
    }

    // Lepas drag: jika ada target drop hierarki yang valid, lakukan reorder.
    if ui.input(|i| i.pointer.any_released()) {
        if let (Some(src), Some((target, posisi))) = (
            state_ui.id_node_sedang_didrag.clone(),
            state_ui.target_drop_hierarki.clone(),
        ) {
            let mut proyek_clone = proyek.clone();
            if proyek_clone.pindahkan_node_hierarki(&src, &target, posisi) {
                riwayat.catat_undo_sebelum_aksi(proyek, "reorder hierarchy");
                let _ = proyek.pindahkan_node_hierarki(&src, &target, posisi);
            }
            state_ui.id_drag_hierarki = None;
            state_ui.id_node_sedang_didrag = None;
            state_ui.target_drop_hierarki = None;
        } else if state_ui.id_node_sedang_didrag.is_some() {
            // Tidak ada target hierarki valid; biarkan id_drag_hierarki untuk panel lain
            // (Clipping Mask / Bind) yang mungkin mengonsumsinya.
            state_ui.id_node_sedang_didrag = None;
            state_ui.target_drop_hierarki = None;
        }
    }

    // Eksekusi aksi konteks setelah UI selesai meminjam node
    match aksi {
        AksiKonteksHierarki::TidakAda => {}
        AksiKonteksHierarki::KembalikanStateAwal(id) => {
            proyek.kembalikan_ke_state_awal(&id);
            state_ui.tambah_log("STATE", format!("Reverted '{}' to Original State", id));
        }
        AksiKonteksHierarki::PerbaruiStateAwal(id) => {
            proyek.perbarui_sebagai_state_awal(&id);
            state_ui.tambah_log("STATE", format!("Updated '{}' as Original State", id));
        }
        AksiKonteksHierarki::BuatAutoMesh(id) => {
            if let Some(node) = proyek.folder_character.cari_node(&id) {
                let (w, h, mask_opt) = node
                    .data_gambar
                    .as_ref()
                    .map(|g| (g.lebar as f32, g.tinggi as f32, g.mask_alfa.as_deref()))
                    .unwrap_or((180.0, 180.0, None));
                // Hormati parameter Auto Mesh yang sedang dipakai layer ini
                // (default hanya bila layer belum pernah diatur di Inspector).
                let parameter = state_ui.parameter_auto_mesh_untuk(&id);
                let mesh = bangun_auto_mesh_dengan_mask(&id, w, h, &parameter, mask_opt);
                state_ui.tambah_log(
                    "MESH",
                    format!(
                        "Auto Mesh '{}': {} points, {} triangles",
                        id,
                        mesh.jumlah_titik(),
                        mesh.jumlah_segitiga()
                    ),
                );
                proyek.peta_mesh.insert(id, mesh);
            }
        }
        AksiKonteksHierarki::BuatBoneKosong => {
            let id_bone = proyek.buat_bone_kosong();
            state_ui.tambah_log("BONE", format!("Created '{}' in Bone", id_bone));
        }
        AksiKonteksHierarki::BuatBone(id) => {
            let pos = proyek
                .cari_node(&id)
                .map(|n| n.transformasi.posisi)
                .unwrap_or([0.0, 0.0]);
            let id_bone = proyek.tambah_bone_untuk_layer(&id, pos, 90.0);
            state_ui.tambah_log("BONE", format!("Created '{}'", id_bone));
        }
        AksiKonteksHierarki::BuatWarpDeformer(id) => {
            let (pos, w, h) = if let Some(n) = proyek.cari_node(&id) {
                let (gw, gh) = n
                    .data_gambar
                    .as_ref()
                    .map(|g| (g.lebar as f32, g.tinggi as f32))
                    .unwrap_or((200.0, 200.0));
                (n.transformasi.posisi, gw, gh)
            } else {
                ([0.0, 0.0], 200.0, 200.0)
            };
            let id_wd = proyek.tambah_warp_deformer_untuk_layer(&id, pos, w, h);
            state_ui.tambah_log("WARP", format!("Created '{}'", id_wd));
        }
        AksiKonteksHierarki::HapusNode(id) => {
            // Pin: data kurva + node Hierarchy diurus `hapus_node_hierarki`
            // (termasuk nomori ulang), jadi node tidak boleh dihapus lagi memakai
            // ID lama yang kini mungkin sudah dipakai pin sisa hasil renumber.
            proyek.hapus_node_hierarki(&id);
            state_ui.tambah_log("HIERARCHY", format!("Deleted '{}'", id));
        }
                AksiKonteksHierarki::PindahNode(sumber, target, posisi) => {
            let mut proyek_clone = proyek.clone();
            if proyek_clone.pindahkan_node_hierarki(&sumber, &target, posisi) {
                riwayat.catat_undo_sebelum_aksi(proyek, "reorder hierarchy");
                let _ = proyek.pindahkan_node_hierarki(&sumber, &target, posisi);
            }
        }

    }
}

fn gambar_root_folder(
    ui: &mut Ui,
    folder: &mut NodeHierarki,
    kategori: KategoriRoot,
    id_terpilih: &mut Option<String>,
    state_ui: &mut StateAntarmuka,
    _id_terpakai: &HashSet<String>,
    aksi: &mut AksiKonteksHierarki,
    link_map: &HashMap<String, String>,
    drag_sumber_id: Option<&str>,
    kategori_sumber_drag: Option<KategoriRoot>,
    subtree_sumber: &std::collections::HashSet<String>,
    sumber_adalah_root: bool,
) {
    // Warna merah untuk root folder sistem agar jelas tidak bisa dihapus.
    let label_root = format!("📁 {} ({})", kategori.nama_tampilan(), folder.daftar_anak.len());
    let respon = egui::CollapsingHeader::new(
        RichText::new(label_root)
            .strong()
            .color(WARNA_ROOT_SISTEM),
    )
    .id_salt(kategori)
    // Status buka/tutup disimpan di model (NodeHierarki::terbuka_di_ui) sehingga
    // bisa dipaksa tertutup setelah import PSD dan bertahan antar frame.
    .open(Some(folder.terbuka_di_ui))
    .show(ui, |ui| {
            let jumlah = folder.daftar_anak.len();
        // Precompute sibling ids so Move Up/Down can target adjacent nodes.
        let ids_saudara: Vec<String> = folder.daftar_anak.iter().map(|n| n.id_unik.clone()).collect();
        for idx in 0..jumlah {
            let id_sebelum = if idx > 0 { Some(ids_saudara[idx - 1].clone()) } else { None };
            let id_sesudah = if idx + 1 < jumlah { Some(ids_saudara[idx + 1].clone()) } else { None };
            gambar_item_node(
                ui,
                &mut folder.daftar_anak[idx],
                kategori,
                idx,
                jumlah,
                id_terpilih,
                state_ui,
                aksi,
                link_map,
                id_sebelum,
                id_sesudah,
                drag_sumber_id.as_deref(),
                kategori_sumber_drag,
                &subtree_sumber,
                sumber_adalah_root,
            );
        }
    });


        // Context menu Folder `Bone` → `Create Empty Bone`.
    if kategori == KategoriRoot::Bone {
        respon.header_response.clone().context_menu(|ui| {
            if ui.button("Create Empty Bone").clicked() {
                *aksi = AksiKonteksHierarki::BuatBoneKosong;
                ui.close_menu();
            }
        });
    }

    // `.open(Some(..))` memaksa state tiap frame, jadi sinkronkan klik header ke model.
    if respon.header_response.clicked() {
        folder.terbuka_di_ui = !folder.terbuka_di_ui;
    }

    // Drop ke dalam root folder (saat drag aktif).
    if let Some(src_id) = drag_sumber_id {
        if !sumber_adalah_root && kategori_sumber_drag == Some(kategori) && src_id != folder.id_unik.as_str() {
            let header_rect = respon.header_response.rect;
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                if header_rect.contains(pos) && !subtree_sumber.contains(&folder.id_unik) {
                    state_ui.target_drop_hierarki =
                        Some((folder.id_unik.clone(), PosisiDropHierarki::KeDalamFolder));
                    let painter = ui.painter();
                    painter.rect_stroke(
                        header_rect.shrink(1.0),
                        4.0,
                        egui::Stroke::new(2.0, Color32::from_rgb(60, 140, 255)),
                    );
                }
            }
        }
    }
}


#[allow(clippy::too_many_arguments)]
fn gambar_item_node(
    ui: &mut Ui,
    node: &mut NodeHierarki,
    kategori: KategoriRoot,
    indeks: usize,
    _total_saudara: usize,
    id_terpilih: &mut Option<String>,
    state_ui: &mut StateAntarmuka,
    aksi: &mut AksiKonteksHierarki,
    link_map: &HashMap<String, String>,
    id_sebelum: Option<String>,
    id_sesudah: Option<String>,
    drag_sumber_id: Option<&str>,
    kategori_sumber_drag: Option<KategoriRoot>,
    subtree_sumber: &std::collections::HashSet<String>,
    sumber_adalah_root: bool,
) {
    let ikon = match node.tipe {
        TipeNode::Group => "📂",
        TipeNode::RasterLayer => "🖼",
        TipeNode::Bone => "🦴",
        TipeNode::WarpDeformer => "🕸",
        TipeNode::SplineDeformerPin => "📍",
        TipeNode::FolderRoot(_) => "📁",
    };

    // Folder Group & Bone yang punya child bisa dilipat (rantai parent-child Bone).
    // Node lain dengan anak (mis. pin Spline Deformer) tetap menampilkan anaknya.
    let bisa_dilipat = matches!(node.tipe, TipeNode::Group | TipeNode::Bone)
        && !node.daftar_anak.is_empty();

    let terpilih = id_terpilih.as_deref() == Some(node.id_unik.as_str());
    let respon = ui.horizontal(|ui| {
        // Kolom panah buka/tutup selalu dipesan, juga untuk node tanpa anak
        // (mis. Bone tanpa child). Kalau tidak, baris yang punya panah bergeser
        // satu kolom sehingga saudaranya tampak beda level dan daftar di folder
        // Bone tampak berantakan dibanding folder Character.
        let ukuran_panah = egui::vec2(LEBAR_KOLOM_PANAH, ui.spacing().interact_size.y);
        if bisa_dilipat {
            let panah = if node.terbuka_di_ui { "▾" } else { "▸" };
            let tip = if node.terbuka_di_ui {
                "Collapse folder"
            } else {
                "Expand folder"
            };
            if ui
                .add_sized(
                    ukuran_panah,
                    egui::Button::new(RichText::new(panah).color(WARNA_FOLDER_EMAS))
                        .small()
                        .frame(false),
                )
                .on_hover_text(tip)
                .clicked()
            {
                node.terbuka_di_ui = !node.terbuka_di_ui;
            }
        } else {
            ui.allocate_exact_size(ukuran_panah, Sense::hover());
        }
        let teks_mata = if node.terlihat { "👁" } else { "🚫" };
        let respon_mata = ui.small_button(teks_mata);
        if respon_mata.clicked() {
            node.terlihat = !node.terlihat;
        }
        let label = format!("{} {}", ikon, node.id_unik);
        let warna_teks = if terpilih {
            if ui.visuals().dark_mode { Color32::WHITE } else { Color32::BLACK }
        } else if node.tipe == TipeNode::Group {
            WARNA_FOLDER_EMAS
        } else {
            ui.visuals().text_color()
        };

        let adalah_root = matches!(node.tipe, TipeNode::FolderRoot(_));
        let sense = if adalah_root { Sense::click() } else { Sense::click_and_drag() };
        let btn = ui.add(
            egui::Button::new(RichText::new(label).color(warna_teks))
                .selected(terpilih)
                .frame(terpilih)
                .sense(sense),
        );
        if btn.clicked() {
            *id_terpilih = Some(node.id_unik.clone());
        }
        if !adalah_root && btn.drag_started() {
            state_ui.id_drag_hierarki = Some(node.id_unik.clone());
            state_ui.id_node_sedang_didrag = Some(node.id_unik.clone());
        }
        (btn, respon_mata)
    });

        let (btn_respon, respon_mata) = respon.inner;
    let baris_rect = respon.response.rect;
    let awal_baris = respon.response.rect.left();
    let offset_ikon = (btn_respon.rect.left() - awal_baris).max(0.0);
    let offset_mata = (respon_mata.rect.left() - awal_baris).max(0.0);

    // --- Drag-and-Drop reorder: deteksi hover target & indikator visual ---
    if let Some(src_id) = drag_sumber_id {
        if src_id != node.id_unik.as_str() && !sumber_adalah_root {
            let node_adalah_root = matches!(node.tipe, TipeNode::FolderRoot(_));
            let target_dalam_subtree_sumber = subtree_sumber.contains(&node.id_unik);
            let kategori_ok = kategori_sumber_drag == Some(kategori);

            if !target_dalam_subtree_sumber && kategori_ok {
                if let Some(pointer_pos) = ui.ctx().pointer_interact_pos() {
                    if baris_rect.contains(pointer_pos) {
                        let tinggi = baris_rect.height().max(1.0);
                        let rel = ((pointer_pos.y - baris_rect.top()) / tinggi).clamp(0.0, 1.0);
                        // Bone bisa menjadi induk Bone lain (rantai FK bertingkat).
                        let bone_bisa_induk = node.tipe == TipeNode::Bone
                            && kategori == KategoriRoot::Bone
                            && kategori_sumber_drag == Some(KategoriRoot::Bone);
                        let adalah_folder =
                            matches!(node.tipe, TipeNode::Group | TipeNode::FolderRoot(_))
                                || bone_bisa_induk;

                        let mode = if rel < 0.25 && !node_adalah_root {
                            Some(PosisiDropHierarki::SebelumTarget)
                        } else if rel > 0.75 {
                            if node_adalah_root {
                                // Arahkan ke dalam root tersebut (bukan reorder root).
                                Some(PosisiDropHierarki::KeDalamFolder)
                            } else {
                                Some(PosisiDropHierarki::SesudahTarget)
                            }
                        } else if adalah_folder {
                            Some(PosisiDropHierarki::KeDalamFolder)
                        } else if node_adalah_root {
                            // Root: area tengah tidak bisa reorder, arahkan ke dalam.
                            Some(PosisiDropHierarki::KeDalamFolder)
                        } else {
                            // Tengah raster layer: fallback ke sebelum/sesudah terdekat.
                            if rel < 0.5 {
                                Some(PosisiDropHierarki::SebelumTarget)
                            } else {
                                Some(PosisiDropHierarki::SesudahTarget)
                            }
                        };

                        if let Some(m) = mode {
                            state_ui.target_drop_hierarki = Some((node.id_unik.clone(), m));
                            let painter = ui.painter();
                            let warna = Color32::from_rgb(60, 140, 255);
                            match m {
                                PosisiDropHierarki::SebelumTarget => {
                                    let y = baris_rect.top();
                                    painter.line_segment(
                                        [
                                            egui::pos2(baris_rect.left(), y),
                                            egui::pos2(baris_rect.right(), y),
                                        ],
                                        egui::Stroke::new(2.0, warna),
                                    );
                                }
                                PosisiDropHierarki::SesudahTarget => {
                                    let y = baris_rect.bottom();
                                    painter.line_segment(
                                        [
                                            egui::pos2(baris_rect.left(), y),
                                            egui::pos2(baris_rect.right(), y),
                                        ],
                                        egui::Stroke::new(2.0, warna),
                                    );
                                }
                                PosisiDropHierarki::KeDalamFolder => {
                                    painter.rect_stroke(
                                        baris_rect.shrink(1.0),
                                        4.0,
                                        egui::Stroke::new(2.0, warna),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Seleksi dari Viewport: gulir panel agar node ini terlihat.
    if state_ui.id_baru_dipilih_viewport.as_deref() == Some(node.id_unik.as_str()) {
        btn_respon.scroll_to_me(Some(egui::Align::Center));
    }

    btn_respon.context_menu(|ui| {
        if node.tipe == TipeNode::Bone {
            if ui.button("Rename").clicked() {
                state_ui.mulai_rename_bone(&node.id_unik);
                state_ui.bone_rename_aktif_hierarki = true;
                ui.close_menu();
            }
            ui.separator();
        }
        if node.tipe == TipeNode::RasterLayer {
            if ui.button("Auto Mesh").clicked() {
                *aksi = AksiKonteksHierarki::BuatAutoMesh(node.id_unik.clone());
                ui.close_menu();
            }
            if ui.button("Create Bone").clicked() {
                *aksi = AksiKonteksHierarki::BuatBone(node.id_unik.clone());
                ui.close_menu();
            }
            if ui.button("Create Warp Deformer").clicked() {
                *aksi = AksiKonteksHierarki::BuatWarpDeformer(node.id_unik.clone());
                ui.close_menu();
            }
            ui.separator();
        }
        if ui.button("Revert To Original State").clicked() {
            *aksi = AksiKonteksHierarki::KembalikanStateAwal(node.id_unik.clone());
            ui.close_menu();
        }
        if ui.button("Update As Original State").clicked() {
            *aksi = AksiKonteksHierarki::PerbaruiStateAwal(node.id_unik.clone());
            ui.close_menu();
        }
        ui.separator();
                if let Some(id_target) = id_sebelum.clone() {
            if ui.button("Move Up").clicked() {
                *aksi = AksiKonteksHierarki::PindahNode(
                    node.id_unik.clone(),
                    id_target,
                    PosisiDropHierarki::SebelumTarget,
                );
                ui.close_menu();
            }
        }
        if let Some(id_target) = id_sesudah.clone() {
            if ui.button("Move Down").clicked() {
                *aksi = AksiKonteksHierarki::PindahNode(
                    node.id_unik.clone(),
                    id_target,
                    PosisiDropHierarki::SesudahTarget,
                );
                ui.close_menu();
            }
        }
        ui.separator();
        if ui.button("Delete").clicked() {
            *aksi = AksiKonteksHierarki::HapusNode(node.id_unik.clone());
            ui.close_menu();
        }
    });

    // Indikator Spline Mesh Linker dirender sebagai baris turunan (terindentasi)
    // agar sejajar dengan child node (mis. Spline Deformer Pin) dan mendapat
    // garis panduan pohon (tree guide line) otomatis dari `ui.indent`.
    let punya_link_spline = node.tipe == TipeNode::RasterLayer
        && link_map.contains_key(&node.id_unik);
    let tampilkan_anak = !node.daftar_anak.is_empty() && (!bisa_dilipat || node.terbuka_di_ui);

    if tampilkan_anak || punya_link_spline {
        // Indentasi turunan mengikuti kolom nyata baris induk, bukan angka 18
        // bawaan egui: picture layer (RasterLayer) memakai kolom ikon induk agar
        // mata Spline Pin & ikon 🔗 sejajar dengan logo 🖼, sedangkan folder Group
        // memakai kolom mata induk agar mata layer anak sejajar dengan mata folder
        // (panah buka/tutup tidak lagi menggeser kolom anak).
        let indent_lama = ui.spacing().indent;
        let indent_target = if node.tipe == TipeNode::RasterLayer {
            offset_ikon
        } else {
            offset_mata
        };
        if indent_target > 0.0 {
            ui.spacing_mut().indent = indent_target;
        }
        ui.indent(node.id_unik.clone(), |ui| {
            if tampilkan_anak {
                let jumlah_anak = node.daftar_anak.len();
                for i in 0..jumlah_anak {
                    let id_sebelum_anak = if i > 0 { Some(node.daftar_anak[i - 1].id_unik.clone()) } else { None };
                    let id_sesudah_anak = if i + 1 < jumlah_anak { Some(node.daftar_anak[i + 1].id_unik.clone()) } else { None };
                    gambar_item_node(
                        ui,
                        &mut node.daftar_anak[i],
                        kategori,
                        i,
                        jumlah_anak,
                        id_terpilih,
                        state_ui,
                        aksi,
                        link_map,
                        id_sebelum_anak,
                        id_sesudah_anak,
                        drag_sumber_id,
                        kategori_sumber_drag,
                        subtree_sumber,
                        sumber_adalah_root,
                    );
                }
            }
            if punya_link_spline {
                if let Some(src) = link_map.get(&node.id_unik) {
                    let warna_link = if ui.visuals().dark_mode {
                        Color32::from_rgb(110, 185, 255)
                    } else {
                        Color32::from_rgb(18, 82, 168)
                    };
                    let padding_ikon = ui.spacing().button_padding.x;
                    ui.horizontal(|ui| {
                        // Spacer selebar padding tombol agar ikon 🔗 sejajar
                        // dengan kolom ikon tipe (logo gambar) pada baris layer.
                        ui.add_space(padding_ikon);
                        ui.label(
                            RichText::new(format!("🔗 {}", src))
                                .small()
                                .color(warna_link),
                        )
                        .on_hover_text(format!("Spline Mesh Linker -> {}", src));
                    });
                }
            }
        });
        ui.spacing_mut().indent = indent_lama;
    }
}

#[cfg(test)]
mod tests {
    use super::gambar_panel_hierarki;
    use crate::model::{NodeHierarki, ProyekAnimus, TipeNode};
    use crate::ui::StateAntarmuka;

    #[test]
    fn panel_hierarki_render_dengan_folder_tertutup() {
        let mut proyek = ProyekAnimus::baru("Hierarchy Test");
        let mut grup = NodeHierarki::buat_node_baru("Model".to_string(), TipeNode::Group);
        grup.daftar_anak
            .push(NodeHierarki::buat_node_baru("Body".to_string(), TipeNode::RasterLayer));
        proyek.folder_character.daftar_anak.push(grup);
        let mut state_ui = StateAntarmuka::default();

        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gambar_panel_hierarki(ui, &mut proyek, &mut state_ui, &mut crate::model::RiwayatAksi::default());
            });
        });

        // Render tanpa input tidak boleh membuka folder secara tidak sengaja.
        assert!(!proyek.folder_character.terbuka_di_ui);
        assert!(!proyek.folder_character.daftar_anak[0].terbuka_di_ui);
    }
}
