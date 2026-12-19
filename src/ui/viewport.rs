use crate::model::{
    arah_bone_derajat, bangun_pose_skinning, bone_target_weight_paint,
    deformasi_titik_oleh_bone, dunia_ke_lokal, dunia_ke_piksel_kanvas, hitung_bobot_vertex,
    hitung_fk_rantai, hitung_ik_dua_tulang, mode_di_titik, pilih_layer_di_titik,
    posisi_lokal_ke_dunia, sudut_terhadap, terapkan_drag_gizmo, titik_di_dalam_kanvas, DragGizmo,
    DataMesh, GeometriGizmo, ModeDragGizmo, ModeKinematika, NodeHierarki,
    ProyekAnimus, RiwayatAksi, SnapGizmo, TipeNode, VertexMesh, PANJANG_BONE_MAKS,
};
use crate::preferensi::{JenisTema, KonfigurasiTema, PengaturanAplikasi, PenyaringTampilan};
use crate::ui::gl_renderer::{
    DataTeksturGlUpload, PerintahGambarLayerGl, RendererKanvasGl, VertexKanvasGl,
};
use crate::ui::wgpu_renderer::CallbackKanvasWgpu;
use crate::ui::{AlatViewport, ModeToolBoxViewport, StateAntarmuka};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// Snapshot awal sebuah drag `Ctrl + Left` pada pin spline.
///
/// `posisi_awal` & `posisi_saat_ini` sama-sama digeser sejauh delta kursor, sehingga
/// kurva awal ($C_0$) dan kurva saat ini ($C_1$) tetap identik dan mesh tidak
/// ikut terdeformasi saat pin dipindah.
#[derive(Clone)]
pub struct DragReposisiPin {
    pub id_layer_mesh: String,
    pub indeks: usize,
    pub posisi_awal: [f32; 2],
    pub posisi_saat_ini: [f32; 2],
    /// Titik dunia kursor saat drag dimulai (acuan perhitungan delta).
    pub titik_tekan: [f32; 2],
}

/// Drag rotasi Bone lewat cincin Universal Transform Gizmo (mode Bone God).
///
/// `palsu == true` (Alt ditahan) mengedit Fake Rotation; selain itu True Rotation.
#[derive(Clone)]
pub struct DragRotasiBone {
    pub id_bone: String,
    pub rotasi_true_awal: f32,
    pub rotasi_palsu_awal: f32,
    /// Titik pangkal bone di dunia (pusat hitung sudut).
    pub pusat_dunia: [f32; 2],
    pub sudut_mulai_rad: f32,
    pub palsu: bool,
}

/// Jarak geser minimum (px layar) agar klik Bone God menjadi Long Bone.
const AMBANG_DRAG_BONE_GOD: f32 = 4.0;

/// State kamera Viewport (pan & zoom).
#[derive(Clone)]
pub struct StateViewport {
    pub pan: Vec2,
    pub zoom: f32,
    pub tekstur_cache: HashMap<String, egui::TextureHandle>,
    pub renderer_gl: Option<Arc<Mutex<RendererKanvasGl>>>,
    pub pakai_wgpu_kanvas: bool,
    pub tekstur_gl_siap: HashSet<String>,
    /// Cache tekstur checkerboard 2x2 (tiled) agar tidak menggambar ribuan rect tiap frame.
    pub tekstur_checker: Option<(egui::TextureHandle, Color32, Color32)>,
    pub titik_warp_sedang_diseret: Option<(String, usize)>,
    pub pin_spline_sedang_diseret: Option<(String, usize)>,
    pub bone_sedang_diseret: Option<String>,
    /// Drag `Ctrl + Left` pada pin spline (reposisi tanpa deformasi).
    pub drag_reposisi_pin: Option<DragReposisiPin>,
    /// True pada frame pelepasan drag reposisi, agar klik itu tidak ikut menambah pin baru.
    pub pin_reposisi_baru_selesai: bool,
    /// Drag Universal Transform Gizmo yang sedang berjalan (`None` = tidak ada).
    pub drag_gizmo: Option<DragGizmo>,
    /// Dirty flag: false saat ada layer yang belum ter-upload ke GPU.
    /// Setelah semua siap, kita skip traversal setiap frame → viewport tidak lag.
    pub semua_tekstur_siap: bool,
    /// Filter sampling terakhir yang dipakai saat upload tekstur. Bila berbeda dengan
    /// `View > Smoothing`, cache dibuang dan semua tekstur di-upload ulang.
    pub penyaring_terpasang: Option<PenyaringTampilan>,
    /// Nilai alpha (0..=255) terakhir yang di-upload ke GPU per layer.
    pub opasitas_terpasang: HashMap<String, u8>,
    /// Warna solid latar belakang kanvas (di atas checkerboard) & opasitasnya (0.0..=1.0).
    pub warna_kanvas_solid: Color32,
    pub opasitas_kanvas_solid: f32,
    /// Posisi kursor terakhir di area kerja Viewport (koordinat dunia kanvas).
    pub posisi_kursor_dunia: Option<[f32; 2]>,
    /// Posisi kursor terakhir dalam piksel kanvas (0 = pojok kiri-atas).
    pub posisi_kursor_piksel_kanvas: Option<[f32; 2]>,
    /// True bila kursor berada di dalam batas dimensi kanvas.
    pub kursor_di_dalam_kanvas: bool,
    /// Rect area kerja & kanvas frame terakhir (HUD, tangkapan MCP, info spasial).
    pub rect_kerja_terakhir: Rect,
    pub rect_kanvas_terakhir: Rect,
    /// Overlay mengambang disembunyikan sementara saat MCP meminta tangkapan canvas-only.
    pub sembunyikan_overlay_mcp: bool,
    /// Drag rotasi Bone (cincin UTG) yang sedang berjalan.
    pub drag_rotasi_bone: Option<DragRotasiBone>,
    /// Titik dunia awal drag Bone God (`None` = tidak ada drag).
    pub bone_god_mulai: Option<[f32; 2]>,
    /// Posisi layar klik awal Bone God (untuk ambang 4 px klik vs drag).
    pub bone_god_layar_mulai: Option<[f32; 2]>,
    /// Titik dunia kursor terakhir selama drag Bone God (pratinjau visual).
    pub bone_god_pratinjau: Option<[f32; 2]>,
}

impl Default for StateViewport {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 0.55,
            tekstur_cache: HashMap::new(),
            renderer_gl: None,
            pakai_wgpu_kanvas: false,
            tekstur_gl_siap: HashSet::new(),
            tekstur_checker: None,
            titik_warp_sedang_diseret: None,
            pin_spline_sedang_diseret: None,
            bone_sedang_diseret: None,
            drag_reposisi_pin: None,
            pin_reposisi_baru_selesai: false,
            drag_gizmo: None,
            semua_tekstur_siap: false,
            penyaring_terpasang: None,
            opasitas_terpasang: HashMap::new(),
            warna_kanvas_solid: Color32::from_rgb(220, 220, 220),
            opasitas_kanvas_solid: 0.0,
            posisi_kursor_dunia: None,
            posisi_kursor_piksel_kanvas: None,
            kursor_di_dalam_kanvas: false,
            rect_kerja_terakhir: Rect::ZERO,
            rect_kanvas_terakhir: Rect::ZERO,
            sembunyikan_overlay_mcp: false,
            drag_rotasi_bone: None,
            bone_god_mulai: None,
            bone_god_layar_mulai: None,
            bone_god_pratinjau: None,
        }
    }
}

/// Pengaturan snapping aktif dari state UI.
fn snap_gizmo(state_ui: &StateAntarmuka) -> SnapGizmo {
    SnapGizmo {
        aktif: state_ui.snapping_aktif,
        pixel: state_ui.snap_pixel,
        derajat: state_ui.snap_derajat,
    }
}

impl StateViewport {
    pub fn dunia_ke_layar(&self, pusat_viewport: Pos2, dunia: [f32; 2]) -> Pos2 {
        Pos2::new(
            pusat_viewport.x + self.pan.x + dunia[0] * self.zoom,
            pusat_viewport.y + self.pan.y + dunia[1] * self.zoom,
        )
    }

    pub fn layar_ke_dunia(&self, pusat_viewport: Pos2, layar: Pos2) -> [f32; 2] {
        [
            (layar.x - pusat_viewport.x - self.pan.x) / self.zoom.max(0.01),
            (layar.y - pusat_viewport.y - self.pan.y) / self.zoom.max(0.01),
        ]
    }
}

/// Mencari pin spline terdekat dari posisi kursor layar (dalam radius `radius` px).
fn pin_spline_di_titik(
    proyek: &ProyekAnimus,
    state_vp: &StateViewport,
    pusat_vp: Pos2,
    pos_ptr: Pos2,
    radius: f32,
) -> Option<(String, usize)> {
    let mut terbaik: Option<(String, usize, f32)> = None;
    for spline in &proyek.daftar_spline_deformer {
        for (i, pin) in spline.daftar_pin.iter().enumerate() {
            let jarak = pos_ptr.distance(state_vp.dunia_ke_layar(pusat_vp, pin.posisi_saat_ini));
            if jarak <= radius && terbaik.as_ref().map_or(true, |t| jarak < t.2) {
                terbaik = Some((spline.id_layer_mesh.clone(), i, jarak));
            }
        }
    }
    terbaik.map(|(id, i, _)| (id, i))
}

/// Palet warna turunan tema untuk elemen Viewport yang digambar manual
/// (tab dokumen, checkerboard transparansi, ruler, dan chip Rulers/Guides).
struct PaletViewport {
    tab: Color32,
    teks_tab: Color32,
    checker_terang: Color32,
    checker_gelap: Color32,
    garis_kanvas: Color32,
    bg_ruler: Color32,
    garis_ruler: Color32,
    chip: Color32,
}

impl PaletViewport {
    fn dari(tema: &KonfigurasiTema) -> Self {
        match tema.jenis {
            JenisTema::Light => Self {
                tab: Color32::from_rgb(228, 230, 234),
                teks_tab: Color32::from_rgb(48, 50, 55),
                checker_terang: Color32::from_rgb(246, 247, 249),
                checker_gelap: Color32::from_rgb(228, 230, 234),
                garis_kanvas: Color32::from_rgb(150, 154, 160),
                bg_ruler: Color32::from_rgb(226, 228, 232),
                garis_ruler: Color32::from_rgb(110, 114, 121),
                chip: Color32::from_rgba_unmultiplied(250, 251, 253, 235),
            },
            JenisTema::Dark => Self {
                tab: Color32::from_gray(44),
                teks_tab: Color32::from_gray(225),
                checker_terang: Color32::from_gray(52),
                checker_gelap: Color32::from_gray(42),
                garis_kanvas: Color32::from_gray(110),
                bg_ruler: Color32::from_gray(30),
                garis_ruler: Color32::from_gray(130),
                chip: Color32::from_rgba_unmultiplied(20, 20, 22, 205),
            },
        }
    }
}

