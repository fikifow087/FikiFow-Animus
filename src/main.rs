mod debug_log;
mod importer;
mod mcp;
mod model;
mod preferensi;
mod ui;

use debug_log::{pasang_panic_hook_crash_log, tulis_log_file};
use mcp::jalankan_mcp_stdio;
use model::ProyekAnimus;
use preferensi::PengaturanAplikasi;
use std::sync::{Arc, Mutex};
use ui::AplikasiAnimus;

/// Menyusun `NativeOptions` sesuai Graphics API yang dipilih di Preferences.
fn buat_opsi_native(pengaturan: &PengaturanAplikasi) -> eframe::NativeOptions {
    let mut opsi = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("FIKIFOW Animus v0.1 Prototype")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1024.0, 720.0]),
        // Default / legacy-safe: OpenGL (glow) untuk Intel HD 3000/4000 tanpa Vulkan/DX12.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    if let Some(backends) = pengaturan.api_grafis.backend_wgpu() {
        let mut opsi_wgpu = eframe::egui_wgpu::WgpuConfiguration::default();
        opsi_wgpu.supported_backends = backends;
        opsi.renderer = eframe::Renderer::Wgpu;
        opsi.wgpu_options = opsi_wgpu;
    }

    opsi
}

fn main() -> eframe::Result<()> {
    pasang_panic_hook_crash_log();
    tulis_log_file("APP", "FIKIFOW Animus v0.1 Prototype started.");

    let proyek_bersama = Arc::new(Mutex::new(ProyekAnimus::baru(
        "Bakso Buyer Newer Model - FIKIFOW",
    )));

    // Jika dijalankan dengan argumen `--mcp`, jalankan mode MCP stdio tanpa GUI
    if std::env::args().any(|a| a == "--mcp") {
        jalankan_mcp_stdio(proyek_bersama);
        return Ok(());
    }

    // Baca `Preferences/settings.json` SEBELUM `run_native` agar renderer yang dipakai sudah benar.
    let akar_proyek = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let pengaturan_awal = preferensi::muat_pengaturan(&akar_proyek);
    tulis_log_file(
        "GFX",
        &format!(
            "Graphics API: {} ({})",
            pengaturan_awal.ringkasan(),
            pengaturan_awal.api_grafis.deskripsi_backend()
        ),
    );
    let opsi_native = buat_opsi_native(&pengaturan_awal);

    eframe::run_native(
        "FIKIFOW Animus",
        opsi_native,
        Box::new(move |cc| Ok(Box::new(AplikasiAnimus::baru(cc, Arc::clone(&proyek_bersama))))),
    )
}

#[cfg(test)]
mod tests {
    use crate::importer::acak_nama_duplikat;
    use crate::mcp::proses_permintaan_mcp;
    use crate::model::{
        bangun_auto_mesh, hitung_ik_dua_tulang, validasi_nama_unik, KategoriRoot, NodeHierarki,
        ParameterAutoMesh, ProyekAnimus, TipeNode,
    };
    use crate::preferensi::{ApiGrafis, PengaturanAplikasi, PenyaringTampilan};

