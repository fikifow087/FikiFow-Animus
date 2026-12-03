use crate::model::{
    bangun_auto_mesh_dengan_mask, validasi_nama_unik, KategoriRoot, NodeHierarki, ProyekAnimus,
    TipeNode,
};
use crate::ui::StateAntarmuka;
use egui::{Color32, RichText, Sense, Ui};
use std::collections::{HashMap, HashSet};

/// Merah untuk 3 root folder bawaan sistem (Character / Bone / Warp Deformer) — immutable.
const WARNA_ROOT_SISTEM: Color32 = Color32::from_rgb(220, 60, 60);
/// Emas agak gelap (DarkGoldenrod) untuk folder biasa beserta labelnya.
const WARNA_FOLDER_EMAS: Color32 = Color32::from_rgb(184, 134, 11);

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

    ui.separator();

    let mut aksi = AksiKonteksHierarki::TidakAda;
    let id_terpakai = proyek.kumpulkan_semua_id();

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
        );
    });

    // Auto-scroll hanya sekali per seleksi dari Viewport: setelah node terpilih
    // digambar (dan folder induknya sudah dibuka), flag dikosongkan lagi.
    state_ui.id_baru_dipilih_viewport = None;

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
    link_map: &HashMap<String, String>,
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
                link_map,
            );
        }
    });

    // `.open(Some(..))` memaksa state tiap frame, jadi sinkronkan klik header ke model.
    if respon.header_response.clicked() {
        folder.terbuka_di_ui = !folder.terbuka_di_ui;
    }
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
    link_map: &HashMap<String, String>,
) {
    let ikon = match node.tipe {
        TipeNode::Group => "📂",
        TipeNode::RasterLayer => "🖼",
        TipeNode::Bone => "🦴",
        TipeNode::WarpDeformer => "🕸",
        TipeNode::SplineDeformerPin => "📍",
        TipeNode::FolderRoot(_) => "📁",
    };

    // Hanya folder (Group) yang bisa dilipat. Node lain dengan anak (mis. pin Spline
    // Deformer) tetap menampilkan anaknya seperti sebelumnya.
    let bisa_dilipat = node.tipe == TipeNode::Group && !node.daftar_anak.is_empty();

    let terpilih = id_terpilih.as_deref() == Some(node.id_unik.as_str());
    let respon = ui.horizontal(|ui| {
        if bisa_dilipat {
            let panah = if node.terbuka_di_ui { "▾" } else { "▸" };
            let tip = if node.terbuka_di_ui {
                "Collapse folder"
            } else {
                "Expand folder"
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(panah).color(WARNA_FOLDER_EMAS))
                        .small()
                        .frame(false),
                )
                .on_hover_text(tip)
                .clicked()
            {
                node.terbuka_di_ui = !node.terbuka_di_ui;
            }
        }
        let teks_mata = if node.terlihat { "👁" } else { "🚫" };
        let respon_mata = ui.small_button(teks_mata);
        if respon_mata.clicked() {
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
        } else if node.tipe == TipeNode::Group {
            // Folder biasa: emas gelap supaya mudah dibedakan dari layer.
            // (3 root folder sistem tetap merah lewat `gambar_root_folder`.)
            WARNA_FOLDER_EMAS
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
        (btn, respon_mata)
    });

    let (btn_respon, respon_mata) = respon.inner;
    let awal_baris = respon.response.rect.left();
    // Jarak horizontal dari awal baris ke kolom ikon/label node. Dipakai agar
    // baris turunan (Spline Pin & indikator link) diindentasi tepat ke kolom
    // ikon induk, sehingga mata show/hide & ikon 🔗 sejajar dengan logo picture
    // layer induknya.
    let offset_ikon = (btn_respon.rect.left() - awal_baris).max(0.0);
    // Jarak dari awal baris ke tombol mata (👁). Dipakai untuk node yang punya
    // panah buka/tutup (folder Group): baris turunannya diindentasi tepat ke
    // kolom mata induk, jadi mata layer anak sejajar dengan mata folder induk
    // (bukan meleset selebar tombol panah).
    let offset_mata = (respon_mata.rect.left() - awal_baris).max(0.0);

    // Seleksi dari Viewport: gulir panel agar node ini terlihat.
    if state_ui.id_baru_dipilih_viewport.as_deref() == Some(node.id_unik.as_str()) {
        btn_respon.scroll_to_me(Some(egui::Align::Center));
    }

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
                gambar_panel_hierarki(ui, &mut proyek, &mut state_ui);
            });
        });

        // Render tanpa input tidak boleh membuka folder secara tidak sengaja.
        assert!(!proyek.folder_character.terbuka_di_ui);
        assert!(!proyek.folder_character.daftar_anak[0].terbuka_di_ui);
    }
}