/// Menggambar seluruh Viewport bergaya Affinity v3 (Rulers, Checkerboard Canvas, Layers, Mesh, Bones, Deformers).
pub fn gambar_viewport(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    proyek: &mut ProyekAnimus,
    state_vp: &mut StateViewport,
    state_ui: &mut StateAntarmuka,
    tema: &KonfigurasiTema,
    pengaturan: &mut PengaturanAplikasi,
    riwayat: &mut RiwayatAksi,
) {
    let tampilkan_rulers = pengaturan.tampilkan_rulers;
    let area_penuh = ui.available_rect_before_wrap();
    let ukuran_ruler = if tampilkan_rulers { 20.0 } else { 0.0 };

    // Bilah judul dokumen & persentase zoom di atas Viewport (contoh: "Bakso Buyer Newer Model - FIKIFOW @ 15%")
    let tinggi_tab = 22.0;
    let rect_tab = Rect::from_min_size(area_penuh.min, Vec2::new(area_penuh.width(), tinggi_tab));
    let rect_kerja = Rect::from_min_max(
        Pos2::new(area_penuh.min.x + ukuran_ruler, area_penuh.min.y + tinggi_tab + ukuran_ruler),
        area_penuh.max,
    );

    let palet = PaletViewport::dari(tema);
    let painter = ui.painter_at(area_penuh);
    let warna_bg = Color32::from_rgb(
        tema.warna_latar_viewport[0],
        tema.warna_latar_viewport[1],
        tema.warna_latar_viewport[2],
    );
    painter.rect_filled(area_penuh, 0.0, warna_bg);

    // Tab Judul Dokumen + Zoom %
    painter.rect_filled(rect_tab, 0.0, palet.tab);
    let persentase_zoom = (state_vp.zoom * 100.0).round() as i32;
    // Tanda `*` menandakan ada perubahan yang belum disimpan (Unsaved Changes).
    let tanda_belum_simpan = if state_ui.belum_disimpan { "*" } else { "" };
    let judul_tab = format!(
        "{}{} @ {}%",
        proyek.nama_dokumen, tanda_belum_simpan, persentase_zoom
    );
    painter.text(
        Pos2::new(rect_tab.min.x + 10.0, rect_tab.center().y),
        egui::Align2::LEFT_CENTER,
        judul_tab,
        egui::FontId::proportional(12.0),
        palet.teks_tab,
    );

    // Interaksi Pan & Zoom pada area kerja (zoom tepat ke posisi kursor mouse)
    let pusat_vp = rect_kerja.center();
    let respon_vp = ui.allocate_rect(rect_kerja, Sense::click_and_drag());
    if respon_vp.dragged_by(egui::PointerButton::Middle)
        || respon_vp.dragged_by(egui::PointerButton::Secondary)
    {
        state_vp.pan += respon_vp.drag_delta();
    }
    if respon_vp.hovered() {
        let scroll = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 0.1 {
            let faktor = if scroll > 0.0 { 1.1 } else { 0.9 };
            let zoom_baru = (state_vp.zoom * faktor).clamp(0.05, 8.0);
            if let Some(pos_kursor) = respon_vp.hover_pos() {
                let dunia_kursor = state_vp.layar_ke_dunia(pusat_vp, pos_kursor);
                state_vp.zoom = zoom_baru;
                state_vp.pan = Vec2::new(
                    pos_kursor.x - pusat_vp.x - dunia_kursor[0] * zoom_baru,
                    pos_kursor.y - pusat_vp.y - dunia_kursor[1] * zoom_baru,
                );
            } else {
                state_vp.zoom = zoom_baru;
            }
        }
    }

    // === Pelacakan kursor untuk HUD koordinat & info spasial MCP ===
    state_vp.rect_kerja_terakhir = rect_kerja;
    match ctx.pointer_latest_pos() {
        Some(pos) if rect_kerja.contains(pos) => {
            let dunia = state_vp.layar_ke_dunia(pusat_vp, pos);
            state_vp.posisi_kursor_dunia = Some(dunia);
            state_vp.posisi_kursor_piksel_kanvas = Some(dunia_ke_piksel_kanvas(
                dunia,
                proyek.lebar_kanvas,
                proyek.tinggi_kanvas,
            ));
            state_vp.kursor_di_dalam_kanvas =
                titik_di_dalam_kanvas(dunia, proyek.lebar_kanvas, proyek.tinggi_kanvas);
        }
        _ => {
            state_vp.posisi_kursor_dunia = None;
            state_vp.posisi_kursor_piksel_kanvas = None;
            state_vp.kursor_di_dalam_kanvas = false;
        }
    }

    let painter_kerja = ui.painter_at(rect_kerja);

    // === Universal Transform Gizmo ===
    // Input pointer dibaca sekali di sini agar gizmo, drag titik kontrol, dan
    // Pixel-Accurate Layer Picking memakai state mouse frame yang sama.
    let (primary_pressed, primary_down, pointer_pos) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.latest_pos(),
        )
    });
    // Ctrl (Windows/Linux) atau Command (macOS) untuk reposisi pin tanpa deformasi.
    let ctrl_aktif = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
    // Alt pada cincin rotasi Bone God mengedit Fake Rotation (bukan True Rotation).
    let alt_aktif = ctx.input(|i| i.modifiers.alt);
    let snap = snap_gizmo(state_ui);
    let izinkan_bone_gizmo =
        state_ui.mode_toolbox_viewport == ModeToolBoxViewport::BoneGod;
    let info_gizmo = if state_ui.tampilkan_gizmo_transform {
        info_gizmo_terpilih(proyek, state_vp, pusat_vp, izinkan_bone_gizmo)
    } else {
        None
    };
    // Toggle (toolbar / keybind Q) yang mematikan gizmo juga membatalkan drag aktif,
    // supaya transform tidak terus berubah saat mouse masih ditahan.
    if !state_ui.tampilkan_gizmo_transform {
        state_vp.drag_gizmo = None;
    }
    if !primary_down {
        state_vp.drag_gizmo = None;
        state_vp.drag_rotasi_bone = None;
    } else if primary_pressed {
        // Handle gizmo diprioritaskan sebelum hit-test Warp/Spline/Bone & pixel picking.
        state_vp.drag_gizmo = None;
        if respon_vp.hovered() {
            if let (Some(info), Some(pos_ptr)) = (info_gizmo.as_ref(), pointer_pos) {
                if let Some(mode) = mode_di_titik(&info.geometri(), [pos_ptr.x, pos_ptr.y]) {
                    let titik_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                    if info.adalah_bone {
                        // Cincin rotasi Bone: Alt = Fake Rotation, tanpa Alt = True Rotation.
                        if mode == ModeDragGizmo::PutarRotasi {
                            let awal = proyek
                                .daftar_bone
                                .iter()
                                .find(|b| b.id_unik == info.id_node)
                                .map(|b| (b.rotasi_lokal_derajat, b.rotasi_palsu_derajat));
                            if let Some((rotasi_true_awal, rotasi_palsu_awal)) = awal {
                                // Satu langkah Undo untuk seluruh drag rotasi bone.
                                riwayat.catat_undo_sebelum_aksi(&*proyek, "rotate bone");
                                state_vp.drag_rotasi_bone = Some(DragRotasiBone {
                                    id_bone: info.id_node.clone(),
                                    rotasi_true_awal,
                                    rotasi_palsu_awal,
                                    pusat_dunia: [
                                        (info.pusat_layar.x - pusat_vp.x - state_vp.pan.x)
                                            / state_vp.zoom.max(0.01),
                                        (info.pusat_layar.y - pusat_vp.y - state_vp.pan.y)
                                            / state_vp.zoom.max(0.01),
                                    ],
                                    sudut_mulai_rad: sudut_terhadap(
                                        [
                                            (info.pusat_layar.x - pusat_vp.x - state_vp.pan.x)
                                                / state_vp.zoom.max(0.01),
                                            (info.pusat_layar.y - pusat_vp.y - state_vp.pan.y)
                                                / state_vp.zoom.max(0.01),
                                        ],
                                        titik_dunia,
                                    ),
                                    palsu: alt_aktif,
                                });
                            }
                        }
                    } else if let Some(node) = proyek.folder_character.cari_node(&info.id_node) {
                        // Satu langkah Undo untuk seluruh drag gizmo.
                        riwayat.catat_undo_sebelum_aksi(&*proyek, "transform");
                        state_vp.drag_gizmo = Some(DragGizmo::baru(
                            info.id_node.clone(),
                            &node.transformasi,
                            mode,
                            titik_dunia,
                        ));
                    }
                }
            }
        }
    }
    // Selama tombol ditahan: hitung ulang transformasi dari kondisi awal drag.
    if primary_down {
        if let (Some(drag), Some(pos_ptr)) = (state_vp.drag_gizmo.clone(), pointer_pos) {
            let titik_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
            if let Some(node) = proyek.folder_character.cari_node_mut(&drag.id_node) {
                terapkan_drag_gizmo(&mut node.transformasi, &drag, titik_dunia, snap);
            }
        }
        if let (Some(drag), Some(pos_ptr)) = (state_vp.drag_rotasi_bone.clone(), pointer_pos) {
            let titik_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
            let delta = (sudut_terhadap(drag.pusat_dunia, titik_dunia)
                - drag.sudut_mulai_rad)
                .to_degrees();
            if let Some(bone) = proyek
                .daftar_bone
                .iter_mut()
                .find(|b| b.id_unik == drag.id_bone)
            {
                if drag.palsu {
                    bone.rotasi_palsu_derajat = snap.snap_rotasi(drag.rotasi_palsu_awal + delta);
                } else {
                    bone.rotasi_lokal_derajat = snap.snap_rotasi(drag.rotasi_true_awal + delta);
                }
                state_ui.belum_disimpan = true;
            }
        }
    }

    // === Bone God: klik = Point Bone, klik & drag = Long Bone ===
    let mode_bone_god = state_ui.mode_toolbox_viewport == ModeToolBoxViewport::BoneGod;
    if mode_bone_god {
        if primary_pressed
            && respon_vp.hovered()
            && state_vp.drag_gizmo.is_none()
            && state_vp.drag_rotasi_bone.is_none()
        {
            // Jangan mulai membuat bone saat klik mengenai handle Universal Transform Gizmo.
            let kena_gizmo = match (info_gizmo.as_ref(), pointer_pos) {
                (Some(info), Some(p)) => {
                    mode_di_titik(&info.geometri(), [p.x, p.y]).is_some()
                }
                _ => false,
            };
            if !kena_gizmo {
                if let Some(p) = pointer_pos {
                    let dunia = state_vp.layar_ke_dunia(pusat_vp, p);
                    state_vp.bone_god_mulai = Some(dunia);
                    state_vp.bone_god_layar_mulai = Some([p.x, p.y]);
                    state_vp.bone_god_pratinjau = Some(dunia);
                }
            }
        }
        if primary_down {
            if let (true, Some(p)) = (state_vp.bone_god_mulai.is_some(), pointer_pos) {
                state_vp.bone_god_pratinjau = Some(state_vp.layar_ke_dunia(pusat_vp, p));
            }
        } else if let Some(mulai) = state_vp.bone_god_mulai.take() {
            let mulai_layar = state_vp.bone_god_layar_mulai.take();
            let akhir = state_vp.bone_god_pratinjau.take();
            if let (Some(mulai_layar), Some(akhir)) = (mulai_layar, akhir) {
                let jarak_layar = match pointer_pos {
                    Some(p) => {
                        ((p.x - mulai_layar[0]).powi(2) + (p.y - mulai_layar[1]).powi(2)).sqrt()
                    }
                    None => ((akhir[0] - mulai[0]) * state_vp.zoom)
                        .hypot((akhir[1] - mulai[1]) * state_vp.zoom),
                };
                riwayat.catat_undo_sebelum_aksi(&*proyek, "create bone");
                if jarak_layar < AMBANG_DRAG_BONE_GOD {
                    let id_bone = proyek.buat_bone_god(mulai, 0.0, 0.0);
                    state_ui.tambah_log("BONE", format!("Created Point Bone '{}'", id_bone));
                } else {
                    let dx = akhir[0] - mulai[0];
                    let dy = akhir[1] - mulai[1];
                    let mut panjang = (dx * dx + dy * dy).sqrt();
                    // Konvensi bone: 0° = atas → sudut = atan2(dx, -dy).
                    let mut sudut = dx.atan2(-dy).to_degrees();
                    if snap.aktif {
                        // Panjang disnap ke kelipatan `snap_pixel` layar dalam satuan dunia.
                        let langkah = (snap.pixel / state_vp.zoom.max(0.01)).max(0.0001);
                        panjang = (panjang / langkah).round() * langkah;
                        sudut = snap.snap_rotasi(sudut);
                    }
                    let id_bone = proyek.buat_bone_god(
                        mulai,
                        panjang.clamp(0.0, PANJANG_BONE_MAKS),
                        sudut,
                    );
                    state_ui.tambah_log(
                        "BONE",
                        format!("Created Long Bone '{}'", id_bone),
                    );
                }
            }
            state_vp.bone_god_layar_mulai = None;
            state_vp.bone_god_pratinjau = None;
        }
    }

    // Vertex God: update drag vertex (deformasi biasa / edit topologi+UV).
    if primary_down && state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod {
        if let (Some(snap), Some(pos_ptr)) = (state_ui.vertex_drag_snapshot.clone(), pointer_pos) {
            if let Some(node) = proyek.folder_character.cari_node(&snap.id_layer).cloned() {
                let lokal_awal = crate::model::pemilihan::dunia_ke_lokal(&node, snap.pointer_dunia_awal);
                let lokal_sekarang =
                    crate::model::pemilihan::dunia_ke_lokal(&node, state_vp.layar_ke_dunia(pusat_vp, pos_ptr));
                let delta = [lokal_sekarang[0] - lokal_awal[0], lokal_sekarang[1] - lokal_awal[1]];
                if let Some(mesh) = proyek.peta_mesh.get_mut(&snap.id_layer) {
                    if let Some(v) = mesh.daftar_vertex.get_mut(snap.indeks_vertex) {
                        v.posisi_saat_ini = [
                            snap.posisi_saat_ini_vertex[0] + delta[0],
                            snap.posisi_saat_ini_vertex[1] + delta[1],
                        ];
                        if state_ui.vertex_drag_edit_topologi {
                            v.posisi_awal = [
                                snap.posisi_awal_vertex[0] + delta[0],
                                snap.posisi_awal_vertex[1] + delta[1],
                            ];
                            if let Some(gbr) = node.data_gambar.as_ref() {
                                let lebar = (gbr.lebar as f32).max(1.0);
                                let tinggi = (gbr.tinggi as f32).max(1.0);
                                // Samakan dengan formula UV meshing (`uv_lokal`): posisi lokal
                                // berpusat di 0, jadi tambah 0.5 sebelum di-clamp 0..=1.
                                v.uv = [
                                    ((v.posisi_awal[0] / lebar) + 0.5).clamp(0.0, 1.0),
                                    ((v.posisi_awal[1] / tinggi) + 0.5).clamp(0.0, 1.0),
                                ];
                            }
                        }
                        state_ui.belum_disimpan = true;
                    }
                }
            }
        }
    }

    // Ctrl + Left Drag pada pin spline (mode `Spline Pin`): pindahkan pin tanpa
    // mendeformasi mesh. `posisi_awal` & `posisi_saat_ini` digeser bersama-sama,
    // jadi kurva awal & kurva saat ini tetap identik.
    if !primary_down {
        state_vp.pin_reposisi_baru_selesai = state_vp.drag_reposisi_pin.take().is_some();
    } else if primary_pressed
        && ctrl_aktif
        && state_ui.tampilkan_spline_god
        && state_ui.alat_aktif == AlatViewport::SplinePin
        && respon_vp.hovered()
        && state_vp.drag_gizmo.is_none()
    {
        if let Some(pos_ptr) = pointer_pos {
            if let Some((id_layer, indeks)) =
                pin_spline_di_titik(&proyek, state_vp, pusat_vp, pos_ptr, 18.0)
            {
                let pin = proyek
                    .daftar_spline_deformer
                    .iter()
                    .find(|s| s.id_layer_mesh == id_layer)
                    .and_then(|s| s.daftar_pin.get(indeks))
                    .cloned();
                if let Some(pin) = pin {
                    riwayat.catat_undo_sebelum_aksi(&*proyek, "reposition pin");
                    state_vp.pin_spline_sedang_diseret = None;
                    state_vp.drag_reposisi_pin = Some(DragReposisiPin {
                        id_layer_mesh: id_layer,
                        indeks,
                        posisi_awal: pin.posisi_awal,
                        posisi_saat_ini: pin.posisi_saat_ini,
                        titik_tekan: state_vp.layar_ke_dunia(pusat_vp, pos_ptr),
                    });
                }
            }
        }
    }

    // Gambar Canvas Artboard + Checkerboard transparan
    let w_kanvas = proyek.lebar_kanvas as f32 * state_vp.zoom;
    let h_kanvas = proyek.tinggi_kanvas as f32 * state_vp.zoom;
    let min_kanvas = state_vp.dunia_ke_layar(
        pusat_vp,
        [
            -(proyek.lebar_kanvas as f32) * 0.5,
            -(proyek.tinggi_kanvas as f32) * 0.5,
        ],
    );
    let rect_kanvas = Rect::from_min_size(min_kanvas, Vec2::new(w_kanvas, h_kanvas));

    gambar_checkerboard(
        ctx,
        state_vp,
        &painter_kerja,
        rect_kanvas,
        16.0 * state_vp.zoom.clamp(0.4, 2.0),
        &palet,
    );
    if state_vp.opasitas_kanvas_solid > 0.001 {
        let alpha_bg = (state_vp.opasitas_kanvas_solid.clamp(0.0, 1.0) * 255.0) as u8;
        let warna_solid = Color32::from_rgba_unmultiplied(
            state_vp.warna_kanvas_solid.r(),
            state_vp.warna_kanvas_solid.g(),
            state_vp.warna_kanvas_solid.b(),
            alpha_bg,
        );
        painter_kerja.rect_filled(rect_kanvas, 0.0, warna_solid);
    }
    painter_kerja.rect_stroke(rect_kanvas, 0.0, Stroke::new(1.0, palet.garis_kanvas));
    state_vp.rect_kanvas_terakhir = rect_kanvas;

    let pakai_gl_kanvas = state_vp.renderer_gl.is_some();
    let pakai_custom_kanvas = pakai_gl_kanvas || state_vp.pakai_wgpu_kanvas;
    let mut perlu_reset_gl = false;

    // Filter sampling melekat pada tekstur, jadi saat `View > Smoothing` berubah
    // cache dibuang lebih dulu lalu semuanya di-upload ulang dengan opsi baru.
    if state_vp.penyaring_terpasang != Some(pengaturan.penyaring_tampilan) {
        state_vp.tekstur_cache.clear();
        state_vp.opasitas_terpasang.clear();
        state_vp.semua_tekstur_siap = false;
        state_vp.tekstur_gl_siap.clear();
        perlu_reset_gl = true;
        state_vp.penyaring_terpasang = Some(pengaturan.penyaring_tampilan);
    }

    // Upload tekstur yang belum ada di GPU. Gunakan dirty flag: kalau sudah semua siap, skip traversal.
    if state_ui.perlu_reset_cache_tekstur {
        // PSD baru diimpor: bersihkan cache lama dan reset dirty flag
        state_vp.tekstur_cache.clear();
        state_vp.opasitas_terpasang.clear();
        state_vp.semua_tekstur_siap = false;
        state_vp.tekstur_gl_siap.clear();
        perlu_reset_gl = true;
        state_ui.perlu_reset_cache_tekstur = false;
    }
    if !pakai_custom_kanvas && !state_vp.semua_tekstur_siap {
        let sebelum = state_vp.tekstur_cache.len();
        unggah_tekstur_layer(
            &mut proyek.folder_character,
            ctx,
            state_vp,
            pengaturan.penyaring_tampilan.opsi_tekstur(),
        );
        let sesudah = state_vp.tekstur_cache.len();
        if sesudah > sebelum {
            // Masih ada upload baru → repaint sekali lagi untuk batch berikutnya
            ctx.request_repaint();
        } else {
            // Tidak ada upload baru → semua sudah siap
            state_vp.semua_tekstur_siap = true;
        }
    }

    // Kumpulkan daftar layer Character dari bawah ke atas (reverse dari urutan Hierarchy atas-ke-bawah)
    let mut urutan_render: Vec<(&NodeHierarki, f32)> = Vec::new();
    kumpulkan_layer_render(&proyek.folder_character, 1.0, &mut urutan_render);
    urutan_render.reverse();

    let mut perlu_reupload_opasitas = false;
    let mut pending_uploads_gl: Vec<DataTeksturGlUpload> = Vec::new();
    let mut daftar_gambar_gl: Vec<PerintahGambarLayerGl> = Vec::new();

    // Pose skinning bone dibangun sekali per frame (klon; pangkal bone asli
    // tidak diubah di sini) dan dipakai semua jalur posisi vertex:
    // tekstur mesh, wireframe, dan overlay Vertex God.
    let pose_skinning = bangun_pose_skinning(&proyek.daftar_bone);

    for (node, opasitas_efektif) in &urutan_render {
        if !node.terlihat {
            continue;
        }
        // Cek apakah punya Clipping Mask yang valid
        let memiliki_mask_aktif = !node.daftar_clipping_mask.is_empty()
            && node
                .daftar_clipping_mask
                .iter()
                .all(|m| proyek.apakah_layer_ada_di_character(m));

        // Cari Spline & Warp Deformer yang terikat pada layer ini (dipakai baik untuk tekstur maupun wireframe)
        let spline_opt = proyek.cari_spline_efektif_layer(&node.id_unik);
        let warp_opt = proyek
            .daftar_warp_deformer
            .iter()
            .find(|w| w.daftar_layer_terikat.contains(&node.id_unik));
        let mesh_opt = proyek.peta_mesh.get(&node.id_unik);

        // Kurva awal/saat ini disiapkan sekali per layer, bukan per vertex.
        let spline_siap = spline_opt.and_then(|s| s.siapkan_deformasi());
        let batas_rect_tekstur = mesh_opt.map(|m| (m.lebar_layer.max(1.0), m.tinggi_layer.max(1.0)));
        let hitung_posisi_vertex = |v_pos: [f32; 2], awal: [f32; 2], bobot: &HashMap<String, f32>| -> Pos2 {
            let v_pos = match batas_rect_tekstur {
                Some((w, h)) => clamp_posisi_render_tekstur(v_pos, awal, w, h),
                None => v_pos,
            };
            let mut p = posisi_lokal_ke_dunia(node, v_pos);
            p = deformasi_titik_oleh_bone(p, bobot, &pose_skinning);
            if let Some(siap) = spline_siap.as_ref() {
                p = siap.deformasi(p);
            } else if let Some(sp) = spline_opt {
                p = sp.deformasi_titik_spline(p);
            }
            if let Some(wd) = warp_opt {
                p = wd.deformasi_titik(p);
            }
            state_vp.dunia_ke_layar(pusat_vp, p)
        };

        // Gambar tekstur raster:
        // - Jika backend OpenGL (`pakai_gl_kanvas`): kumpulkan ke `daftar_gambar_gl` (straight-alpha GLSL).
        // - Jika backend wgpu (DX12/Vulkan): render langsung via `egui::Painter`.
        if let Some(ref gambar) = node.data_gambar {
            let alpha_f = opasitas_efektif.clamp(0.0, 1.0);
            let alpha = (alpha_f * 255.0) as u8;
            if alpha == 0 {
                continue;
            }

            let sedang_terdeformasi = spline_opt.is_some()
                || warp_opt.is_some()
                || mesh_opt.map_or(false, |m| {
                    m.daftar_vertex.iter().any(|v| {
                        (v.posisi_saat_ini[0] - v.posisi_awal[0]).abs() > 1e-3
                            || (v.posisi_saat_ini[1] - v.posisi_awal[1]).abs() > 1e-3
                            // Skinning hanya memicu jalur mesh bila benar-benar
                            // menggeser vertex dari rest (bobot ada tapi bone di
                            // rest = identitas -> tetap quad statis yang bersih).
                            || {
                                let p_rest = posisi_lokal_ke_dunia(node, v.posisi_awal);
                                let p_skin = deformasi_titik_oleh_bone(
                                    posisi_lokal_ke_dunia(node, v.posisi_saat_ini),
                                    &v.bobot_tulang,
                                    &pose_skinning,
                                );
                                (p_skin[0] - p_rest[0]).abs() > 1e-3
                                    || (p_skin[1] - p_rest[1]).abs() > 1e-3
                            }
                    })
                });

            if pakai_custom_kanvas {
                if !state_vp.tekstur_gl_siap.contains(&node.id_unik) {
                    if let Some(ref piksel) = gambar.piksel_rgba {
                        pending_uploads_gl.push(DataTeksturGlUpload {
                            id_unik: node.id_unik.clone(),
                            lebar: gambar.lebar,
                            tinggi: gambar.tinggi,
                            piksel_rgba: (**piksel).clone(),
                        });
                    }
                }

                let color_gl = if memiliki_mask_aktif {
                    [235.0 / 255.0, 250.0 / 255.0, 1.0, alpha_f]
                } else {
                    [1.0, 1.0, 1.0, alpha_f]
                };

                let mut cmd = PerintahGambarLayerGl {
                    id_unik: node.id_unik.clone(),
                    vertices: Vec::new(),
                    indices: Vec::new(),
                };

                if let (true, Some(mesh)) = (sedang_terdeformasi, mesh_opt) {
                    cmd.vertices.reserve(mesh.daftar_vertex.len());
                    for v in &mesh.daftar_vertex {
                        let p = hitung_posisi_vertex(v.posisi_saat_ini, v.posisi_awal, &v.bobot_tulang);
                        cmd.vertices.push(VertexKanvasGl {
                            pos: [p.x, p.y],
                            uv: uv_render_vertex(v, mesh),
                            color: color_gl,
                        });
                    }
                    cmd.indices.reserve(mesh.daftar_segitiga.len() * 3);
                    for tri in &mesh.daftar_segitiga {
                        if tri.indeks[0] < cmd.vertices.len()
                            && tri.indeks[1] < cmd.vertices.len()
                            && tri.indeks[2] < cmd.vertices.len()
                        {
                            cmd.indices.push(tri.indeks[0] as u32);
                            cmd.indices.push(tri.indeks[1] as u32);
                            cmd.indices.push(tri.indeks[2] as u32);
                        }
                    }
                } else if spline_opt.is_some() || warp_opt.is_some() {
                    let div = 8usize;
                    let w_lokal = gambar.lebar as f32;
                    let h_lokal = gambar.tinggi as f32;
                    for iy in 0..=div {
                        let fy = iy as f32 / div as f32;
                        for ix in 0..=div {
                            let fx = ix as f32 / div as f32;
                            let lx = (fx - 0.5) * w_lokal;
                            let ly = (fy - 0.5) * h_lokal;
                            let p = hitung_posisi_vertex([lx, ly], [lx, ly], &HashMap::new());
                            cmd.vertices.push(VertexKanvasGl {
                                pos: [p.x, p.y],
                                uv: [fx, fy],
                                color: color_gl,
                            });
                        }
                    }
                    let cols = div + 1;
                    for iy in 0..div {
                        for ix in 0..div {
                            let i00 = (iy * cols + ix) as u32;
                            let i10 = (iy * cols + ix + 1) as u32;
                            let i01 = ((iy + 1) * cols + ix) as u32;
                            let i11 = ((iy + 1) * cols + ix + 1) as u32;
                            cmd.indices.extend_from_slice(&[i00, i10, i11, i00, i11, i01]);
                        }
                    }
                } else {
                    // Layer statis: quad 4 sudut yang ikut skala & rotasi mengelilingi pusat layer.
                    cmd.vertices = sudut_quad_layer(gambar.lebar, gambar.tinggi)
                        .iter()
                        .zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
                        .map(|(lokal, uv)| {
                            let p = state_vp
                                .dunia_ke_layar(pusat_vp, posisi_lokal_ke_dunia(node, *lokal));
                            VertexKanvasGl {
                                pos: [p.x, p.y],
                                uv,
                                color: color_gl,
                            }
                        })
                        .collect();
                    cmd.indices = vec![0, 1, 2, 0, 2, 3];
                }

                daftar_gambar_gl.push(cmd);
            } else {
                if state_vp.opasitas_terpasang.get(&node.id_unik).copied() != Some(alpha) {
                    perlu_reupload_opasitas = true;
                }
                if let Some(tekstur) = state_vp.tekstur_cache.get(&node.id_unik) {
                    let tint = if memiliki_mask_aktif {
                        Color32::from_rgb(235, 250, 255)
                    } else {
                        Color32::WHITE
                    };
                    let tint_premul = tint;

                    if let (true, Some(mesh)) = (sedang_terdeformasi, mesh_opt) {
                        let mut egui_mesh = egui::Mesh::with_texture(tekstur.id());
                        egui_mesh.vertices.reserve(mesh.daftar_vertex.len());
                        for v in &mesh.daftar_vertex {
                            let uv = uv_render_vertex(v, mesh);
                            egui_mesh.vertices.push(egui::epaint::Vertex {
                                pos: hitung_posisi_vertex(v.posisi_saat_ini, v.posisi_awal, &v.bobot_tulang),
                                uv: Pos2::new(uv[0], uv[1]),
                                color: tint_premul,
                            });
                        }
                        for tri in &mesh.daftar_segitiga {
                            if tri.indeks[0] < egui_mesh.vertices.len()
                                && tri.indeks[1] < egui_mesh.vertices.len()
                                && tri.indeks[2] < egui_mesh.vertices.len()
                            {
                                egui_mesh.add_triangle(
                                    tri.indeks[0] as u32,
                                    tri.indeks[1] as u32,
                                    tri.indeks[2] as u32,
                                );
                            }
                        }
                        painter_kerja.add(egui::Shape::mesh(egui_mesh));
                    } else if spline_opt.is_some() || warp_opt.is_some() {
                        let div = 8usize;
                        let w_lokal = gambar.lebar as f32;
                        let h_lokal = gambar.tinggi as f32;
                        let mut egui_mesh = egui::Mesh::with_texture(tekstur.id());
                        for iy in 0..=div {
                            let fy = iy as f32 / div as f32;
                            for ix in 0..=div {
                                let fx = ix as f32 / div as f32;
                                let lx = (fx - 0.5) * w_lokal;
                                let ly = (fy - 0.5) * h_lokal;
                                egui_mesh.vertices.push(egui::epaint::Vertex {
                                    pos: hitung_posisi_vertex([lx, ly], [lx, ly], &HashMap::new()),
                                    uv: Pos2::new(fx, fy),
                                    color: tint_premul,
                                });
                            }
                        }
                        let cols = div + 1;
                        for iy in 0..div {
                            for ix in 0..div {
                                let i00 = (iy * cols + ix) as u32;
                                let i10 = (iy * cols + ix + 1) as u32;
                                let i01 = ((iy + 1) * cols + ix) as u32;
                                let i11 = ((iy + 1) * cols + ix + 1) as u32;
                                egui_mesh.add_triangle(i00, i10, i11);
                                egui_mesh.add_triangle(i00, i11, i01);
                            }
                        }
                        painter_kerja.add(egui::Shape::mesh(egui_mesh));
                    } else {
                        // Layer statis: quad bertekstur yang ikut rotasi layer.
                        let mut egui_mesh = egui::Mesh::with_texture(tekstur.id());
                        for (lokal, uv) in sudut_quad_layer(gambar.lebar, gambar.tinggi)
                            .iter()
                            .zip([[0.0f32, 0.0f32], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
                        {
                            egui_mesh.vertices.push(egui::epaint::Vertex {
                                pos: state_vp
                                    .dunia_ke_layar(pusat_vp, posisi_lokal_ke_dunia(node, *lokal)),
                                uv: Pos2::new(uv[0], uv[1]),
                                color: tint_premul,
                            });
                        }
                        egui_mesh.add_triangle(0, 1, 2);
                        egui_mesh.add_triangle(0, 2, 3);
                        painter_kerja.add(egui::Shape::mesh(egui_mesh));
                    }
                }
            }
        }
    }

    for data in &pending_uploads_gl {
        state_vp.tekstur_gl_siap.insert(data.id_unik.clone());
    }

    if pakai_gl_kanvas && (!daftar_gambar_gl.is_empty() || perlu_reset_gl) {
        if let Some(ref gl_arc) = state_vp.renderer_gl {
            let gl_arc_cb = Arc::clone(gl_arc);
            let penyaring_aktif = pengaturan.penyaring_tampilan;
            let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                if let Ok(mut renderer) = gl_arc_cb.lock() {
                    if perlu_reset_gl {
                        renderer.bersihkan_tekstur(gl);
                        renderer.penyaring_terpasang = Some(penyaring_aktif);
                    }
                    for data in &pending_uploads_gl {
                        renderer.pastikan_tekstur(gl, data, penyaring_aktif);
                    }
                    let vp = info.viewport_in_pixels();
                    let ppp = info.pixels_per_point;
                    let vp_min_y_px =
                        info.screen_size_px[1] as f32 - (vp.from_bottom_px + vp.height_px) as f32;
                    let viewport_points = [
                        vp.left_px as f32 / ppp,
                        vp_min_y_px / ppp,
                        vp.width_px as f32 / ppp,
                        vp.height_px as f32 / ppp,
                    ];
                    renderer.gambar_daftar_layer(gl, viewport_points, &daftar_gambar_gl);
                }
            });
            painter_kerja.add(egui::Shape::Callback(egui::PaintCallback {
                rect: rect_kerja,
                callback: Arc::new(cb),
            }));
        }
    } else if state_vp.pakai_wgpu_kanvas && (!daftar_gambar_gl.is_empty() || perlu_reset_gl) {
        let cb = CallbackKanvasWgpu {
            perlu_reset: perlu_reset_gl,
            penyaring: pengaturan.penyaring_tampilan,
            pending_uploads: Arc::new(pending_uploads_gl),
            daftar_gambar: Arc::new(daftar_gambar_gl),
            viewport_points: [
                rect_kerja.min.x,
                rect_kerja.min.y,
                rect_kerja.width(),
                rect_kerja.height(),
            ],
        };
        painter_kerja.add(eframe::egui_wgpu::Callback::new_paint_callback(
            rect_kerja,
            cb,
        ));
    }

    // Render wireframe Mesh & titik Weight Paint di atas seluruh tekstur layer
    for (node, _) in &urutan_render {
        if !node.terlihat {
            continue;
        }
        let spline_opt = proyek.cari_spline_efektif_layer(&node.id_unik);
        let warp_opt = proyek
            .daftar_warp_deformer
            .iter()
            .find(|w| w.daftar_layer_terikat.contains(&node.id_unik));
        let mesh_opt = proyek.peta_mesh.get(&node.id_unik);

        // Kurva awal/saat ini disiapkan sekali per layer, bukan per vertex.
        let spline_siap = spline_opt.and_then(|s| s.siapkan_deformasi());
        let hitung_posisi_vertex = |v_pos: [f32; 2], bobot: &HashMap<String, f32>| -> Pos2 {
            let mut p = posisi_lokal_ke_dunia(node, v_pos);
            p = deformasi_titik_oleh_bone(p, bobot, &pose_skinning);
            if let Some(siap) = spline_siap.as_ref() {
                p = siap.deformasi(p);
            } else if let Some(sp) = spline_opt {
                p = sp.deformasi_titik_spline(p);
            }
            if let Some(wd) = warp_opt {
                p = wd.deformasi_titik(p);
            }
            state_vp.dunia_ke_layar(pusat_vp, p)
        };

        // Wireframe Mesh hanya tampil saat mode Vertex God / Weight Paint,
        // supaya tidak menutupi tekstur layer saat mode lain aktif.
        let tampilkan_wireframe = state_ui.alat_aktif == AlatViewport::WeightPaint
            || state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod;
        if let (true, Some(mesh)) = (tampilkan_wireframe, mesh_opt) {
            let terpilih = state_ui_terpilih(proyek, &node.id_unik);
            let warna_kawat = Color32::from_rgba_unmultiplied(
                pengaturan.warna_mesh_inline_point[0],
                pengaturan.warna_mesh_inline_point[1],
                pengaturan.warna_mesh_inline_point[2],
                pengaturan.warna_mesh_inline_point[3],
            );

            for tri in &mesh.daftar_segitiga {
                let p0 = hitung_posisi_vertex(mesh.daftar_vertex[tri.indeks[0]].posisi_saat_ini, &mesh.daftar_vertex[tri.indeks[0]].bobot_tulang);
                let p1 = hitung_posisi_vertex(mesh.daftar_vertex[tri.indeks[1]].posisi_saat_ini, &mesh.daftar_vertex[tri.indeks[1]].bobot_tulang);
                let p2 = hitung_posisi_vertex(mesh.daftar_vertex[tri.indeks[2]].posisi_saat_ini, &mesh.daftar_vertex[tri.indeks[2]].bobot_tulang);
                painter_kerja.line_segment([p0, p1], Stroke::new(1.0_f32, warna_kawat));
                painter_kerja.line_segment([p1, p2], Stroke::new(1.0_f32, warna_kawat));
                painter_kerja.line_segment([p2, p0], Stroke::new(1.0_f32, warna_kawat));
            }

            // Garis keliling Cincin Auto Outline (biru tua tebal) bila layer memiliki cincin outline
            let titik_outline_layar: Vec<Pos2> = mesh
                .daftar_vertex
                .iter()
                .filter(|v| v.adalah_outline)
                .map(|v| hitung_posisi_vertex(v.posisi_saat_ini, &v.bobot_tulang))
                .collect();
            if titik_outline_layar.len() >= 3 {
                let warna_garis_outline = if terpilih {
                    Color32::from_rgba_unmultiplied(
                        pengaturan.warna_mesh_outline[0],
                        pengaturan.warna_mesh_outline[1],
                        pengaturan.warna_mesh_outline[2],
                        pengaturan.warna_mesh_outline[3],
                    )
                } else {
                    Color32::from_rgba_unmultiplied(
                        pengaturan.warna_mesh_outline[0],
                        pengaturan.warna_mesh_outline[1],
                        pengaturan.warna_mesh_outline[2],
                        (pengaturan.warna_mesh_outline[3] as u16 * 90 / 255) as u8,
                    )
                };
                let tebal_outline = if terpilih { 2.0_f32 } else { 1.2_f32 };
                for idx in 0..titik_outline_layar.len() {
                    let a = titik_outline_layar[idx];
                    let b = titik_outline_layar[(idx + 1) % titik_outline_layar.len()];
                    painter_kerja.line_segment([a, b], Stroke::new(tebal_outline, warna_garis_outline));
                }
            }

            // Visualisasi titik vertex / Weight Paint.
            // Vertex God: handle vertex digambar oleh overlay khusus (dengan hover/drag).
            let tampilkan_titik_vertex = state_ui.alat_aktif == AlatViewport::WeightPaint
                || (terpilih && state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod);
            if tampilkan_titik_vertex
                && state_ui.mode_toolbox_viewport != ModeToolBoxViewport::VertexGod
            {
                // Pewarnaan Weight Paint menampilkan bobot bone TARGET saja
                // (bukan maksimum semua bone), agar sapuan kuas langsung terlihat.
                let bone_target_tampil = if state_ui.alat_aktif == AlatViewport::WeightPaint {
                    bone_target_weight_paint(
                        &proyek.daftar_bone,
                        &node.id_unik,
                        proyek.id_terpilih.as_deref(),
                        state_ui.bone_weight_paint_terpilih.as_deref(),
                    )
                } else {
                    None
                };
                // Vertex terdekat dari kursor (layer terpilih saja) untuk label angka hover.
                let hover_terdekat: Option<(Pos2, f32)> =
                    if state_ui.alat_aktif == AlatViewport::WeightPaint && terpilih {
                        respon_vp.hover_pos().and_then(|hover| {
                            mesh.daftar_vertex
                                .iter()
                                .map(|v| {
                                    let p = hitung_posisi_vertex(
                                        v.posisi_saat_ini,
                                        &v.bobot_tulang,
                                    );
                                    let w = bone_target_tampil
                                        .as_ref()
                                        .map(|id| v.bobot_tulang.get(id).copied().unwrap_or(0.0))
                                        .unwrap_or(0.0);
                                    (hover.distance(p), p, w)
                                })
                                .filter(|(d, _, _)| *d < 16.0)
                                .min_by(|a, b| a.0.total_cmp(&b.0))
                                .map(|(_, p, w)| (p, w))
                        })
                    } else {
                        None
                    };
                for v in &mesh.daftar_vertex {
                    let p_layar = hitung_posisi_vertex(v.posisi_saat_ini, &v.bobot_tulang);
                    let bobot_tampil = bone_target_tampil
                        .as_ref()
                        .map(|id| v.bobot_tulang.get(id).copied().unwrap_or(0.0))
                        .unwrap_or(0.0);
                    if state_ui.alat_aktif == AlatViewport::WeightPaint {
                        let warna = warna_bobot(bobot_tampil);
                        painter_kerja.circle_filled(p_layar, 4.2_f32, warna);
                        painter_kerja.circle_stroke(
                            p_layar,
                            4.2_f32,
                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(20, 20, 20, 180)),
                        );
                    } else if v.adalah_outline {
                        painter_kerja.circle_filled(
                            p_layar,
                            3.8_f32,
                            Color32::from_rgba_unmultiplied(
                                pengaturan.warna_mesh_outline_pin[0],
                                pengaturan.warna_mesh_outline_pin[1],
                                pengaturan.warna_mesh_outline_pin[2],
                                pengaturan.warna_mesh_outline_pin[3],
                            ),
                        );
                        painter_kerja.circle_stroke(
                            p_layar,
                            3.8_f32,
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    pengaturan.warna_mesh_outline[0],
                                    pengaturan.warna_mesh_outline[1],
                                    pengaturan.warna_mesh_outline[2],
                                    pengaturan.warna_mesh_outline[3],
                                ),
                            ),
                        );
                    } else {
                        // Titik vertex internal & batas siluet (!adalah_outline)
                        // memakai warna Mesh Inline Pin.
                        painter_kerja.circle_filled(
                            p_layar,
                            2.6_f32,
                            Color32::from_rgba_unmultiplied(
                                pengaturan.warna_mesh_inline_pin[0],
                                pengaturan.warna_mesh_inline_pin[1],
                                pengaturan.warna_mesh_inline_pin[2],
                                pengaturan.warna_mesh_inline_pin[3],
                            ),
                        );
                    }
                }
                // Label angka bobot pada vertex terdekat dari kursor.
                if let Some((p_hover, w_hover)) = hover_terdekat {
                    painter_kerja.circle_stroke(
                        p_hover,
                        6.5_f32,
                        Stroke::new(1.5, Color32::WHITE),
                    );
                    let teks = match &bone_target_tampil {
                        Some(id) => format!("{id}: {:.0}%", w_hover * 100.0),
                        None => format!("{:.0}%", w_hover * 100.0),
                    };
                    let lebar_teks = teks.chars().count() as f32 * 7.2 + 10.0;
                    let rect_label = Rect::from_min_size(
                        p_hover + Vec2::new(10.0, -10.0),
                        Vec2::new(lebar_teks, 18.0),
                    );
                    painter_kerja.rect_filled(
                        rect_label,
                        3.0,
                        Color32::from_rgba_unmultiplied(0, 0, 0, 190),
                    );
                    painter_kerja.text(
                        rect_label.left_center() + Vec2::new(5.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        teks,
                        egui::FontId::monospace(11.0),
                        Color32::WHITE,
                    );
                }
            }
        }
    }
    if perlu_reupload_opasitas {
        state_vp.semua_tekstur_siap = false;
    }

    // Vertex God overlay: titik vertex layer terpilih + hover highlight.
    if state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod {
        if let Some(id_layer) =
            layer_target_vertex_god(proyek, state_vp, pusat_vp, pointer_pos)
        {
            if let (Some(node), Some(mesh)) = (
                proyek.folder_character.cari_node(&id_layer).cloned(),
                proyek.peta_mesh.get(&id_layer),
            ) {
                let spline_opt = proyek.cari_spline_efektif_layer(&id_layer).cloned();
                let warp_opt = proyek
                    .daftar_warp_deformer
                    .iter()
                    .find(|w| w.daftar_layer_terikat.contains(&id_layer))
                    .cloned();
                let spline_siap = spline_opt.as_ref().and_then(|s| s.siapkan_deformasi());
                let hitung = |v_pos: [f32; 2], bobot: &HashMap<String, f32>| -> Pos2 {
                    let mut p = posisi_lokal_ke_dunia(&node, v_pos);
                    p = deformasi_titik_oleh_bone(p, bobot, &pose_skinning);
                    if let Some(siap) = spline_siap.as_ref() {
                        p = siap.deformasi(p);
                    } else if let Some(sp) = spline_opt.as_ref() {
                        p = sp.deformasi_titik_spline(p);
                    }
                    if let Some(wd) = warp_opt.as_ref() {
                        p = wd.deformasi_titik(p);
                    }
                    state_vp.dunia_ke_layar(pusat_vp, p)
                };
                // Hover detection (saat tidak sedang drag).
                if !primary_down {
                    let mut kandidat: Option<(usize, f32)> = None;
                    if let Some(pos_ptr) = respon_vp.hover_pos().or(pointer_pos) {
                        for (idx, v) in mesh.daftar_vertex.iter().enumerate() {
                            let jarak = pos_ptr.distance(hitung(v.posisi_saat_ini, &v.bobot_tulang));
                            if jarak <= 12.0 && kandidat.map_or(true, |(_, j)| jarak < j) {
                                kandidat = Some((idx, jarak));
                            }
                        }
                    }
                    state_ui.vertex_hover_mesh = kandidat.map(|(i, _)| i);
                }
                for (idx, v) in mesh.daftar_vertex.iter().enumerate() {
                    let p = hitung(v.posisi_saat_ini, &v.bobot_tulang);
                    let hover = state_ui.vertex_hover_mesh == Some(idx);
                    let drag = state_ui.vertex_drag_mesh == Some(idx);
                    let (radius, warna_isi, warna_tepi) = if drag {
                        (6.5, Color32::from_rgb(255, 210, 80), Color32::WHITE)
                    } else if hover {
                        (5.8, Color32::from_rgb(120, 220, 255), Color32::WHITE)
                    } else {
                        (4.0, Color32::from_rgb(255, 255, 255), Color32::from_rgb(30, 30, 30))
                    };
                    painter_kerja.circle_filled(p, radius, warna_isi);
                    painter_kerja.circle_stroke(p, radius, Stroke::new(1.0, warna_tepi));
                }
            }
        }
    } else if !primary_down {
        state_ui.vertex_hover_mesh = None;
    }

    // Garis bantu sumbu tengah digambar di atas seluruh layer PSD agar tidak tertutup
    if pengaturan.tampilkan_sumbu_tengah {
        let pusat_kanvas = state_vp.dunia_ke_layar(pusat_vp, [0.0, 0.0]);
        let warna_guides = pengaturan.warna_guides_color32();
        painter_kerja.line_segment(
            [
                Pos2::new(pusat_kanvas.x, rect_kanvas.min.y),
                Pos2::new(pusat_kanvas.x, rect_kanvas.max.y),
            ],
            Stroke::new(1.0, warna_guides),
        );
        painter_kerja.line_segment(
            [
                Pos2::new(rect_kanvas.min.x, pusat_kanvas.y),
                Pos2::new(rect_kanvas.max.x, pusat_kanvas.y),
            ],
            Stroke::new(1.0, warna_guides),
        );
    }

    // Interaksi Weight Paint atau Spline Pin saat klik/drag di Viewport
    if let Some(pos_pointer) = respon_vp.interact_pointer_pos() {
        let pos_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_pointer);
        if state_ui.alat_aktif == AlatViewport::WeightPaint
            && (respon_vp.clicked() || respon_vp.dragged_by(egui::PointerButton::Primary))
        {
            if let Some(id_terpilih) = proyek.id_terpilih.clone() {
                let id_bone = bone_target_weight_paint(
                    &proyek.daftar_bone,
                    &id_terpilih,
                    proyek.id_terpilih.as_deref(),
                    state_ui.bone_weight_paint_terpilih.as_deref(),
                );
                if let (Some(id_bone), Some(node)) = (
                    id_bone,
                    proyek.folder_character.cari_node(&id_terpilih).cloned(),
                ) {
                    // Kuas bekerja di ruang LOKAL layer (posisi vertex), bukan
                    // dunia — tanpa konversi ini sapuan tidak pernah mengenai
                    // vertex layer yang posisinya tidak di origin kanvas.
                    let pusat_lokal = dunia_ke_lokal(&node, pos_dunia);
                    let skala = node.transformasi.skala;
                    let skala_xy = (skala[0].abs() * skala[1].abs()).sqrt();
                    let radius_lokal = state_ui.radius_kuas_weight
                        / if skala_xy > 1e-3 { skala_xy } else { 1.0 };
                    if let Some(mesh) = proyek.peta_mesh.get_mut(&id_terpilih) {
                        let mode_tambah_efektif = state_ui.tambah_bobot_weight && !alt_aktif;
                        hitung_bobot_vertex(
                            mesh,
                            &id_bone,
                            pusat_lokal,
                            radius_lokal,
                            state_ui.kekuatan_kuas_weight,
                            mode_tambah_efektif,
                        );
                    }
                }
            }
        } else if state_ui.alat_aktif == AlatViewport::SplinePin && state_ui.tampilkan_spline_god {
            // Klik kanan selalu menambah pin; klik kiri hanya di area kosong (bukan di
            // atas pin yang sudah ada) dan bukan bagian dari drag pin.
            let klik_kanan = respon_vp.clicked_by(egui::PointerButton::Secondary);
            let kena_pin = pin_spline_di_titik(&proyek, state_vp, pusat_vp, pos_pointer, 12.0)
                .is_some();
            let klik_kiri_kosong = respon_vp.clicked_by(egui::PointerButton::Primary)
                && !ctrl_aktif
                && !kena_pin
                && !state_vp.pin_reposisi_baru_selesai
                && state_vp.pin_spline_sedang_diseret.is_none()
                && state_vp.drag_reposisi_pin.is_none();
            if klik_kanan || klik_kiri_kosong {
                if let Some(id_terpilih) = proyek.id_terpilih.clone() {
                    if proyek.peta_mesh.contains_key(&id_terpilih) {
                        riwayat.catat_undo_sebelum_aksi(&*proyek, "add spline pin");
                        if let Some(id_pin) =
                            proyek.tambah_spline_pin_pada_layer(&id_terpilih, pos_dunia)
                        {
                            state_ui.tambah_log(
                                "SPLINE",
                                format!("Added '{}' to '{}'", id_pin, id_terpilih),
                            );
                        }
                    }
                }
            }
        }
    }

    // Lingkaran kuas Weight Paint
    if state_ui.alat_aktif == AlatViewport::WeightPaint {
        if let Some(hover_pos) = respon_vp.hover_pos() {
            let mode_tambah_efektif = state_ui.tambah_bobot_weight && !alt_aktif;
            let warna_kuas = if mode_tambah_efektif {
                Color32::from_rgb(255, 110, 80)
            } else {
                Color32::from_rgb(90, 170, 255)
            };
            painter_kerja.circle_stroke(
                hover_pos,
                state_ui.radius_kuas_weight * state_vp.zoom,
                Stroke::new(1.5, warna_kuas),
            );
        }
    }

    // Input pointer sudah dibaca di awal frame (dipakai juga oleh Universal Transform Gizmo).
    let hover_pos_vp = respon_vp.hover_pos();

    let mode_vertex_god = state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod;

    if !primary_down {
        state_vp.titik_warp_sedang_diseret = None;
        state_vp.pin_spline_sedang_diseret = None;
        state_vp.bone_sedang_diseret = None;
        state_ui.vertex_drag_mesh = None;
        state_ui.vertex_drag_snapshot = None;
        state_ui.vertex_drag_edit_topologi = false;
    } else if primary_pressed
        && mode_vertex_god
        && respon_vp.hovered()
        && state_vp.drag_gizmo.is_none()
    {
        // Vertex God: hit-test vertex pada layer mesh target (terpilih atau
        // layer mesh terdekat dari kursor).
        state_ui.vertex_hover_mesh = None;
        if let Some(pos_ptr) = pointer_pos {
            if let Some(id_layer) =
                layer_target_vertex_god(proyek, state_vp, pusat_vp, pointer_pos)
            {
                if let Some(mesh) = proyek.peta_mesh.get(&id_layer).cloned() {
                    // Hitung posisi layar tiap vertex (pakai transform node + deformasi aktif).
                    if let Some(node) = proyek.folder_character.cari_node(&id_layer).cloned() {
                        let spline_opt = proyek.cari_spline_efektif_layer(&id_layer).cloned();
                        let warp_opt = proyek
                            .daftar_warp_deformer
                            .iter()
                            .find(|w| w.daftar_layer_terikat.contains(&id_layer))
                            .cloned();
                        let spline_siap = spline_opt.as_ref().and_then(|s| s.siapkan_deformasi());
                        let mut kandidat: Option<(usize, f32)> = None;
                        for (idx, v) in mesh.daftar_vertex.iter().enumerate() {
                            let mut p = posisi_lokal_ke_dunia(&node, v.posisi_saat_ini);
                            p = deformasi_titik_oleh_bone(p, &v.bobot_tulang, &pose_skinning);
                            if let Some(siap) = spline_siap.as_ref() {
                                p = siap.deformasi(p);
                            } else if let Some(sp) = spline_opt.as_ref() {
                                p = sp.deformasi_titik_spline(p);
                            }
                            if let Some(wd) = warp_opt.as_ref() {
                                p = wd.deformasi_titik(p);
                            }
                            let jarak = pos_ptr.distance(state_vp.dunia_ke_layar(pusat_vp, p));
                            if jarak <= 12.0 && kandidat.map_or(true, |(_, j)| jarak < j) {
                                kandidat = Some((idx, jarak));
                            }
                        }
                        if let Some((idx, _)) = kandidat {
                            let v = &mesh.daftar_vertex[idx];
                            riwayat.catat_undo_sebelum_aksi(&*proyek, "edit vertex");
                            // Layer mesh yang di-grab langsung menjadi layer aktif.
                            proyek.id_terpilih = Some(id_layer.clone());
                            state_ui.vertex_drag_mesh = Some(idx);
                            state_ui.vertex_drag_edit_topologi = ctrl_aktif;
                            state_ui.vertex_drag_snapshot = Some(crate::ui::VertexDragSnapshot {
                                id_layer: id_layer.clone(),
                                indeks_vertex: idx,
                                posisi_awal_vertex: v.posisi_awal,
                                posisi_saat_ini_vertex: v.posisi_saat_ini,
                                uv_awal: v.uv,
                                pointer_dunia_awal: state_vp.layar_ke_dunia(pusat_vp, pos_ptr),
                            });
                        }
                    }
                }
            }
        }
    } else if primary_pressed
        && respon_vp.hovered()
        && matches!(
            state_ui.alat_aktif,
            AlatViewport::Select | AlatViewport::SplinePin
        )
        && state_vp.drag_gizmo.is_none()
        && state_vp.drag_reposisi_pin.is_none()
        && !mode_vertex_god
        && !mode_bone_god
    {
        if let Some(pos_ptr) = pointer_pos {
            let radius_klik = 18.0f32;
            // Mode `Spline Pin` hanya mengurus pin spline; Warp/Bone/Pixel Picking di `Select`.
            let mode_select = state_ui.alat_aktif == AlatViewport::Select;
            let mut kandidat_warp: Option<(String, usize, f32)> = None;
            for wd in proyek.daftar_warp_deformer.iter().filter(|_| mode_select) {
                for (idx, titik) in wd.titik_kontrol.iter().enumerate() {
                    let jarak = pos_ptr.distance(state_vp.dunia_ke_layar(pusat_vp, *titik));
                    if jarak < radius_klik
                        && kandidat_warp.as_ref().map_or(true, |k| jarak < k.2)
                    {
                        kandidat_warp = Some((wd.id_unik.clone(), idx, jarak));
                    }
                }
            }
            if let Some((id_wd, idx, _)) = kandidat_warp {
                riwayat.catat_undo_sebelum_aksi(&*proyek, "warp point drag");
                state_vp.titik_warp_sedang_diseret = Some((id_wd, idx));
            } else {
                let mut kandidat_spline: Option<(String, usize, f32)> = None;
                if state_ui.tampilkan_spline_god {
                    for spline in &proyek.daftar_spline_deformer {
                        for (i, pin) in spline.daftar_pin.iter().enumerate() {
                            let jarak = pos_ptr
                                .distance(state_vp.dunia_ke_layar(pusat_vp, pin.posisi_saat_ini));
                            if jarak < radius_klik
                                && kandidat_spline.as_ref().map_or(true, |k| jarak < k.2)
                            {
                                kandidat_spline = Some((spline.id_layer_mesh.clone(), i, jarak));
                            }
                        }
                    }
                }
                if let Some((id_sp, idx, _)) = kandidat_spline {
                    riwayat.catat_undo_sebelum_aksi(&*proyek, "spline pin drag");
                    state_vp.pin_spline_sedang_diseret = Some((id_sp, idx));
                } else if mode_select {
                    let pose_cek = hitung_fk_rantai(&mut proyek.daftar_bone);
                    let mut kandidat_bone: Option<(String, f32)> = None;
                    for (idx, (pangkal_chk, _, rotasi_chk)) in pose_cek.iter().enumerate() {
                        let bone = &proyek.daftar_bone[idx];
                        // Handle Bone mengikuti arah visual (True + Fake Rotation).
                        let arah = arah_bone_derajat(bone.rotasi_visual_derajat(*rotasi_chk));
                        let ujung_dunia = [
                            pangkal_chk[0] + bone.panjang * arah[0],
                            pangkal_chk[1] + bone.panjang * arah[1],
                        ];
                        let titik_handle = if bone.apakah_point_bone() {
                            *pangkal_chk
                        } else {
                            ujung_dunia
                        };
                        let jarak =
                            pos_ptr.distance(state_vp.dunia_ke_layar(pusat_vp, titik_handle));
                        if jarak < radius_klik
                            && kandidat_bone.as_ref().map_or(true, |k| jarak < k.1)
                        {
                            kandidat_bone = Some((bone.id_unik.clone(), jarak));
                        }
                    }
                    if let Some((id_b, _)) = kandidat_bone {
                        riwayat.catat_undo_sebelum_aksi(&*proyek, "bone drag");
                        state_vp.bone_sedang_diseret = Some(id_b);
                    } else {
                        // Tidak mengenai handle rig mana pun → Pixel-Accurate Layer Picking:
                        // telusuri layer dari depan ke belakang dan pilih yang pikselnya
                        // tidak transparan pada titik klik. Klik di area kosong tidak
                        // mengubah pilihan (pan/zoom tetap aman).
                        let titik_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                        if let Some(id_layer) = pilih_layer_di_titik(&*proyek, titik_dunia) {
                            // Buka seluruh folder induk agar layer terlihat di Hierarchy.
                            proyek.folder_character.buka_jalur_ke_node(&id_layer);
                            proyek.id_terpilih = Some(id_layer.clone());
                            // Picu auto-scroll sekali di panel Hierarchy.
                            state_ui.id_baru_dipilih_viewport = Some(id_layer);
                        }
                    }
                }
            }
        }
    }

    // Gambar & interaksi Warp Deformer (2D Grid Cage)
    let warna_warp = Color32::from_rgb(
        tema.warna_warp_grid[0],
        tema.warna_warp_grid[1],
        tema.warna_warp_grid[2],
    );
    for wd in &mut proyek.daftar_warp_deformer {
        let cols = wd.warp_division_w + 1;
        let rows = wd.warp_division_h + 1;
        // Garis horizontal & vertikal grid
        for r in 0..rows {
            for c in 0..cols {
                let idx = r * cols + c;
                if idx >= wd.titik_kontrol.len() {
                    continue;
                }
                let p = state_vp.dunia_ke_layar(pusat_vp, wd.titik_kontrol[idx]);
                if c + 1 < cols {
                    let p_kanan = state_vp.dunia_ke_layar(pusat_vp, wd.titik_kontrol[idx + 1]);
                    painter_kerja.line_segment([p, p_kanan], Stroke::new(1.2, warna_warp));
                }
                if r + 1 < rows {
                    let p_bawah = state_vp.dunia_ke_layar(pusat_vp, wd.titik_kontrol[idx + cols]);
                    painter_kerja.line_segment([p, p_bawah], Stroke::new(1.2, warna_warp));
                }
            }
        }

        // Titik kontrol draggable
        for (idx, titik) in wd.titik_kontrol.iter_mut().enumerate() {
            let sedang_diseret = state_vp
                .titik_warp_sedang_diseret
                .as_ref()
                .map_or(false, |(id_aktif, idx_aktif)| {
                    id_aktif == &wd.id_unik && *idx_aktif == idx
                });

            if sedang_diseret && primary_down && state_ui.alat_aktif == AlatViewport::Select {
                if let Some(pos_ptr) = pointer_pos {
                    *titik = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                }
            }

            let p_layar = state_vp.dunia_ke_layar(pusat_vp, *titik);
            let sedang_hover = hover_pos_vp.map_or(false, |hp| hp.distance(p_layar) < 16.0);
            if sedang_diseret || sedang_hover {
                painter_kerja.circle_filled(p_layar, 6.5, warna_warp);
                painter_kerja.circle_stroke(p_layar, 6.5, Stroke::new(1.5, Color32::WHITE));
            } else {
                painter_kerja.circle_filled(p_layar, 4.5, warna_warp);
            }
        }
    }

    // Gambar & interaksi Spline Mesh Deformer (kurva Catmull-Rom mulus)
    if state_ui.tampilkan_spline_god {
        let id_terpilih_spline = proyek.id_terpilih.clone();
        for spline in &mut proyek.daftar_spline_deformer {
        let jumlah_pin = spline.daftar_pin.len();

        // 1) Update posisi pin sesuai drag yang sedang berjalan.
        for i in 0..jumlah_pin {
            let info_reposisi = state_vp
                .drag_reposisi_pin
                .as_ref()
                .filter(|d| d.id_layer_mesh == spline.id_layer_mesh && d.indeks == i)
                .cloned();
            if let (Some(drag), Some(pos_ptr)) = (info_reposisi, pointer_pos) {
                if primary_down {
                    let dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                    let delta = [
                        dunia[0] - drag.titik_tekan[0],
                        dunia[1] - drag.titik_tekan[1],
                    ];
                    let pin = &mut spline.daftar_pin[i];
                    pin.posisi_awal = [
                        drag.posisi_awal[0] + delta[0],
                        drag.posisi_awal[1] + delta[1],
                    ];
                    pin.posisi_saat_ini = [
                        drag.posisi_saat_ini[0] + delta[0],
                        drag.posisi_saat_ini[1] + delta[1],
                    ];
                }
                continue;
            }

            let sedang_diseret = state_vp
                .pin_spline_sedang_diseret
                .as_ref()
                .map_or(false, |(id_aktif, idx_aktif)| {
                    id_aktif == &spline.id_layer_mesh && *idx_aktif == i
                });
            if sedang_diseret
                && primary_down
                && matches!(
                    state_ui.alat_aktif,
                    AlatViewport::Select | AlatViewport::SplinePin
                )
            {
                if let Some(pos_ptr) = pointer_pos {
                    // Soft-pin propagation: pin tetangga di dalam `Deform Path Width`
                    // ikut tertarik elastis, sehingga kurva & mesh tidak patah.
                    let target = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                    let lama = spline.daftar_pin[i].posisi_saat_ini;
                    spline.geser_pin_dengan_pengaruh(
                        i,
                        [target[0] - lama[0], target[1] - lama[1]],
                    );
                }
            }
        }

        // 2) Garis kurva halus antar-pin (bukan garis lurus patah).
        let titik_kurva: Vec<Pos2> = spline
            .polyline_saat_ini()
            .into_iter()
            .map(|t| state_vp.dunia_ke_layar(pusat_vp, t))
            .collect();
        if titik_kurva.len() >= 2 {
            painter_kerja.add(egui::Shape::line(
                titik_kurva,
                Stroke::new(2.0_f32, Color32::from_rgb(240, 120, 255)),
            ));
        }

        // 3) Pin, indikator radius pengaruh, dan highlight mode reposisi.
        let lebar_pengaruh = spline.lebar_pengaruh;
        let kekerasan = spline.kekerasan;
        for i in 0..jumlah_pin {
            let pin = &spline.daftar_pin[i];
            let p_layar = state_vp.dunia_ke_layar(pusat_vp, pin.posisi_saat_ini);
            let sedang_diseret = state_vp
                .pin_spline_sedang_diseret
                .as_ref()
                .map_or(false, |(id_aktif, idx_aktif)| {
                    id_aktif == &spline.id_layer_mesh && *idx_aktif == i
                });
            let sedang_reposisi = state_vp.drag_reposisi_pin.as_ref().map_or(false, |d| {
                d.id_layer_mesh == spline.id_layer_mesh && d.indeks == i
            });
            let terpilih = id_terpilih_spline.as_deref() == Some(pin.id_unik.as_str())
                || id_terpilih_spline.as_deref() == Some(spline.id_layer_mesh.as_str());

            if terpilih || sedang_diseret || sedang_reposisi {
                let radius_layar = (lebar_pengaruh * 0.5).max(1.0) * state_vp.zoom;
                painter_kerja.circle_stroke(
                    p_layar,
                    radius_layar,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(240, 120, 255, 70)),
                );
                let inti_layar = (kekerasan.clamp(0.0, 1.0) * radius_layar).max(0.0);
                if inti_layar > 1.5 {
                    painter_kerja.circle_stroke(
                        p_layar,
                        inti_layar,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 210, 90, 90)),
                    );
                }
            }

            painter_kerja.circle_filled(
                p_layar,
                if sedang_diseret || sedang_reposisi {
                    6.5
                } else {
                    5.0
                },
                Color32::from_rgb(240, 120, 255),
            );

            if sedang_reposisi {
                painter_kerja.circle_stroke(
                    p_layar,
                    11.0,
                    Stroke::new(2.0_f32, Color32::from_rgb(0, 225, 255)),
                );
                painter_kerja.text(
                    p_layar + Vec2::new(14.0, -18.0),
                    egui::Align2::LEFT_BOTTOM,
                    "Repositioning Pin (No Mesh Deformation)",
                    egui::FontId::proportional(11.0),
                    Color32::from_rgb(0, 225, 255),
                );
            }
        }
        }
    }

    // Gambar & interaksi Bone System (FK & IK)
    let pose_bone = hitung_fk_rantai(&mut proyek.daftar_bone);
    let warna_bone = Color32::from_rgb(
        tema.warna_tulang[0],
        tema.warna_tulang[1],
        tema.warna_tulang[2],
    );
    for (idx, (pangkal, _ujung, rotasi_true)) in pose_bone.iter().enumerate() {
        let p0 = state_vp.dunia_ke_layar(pusat_vp, *pangkal);
        let id_bone = proyek.daftar_bone[idx].id_unik.clone();
        let terpilih = state_ui_terpilih(proyek, &id_bone);
        let warna = if terpilih {
            Color32::from_rgb(255, 245, 130)
        } else {
            warna_bone
        };

        // Dua lapis visual dari pangkal yang sama:
        // 1. Fake Rotation — panel penuh seperti sebelumnya, kini lebih fat (tebal).
        //    Arah visual = True Rotation dunia + Fake Rotation (rest orientation).
        // 2. True Rotation — di atasnya, setengah panjang dan ramping, arah True murni
        //    (tanpa Fake Rotation), agar arah kinematika asli tetap terlihat.
        // Point Bone (`panjang == 0`) hanya digambar sekali (crosshair).
        let sudut_visual = proyek.daftar_bone[idx].rotasi_visual_derajat(*rotasi_true);
        let panjang = proyek.daftar_bone[idx].panjang;
        let panjang_layar = panjang * state_vp.zoom;
        gambar_bone_visual(
            &painter_kerja,
            p0,
            sudut_visual,
            panjang_layar,
            warna,
            terpilih,
            FAKTOR_LEBAR_BONE_FAKE,
            OPASITAS_BONE_FAKE,
        );
        if panjang_layar > 0.5 {
            gambar_bone_visual(
                &painter_kerja,
                p0,
                *rotasi_true,
                panjang_bone_true_layar(panjang_layar),
                WARNA_BONE_TRUE_ROTATION,
                terpilih,
                FAKTOR_LEBAR_BONE_TRUE,
                OPASITAS_BONE_TRUE,
            );
        }

        // Drag ujung bone untuk memutar (FK) atau menggerakkan target (IK)
        if state_ui.alat_aktif == AlatViewport::Select && primary_down {
            if let Some(ref id_aktif) = state_vp.bone_sedang_diseret {
                if id_aktif == &id_bone {
                    if let Some(pos_ptr) = pointer_pos {
                        let target_dunia = state_vp.layar_ke_dunia(pusat_vp, pos_ptr);
                        // Rotasi induk = rotasi dunia True - rotasi lokal bone ini.
                        let rotasi_induk =
                            *rotasi_true - proyek.daftar_bone[idx].rotasi_lokal_derajat;
                        let bone = &mut proyek.daftar_bone[idx];
                        if bone.mode_kinematika == ModeKinematika::IK {
                            bone.target_ik.posisi_target = target_dunia;
                            let (r1, _r2) = hitung_ik_dua_tulang(
                                bone.posisi_pangkal,
                                bone.panjang,
                                bone.panjang * 0.85,
                                target_dunia,
                                bone.target_ik.balik_tekukan,
                            );
                            bone.rotasi_lokal_derajat = r1;
                        } else {
                            let dx = target_dunia[0] - bone.posisi_pangkal[0];
                            let dy = target_dunia[1] - bone.posisi_pangkal[1];
                            // Konvensi bone: 0° = atas → sudut = atan2(dx, -dy).
                            let sudut_target = dx.atan2(-dy).to_degrees();
                            // Kursor mengikuti arah visual, jadi kurangi Fake Rotation
                            // dan rotasi induk agar True Rotation konsisten.
                            let true_baru =
                                sudut_target - bone.rotasi_palsu_derajat - rotasi_induk;
                            bone.rotasi_lokal_derajat = snap.snap_rotasi(true_baru);
                        }
                    }
                }
            }
        }
    }

    // Pratinjau Long Bone selama drag Bone God berlangsung.
    if mode_bone_god && primary_down {
        if let (Some(mulai), Some(akhir)) = (state_vp.bone_god_mulai, state_vp.bone_god_pratinjau) {
            let p0 = state_vp.dunia_ke_layar(pusat_vp, mulai);
            let p1 = state_vp.dunia_ke_layar(pusat_vp, akhir);
            let dx = akhir[0] - mulai[0];
            let dy = akhir[1] - mulai[1];
            let panjang_layar = p0.distance(p1);
            if panjang_layar >= AMBANG_DRAG_BONE_GOD {
                let sudut = dx.atan2(-dy).to_degrees();
                gambar_bone_visual(
                    &painter_kerja,
                    p0,
                    sudut,
                    panjang_layar,
                    Color32::from_rgb(0, 235, 255),
                    true,
                    FAKTOR_LEBAR_BONE_FAKE,
                    OPASITAS_BONE_FAKE,
                );
            }
        }
    }

    // Universal Transform Gizmo digambar paling atas (di atas tekstur, wireframe,
    // titik kontrol, dan garis bantu) dengan ukuran layar yang konstan.
    if let Some(info) = saring_gizmo_aktif(
        state_ui.tampilkan_gizmo_transform && !state_vp.sembunyikan_overlay_mcp,
        info_gizmo_terpilih(proyek, state_vp, pusat_vp, izinkan_bone_gizmo),
    ) {
        gambar_gizmo_transform(&painter_kerja, &info, state_vp.drag_gizmo.as_ref());
    }

    // Penggaris Piksel (Rulers) di sisi atas dan kiri Viewport
    if tampilkan_rulers {
        gambar_rulers(
            &painter,
            area_penuh,
            rect_kerja,
            tinggi_tab,
            ukuran_ruler,
            proyek.lebar_kanvas as f32,
            proyek.tinggi_kanvas as f32,
            state_vp,
            &palet,
        );
    }

    // Kontrol mengambang Warna Kanvas + Opacity (pojok kiri atas area kerja)
    egui::Area::new(egui::Id::new("kontrol_warna_kanvas_vp"))
        .fixed_pos(Pos2::new(rect_kerja.min.x + 8.0, rect_kerja.min.y + 8.0))
        .show(ctx, |ui| {
            // Overlay disembunyikan saat MCP meminta tangkapan canvas-only.
            if state_vp.sembunyikan_overlay_mcp {
                return;
            }
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Canvas:");
                    let mut rgb = [
                        state_vp.warna_kanvas_solid.r(),
                        state_vp.warna_kanvas_solid.g(),
                        state_vp.warna_kanvas_solid.b(),
                    ];
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        state_vp.warna_kanvas_solid = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    }
                    let mut persen = state_vp.opasitas_kanvas_solid * 100.0;
                    if ui
                        .add(
                            egui::Slider::new(&mut persen, 0.0..=100.0)
                                .show_value(true)
                                .suffix("%"),
                        )
                        .changed()
                    {
                        state_vp.opasitas_kanvas_solid = (persen / 100.0).clamp(0.0, 1.0);
                    }
                });
            });
        });

    // Toolbar vertikal mengambang di bawah kontrol Canvas (dock slot tombol Viewport).
    egui::Area::new(egui::Id::new("toolbar_vertikal_vp"))
        .fixed_pos(Pos2::new(rect_kerja.min.x + 8.0, rect_kerja.min.y + 46.0))
        .show(ctx, |ui| {
            // Overlay disembunyikan saat MCP meminta tangkapan canvas-only.
            if state_vp.sembunyikan_overlay_mcp {
                return;
            }
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.vertical(|ui| {
                    let ringkasan_gizmo = pengaturan.keybinds.toggle_gizmo_transform.ringkasan();
                    let ringkasan_vertices = pengaturan.keybinds.toggle_vertex_god.ringkasan();
                    let ringkasan_spline = pengaturan.keybinds.toggle_spline_god.ringkasan();

                    let tombol_toolbox = |ui: &mut egui::Ui,
                                          aktif: bool,
                                          tooltip: String,
                                          gambar_ikon: &dyn Fn(&egui::Painter, Pos2, Color32)| {
                        let latar = if aktif {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.weak_bg_fill
                        };
                        let warna_ikon = if aktif {
                            warna_ikon_kontras(latar)
                        } else {
                            ui.visuals().widgets.inactive.fg_stroke.color
                        };
                        let tombol = egui::Button::new("")
                            .fill(latar)
                            .min_size(Vec2::splat(28.0))
                            .stroke(Stroke::new(
                                1.0_f32,
                                ui.visuals().widgets.noninteractive.bg_stroke.color,
                            ));
                        let respon = ui.add(tombol).on_hover_text(tooltip);
                        gambar_ikon(ui.painter(), respon.rect.center(), warna_ikon);
                        respon
                    };

                    // 1) Universal Transform Gizmo
                    let aktif_gizmo = state_ui.tampilkan_gizmo_transform
                        && state_ui.mode_toolbox_viewport == ModeToolBoxViewport::UniversalTransformGizmo;
                    let tooltip_gizmo = if ringkasan_gizmo.is_empty() {
                        ModeToolBoxViewport::UniversalTransformGizmo.tooltip_lengkap()
                    } else {
                        format!(
                            "ToolBox: Universal Transform Gizmo ({})\n{}",
                            ringkasan_gizmo,
                            ModeToolBoxViewport::UniversalTransformGizmo.deskripsi_tooltip()
                        )
                    };
                    let respon_gizmo = tombol_toolbox(ui, aktif_gizmo, tooltip_gizmo, &|p, pusat, warna| {
                        let s = Stroke::new(1.2_f32, warna);
                        p.circle_stroke(pusat, 7.5, s);
                        p.line_segment(
                            [Pos2::new(pusat.x - 12.0, pusat.y), Pos2::new(pusat.x + 12.0, pusat.y)],
                            s,
                        );
                        p.line_segment(
                            [Pos2::new(pusat.x, pusat.y - 12.0), Pos2::new(pusat.x, pusat.y + 12.0)],
                            s,
                        );
                    });
                    if respon_gizmo.clicked() {
                        let akan_aktif = !(state_ui.tampilkan_gizmo_transform
                            && state_ui.mode_toolbox_viewport == ModeToolBoxViewport::UniversalTransformGizmo);
                        state_ui.tampilkan_gizmo_transform = akan_aktif;
                        state_ui.mode_toolbox_viewport = ModeToolBoxViewport::UniversalTransformGizmo;
                        if akan_aktif {
                            state_ui.vertex_drag_mesh = None;
                            state_ui.vertex_hover_mesh = None;
                            state_ui.vertex_drag_snapshot = None;
                        }
                    }

                    // 2) Vertex God
                    let aktif_vertices = state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod;
                    let tooltip_vertices = if ringkasan_vertices.is_empty() {
                        ModeToolBoxViewport::VertexGod.tooltip_lengkap()
                    } else {
                        format!(
                            "ToolBox: Vertex God ({})\n{}",
                            ringkasan_vertices,
                            ModeToolBoxViewport::VertexGod.deskripsi_tooltip()
                        )
                    };
                    let respon_vertices = tombol_toolbox(ui, aktif_vertices, tooltip_vertices, &|p, pusat, warna| {
                        let s = Stroke::new(1.1_f32, warna);
                        // Segitiga wireframe + titik vertex
                        let a = Pos2::new(pusat.x, pusat.y - 9.0);
                        let b = Pos2::new(pusat.x - 9.0, pusat.y + 7.0);
                        let c = Pos2::new(pusat.x + 9.0, pusat.y + 7.0);
                        p.line_segment([a, b], s);
                        p.line_segment([b, c], s);
                        p.line_segment([c, a], s);
                        for pt in [a, b, c, Pos2::new(pusat.x, pusat.y + 1.0)] {
                            p.circle_filled(pt, 1.8, warna);
                        }
                    });
                    if respon_vertices.clicked() {
                        if state_ui.mode_toolbox_viewport == ModeToolBoxViewport::VertexGod {
                            state_ui.mode_toolbox_viewport = ModeToolBoxViewport::UniversalTransformGizmo;
                            state_ui.tampilkan_gizmo_transform = true;
                        } else {
                            state_ui.mode_toolbox_viewport = ModeToolBoxViewport::VertexGod;
                            state_ui.tampilkan_gizmo_transform = false;
                            state_vp.drag_gizmo = None;
                        }
                        state_ui.vertex_drag_mesh = None;
                        state_ui.vertex_hover_mesh = None;
                        state_ui.vertex_drag_snapshot = None;
                    }

                    // 3) Spline God
                    let aktif_spline = state_ui.tampilkan_spline_god;
                    let tooltip_spline = if ringkasan_spline.is_empty() {
                        ModeToolBoxViewport::SplineGod.tooltip_lengkap()
                    } else {
                        format!(
                            "ToolBox: Spline God ({})\n{}",
                            ringkasan_spline,
                            ModeToolBoxViewport::SplineGod.deskripsi_tooltip()
                        )
                    };
                    let respon_spline = tombol_toolbox(ui, aktif_spline, tooltip_spline, &|p, pusat, warna| {
                        let s = Stroke::new(1.3_f32, warna);
                        // Kurva spline sederhana dengan 3 pin
                        let p0 = Pos2::new(pusat.x - 10.0, pusat.y + 6.0);
                        let p1 = Pos2::new(pusat.x - 2.0, pusat.y - 7.0);
                        let p2 = Pos2::new(pusat.x + 10.0, pusat.y + 2.0);
                        let sampel = 12;
                        let mut prev = p0;
                        for i in 1..=sampel {
                            let t = i as f32 / sampel as f32;
                            // Quadratic bezier visual
                            let x = (1.0 - t) * (1.0 - t) * p0.x + 2.0 * (1.0 - t) * t * p1.x + t * t * p2.x;
                            let y = (1.0 - t) * (1.0 - t) * p0.y + 2.0 * (1.0 - t) * t * p1.y + t * t * p2.y;
                            let cur = Pos2::new(x, y);
                            p.line_segment([prev, cur], s);
                            prev = cur;
                        }
                        for pt in [p0, p1, p2] {
                            p.circle_filled(pt, 2.0, warna);
                            p.circle_stroke(pt, 2.0, Stroke::new(0.8, warna));
                        }
                    });
                    if respon_spline.clicked() {
                        state_ui.tampilkan_spline_god = !state_ui.tampilkan_spline_god;
                    }

                    // 4) Bone God
                    let ringkasan_bone = pengaturan.keybinds.toggle_bone_god.ringkasan();
                    let aktif_bone = state_ui.mode_toolbox_viewport == ModeToolBoxViewport::BoneGod;
                    let tooltip_bone = if ringkasan_bone.is_empty() {
                        ModeToolBoxViewport::BoneGod.tooltip_lengkap()
                    } else {
                        format!(
                            "ToolBox: Bone God ({})\n{}",
                            ringkasan_bone,
                            ModeToolBoxViewport::BoneGod.deskripsi_tooltip()
                        )
                    };
                    let respon_bone = tombol_toolbox(ui, aktif_bone, tooltip_bone, &|p, pusat, warna| {
                        let s = Stroke::new(1.3_f32, warna);
                        // Ikon tulang: sendi + badan meruncing ke kanan atas.
                        let a = Pos2::new(pusat.x - 8.0, pusat.y + 7.0);
                        let b = Pos2::new(pusat.x + 8.0, pusat.y - 7.0);
                        p.line_segment([a, b], s);
                        p.circle_filled(a, 3.0, warna);
                        p.circle_stroke(b, 2.0, s);
                    });
                    if respon_bone.clicked() {
                        if aktif_bone {
                            state_ui.mode_toolbox_viewport =
                                ModeToolBoxViewport::UniversalTransformGizmo;
                            state_ui.tampilkan_gizmo_transform = true;
                        } else {
                            // Gizmo tetap aktif agar cincin rotasi Bone bisa memakai Alt.
                            state_ui.mode_toolbox_viewport = ModeToolBoxViewport::BoneGod;
                            state_ui.tampilkan_gizmo_transform = true;
                            state_vp.drag_gizmo = None;
                        }
                        state_ui.vertex_drag_mesh = None;
                        state_ui.vertex_hover_mesh = None;
                        state_ui.vertex_drag_snapshot = None;
                    }
                });
            });
        });

    // Chip toggle Rulers & Guides digambar paling akhir agar tidak tertutup kanvas/tekstur
    // di viewport. Widget tetap menang atas area drag karena didaftarkan setelahnya.
    // HUD koordinat & chip Rulers ikut disembunyikan saat tangkapan MCP canvas-only.
    if !state_vp.sembunyikan_overlay_mcp {
        gambar_toggle_guide(ui, rect_kerja, pengaturan, state_ui, &palet);
        gambar_hud_koordinat(&painter_kerja, rect_kerja, state_vp, proyek, &palet);
    }
}

