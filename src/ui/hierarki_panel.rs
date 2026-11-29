use crate::model::{
    bangun_auto_mesh, validasi_nama_unik, KategoriRoot, NodeHierarki, ParameterAutoMesh,
    ProyekAnimus, TipeNode,
};
use crate::ui::StateAntarmuka;
use egui::{Color32, RichText, Sense, Ui};
use std::collections::HashSet;

#[derive(Debug, Clone)]
enum AksiKonteksHierarki {
    TidakAda,
    KembalikanStateAwal(String),
    PerbaruiStateAwal(String),
    BuatAutoMesh(String),
    BuatBone(String),
    BuatWarpDeformer(String),
    HapusNode(String),
    GeserNaik(KategoriRoot, usize),
    GeserTurun(KategoriRoot, usize),
}

/// Menggambar panel Hierarchy di sisi kiri (standar render dari atas ke bawah).
pub fn gambar_panel_hierarki(
    ui: &mut Ui,
    proyek: &mut ProyekAnimus,
    state_ui: &mut StateAntarmuka,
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
                    state_ui.tambah_log("HIERARCHY", format!("Created folder '{}' in Character", kandidat));
                    state_ui.nama_folder_baru.clear();
                    state_ui.tampilkan_popup_folder_baru = false;
                } else {
                    state_ui.tambah_log("WARN", "Layer/Folder name must be unique and non-empty!");
                }
            }
        });
    }

    ui.separator();

    let mut aksi = AksiKonteksHierarki::TidakAda;
    let id_terpakai = proyek.kumpulkan_semua_id();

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
        );
    });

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
                let (w, h) = node
                    .data_gambar
                    .as_ref()
                    .map(|g| (g.lebar as f32, g.tinggi as f32))
                    .unwrap_or((180.0, 180.0));
                let mesh = bangun_auto_mesh(&id, w, h, &ParameterAutoMesh::default());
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
            hapus_node_di_folder(&mut proyek.folder_character, &id);
            hapus_node_di_folder(&mut proyek.folder_bone, &id);
            hapus_node_di_folder(&mut proyek.folder_warp_deformer, &id);
            proyek.daftar_bone.retain(|b| b.id_unik != id);
            proyek.daftar_warp_deformer.retain(|w| w.id_unik != id);
            if proyek.id_terpilih.as_deref() == Some(id.as_str()) {
                proyek.id_terpilih = None;
            }
            state_ui.tambah_log("HIERARCHY", format!("Deleted '{}'", id));
        }
        AksiKonteksHierarki::GeserNaik(kat, idx) => {
            let daftar = match kat {
                KategoriRoot::Character => &mut proyek.folder_character.daftar_anak,
                KategoriRoot::Bone => &mut proyek.folder_bone.daftar_anak,
                KategoriRoot::WarpDeformer => &mut proyek.folder_warp_deformer.daftar_anak,
            };
            if idx > 0 && idx < daftar.len() {
                daftar.swap(idx, idx - 1);
            }
        }
        AksiKonteksHierarki::GeserTurun(kat, idx) => {
            let daftar = match kat {
                KategoriRoot::Character => &mut proyek.folder_character.daftar_anak,
                KategoriRoot::Bone => &mut proyek.folder_bone.daftar_anak,
                KategoriRoot::WarpDeformer => &mut proyek.folder_warp_deformer.daftar_anak,
            };
            if idx + 1 < daftar.len() {
                daftar.swap(idx, idx + 1);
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
) {
    // Warna merah untuk root folder sistem agar jelas tidak bisa dihapus
    let warna_root = Color32::from_rgb(220, 60, 60);
    let label_root = format!("📁 {} ({})", kategori.nama_tampilan(), folder.daftar_anak.len());
    egui::CollapsingHeader::new(
        RichText::new(label_root)
            .strong()
            .color(warna_root),
    )
    .default_open(true)
    .show(ui, |ui| {
        let jumlah = folder.daftar_anak.len();
        for idx in 0..jumlah {
            gambar_item_node(
                ui,
                &mut folder.daftar_anak[idx],
                kategori,
                idx,
                jumlah,
                id_terpilih,
                state_ui,
                aksi,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn gambar_item_node(
    ui: &mut Ui,
    node: &mut NodeHierarki,
    kategori: KategoriRoot,
    indeks: usize,
    total_saudara: usize,
    id_terpilih: &mut Option<String>,
    state_ui: &mut StateAntarmuka,
    aksi: &mut AksiKonteksHierarki,
) {
    let ikon = match node.tipe {
        TipeNode::Group => "📂",
        TipeNode::RasterLayer => "🖼",
        TipeNode::Bone => "🦴",
        TipeNode::WarpDeformer => "🕸",
        TipeNode::SplineDeformerPin => "📍",
        TipeNode::FolderRoot(_) => "📁",
    };

    let terpilih = id_terpilih.as_deref() == Some(node.id_unik.as_str());
    let respon = ui.horizontal(|ui| {
        let teks_mata = if node.terlihat { "👁" } else { "🚫" };
        if ui.small_button(teks_mata).clicked() {
            node.terlihat = !node.terlihat;
        }
        let label = format!("{} {}", ikon, node.id_unik);
        let warna_teks = if terpilih {
            // Terpilih: putih di dark mode, hitam di light mode agar kontras di atas highlight
            if ui.visuals().dark_mode {
                Color32::WHITE
            } else {
                Color32::BLACK
            }
        } else {
            // Tidak terpilih: gunakan warna teks default theme agar selalu kontras
            ui.visuals().text_color()
        };
        let btn = ui.add(
            egui::Button::new(
                RichText::new(label).color(warna_teks),
            )
            .selected(terpilih)
            .frame(terpilih)
            .sense(Sense::click_and_drag()),
        );
        if btn.clicked() {
            *id_terpilih = Some(node.id_unik.clone());
        }
        if btn.drag_started() {
            state_ui.id_drag_hierarki = Some(node.id_unik.clone());
        }
        btn
    });

    let btn_respon = respon.inner;
    btn_respon.context_menu(|ui| {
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
        if indeks > 0 && ui.button("Move Up").clicked() {
            *aksi = AksiKonteksHierarki::GeserNaik(kategori, indeks);
            ui.close_menu();
        }
        if indeks + 1 < total_saudara && ui.button("Move Down").clicked() {
            *aksi = AksiKonteksHierarki::GeserTurun(kategori, indeks);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("Delete").clicked() {
            *aksi = AksiKonteksHierarki::HapusNode(node.id_unik.clone());
            ui.close_menu();
        }
    });

    // Tampilkan anak-anak (mis. isi Group di Character atau Spline Deformer Pin 1..N di bawah Mesh)
    if !node.daftar_anak.is_empty() {
        ui.indent(node.id_unik.clone(), |ui| {
            let jumlah_anak = node.daftar_anak.len();
            for i in 0..jumlah_anak {
                gambar_item_node(
                    ui,
                    &mut node.daftar_anak[i],
                    kategori,
                    i,
                    jumlah_anak,
                    id_terpilih,
                    state_ui,
                    aksi,
                );
            }
        });
    }
}

fn hapus_node_di_folder(induk: &mut NodeHierarki, target_id: &str) {
    induk.daftar_anak.retain(|n| n.id_unik != target_id);
    for anak in &mut induk.daftar_anak {
        hapus_node_di_folder(anak, target_id);
    }
}