    #[test]
    fn uji_tiga_folder_root_bawaan_dan_keunikan_id() {
        let mut proyek = ProyekAnimus::baru("Test Rig");
        assert_eq!(proyek.folder_character.id_unik, "Character");
        assert_eq!(proyek.folder_bone.id_unik, "Bone");
        assert_eq!(proyek.folder_warp_deformer.id_unik, "Warp Deformer");
        assert!(KategoriRoot::Character.boleh_buat_subfolder());
        assert!(!KategoriRoot::Bone.boleh_buat_subfolder());
        assert!(!KategoriRoot::WarpDeformer.boleh_buat_subfolder());

        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                "Head 1".to_string(),
                TipeNode::RasterLayer,
            ));
        let id_terpakai = proyek.kumpulkan_semua_id();
        assert!(!validasi_nama_unik("Head 1", &id_terpakai));
        assert!(validasi_nama_unik("Face 1", &id_terpakai));

        let id_bone = proyek.tambah_bone_untuk_layer("Head 1", [0.0, 0.0], 80.0);
        assert_eq!(id_bone, "B - Head 1");

        let id_wd = proyek.tambah_warp_deformer_untuk_layer("Face 1", [0.0, 0.0], 200.0, 200.0);
        assert_eq!(id_wd, "WD - Face 1");

        let pin_1 = proyek
            .tambah_spline_pin_pada_layer("Head 1", [10.0, 10.0])
            .unwrap();
        let pin_2 = proyek
            .tambah_spline_pin_pada_layer("Head 1", [10.0, 50.0])
            .unwrap();
        assert_eq!(pin_1, "Spline Deformer Pin 1");
        assert_eq!(pin_2, "Spline Deformer Pin 2");
    }

    #[test]
    fn uji_acak_nama_duplikat_dan_auto_mesh() {
        let proyek = ProyekAnimus::baru("Mesh Test");
        let id_terpakai = proyek.kumpulkan_semua_id();
        let acak = acak_nama_duplikat(&id_terpakai);
        assert!(acak.starts_with("Layer_"));
        assert_eq!(acak.len(), 11);

        let mut param = ParameterAutoMesh::default();
        param.outline_only = true;
        let mesh_outline = bangun_auto_mesh("Rambut", 100.0, 200.0, &param);
        assert!(mesh_outline.jumlah_titik() > 0);
        assert!(mesh_outline.jumlah_segitiga() > 0);
        assert!(mesh_outline
            .daftar_vertex
            .iter()
            .all(|v| v.adalah_outline || v.adalah_batas_siluet));

        param.outline_only = false;
        let mesh_penuh = bangun_auto_mesh("Rambut", 100.0, 200.0, &param);
        assert!(mesh_penuh.jumlah_titik() > mesh_outline.jumlah_titik());
    }

    #[test]
    fn uji_ik_dan_original_state_serta_mcp() {
        let (r1, r2) = hitung_ik_dua_tulang([0.0, 0.0], 100.0, 100.0, [140.0, 0.0], false);
        assert!(r1.is_finite() && r2.is_finite());

        let mut proyek = ProyekAnimus::baru("MCP Test");
        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                "Pupil".to_string(),
                TipeNode::RasterLayer,
            ));

        // Uji MCP initialize & create_bone
        let res_init = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        );
        assert_eq!(res_init["result"]["serverInfo"]["name"], "fikifow-animus-mcp");

        let res_bone = proses_permintaan_mcp(
            &mut proyek,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_bone","arguments":{"target_layer":"Pupil"}}}"#,
        );
        assert!(res_bone["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("B - Pupil"));

        // Uji Original State
        proyek.daftar_bone[0].rotasi_lokal_derajat = 45.0;
        proyek.kembalikan_ke_state_awal("B - Pupil");
        assert_eq!(proyek.daftar_bone[0].rotasi_lokal_derajat, 0.0);
    }

    #[test]
    fn uji_preferensi_graphics_api_persisten() {
        let akar = std::env::temp_dir().join(format!(
            "fikifow_uji_pref_{}_{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));

        // File belum ada -> nilai bawaan OpenGL 2.0.
        let bawaan = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(bawaan.api_grafis, ApiGrafis::OpenGL);
        assert_eq!(bawaan.versi_api, "2.0");

        // Simpan pilihan Vulkan 1.2 lalu muat kembali.
        let mut p = bawaan.clone();
        p.api_grafis = ApiGrafis::Vulkan;
        p.versi_api = "1.2".to_string();
        p.tema_aktif = crate::preferensi::JenisTema::Light;
        crate::preferensi::simpan_pengaturan(&akar, &p).expect("settings.json harus tersimpan");

        let dimuat = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(dimuat.api_grafis, ApiGrafis::Vulkan);
        assert_eq!(dimuat.versi_api, "1.2");
        assert_eq!(dimuat.tema_aktif, crate::preferensi::JenisTema::Light);
        assert_eq!(dimuat.ringkasan(), "Vulkan 1.2");

        // `settings.json` versi lama tanpa field grafis tetap terbaca dengan default.
        std::fs::write(
            crate::preferensi::jalur_settings(&akar),
            r#"{"tema_aktif":"Dark","tampilkan_rulers":false,"tampilkan_sumbu_tengah":true,"port_mcp":7420}"#,
        )
        .unwrap();
        let lama = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(lama.api_grafis, ApiGrafis::OpenGL);
        assert_eq!(lama.versi_api, "2.0");
        assert!(!lama.tampilkan_rulers);
        // `settings.json` lama tanpa field `penyaring_tampilan` tetap membaca Nearest (bawaan).
        assert_eq!(lama.penyaring_tampilan, PenyaringTampilan::Nearest);

        // Versi yang tidak sah untuk API terpilih dinormalisasi ke versi bawaan.
        let mut tidak_sah = lama.clone();
        tidak_sah.api_grafis = ApiGrafis::DirectX;
        tidak_sah.versi_api = "1.2".to_string();
        tidak_sah.normalisasi_grafis();
        assert_eq!(tidak_sah.versi_api, "12.0");

        std::fs::remove_dir_all(&akar).ok();
    }

    #[test]
    fn uji_hapus_spline_pin_sinkron_dan_nomori_ulang() {
        let mut proyek = ProyekAnimus::baru("Spline Sync");
        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                "Neck".to_string(),
                TipeNode::RasterLayer,
            ));
        proyek.peta_mesh.insert(
            "Neck".to_string(),
            bangun_auto_mesh("Neck", 100.0, 100.0, &ParameterAutoMesh::default()),
        );

        let mut id_pin: Vec<String> = Vec::new();
        for i in 0..8 {
            id_pin.push(
                proyek
                    .tambah_spline_pin_pada_layer("Neck", [i as f32 * 10.0, 0.0])
                    .unwrap(),
            );
        }
        assert_eq!(proyek.daftar_spline_deformer[0].daftar_pin.len(), 8);

        // Hapus Pin 1..6 seperti tombol Delete di panel Hierarchy
        // (setelah tiap penghapusan, nama pin yang tersisa dinomori ulang)
        for _ in 0..6 {
            let id_sekarang = proyek.daftar_spline_deformer[0].daftar_pin[0]
                .id_unik
                .clone();
            assert!(proyek.hapus_spline_pin(&id_sekarang));
        }
        let spline = &proyek.daftar_spline_deformer[0];
        assert_eq!(spline.daftar_pin.len(), 2, "data pin harus ikut terhapus");
        assert_eq!(spline.daftar_pin[0].id_unik, "Spline Deformer Pin 1");
        assert_eq!(spline.daftar_pin[1].id_unik, "Spline Deformer Pin 2");
        assert!(proyek.cari_node("Spline Deformer Pin 2").is_some());
        assert!(
            proyek.cari_node(&id_pin[7]).is_none(),
            "nama pin lama tidak boleh tersisa"
        );

        // Remove Mesh harus ikut menghapus sisa Spline Deformer Pin
        let (_, _, pin_terhapus) = proyek.hapus_mesh_layer("Neck").expect("mesh harus ada");
        assert_eq!(pin_terhapus, 2);
        assert!(proyek.daftar_spline_deformer.is_empty());
        assert!(!proyek.peta_mesh.contains_key("Neck"));
        assert!(proyek.cari_node("Neck").unwrap().daftar_anak.is_empty());
    }

    #[test]
    fn uji_tema_bawaan_light_dan_penerapan_ke_egui() {
        assert_eq!(
            PengaturanAplikasi::default().tema_aktif,
            crate::preferensi::JenisTema::Light,
            "tema bawaan aplikasi harus Light"
        );

        // Tema Light harus benar-benar menjadi tema aktif egui, bukan cuma warna viewport.
        let ctx = egui::Context::default();
        let terang = crate::preferensi::KonfigurasiTema::tema_light_bawaan();
        terang.terapkan_ke_egui(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert!(!ctx.style().visuals.dark_mode);
        assert_eq!(
            ctx.style().visuals.panel_fill,
            egui::Color32::from_rgb(235, 237, 240)
        );

        // Beralih ke Dark juga harus mengganti tema aktif, bukan hanya slot warnanya.
        let gelap = crate::preferensi::KonfigurasiTema::tema_dark_bawaan();
        gelap.terapkan_ke_egui(&ctx);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        assert!(ctx.style().visuals.dark_mode);
    }

    #[test]
    fn uji_spline_pin_baru_tidak_mengubah_bentuk_mesh() {
        let mut proyek = ProyekAnimus::baru("Spline Retain");
        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                "Body Neck R".to_string(),
                TipeNode::RasterLayer,
            ));
        proyek.peta_mesh.insert(
            "Body Neck R".to_string(),
            bangun_auto_mesh("Body Neck R", 300.0, 200.0, &ParameterAutoMesh::default()),
        );
        let titik_uji = [
            [0.0f32, 0.0f32],
            [150.0, 100.0],
            [300.0, 200.0],
            [-80.0, 260.0],
            [40.0, 40.0],
        ];

        // Satu pin: tidak ada deformasi.
        proyek
            .tambah_spline_pin_pada_layer("Body Neck R", [40.0, 40.0])
            .unwrap();
        for t in titik_uji {
            let hasil = proyek.daftar_spline_deformer[0].deformasi_titik_spline(t);
            assert!((hasil[0] - t[0]).abs() < 1e-3 && (hasil[1] - t[1]).abs() < 1e-3);
        }

        // Pin kedua ditambahkan tetapi belum digeser: bentuk mesh harus tetap sama.
        proyek
            .tambah_spline_pin_pada_layer("Body Neck R", [240.0, 180.0])
            .unwrap();
        for t in titik_uji {
            let hasil = proyek.daftar_spline_deformer[0].deformasi_titik_spline(t);
            assert!(
                (hasil[0] - t[0]).abs() < 1e-3 && (hasil[1] - t[1]).abs() < 1e-3,
                "pin baru tanpa geser tidak boleh mengubah bentuk {t:?} -> {hasil:?}"
            );
        }

        // Setelah Pin 1 digeser 20 px ke kiri, area dekat pin ikut bergeser sedangkan
        // area jauh di luar radius pengaruh tetap hampir diam.
        proyek.daftar_spline_deformer[0].daftar_pin[0].posisi_saat_ini = [20.0, 40.0];
        let dekat = proyek.daftar_spline_deformer[0].deformasi_titik_spline([40.0, 40.0]);
        assert!(dekat[0] < 25.0, "titik dekat pin harus ikut bergeser: {dekat:?}");
        let jauh = proyek.daftar_spline_deformer[0].deformasi_titik_spline([-80.0, 260.0]);
        assert!(
            (jauh[0] + 80.0).abs() < 5.0 && (jauh[1] - 260.0).abs() < 5.0,
            "titik jauh tidak boleh ikut terdeformasi: {jauh:?}"
        );
    }

    #[test]
    fn uji_hapus_pin_hierarchy_tidak_menghapus_pin_sisa() {
        let mut proyek = ProyekAnimus::baru("Spline Delete");
        proyek
            .folder_character
            .daftar_anak
            .push(NodeHierarki::buat_node_baru(
                "Body Neck R".to_string(),
                TipeNode::RasterLayer,
            ));
        proyek.peta_mesh.insert(
            "Body Neck R".to_string(),
            bangun_auto_mesh("Body Neck R", 100.0, 100.0, &ParameterAutoMesh::default()),
        );
        for i in 0..3 {
            proyek
                .tambah_spline_pin_pada_layer("Body Neck R", [i as f32 * 20.0, 0.0])
                .unwrap();
        }

        // Hapus pin nomor 2 (3 -> 2 pin). Node pin sisa harus ikut tersinkron dan
        // tidak boleh ada node lain yang terhapus karena memakai ID lama hasil renumber.
        proyek.hapus_node_hierarki("Spline Deformer Pin 2");
        let spline = &proyek.daftar_spline_deformer[0];
        assert_eq!(spline.daftar_pin.len(), 2);
        assert_eq!(spline.daftar_pin[0].id_unik, "Spline Deformer Pin 1");
        assert_eq!(spline.daftar_pin[1].id_unik, "Spline Deformer Pin 2");

        let id_anak: Vec<String> = proyek
            .cari_node("Body Neck R")
            .unwrap()
            .daftar_anak
            .iter()
            .map(|n| n.id_unik.clone())
            .collect();
        assert_eq!(id_anak.len(), 2, "node pin harus sinkron dengan data kurva");
        assert_eq!(id_anak, vec!["Spline Deformer Pin 1", "Spline Deformer Pin 2"]);

        // Hapus satu pin dari dua pin sisa: harus sisa satu, bukan terhapus semua.
        proyek.hapus_node_hierarki("Spline Deformer Pin 2");
        assert_eq!(proyek.daftar_spline_deformer[0].daftar_pin.len(), 1);
        assert_eq!(
            proyek.daftar_spline_deformer[0].daftar_pin[0].id_unik,
            "Spline Deformer Pin 1"
        );
        let id_anak = &proyek.cari_node("Body Neck R").unwrap().daftar_anak;
        assert_eq!(id_anak.len(), 1);
        assert_eq!(id_anak[0].id_unik, "Spline Deformer Pin 1");

        // Hapus pin terakhir: entri Spline Deformer dibuang total.
        proyek.hapus_node_hierarki("Spline Deformer Pin 1");
        assert!(proyek.daftar_spline_deformer.is_empty());
        assert!(proyek.cari_node("Body Neck R").unwrap().daftar_anak.is_empty());
    }
}