/// Chip melayang di pojok kanan-atas Viewport untuk menyalakan/mematikan Rulers & Guides.
fn gambar_toggle_guide(
    ui: &mut egui::Ui,
    rect_kerja: Rect,
    pengaturan: &mut PengaturanAplikasi,
    state_ui: &mut StateAntarmuka,
    palet: &PaletViewport,
) {
    // Area foreground dengan pivot kanan-atas: lebar chip mengikuti ukuran konten
    // (tidak melewati batas Viewport / menimpa Inspector) dan tetap menang klik
    // atas area drag viewport di bawahnya.
    egui::Area::new(egui::Id::new("chip_toggle_guide_viewport"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(rect_kerja.max.x - 8.0, rect_kerja.min.y + 8.0))
        .pivot(egui::Align2::RIGHT_TOP)
        .interactable(true)
        .show(ui.ctx(), |ui| {
        egui::Frame::none()
            .fill(palet.chip)
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(8.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut pengaturan.tampilkan_rulers, "Rulers")
                        .on_hover_text("Show / hide the pixel ruler along the top and left edges");
                    ui.checkbox(&mut pengaturan.tampilkan_sumbu_tengah, "Guides")
                        .on_hover_text("Show / hide the guideline lines on the canvas");
                    ui.checkbox(&mut state_ui.snapping_aktif, "Snap (Tab)")
                        .on_hover_text("Snap gizmo move/rotate to fixed increments (Tab)");
                    ui.label("Move:");
                    ui.add(
                        egui::DragValue::new(&mut state_ui.snap_pixel)
                            .speed(0.5)
                            .range(1.0..=100.0)
                            .suffix(" px"),
                    )
                    .on_hover_text("Snap increment for gizmo position");
                    ui.label("Rotate:");
                    ui.add(
                        egui::DragValue::new(&mut state_ui.snap_derajat)
                            .speed(0.5)
                            .range(1.0..=90.0)
                            .suffix("°"),
                    )
                    .on_hover_text("Snap increment for gizmo rotation");
                    ui.label("Smoothing");
                    egui::ComboBox::from_id_source("combo_smoothing_viewport")
                        .selected_text(pengaturan.penyaring_tampilan.label())
                        .width(112.0)
                        .show_ui(ui, |ui| {
                            for opsi in PenyaringTampilan::SEMUA {
                                if ui
                                    .selectable_label(
                                        pengaturan.penyaring_tampilan == opsi,
                                        opsi.label(),
                                    )
                                    .clicked()
                                {
                                    pengaturan.penyaring_tampilan = opsi;
                                }
                            }
                        });
                });
            });
        });
}

/// HUD koordinat kursor real-time di pojok kanan-bawah area kerja Viewport.
///
/// Angka memakai font monospace supaya lebar teks tidak bergetar saat nilai
/// berubah cepat. Koordinat dunia (X/Y) memakai pusat kanvas sebagai (0, 0),
/// sedangkan `Px` memakai piksel kanvas (0 = pojok kiri-atas).
fn gambar_hud_koordinat(
    painter: &egui::Painter,
    rect_kerja: Rect,
    state_vp: &StateViewport,
    proyek: &ProyekAnimus,
    palet: &PaletViewport,
) {
    let teks = match (
        state_vp.posisi_kursor_dunia,
        state_vp.posisi_kursor_piksel_kanvas,
    ) {
        (Some(dunia), Some(piksel)) => {
            let penanda = if state_vp.kursor_di_dalam_kanvas {
                ""
            } else {
                "  (outside canvas)"
            };
            format!(
                "X: {:.1}  Y: {:.1}  |  Px: ({:.0}, {:.0}){}  |  Canvas: {}×{}",
                dunia[0],
                dunia[1],
                piksel[0],
                piksel[1],
                penanda,
                proyek.lebar_kanvas,
                proyek.tinggi_kanvas
            )
        }
        _ => format!(
            "X: —  Y: —  |  Canvas: {}×{}",
            proyek.lebar_kanvas, proyek.tinggi_kanvas
        ),
    };

    let galley = painter.layout_no_wrap(
        teks,
        egui::FontId::monospace(11.0),
        palet.teks_tab,
    );
    let padding = Vec2::new(8.0, 4.0);
    let ukuran = galley.size() + padding * 2.0;
    let pojok = Pos2::new(
        rect_kerja.max.x - 8.0 - ukuran.x,
        rect_kerja.max.y - 8.0 - ukuran.y,
    );
    painter.rect_filled(Rect::from_min_size(pojok, ukuran), 6.0, palet.chip);
    painter.galley(pojok + padding, galley, palet.teks_tab);
}

fn state_ui_terpilih(proyek: &ProyekAnimus, id: &str) -> bool {
    proyek.id_terpilih.as_deref() == Some(id)
}

/// Daftar ID Raster Layer yang terlihat (urutan render) dan punya Mesh.
/// `root` membatasi pencarian ke subtree grup tertentu (mis. grup terpilih).
fn layer_mesh_terlihat_dari(proyek: &ProyekAnimus, root: Option<&str>) -> Vec<String> {
    fn kumpul(node: &NodeHierarki, proyek: &ProyekAnimus, hasil: &mut Vec<String>) {
        if !node.terlihat {
            return;
        }
        if node.tipe == TipeNode::RasterLayer && proyek.peta_mesh.contains_key(&node.id_unik) {
            hasil.push(node.id_unik.clone());
        }
        for anak in &node.daftar_anak {
            kumpul(anak, proyek, hasil);
        }
    }
    let mut hasil = Vec::new();
    match root {
        Some(id) => {
            if let Some(node) = proyek.folder_character.cari_node(id) {
                kumpul(node, proyek, &mut hasil);
            }
        }
        None => kumpul(&proyek.folder_character, proyek, &mut hasil),
    }
    hasil
}

/// Menentukan layer target untuk mode Vertex God.
///
/// Urutan prioritas: layer terpilih bila punya Mesh → layer mesh terdekat dari
/// kursor (seperti Live2D, memudahkan memilih layer yang terlihat) → layer mesh
/// pertama yang terlihat. Fallback ini penting karena item yang dipilih di
/// Hierarchy bisa berupa Group/FolderRoot yang tidak punya Mesh sendiri.
fn layer_target_vertex_god(
    proyek: &ProyekAnimus,
    state_vp: &StateViewport,
    pusat_vp: Pos2,
    pos_ptr: Option<Pos2>,
) -> Option<String> {
    if let Some(id) = proyek.id_terpilih.as_ref() {
        if proyek.peta_mesh.contains_key(id) {
            return Some(id.clone());
        }
    }

    // Bila yang dipilih adalah Group/FolderRoot, utamakan layer mesh di subtree-nya.
    let mut daftar = proyek
        .id_terpilih
        .as_deref()
        .map(|id| layer_mesh_terlihat_dari(proyek, Some(id)))
        .unwrap_or_default();
    if daftar.is_empty() {
        daftar = layer_mesh_terlihat_dari(proyek, None);
    }

    if let Some(pos) = pos_ptr {
        let mut terbaik: Option<(String, f32)> = None;
        for id in &daftar {
            let Some(mesh) = proyek.peta_mesh.get(id) else {
                continue;
            };
            let Some(node) = proyek.folder_character.cari_node(id) else {
                continue;
            };
            let spline_opt = proyek.cari_spline_efektif_layer(id);
            let warp_opt = proyek
                .daftar_warp_deformer
                .iter()
                .find(|w| w.daftar_layer_terikat.contains(id));
            let spline_siap = spline_opt.and_then(|s| s.siapkan_deformasi());
            for v in &mesh.daftar_vertex {
                let mut p = posisi_lokal_ke_dunia(node, v.posisi_saat_ini);
                if let Some(siap) = spline_siap.as_ref() {
                    p = siap.deformasi(p);
                } else if let Some(sp) = spline_opt {
                    p = sp.deformasi_titik_spline(p);
                }
                if let Some(wd) = warp_opt {
                    p = wd.deformasi_titik(p);
                }
                let jarak = pos.distance(state_vp.dunia_ke_layar(pusat_vp, p));
                if jarak <= 20.0 && terbaik.as_ref().map_or(true, |t| jarak < t.1) {
                    terbaik = Some((id.clone(), jarak));
                }
            }
        }
        if let Some((id, _)) = terbaik {
            return Some(id);
        }
    }

    daftar.into_iter().next()
}

/// Node terpilih yang bisa dipindah/diputar lewat Universal Transform Gizmo.
struct InfoGizmo {
    id_node: String,
    pusat_layar: Pos2,
    rotasi_derajat: f32,
    /// `true` bila node ini Bone (cincin rotasi mengubah True/Fake Rotation).
    adalah_bone: bool,
}

impl InfoGizmo {
    fn geometri(&self) -> GeometriGizmo {
        GeometriGizmo::dari_pusat([self.pusat_layar.x, self.pusat_layar.y])
    }
}

fn info_gizmo_terpilih(
    proyek: &ProyekAnimus,
    state_vp: &StateViewport,
    pusat_vp: Pos2,
    // Bone hanya menampilkan gizmo di mode Bone God (cincin rotasi Fake/True).
    izinkan_bone: bool,
) -> Option<InfoGizmo> {
    let id = proyek.id_terpilih.as_ref()?;
    if let Some(node) = proyek.folder_character.cari_node(id) {
        if !node.terlihat || !matches!(node.tipe, TipeNode::RasterLayer | TipeNode::Group) {
            return None;
        }
        return Some(InfoGizmo {
            id_node: node.id_unik.clone(),
            pusat_layar: state_vp.dunia_ke_layar(pusat_vp, node.transformasi.posisi),
            rotasi_derajat: node.transformasi.rotasi_derajat,
            adalah_bone: false,
        });
    }

    // Bone terpilih (Bone God): pusat = pangkal hasil FK, rotasi = True Rotation dunia.
    if !izinkan_bone {
        return None;
    }
    let indeks = proyek.daftar_bone.iter().position(|b| &b.id_unik == id)?;
    let mut salinan = proyek.daftar_bone.clone();
    let pose = hitung_fk_rantai(&mut salinan);
    let (pangkal, _, rotasi) = *pose.get(indeks)?;
    Some(InfoGizmo {
        id_node: id.clone(),
        pusat_layar: state_vp.dunia_ke_layar(pusat_vp, pangkal),
        rotasi_derajat: rotasi,
        adalah_bone: true,
    })
}

/// Ramp warna bobot Weight Paint standar (seperti Blender):
/// 0.0 biru murni → 0.25 cyan → 0.5 hijau → 0.75 kuning → **1.0 merah murni**.
/// Dipakai titik vertex maupun legenda Inspector agar nilai terbaca konsisten.
pub fn warna_bobot(bobot: f32) -> Color32 {
    const STOP: [(f32, [u8; 3]); 5] = [
        (0.0, [0, 0, 255]),
        (0.25, [0, 255, 255]),
        (0.5, [0, 230, 0]),
        (0.75, [255, 230, 0]),
        (1.0, [255, 0, 0]),
    ];
    let w = bobot.clamp(0.0, 1.0);
    for pasangan in STOP.windows(2) {
        let (t0, c0) = pasangan[0];
        let (t1, c1) = pasangan[1];
        if w <= t1 {
            let f = if t1 > t0 { (w - t0) / (t1 - t0) } else { 0.0 };
            let campur = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f).round() as u8;
            return Color32::from_rgb(campur(c0[0], c1[0]), campur(c0[1], c1[1]), campur(c0[2], c1[2]));
        }
    }
    Color32::from_rgb(255, 0, 0)
}

/// Jepit posisi render TEKSTUR ke rect gambar untuk vertex yang belum diubah
/// manual (`saat_ini == awal`) tetapi posisi rest-nya di luar rect — yaitu
/// cincin siluet/outline-expand. Tanpa penjepitan, segitiga skirt melukis
/// texel tepi ter-clamp di luar bentuk sebagai pita abu saat mesh berputar.
/// Dengan penjepitan ini (plus UV yang ikut dijepit di `uv_render_vertex`),
/// segitiga skirt tetap digambar dan justru menutup celah antara siluet mesh
/// dan tepi rect gambar (mis. sudut kanan `Teeth Top`), tanpa melukis apa pun
/// di luar rect. Vertex yang sengaja digeser user (edit manual) dihormati.
fn clamp_posisi_render_tekstur(
    saat_ini: [f32; 2],
    awal: [f32; 2],
    lebar: f32,
    tinggi: f32,
) -> [f32; 2] {
    let w = lebar.max(1.0) * 0.5;
    let h = tinggi.max(1.0) * 0.5;
    let di_luar = awal[0].abs() > w || awal[1].abs() > h;
    if di_luar && saat_ini == awal {
        [saat_ini[0].clamp(-w, w), saat_ini[1].clamp(-h, h)]
    } else {
        saat_ini
    }
}

/// UV render satu vertex mesh.
///
/// Vertex yang belum diedit dengan posisi rest di luar rect gambar dijepit
/// posisinya ke rect oleh `clamp_posisi_render_tekstur`. UV-nya wajib ikut
/// dijepit ke 0..=1 agar pemetaan tekstur tetap sama dengan quad statis:
/// UV ekstrapolasi (< 0 / > 1) pada posisi terjepit mengompresi tekstur di
/// tepi dan membuat art menyusut/penyok saat mesh berputar.
/// UV lain (termasuk vertex yang diedit manual) dipertahankan apa adanya.
fn uv_render_vertex(v: &VertexMesh, mesh: &DataMesh) -> [f32; 2] {
    let w = mesh.lebar_layer.max(1.0) * 0.5;
    let h = mesh.tinggi_layer.max(1.0) * 0.5;
    let di_luar = v.posisi_awal[0].abs() > w || v.posisi_awal[1].abs() > h;
    if di_luar && v.posisi_saat_ini == v.posisi_awal {
        [v.uv[0].clamp(0.0, 1.0), v.uv[1].clamp(0.0, 1.0)]
    } else {
        v.uv
    }
}

/// Faktor lebar pangkal tulang **Fake Rotation**: penuh seperti tampilan lama,
/// tetapi sengaja lebih fat (tebal) dibandingkan tulang True di bawahnya.
const FAKTOR_LEBAR_BONE_FAKE: f32 = 1.6;
/// Faktor lebar pangkal tulang **True Rotation**: ramping, di dalam tulang Fake.
const FAKTOR_LEBAR_BONE_TRUE: f32 = 0.55;
/// Tulang True hanya digambar setengah panjang tulang Fake-nya.
const FAKTOR_PANJANG_BONE_TRUE: f32 = 0.5;
/// Warna tulang **True Rotation**: cyan terang yang kontras terhadap oranye/kuning
/// tulang Fake (warna tema & warna terpilih), agar arah True selalu terbaca di
/// atasnya walau sudutnya sama dengan Fake.
const WARNA_BONE_TRUE_ROTATION: Color32 = Color32::from_rgb(0, 200, 255);
/// Isi tulang Fake sengaja transparan; tulang True di atasnya memakai isi opaque
/// penuh sehingga tidak blending/terhalang oleh Fake di bawahnya.
const OPASITAS_BONE_FAKE: u8 = 110;
const OPASITAS_BONE_TRUE: u8 = 255;

/// Lebar pangkal (setengah) badan tulang di layar untuk status & faktor lebar tertentu.
fn lebar_pangkal_bone(terpilih: bool, faktor_lebar: f32) -> f32 {
    let basis = if terpilih { 5.0 } else { 4.0 };
    basis * faktor_lebar.max(0.1)
}

/// Panjang tulang True di layar: setengah dari panjang tulang Fake.
fn panjang_bone_true_layar(panjang_layar: f32) -> f32 {
    (panjang_layar * FAKTOR_PANJANG_BONE_TRUE).max(0.0)
}

/// Menggambar satu Bone di Viewport.
///
/// Long Bone (`panjang > 0`) digambar sebagai badan meruncing (tapered polygon)
/// berwarna `warna` dengan sendi di pangkal. Point Bone (`panjang == 0`) digambar
/// sebagai simbol crosshair `(+)` dengan lingkaran kecil di pusat pangkal.
///
/// `faktor_lebar` mengatur ketebalan badan: tulang Fake memakai faktor fat
/// (`FAKTOR_LEBAR_BONE_FAKE`), tulang True memakai faktor ramping
/// (`FAKTOR_LEBAR_BONE_TRUE`) dengan panjang setengahnya — keduanya digambar
/// dari pangkal yang sama pada sudut masing-masing.
fn gambar_bone_visual(
    painter: &egui::Painter,
    pangkal: Pos2,
    sudut_derajat: f32,
    panjang_layar: f32,
    warna: Color32,
    terpilih: bool,
    faktor_lebar: f32,
    opasitas_isi: u8,
) {
    // Konvensi bone: 0° = lurus ke atas pada layar.
    let arah_bone = arah_bone_derajat(sudut_derajat);
    let arah = Vec2::new(arah_bone[0], arah_bone[1]);

    if panjang_layar <= 0.5 {
        let r = if terpilih { 7.0 } else { 5.5 };
        painter.circle_stroke(pangkal, r, Stroke::new(1.8, warna));
        painter.circle_filled(pangkal, 1.6, warna);
        let panjang_silang = r + 5.0;
        painter.line_segment(
            [
                Pos2::new(pangkal.x - panjang_silang, pangkal.y),
                Pos2::new(pangkal.x + panjang_silang, pangkal.y),
            ],
            Stroke::new(1.4, warna),
        );
        painter.line_segment(
            [
                Pos2::new(pangkal.x, pangkal.y - panjang_silang),
                Pos2::new(pangkal.x, pangkal.y + panjang_silang),
            ],
            Stroke::new(1.4, warna),
        );
        return;
    }

    let ujung = pangkal + arah * panjang_layar;
    let normal = Vec2::new(-arah.y, arah.x);
    let lebar_pangkal = lebar_pangkal_bone(terpilih, faktor_lebar);
    let lebar_ujung = (0.8 * faktor_lebar).max(0.4);
    let isi = Color32::from_rgba_unmultiplied(warna.r(), warna.g(), warna.b(), opasitas_isi);
    painter.add(egui::Shape::convex_polygon(
        vec![
            pangkal + normal * lebar_pangkal,
            ujung + normal * lebar_ujung,
            ujung - normal * lebar_ujung,
            pangkal - normal * lebar_pangkal,
        ],
        isi,
        Stroke::new(1.2, warna),
    ));
    // Sendi pangkal ikut sedikit membesar/mengecil mengikuti lebar badan,
    // tetapi dibatasi agar tidak mendominasi (Fake fat / True ramping).
    let r_sendi = (if terpilih { 5.5 } else { 4.5 }) * faktor_lebar.clamp(0.65, 1.2);
    painter.circle_filled(pangkal, r_sendi, warna);
    painter.circle_stroke(pangkal, r_sendi, Stroke::new(1.2, Color32::WHITE));
    painter.circle_stroke(ujung, 2.5, Stroke::new(1.2, warna));
}

/// Empat sudut lokal layer (piksel, relatif titik pusat) untuk quad statis.
/// Urutan: kiri-atas, kanan-atas, kanan-bawah, kiri-bawah (cocok dengan UV 0..1).
fn sudut_quad_layer(lebar: u32, tinggi: u32) -> [[f32; 2]; 4] {
    let setengah = [lebar as f32 * 0.5, tinggi as f32 * 0.5];
    [
        [-setengah[0], -setengah[1]],
        [setengah[0], -setengah[1]],
        [setengah[0], setengah[1]],
        [-setengah[0], setengah[1]],
    ]
}

fn gambar_gizmo_transform(painter: &egui::Painter, info: &InfoGizmo, drag: Option<&DragGizmo>) {
    let geometri = info.geometri();
    let pusat = info.pusat_layar;
    let sedang_putar = drag.map_or(false, |d| d.mode == ModeDragGizmo::PutarRotasi);
    let warna_x = Color32::from_rgb(232, 72, 72);
    let warna_y = Color32::from_rgb(86, 200, 110);
    let warna_rotasi = if sedang_putar {
        Color32::from_rgb(130, 225, 255)
    } else {
        Color32::from_rgb(70, 180, 255)
    };

    // Cincin rotasi
    painter.circle_stroke(
        pusat,
        geometri.radius_cincin,
        Stroke::new(if sedang_putar { 2.5_f32 } else { 1.6_f32 }, warna_rotasi),
    );

    // Sumbu X (merah, ke kanan) & sumbu Y (hijau, ke atas)
    let ujung_x = geometri.ujung_x();
    let ujung_y = geometri.ujung_y();
    gambar_panah_gizmo(painter, pusat, Pos2::new(ujung_x[0], ujung_x[1]), warna_x);
    gambar_panah_gizmo(painter, pusat, Pos2::new(ujung_y[0], ujung_y[1]), warna_y);

    // Handle pusat (geser bebas XY)
    let kotak = Rect::from_center_size(pusat, Vec2::splat(9.0));
    painter.rect_filled(kotak, 1.5, Color32::from_rgb(255, 214, 90));
    painter.rect_stroke(kotak, 1.5, Stroke::new(1.0_f32, Color32::WHITE));

    // Label sudut kecil saat sedang memutar.
    if sedang_putar {
        painter.text(
            Pos2::new(pusat.x + 8.0, pusat.y + geometri.radius_cincin + 14.0),
            egui::Align2::LEFT_CENTER,
            format!("{:.1}°", info.rotasi_derajat),
            egui::FontId::monospace(11.0),
            warna_rotasi,
        );
    }
}

fn gambar_panah_gizmo(painter: &egui::Painter, dari: Pos2, ke: Pos2, warna: Color32) {
    painter.line_segment([dari, ke], Stroke::new(2.0_f32, warna));
    let arah = (ke - dari).normalized();
    let tegak = Vec2::new(-arah.y, arah.x);
    let ujung_belakang = ke - arah * 9.0;
    painter.line_segment(
        [ke, ujung_belakang + tegak * 4.5],
        Stroke::new(2.0_f32, warna),
    );
    painter.line_segment(
        [ke, ujung_belakang - tegak * 4.5],
        Stroke::new(2.0_f32, warna),
    );
}

/// Warna ikon yang tetap terbaca di atas latar tombol aktif.
fn warna_ikon_kontras(latar: Color32) -> Color32 {
    let kecerahan = latar.r() as f32 * 0.299 + latar.g() as f32 * 0.587 + latar.b() as f32 * 0.114;
    if kecerahan > 150.0 {
        Color32::from_rgb(24, 26, 30)
    } else {
        Color32::WHITE
    }
}

fn unggah_tekstur_layer(
    node: &mut NodeHierarki,
    ctx: &egui::Context,
    state_vp: &mut StateViewport,
    opsi_tekstur: egui::TextureOptions,
) {
    if node.tipe == TipeNode::RasterLayer && node.terlihat {
        let alpha_target = ((node.opasitas_persen / 100.0).clamp(0.0, 1.0) * 255.0) as u8;
        let perlu_upload = !state_vp.tekstur_cache.contains_key(&node.id_unik)
            || state_vp.opasitas_terpasang.get(&node.id_unik).copied() != Some(alpha_target);
        if perlu_upload {
            if let Some(ref gambar) = node.data_gambar {
                // Piksel sengaja dipinjam (tidak di-`take()`) agar tekstur bisa dibangun ulang
                // ketika filter sampling atau opacity layer berubah.
                if let Some(ref piksel) = gambar.piksel_rgba {
                    let color_image = if alpha_target == 255 {
                        egui::ColorImage::from_rgba_unmultiplied(
                            [gambar.lebar as usize, gambar.tinggi as usize],
                            piksel,
                        )
                    } else {
                        let mut piksel_opasitas = (**piksel).clone();
                        let a_mul = alpha_target as u32;
                        for chunk in piksel_opasitas.chunks_exact_mut(4) {
                            chunk[3] = ((chunk[3] as u32 * a_mul) / 255) as u8;
                        }
                        egui::ColorImage::from_rgba_unmultiplied(
                            [gambar.lebar as usize, gambar.tinggi as usize],
                            &piksel_opasitas,
                        )
                    };
                    let handle = ctx.load_texture(&node.id_unik, color_image, opsi_tekstur);
                    state_vp.tekstur_cache.insert(node.id_unik.clone(), handle);
                    state_vp.opasitas_terpasang.insert(node.id_unik.clone(), alpha_target);
                }
            }
        }
    }
    if node.terlihat {
        for anak in &mut node.daftar_anak {
            unggah_tekstur_layer(anak, ctx, state_vp, opsi_tekstur);
        }
    }
}

fn kumpulkan_layer_render<'a>(
    node: &'a NodeHierarki,
    opasitas_induk: f32,
    hasil: &mut Vec<(&'a NodeHierarki, f32)>,
) {
    if !node.terlihat {
        return;
    }
    let opasitas_saat_ini = opasitas_induk * (node.opasitas_persen / 100.0).clamp(0.0, 1.0);
    match node.tipe {
        TipeNode::RasterLayer => hasil.push((node, opasitas_saat_ini)),
        TipeNode::FolderRoot(_) | TipeNode::Group => {
            for anak in &node.daftar_anak {
                kumpulkan_layer_render(anak, opasitas_saat_ini, hasil);
            }
        }
        _ => {}
    }
}

fn gambar_checkerboard(
    ctx: &egui::Context,
    state_vp: &mut StateViewport,
    painter: &egui::Painter,
    rect: Rect,
    ukuran_kotak: f32,
    palet: &PaletViewport,
) {
    let rect_tampil = rect.intersect(painter.clip_rect());
    if rect_tampil.width() <= 0.0 || rect_tampil.height() <= 0.0 {
        return;
    }

    let perlu_buat = match state_vp.tekstur_checker {
        Some((_, t, g)) => t != palet.checker_terang || g != palet.checker_gelap,
        None => true,
    };
    if perlu_buat {
        let img = egui::ColorImage {
            size: [2, 2],
            pixels: vec![
                palet.checker_terang,
                palet.checker_gelap,
                palet.checker_gelap,
                palet.checker_terang,
            ],
        };
        let opts = egui::TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            minification: egui::TextureFilter::Nearest,
            wrap_mode: egui::TextureWrapMode::Repeat,
            ..Default::default()
        };
        let handle = ctx.load_texture("checkerboard_2x2", img, opts);
        state_vp.tekstur_checker = Some((handle, palet.checker_terang, palet.checker_gelap));
    }

    if let Some((ref handle, _, _)) = state_vp.tekstur_checker {
        let periode = ukuran_kotak.max(8.0) * 2.0;
        let u0 = (rect_tampil.min.x - rect.min.x) / periode;
        let v0 = (rect_tampil.min.y - rect.min.y) / periode;
        let u1 = (rect_tampil.max.x - rect.min.x) / periode;
        let v1 = (rect_tampil.max.y - rect.min.y) / periode;

        let mut mesh = egui::Mesh::with_texture(handle.id());
        mesh.add_rect_with_uv(
            rect_tampil,
            Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1)),
            Color32::WHITE,
        );
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// Jarak minimum antar-label mayor di ruler (piksel layar) agar angka tidak menumpuk.
const SPASI_MIN_LABEL_RULER: f32 = 64.0;

/// Jumlah tick minor di antara dua tick mayor.
const SUBDIVISI_TICK_RULER: i64 = 5;

/// Batas jumlah tick per frame agar ruler tidak pernah loop liar (zoom/pan ekstrem).
const BATAS_ITERASI_RULER: i64 = 4096;

/// Menghitung jarak tick mayor di ruler (satuan dokumen) untuk zoom saat ini.
///
/// Langkah selalu berbentuk `1/2/5 × 10^n` supaya angka mudah dibaca, dan dipilih
/// nilai terkecil yang masih memberi jarak label di layar >= `spasi_min_piksel`.
fn hitung_langkah_ruler(zoom: f32, spasi_min_piksel: f32) -> f32 {
    let zoom = zoom.max(1e-4);
    let mentah = (spasi_min_piksel / zoom).max(1e-4);
    let basis = 10f32.powf(mentah.log10().floor());
    let ternormal = mentah / basis;
    let kelipatan = if ternormal <= 1.0 {
        1.0
    } else if ternormal <= 2.0 {
        2.0
    } else if ternormal <= 5.0 {
        5.0
    } else {
        10.0
    };
    kelipatan * basis
}

/// Koordinat dokumen (0 = pojok kiri-atas kanvas) → piksel layar pada satu sumbu.
fn dokumen_ke_layar(pusat: f32, pan: f32, zoom: f32, setengah_kanvas: f32, nilai: f32) -> f32 {
    pusat + pan + (nilai - setengah_kanvas) * zoom.max(1e-4)
}

/// Kebalikan [`dokumen_ke_layar`]: piksel layar → koordinat dokumen pada satu sumbu.
fn layar_ke_dokumen(pusat: f32, pan: f32, zoom: f32, setengah_kanvas: f32, piksel: f32) -> f32 {
    (piksel - pusat - pan) / zoom.max(1e-4) + setengah_kanvas
}

/// Format angka ruler: bulat bila mendekati bilangan bulat (mis. `500`), selain itu satu desimal.
fn format_nilai_ruler(nilai: f32) -> String {
    if (nilai - nilai.round()).abs() < 1e-3 {
        format!("{}", nilai.round() as i64)
    } else {
        format!("{:.1}", nilai)
    }
}

/// Menggambar Ruler atas & kiri dengan tick adaptif mengikuti zoom.
///
/// Angka memakai **koordinat dokumen** (0 di pojok kiri-atas kanvas, seperti Affinity),
/// bukan koordinat dunia yang berpusat di tengah kanvas.
fn gambar_rulers(
    painter: &egui::Painter,
    area_penuh: Rect,
    rect_kerja: Rect,
    tinggi_tab: f32,
    ukuran_ruler: f32,
    lebar_kanvas: f32,
    tinggi_kanvas: f32,
    state_vp: &StateViewport,
    palet: &PaletViewport,
) {
    let garis_ruler = palet.garis_ruler;
    let sudut_ruler = Rect::from_min_max(
        Pos2::new(area_penuh.min.x, area_penuh.min.y + tinggi_tab),
        Pos2::new(
            area_penuh.min.x + ukuran_ruler,
            area_penuh.min.y + tinggi_tab + ukuran_ruler,
        ),
    );
    let ruler_atas = Rect::from_min_max(
        Pos2::new(area_penuh.min.x + ukuran_ruler, area_penuh.min.y + tinggi_tab),
        Pos2::new(
            area_penuh.max.x,
            area_penuh.min.y + tinggi_tab + ukuran_ruler,
        ),
    );
    let ruler_kiri = Rect::from_min_max(
        Pos2::new(area_penuh.min.x, area_penuh.min.y + tinggi_tab + ukuran_ruler),
        Pos2::new(area_penuh.min.x + ukuran_ruler, area_penuh.max.y),
    );
    painter.rect_filled(sudut_ruler, 0.0, palet.bg_ruler);
    painter.rect_filled(ruler_atas, 0.0, palet.bg_ruler);
    painter.rect_filled(ruler_kiri, 0.0, palet.bg_ruler);

    let pusat_vp = rect_kerja.center();
    let zoom = state_vp.zoom.max(1e-4);
    let langkah_mayor = hitung_langkah_ruler(zoom, SPASI_MIN_LABEL_RULER);
    let langkah_minor = langkah_mayor / SUBDIVISI_TICK_RULER as f32;
    let font_label = egui::FontId::proportional(9.0);

    // === Ruler atas (sumbu X dokumen) ===
    let setengah_x = lebar_kanvas * 0.5;
    let dok_awal_x =
        layar_ke_dokumen(pusat_vp.x, state_vp.pan.x, zoom, setengah_x, ruler_atas.min.x);
    let dok_akhir_x =
        layar_ke_dokumen(pusat_vp.x, state_vp.pan.x, zoom, setengah_x, ruler_atas.max.x);
    if dok_awal_x.is_finite() && dok_akhir_x.is_finite() {
        let k_awal = (dok_awal_x / langkah_minor).ceil() as i64;
        let k_akhir = (dok_akhir_x / langkah_minor).floor() as i64;
        if k_akhir >= k_awal && k_akhir - k_awal <= BATAS_ITERASI_RULER {
            for k in k_awal..=k_akhir {
                let mayor = k % SUBDIVISI_TICK_RULER == 0;
                let nilai = k as f32 * langkah_minor;
                let x = dokumen_ke_layar(pusat_vp.x, state_vp.pan.x, zoom, setengah_x, nilai);
                if !x.is_finite() {
                    break;
                }
                let panjang_tick = if mayor { 8.0_f32 } else { 4.0_f32 };
                painter.line_segment(
                    [
                        Pos2::new(x, ruler_atas.max.y - panjang_tick),
                        Pos2::new(x, ruler_atas.max.y),
                    ],
                    Stroke::new(1.0_f32, garis_ruler),
                );
                // Label yang akan terpotong tepi ruler dilewati agar tidak meluber.
                if mayor && x >= ruler_atas.min.x + 12.0 && x <= ruler_atas.max.x - 12.0 {
                    painter.text(
                        Pos2::new(x, ruler_atas.min.y + 2.0),
                        egui::Align2::CENTER_TOP,
                        format_nilai_ruler(nilai),
                        font_label.clone(),
                        garis_ruler,
                    );
                }
            }
        }
    }

    // === Ruler kiri (sumbu Y dokumen), angka diputar -90° agar terbaca dari bawah ===
    let setengah_y = tinggi_kanvas * 0.5;
    let dok_awal_y =
        layar_ke_dokumen(pusat_vp.y, state_vp.pan.y, zoom, setengah_y, ruler_kiri.min.y);
    let dok_akhir_y =
        layar_ke_dokumen(pusat_vp.y, state_vp.pan.y, zoom, setengah_y, ruler_kiri.max.y);
    if dok_awal_y.is_finite() && dok_akhir_y.is_finite() {
        let k_awal = (dok_awal_y / langkah_minor).ceil() as i64;
        let k_akhir = (dok_akhir_y / langkah_minor).floor() as i64;
        if k_akhir >= k_awal && k_akhir - k_awal <= BATAS_ITERASI_RULER {
            for k in k_awal..=k_akhir {
                let mayor = k % SUBDIVISI_TICK_RULER == 0;
                let nilai = k as f32 * langkah_minor;
                let y = dokumen_ke_layar(pusat_vp.y, state_vp.pan.y, zoom, setengah_y, nilai);
                if !y.is_finite() {
                    break;
                }
                let panjang_tick = if mayor { 8.0_f32 } else { 4.0_f32 };
                painter.line_segment(
                    [
                        Pos2::new(ruler_kiri.max.x - panjang_tick, y),
                        Pos2::new(ruler_kiri.max.x, y),
                    ],
                    Stroke::new(1.0_f32, garis_ruler),
                );
                if mayor && y >= ruler_kiri.min.y + 14.0 && y <= ruler_kiri.max.y - 14.0 {
                    let galley = painter.layout_no_wrap(
                        format_nilai_ruler(nilai),
                        font_label.clone(),
                        garis_ruler,
                    );
                    // Rotasi -90° berporos di anchor: teks memanjang ke atas dan
                    // melebar ke kanan, jadi anchor digeser agar label terpusat di tick.
                    let ukuran = galley.size();
                    let anchor = Pos2::new(
                        ruler_kiri.center().x - ukuran.y * 0.5,
                        y + ukuran.x * 0.5,
                    );
                    painter.add(egui::Shape::Text(
                        egui::epaint::TextShape::new(anchor, galley, garis_ruler)
                            .with_angle(-std::f32::consts::FRAC_PI_2),
                    ));
                }
            }
        }
    }
}

/// Menyaring info gizmo dengan state toggle user.
///
/// Gizmo hanya boleh digambar bila fitur aktif **dan** ada node yang bisa
/// ditransform. Tanpa saringan ini, mematikan gizmo lewat toolbar atau keybind Q
/// tidak berpengaruh ke Viewport karena node-nya masih terpilih.
fn saring_gizmo_aktif(aktif: bool, info: Option<InfoGizmo>) -> Option<InfoGizmo> {
    if aktif {
        info
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info_contoh() -> InfoGizmo {
        InfoGizmo {
            id_node: "layer_uji".to_string(),
            pusat_layar: Pos2::new(120.0, 90.0),
            rotasi_derajat: 0.0,
            adalah_bone: false,
        }
    }

    #[test]
    fn uji_gizmo_hilang_saat_toggle_dimatikan() {
        // Node tetap terpilih, tetapi toggle dimatikan (toolbar / Q) → tidak digambar.
        assert!(
            saring_gizmo_aktif(false, Some(info_contoh())).is_none(),
            "gizmo harus hilang saat toggle dimatikan meski node masih terpilih"
        );
        // Dinyalakan lagi (Q kedua kali) → muncul kembali.
        assert!(saring_gizmo_aktif(true, Some(info_contoh())).is_some());
        // Tidak ada node terpilih → tidak ada gizmo meski toggle aktif.
        assert!(saring_gizmo_aktif(true, None).is_none());
    }

    #[test]
    fn uji_skirt_outline_terjepit_menutup_tepi_rect() {
        // Regresi sudut kanan Teeth Top: segitiga skirt (cincin outline-expand)
        // ikut digambar, dan tiap vertex-nya jatuh di tepi rect dengan UV 0..1
        // sehingga menutup celah siluet-rect tanpa melukis pita di luar rect.
        let mesh = crate::model::DataMesh {
            id_layer: "Uji".to_string(),
            lebar_layer: 60.0,
            tinggi_layer: 13.0,
            parameter: Default::default(),
            daftar_vertex: Vec::new(),
            daftar_segitiga: Vec::new(),
            spline_mesh_linker_ke: None,
        };
        let buat = |awal: [f32; 2], uv: [f32; 2], outline: bool, siluet: bool| {
            crate::model::VertexMesh {
                posisi_awal: awal,
                posisi_saat_ini: awal,
                uv,
                adalah_outline: outline,
                adalah_batas_siluet: siluet,
                bobot_tulang: Default::default(),
            }
        };
        // Vertex outline-expand kanan di luar rect: posisi & UV dijepit ke tepi.
        let outline_b = buat([31.95, -4.56], [1.0, 0.0], true, false);
        let pos = clamp_posisi_render_tekstur(
            outline_b.posisi_saat_ini,
            outline_b.posisi_awal,
            60.0,
            13.0,
        );
        assert_eq!(pos, [30.0, -4.56], "outline-expand dijepit ke tepi kanan rect");
        let uv = uv_render_vertex(&outline_b, &mesh);
        assert!(uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0);

        // Sudut kanan atas: texel putih (col 59, row 0) di (29.5, -6.0) yang
        // dulu terpotong siluet kini tertutup segitiga skirt terjepit
        // [siluet (29,-6.5), outline (30,-4.56), outline (30,-6.5)].
        let a = clamp_posisi_render_tekstur([29.0, -7.44], [29.0, -7.44], 60.0, 13.0);
        let b = pos;
        let c = clamp_posisi_render_tekstur([30.49, -9.44], [30.49, -9.44], 60.0, 13.0);
        let titik = [29.5_f32, -6.0_f32];
        let s = (b[0] - a[0]) * (titik[1] - a[1]) - (b[1] - a[1]) * (titik[0] - a[0]);
        let q = (c[0] - b[0]) * (titik[1] - b[1]) - (c[1] - b[1]) * (titik[0] - b[0]);
        let r = (a[0] - c[0]) * (titik[1] - c[1]) - (a[1] - c[1]) * (titik[0] - c[0]);
        let neg = s < 0.0 || q < 0.0 || r < 0.0;
        let pos_t = s > 0.0 || q > 0.0 || r > 0.0;
        assert!(!(neg && pos_t), "texel sudut kanan harus tertutup skirt terjepit");
    }

    #[test]
    fn uji_clamp_posisi_render_tekstur() {
        // Vertex outline-expand belum diedit: dijepit ke tepi rect 60x13.
        assert_eq!(
            clamp_posisi_render_tekstur([-32.85, -9.44], [-32.85, -9.44], 60.0, 13.0),
            [-30.0, -6.5]
        );
        // Vertex siluet atas sedikit di luar: dijepit ke tepi atas.
        assert_eq!(
            clamp_posisi_render_tekstur([10.0, -7.44], [10.0, -7.44], 60.0, 13.0),
            [10.0, -6.5]
        );
        // Sudah diedit manual keluar rect: dihormati apa adanya.
        assert_eq!(
            clamp_posisi_render_tekstur([-45.0, -20.0], [-32.85, -9.44], 60.0, 13.0),
            [-45.0, -20.0]
        );
        // Di dalam rect: tidak berubah.
        assert_eq!(
            clamp_posisi_render_tekstur([5.0, 2.0], [5.0, 2.0], 60.0, 13.0),
            [5.0, 2.0]
        );
    }

    #[test]
    fn uji_uv_render_vertex_di_luar_rect_ikut_dijepit() {
        // Regresi penyok Teeth Top: vertex siluet di luar rect (y=-7.44 dari
        // tinggi 13) dijepit posisinya ke y=-6.5, jadi UV-nya juga harus
        // ter-clamp 0..=1 (bukan ekstrapolasi negatif) agar tekstur tidak
        // terkompresi dan art tidak menyusut saat mesh berputar.
        let mesh = crate::model::DataMesh {
            id_layer: "Teeth Top".to_string(),
            lebar_layer: 60.0,
            tinggi_layer: 13.0,
            parameter: Default::default(),
            daftar_vertex: Vec::new(),
            daftar_segitiga: Vec::new(),
            spline_mesh_linker_ke: None,
        };
        let mut v = crate::model::VertexMesh {
            posisi_awal: [-26.33, -7.44],
            posisi_saat_ini: [-26.33, -7.44],
            uv: [0.061, 0.0],
            adalah_outline: false,
            adalah_batas_siluet: true,
            bobot_tulang: Default::default(),
        };
        let uv = uv_render_vertex(&v, &mesh);
        assert_eq!(uv, [0.061, 0.0], "UV vertex terjepit harus 0..=1");

        // Pemetaan UV cocok dengan quad statis: UV dihitung dari posisi
        // terjepit sama dengan UV render.
        let pos_jepit = clamp_posisi_render_tekstur(v.posisi_saat_ini, v.posisi_awal, 60.0, 13.0);
        let uv_dari_pos_jepit = [
            pos_jepit[0] / 60.0 + 0.5,
            pos_jepit[1] / 13.0 + 0.5,
        ];
        assert!((uv[0] - uv_dari_pos_jepit[0]).abs() < 1e-3);
        assert!((uv[1] - uv_dari_pos_jepit[1]).abs() < 1e-3);

        // Vertex kiri di luar rect: u ikut ter-clamp ke 0.
        v.posisi_awal = [-30.85, -2.78];
        v.posisi_saat_ini = [-30.85, -2.78];
        v.uv = [0.0, 0.287];
        let uv = uv_render_vertex(&v, &mesh);
        assert_eq!(uv, [0.0, 0.287]);

        // Vertex yang diedit manual keluar rect: posisi & UV dihormati.
        v.posisi_saat_ini = [-45.0, -20.0];
        v.uv = [0.061, -0.05];
        let uv = uv_render_vertex(&v, &mesh);
        assert_eq!(uv, [0.061, -0.05]);

        // Vertex dalam rect dengan UV edit khusus tetap dipertahankan.
        v.posisi_awal = [0.0, 0.0];
        v.posisi_saat_ini = [0.0, 0.0];
        v.uv = [0.25, 0.75];
        let uv = uv_render_vertex(&v, &mesh);
        assert_eq!(uv, [0.25, 0.75]);
    }

    #[test]
    fn uji_ramp_warna_bobot() {
        // Ujung ramp eksak: 0 biru murni, 1.0 merah murni (bukan oranye).
        assert_eq!(warna_bobot(0.0), Color32::from_rgb(0, 0, 255));
        assert_eq!(warna_bobot(1.0), Color32::from_rgb(255, 0, 0));
        assert_eq!(warna_bobot(0.5), Color32::from_rgb(0, 230, 0));
        // Di luar rentang di-clamp.
        assert_eq!(warna_bobot(-1.0), warna_bobot(0.0));
        assert_eq!(warna_bobot(2.0), warna_bobot(1.0));
        // 0.75 kuning vs 1.0 merah murni dibedakan kanal hijau 230 -> 0.
        assert_eq!(warna_bobot(0.75), Color32::from_rgb(255, 230, 0));
        assert_eq!(warna_bobot(1.0).g(), 0);
    }

    #[test]
    fn uji_geometri_bone_true_setengah_dan_fake_lebih_fat() {
        // True Rotation: tepat setengah panjang Fake, termasuk panjang 0 (Point Bone).
        assert!((panjang_bone_true_layar(100.0) - 50.0).abs() < 1e-3);
        assert!((panjang_bone_true_layar(0.0)).abs() < 1e-3);
        assert!((panjang_bone_true_layar(-20.0)).abs() < 1e-3);

        // Fake Rotation selalu lebih fat daripada True, dalam keadaan terpilih maupun tidak.
        for terpilih in [false, true] {
            let lebar_fake = lebar_pangkal_bone(terpilih, FAKTOR_LEBAR_BONE_FAKE);
            let lebar_true = lebar_pangkal_bone(terpilih, FAKTOR_LEBAR_BONE_TRUE);
            assert!(
                lebar_fake > lebar_true,
                "Fake harus lebih fat dari True (terpilih={terpilih}): {lebar_fake} vs {lebar_true}"
            );
        }
        // Nilai konkret: tidak terpilih 6.4 vs 2.2; terpilih 8.0 vs 2.75.
        assert!((lebar_pangkal_bone(false, FAKTOR_LEBAR_BONE_FAKE) - 6.4).abs() < 1e-3);
        assert!((lebar_pangkal_bone(false, FAKTOR_LEBAR_BONE_TRUE) - 2.2).abs() < 1e-3);
        assert!((lebar_pangkal_bone(true, FAKTOR_LEBAR_BONE_FAKE) - 8.0).abs() < 1e-3);
        assert!((lebar_pangkal_bone(true, FAKTOR_LEBAR_BONE_TRUE) - 2.75).abs() < 1e-3);

        // True wajib di atas & berbeda jelas dari Fake: digambar terakhir dengan
        // warna cyan opaque, sedangkan Fake oranye/kuning tema & transparan.
        assert_eq!(OPASITAS_BONE_TRUE, 255);
        assert!(OPASITAS_BONE_FAKE < OPASITAS_BONE_TRUE);
        assert_ne!(WARNA_BONE_TRUE_ROTATION, Color32::from_rgb(255, 245, 130));
        assert_ne!(WARNA_BONE_TRUE_ROTATION, Color32::from_rgb(210, 120, 20));
        assert_ne!(WARNA_BONE_TRUE_ROTATION, Color32::from_rgb(255, 196, 64));
    }

    #[test]
    fn uji_langkah_ruler_adaptif_tanpa_label_menumpuk() {
        // Jarak label di layar harus selalu >= batas minimum pada zoom mana pun.
        for zoom in [0.05_f32, 0.1, 0.18, 0.23, 0.55, 1.0, 2.0, 8.0] {
            let langkah = hitung_langkah_ruler(zoom, SPASI_MIN_LABEL_RULER);
            assert!(
                langkah * zoom >= SPASI_MIN_LABEL_RULER - 0.01,
                "label ruler menumpuk di zoom {}: langkah {} = {} px",
                zoom,
                langkah,
                langkah * zoom
            );
            // Langkah selalu berbentuk 1/2/5 x 10^n.
            let mantissa = langkah / 10f32.powf(langkah.log10().floor());
            assert!(
                (mantissa - 1.0).abs() < 1e-3
                    || (mantissa - 2.0).abs() < 1e-3
                    || (mantissa - 5.0).abs() < 1e-3
                    || (mantissa - 10.0).abs() < 1e-3,
                "langkah ruler {} bukan kelipatan 1/2/5 x 10^n",
                langkah
            );
        }
        // Kanvas 4000 px pada zoom 18% (screenshot) → label tiap 500 px dokumen.
        assert_eq!(hitung_langkah_ruler(0.18, SPASI_MIN_LABEL_RULER), 500.0);
    }

    #[test]
    fn uji_ruler_memakai_koordinat_dokumen() {
        let pusat = 500.0_f32;
        let pan = 12.0_f32;
        let zoom = 0.5_f32;
        let setengah = 2000.0_f32; // kanvas 4000 px

        // Dokumen 0 = pojok kiri-atas kanvas di layar.
        let x0 = dokumen_ke_layar(pusat, pan, zoom, setengah, 0.0);
        assert!((x0 - (pusat + pan - setengah * zoom)).abs() < 1e-3);

        // Pergeseran 100 satuan dokumen = 100 * zoom piksel layar.
        let x100 = dokumen_ke_layar(pusat, pan, zoom, setengah, 100.0);
        assert!(((x100 - x0) - 100.0 * zoom).abs() < 1e-3);

        // Konversi bolak-balik layar → dokumen konsisten.
        let kembali = layar_ke_dokumen(pusat, pan, zoom, setengah, x100);
        assert!((kembali - 100.0).abs() < 1e-3);

        // Pan menggeser seluruh ruler tanpa mengubah skala.
        let x0_pan = dokumen_ke_layar(pusat, pan + 40.0, zoom, setengah, 0.0);
        assert!((x0_pan - x0 - 40.0).abs() < 1e-3);
    }

    /// Regresi: bila yang dipilih di Hierarchy adalah Group (tanpa Mesh),
    /// Vertex God harus memakai layer mesh di dalam grup tersebut.
    #[test]
    fn uji_vertex_god_target_fallback_grup() {
        use crate::model::DataMesh;

        let mut proyek = ProyekAnimus::baru("Fallback Test");
        let mut grup = NodeHierarki::buat_node_baru("Grup Rambut".to_string(), TipeNode::Group);
        grup.daftar_anak.push(NodeHierarki::buat_node_baru(
            "Rambut Depan".to_string(),
            TipeNode::RasterLayer,
        ));
        grup.daftar_anak.push(NodeHierarki::buat_node_baru(
            "Rambut Belakang".to_string(),
            TipeNode::RasterLayer,
        ));
        proyek.folder_character.daftar_anak.push(grup);

        for id in ["Rambut Depan", "Rambut Belakang"] {
            proyek.peta_mesh.insert(
                id.to_string(),
                DataMesh {
                    id_layer: id.to_string(),
                    lebar_layer: 10.0,
                    tinggi_layer: 10.0,
                    parameter: Default::default(),
                    daftar_vertex: Vec::new(),
                    daftar_segitiga: Vec::new(),
                    spline_mesh_linker_ke: None,
                },
            );
        }
        proyek.id_terpilih = Some("Grup Rambut".to_string());

        let state_vp = StateViewport::default();
        let target = layer_target_vertex_god(&proyek, &state_vp, Pos2::ZERO, None);
        assert_eq!(
            target.as_deref(),
            Some("Rambut Depan"),
            "grup terpilih harus diarahkan ke layer mesh pertama di subtree-nya"
        );
    }

    /// Regresi: mode Vertex God harus bisa men-drag vertex mesh layer terpilih.
    #[test]
    fn uji_vertex_god_drag_mendeformasi_vertex() {
        use crate::model::{DataMesh, SegitigaMesh, VertexMesh};

        let mut proyek = ProyekAnimus::baru("Vertex Test");
        let node = NodeHierarki::buat_node_baru("Layer Uji".to_string(), TipeNode::RasterLayer);
        proyek.folder_character.daftar_anak.push(node);

        let vertex = |pos: [f32; 2]| VertexMesh {
            posisi_awal: pos,
            posisi_saat_ini: pos,
            uv: [0.5, 0.5],
            adalah_outline: false,
            adalah_batas_siluet: false,
            bobot_tulang: HashMap::new(),
        };
        proyek.peta_mesh.insert(
            "Layer Uji".to_string(),
            DataMesh {
                id_layer: "Layer Uji".to_string(),
                lebar_layer: 100.0,
                tinggi_layer: 100.0,
                parameter: Default::default(),
                daftar_vertex: vec![
                    vertex([0.0, 0.0]),
                    vertex([50.0, 0.0]),
                    vertex([0.0, 50.0]),
                ],
                daftar_segitiga: vec![SegitigaMesh { indeks: [0, 1, 2] }],
                spline_mesh_linker_ke: None,
            },
        );
        proyek.id_terpilih = Some("Layer Uji".to_string());

        let mut state_ui = StateAntarmuka::default();
        state_ui.mode_toolbox_viewport = ModeToolBoxViewport::VertexGod;
        state_ui.tampilkan_gizmo_transform = false;
        let mut state_vp = StateViewport::default();
        let mut pengaturan = PengaturanAplikasi::default();
        let tema = KonfigurasiTema::tema_dark_bawaan();
        let mut riwayat = RiwayatAksi::default();
        let ctx = egui::Context::default();
        let layar = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));

        // Frame 1: tata letak awal (tanpa input) untuk mengetahui posisi kanvas.
        let mut input = egui::RawInput {
            screen_rect: Some(layar),
            ..Default::default()
        };
        input.time = Some(0.0);
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gambar_viewport(
                    ui,
                    ctx,
                    &mut proyek,
                    &mut state_vp,
                    &mut state_ui,
                    &tema,
                    &mut pengaturan,
                    &mut riwayat,
                );
            });
        });

        // Vertex [0,0] dunia (posisi node default 0,0, pan 0) = titik tengah area kerja.
        let target = state_vp.rect_kerja_terakhir.center();

        // Frame 2: arahkan kursor ke vertex dulu (egui memakai interaksi frame
        // sebelumnya untuk menentukan hover).
        let mut input = egui::RawInput {
            screen_rect: Some(layar),
            ..Default::default()
        };
        input.time = Some(0.1);
        input.events = vec![egui::Event::PointerMoved(target)];
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gambar_viewport(
                    ui,
                    ctx,
                    &mut proyek,
                    &mut state_vp,
                    &mut state_ui,
                    &tema,
                    &mut pengaturan,
                    &mut riwayat,
                );
            });
        });

        // Frame 3: tekan tepat di atas vertex.
        let mut input = egui::RawInput {
            screen_rect: Some(layar),
            ..Default::default()
        };
        input.time = Some(0.15);
        input.events = vec![egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }];
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gambar_viewport(
                    ui,
                    ctx,
                    &mut proyek,
                    &mut state_vp,
                    &mut state_ui,
                    &tema,
                    &mut pengaturan,
                    &mut riwayat,
                );
            });
        });
        assert_eq!(
            state_ui.vertex_drag_mesh,
            Some(0),
            "klik di atas vertex harus memulai drag vertex"
        );

        // Frame 4: geser pointer 40 px ke kanan sambil tombol ditahan.
        let tujuan = target + Vec2::new(40.0, 0.0);
        let mut input = egui::RawInput {
            screen_rect: Some(layar),
            ..Default::default()
        };
        input.time = Some(0.2);
        input.events = vec![egui::Event::PointerMoved(tujuan)];
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gambar_viewport(
                    ui,
                    ctx,
                    &mut proyek,
                    &mut state_vp,
                    &mut state_ui,
                    &tema,
                    &mut pengaturan,
                    &mut riwayat,
                );
            });
        });

        let v = &proyek.peta_mesh["Layer Uji"].daftar_vertex[0];
        assert!(
            v.posisi_saat_ini[0] > 10.0,
            "vertex harus ikut bergeser saat drag (sekarang {:?})",
            v.posisi_saat_ini
        );
        assert_eq!(
            v.posisi_awal,
            [0.0, 0.0],
            "drag deformasi biasa tidak boleh mengubah posisi_awal"
        );
    }
}
