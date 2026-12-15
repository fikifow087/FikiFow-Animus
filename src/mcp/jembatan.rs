//! Jembatan antara server MCP (thread TCP/stdio) dan GUI Animus.
//!
//! Server MCP berjalan di thread sendiri dan hanya memegang `ProyekAnimus`. Untuk
//! membaca kursor/camera Viewport dan mengambil gambar jendela, thread tersebut
//! memakai [`JembatanMcp`]: snapshot state Viewport ditulis setiap frame oleh GUI,
//! sedangkan tangkapan layar diminta lewat `egui::ViewportCommand::Screenshot`
//! lalu dijawab pada frame berikutnya sebagai `egui::Event::Screenshot`.
//!
//! Tangkapan **tidak boleh** diminta sambil memegang guard `ProyekAnimus`: GUI
//! mengunci proyek di setiap frame, jadi menunggu screenshot dengan guard aktif
//! akan deadlock. `server_mcp` menangani `capture_viewport` sebelum lock.

use crate::model::kompresi_gambar::encode_png;
use crate::model::{batas_dunia_kanvas, uv_kanvas, PemetaanTangkapanKanvas, ProyekAnimus};
use crate::ui::viewport::StateViewport;
use egui::{ColorImage, Context, Event, Pos2, Rect, Vec2, ViewportCommand};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Lama maksimum menunggu GUI menjawab permintaan tangkapan.
const BATAS_WAKTU_TANGKAP: Duration = Duration::from_secs(8);

/// Mode tangkapan gambar yang didukung MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeTangkapan {
    /// Seluruh jendela editor (Hierarchy, Viewport, Inspector, Toolbar).
    FullWindow,
    /// Hanya isi kanvas yang terlihat, untuk penempatan rig presisi.
    CanvasOnly,
}

impl ModeTangkapan {
    /// Nama mode pada argumen & respons JSON MCP.
    pub fn nama(&self) -> &'static str {
        match self {
            ModeTangkapan::FullWindow => "full_window",
            ModeTangkapan::CanvasOnly => "canvas_only",
        }
    }

    /// Membaca nama mode dari argumen tool MCP.
    pub fn dari_nama(nama: &str) -> Option<Self> {
        match nama {
            "full_window" => Some(ModeTangkapan::FullWindow),
            "canvas_only" => Some(ModeTangkapan::CanvasOnly),
            _ => None,
        }
    }
}

/// Snapshot state Viewport untuk dibaca thread MCP (koordinat & camera).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InfoViewportMcp {
    pub lebar_kanvas: u32,
    pub tinggi_kanvas: u32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub pixels_per_point: f32,
    /// Area kerja Viewport `[x, y, lebar, tinggi]` dalam point layar.
    pub viewport_rect: [f32; 4],
    /// Kotak kanvas `[x, y, lebar, tinggi]` dalam point layar.
    pub canvas_rect: [f32; 4],
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub kursor_dunia: Option<[f32; 2]>,
    pub kursor_piksel: Option<[f32; 2]>,
    pub kursor_uv: Option<[f32; 2]>,
    pub kursor_di_viewport: bool,
    pub di_dalam_kanvas: bool,
    /// True bila seluruh kanvas terlihat di Viewport (tangkapan canvas_only lengkap).
    pub kanvas_tampak_penuh: bool,
}

impl Default for InfoViewportMcp {
    fn default() -> Self {
        let (lebar_kanvas, tinggi_kanvas) = (1280u32, 1024u32);
        let (min_x, max_x, min_y, max_y) = batas_dunia_kanvas(lebar_kanvas, tinggi_kanvas);
        Self {
            lebar_kanvas,
            tinggi_kanvas,
            zoom: 0.55,
            pan: [0.0, 0.0],
            pixels_per_point: 1.0,
            viewport_rect: [0.0, 0.0, 0.0, 0.0],
            canvas_rect: [0.0, 0.0, 0.0, 0.0],
            min_x,
            max_x,
            min_y,
            max_y,
            kursor_dunia: None,
            kursor_piksel: None,
            kursor_uv: None,
            kursor_di_viewport: false,
            di_dalam_kanvas: false,
            kanvas_tampak_penuh: false,
        }
    }
}

/// Geometri Viewport yang dibekukan saat permintaan tangkapan dibuat, agar
/// konversi piksel gambar memakai camera pada frame yang sama dengan gambarnya.
#[derive(Debug, Clone, Copy)]
struct GeometriTangkap {
    pixels_per_point: f32,
    zoom: f32,
    pan: [f32; 2],
    pusat_viewport: Pos2,
    rect_kerja: Rect,
    rect_kanvas: Rect,
    lebar_kanvas: u32,
    tinggi_kanvas: u32,
}

impl GeometriTangkap {
    fn dari_info(info: &InfoViewportMcp) -> Result<Self, String> {
        let rect_kerja = rect_dari_array(info.viewport_rect);
        let rect_kanvas = rect_dari_array(info.canvas_rect);
        if !(info.zoom > 0.0)
            || !info.zoom.is_finite()
            || rect_kerja.width() < 1.0
            || rect_kerja.height() < 1.0
            || rect_kanvas.width() < 1.0
            || rect_kanvas.height() < 1.0
        {
            return Err(
                "Viewport is not ready yet (open the Animus window and let it draw one frame)"
                    .to_string(),
            );
        }
        Ok(Self {
            pixels_per_point: info.pixels_per_point.clamp(0.1, 8.0),
            zoom: info.zoom,
            pan: info.pan,
            pusat_viewport: rect_kerja.center(),
            rect_kerja,
            rect_kanvas,
            lebar_kanvas: info.lebar_kanvas,
            tinggi_kanvas: info.tinggi_kanvas,
        })
    }
}

fn rect_dari_array(data: [f32; 4]) -> Rect {
    Rect::from_min_size(
        Pos2::new(data[0], data[1]),
        Vec2::new(data[2].max(0.0), data[3].max(0.0)),
    )
}

/// Permintaan tangkapan yang sedang menunggu frame GUI.
struct PermintaanTangkapan {
    mode: ModeTangkapan,
    geometri: GeometriTangkap,
    pengirim: Sender<Result<HasilTangkap, String>>,
    sudah_diminta: bool,
}

/// Hasil satu tangkapan: PNG + metadata pemetaan koordinat.
pub struct HasilTangkap {
    pub mode: ModeTangkapan,
    pub png: Vec<u8>,
    pub lebar_gambar: u32,
    pub tinggi_gambar: u32,
    /// Terisi untuk `canvas_only` (piksel gambar → koordinat dunia).
    pub pemetaan: Option<PemetaanTangkapanKanvas>,
    pub pixels_per_point: f32,
    pub rect_kerja: Rect,
    pub rect_kanvas: Rect,
    /// Piksel gambar tempat crop dimulai (0,0 untuk full window).
    pub piksel_asal: [i64; 2],
}

/// Mengambil sebagian `ColorImage` menjadi buffer RGBA8 (unmultiplied, sRGB).
fn potong_piksel(
    image: &ColorImage,
    x0: i64,
    y0: i64,
    lebar: i64,
    tinggi: i64,
) -> Option<Vec<u8>> {
    let lebar_gambar = image.width() as i64;
    let tinggi_gambar = image.height() as i64;
    if lebar <= 0 || tinggi <= 0 || x0 < 0 || y0 < 0 {
        return None;
    }
    if x0 + lebar > lebar_gambar || y0 + tinggi > tinggi_gambar {
        return None;
    }
    let mut rgba = Vec::with_capacity((lebar * tinggi * 4) as usize);
    for y in y0..(y0 + tinggi) {
        let baris = (y * lebar_gambar) as usize;
        for x in x0..(x0 + lebar) {
            let piksel = image.pixels.get(baris + x as usize)?;
            rgba.extend_from_slice(&piksel.to_srgba_unmultiplied());
        }
    }
    Some(rgba)
}

/// Memotong gambar sesuai mode lalu meng-encode PNG.
///
/// `canvas_only` memotong tepat pada kotak kanvas yang terlihat (irisan kanvas &
/// area kerja Viewport), sehingga tidak ada panel UI yang ikut. Metadata pemetaan
/// dihitung dari camera yang dibekukan saat permintaan dibuat.
fn proses_gambar(
    image: &ColorImage,
    permintaan: &PermintaanTangkapan,
) -> Result<HasilTangkap, String> {
    let geometri = &permintaan.geometri;
    let (x0, y0, lebar, tinggi, pemetaan) = match permintaan.mode {
        ModeTangkapan::FullWindow => (
            0i64,
            0i64,
            image.width() as i64,
            image.height() as i64,
            None,
        ),
        ModeTangkapan::CanvasOnly => {
            let area = geometri.rect_kanvas.intersect(geometri.rect_kerja);
            if area.width() < 1.0 || area.height() < 1.0 {
                return Err(
                    "The canvas is outside the Viewport area, so there is nothing to capture"
                        .to_string(),
                );
            }
            let ppp = geometri.pixels_per_point;
            let x0 = (area.min.x * ppp).floor().max(0.0) as i64;
            let y0 = (area.min.y * ppp).floor().max(0.0) as i64;
            let x1 = ((area.max.x * ppp).ceil() as i64).min(image.width() as i64);
            let y1 = ((area.max.y * ppp).ceil() as i64).min(image.height() as i64);
            let (lebar, tinggi) = (x1 - x0, y1 - y0);
            if lebar <= 0 || tinggi <= 0 {
                return Err("Canvas capture area is empty".to_string());
            }
            // Piksel gambar (0,0) ada di point layar x0/ppp; ubah ke koordinat dunia
            // memakai camera yang sama dengan frame tangkapan.
            let asal_dunia = [
                (x0 as f32 / ppp - geometri.pusat_viewport.x - geometri.pan[0]) / geometri.zoom,
                (y0 as f32 / ppp - geometri.pusat_viewport.y - geometri.pan[1]) / geometri.zoom,
            ];
            let pemetaan = PemetaanTangkapanKanvas::baru(
                lebar as u32,
                tinggi as u32,
                geometri.zoom * ppp,
                asal_dunia,
                geometri.lebar_kanvas,
                geometri.tinggi_kanvas,
            )
            .ok_or_else(|| "Invalid canvas capture mapping".to_string())?;
            (x0, y0, lebar, tinggi, Some(pemetaan))
        }
    };

    let rgba = potong_piksel(image, x0, y0, lebar, tinggi)
        .ok_or_else(|| "Failed to crop the captured frame".to_string())?;
    let png = encode_png(&rgba, lebar as u32, tinggi as u32)?;
    Ok(HasilTangkap {
        mode: permintaan.mode,
        png,
        lebar_gambar: lebar as u32,
        tinggi_gambar: tinggi as u32,
        pemetaan,
        pixels_per_point: geometri.pixels_per_point,
        rect_kerja: geometri.rect_kerja,
        rect_kanvas: geometri.rect_kanvas,
        piksel_asal: [x0, y0],
    })
}

/// Jembatan GUI ↔ MCP (dapat di-clone; semua state dibagi lewat `Arc`).
#[derive(Clone)]
pub struct JembatanMcp {
    ctx: Context,
    info: Arc<Mutex<InfoViewportMcp>>,
    permintaan: Arc<Mutex<Option<PermintaanTangkapan>>>,
    /// Serialisasi permintaan tangkapan agar dua klien tidak saling menimpa.
    sesi: Arc<Mutex<()>>,
    /// Path `.animus_rig` yang baru dimuat lewat tool MCP `open_rig`; diambil
    /// sekali oleh loop utama GUI untuk menyelaraskan cache tekstur, jalur
    /// file aktif, riwayat undo, dan daftar recent GUI.
    rig_dimuat_mcp: Arc<Mutex<Option<std::path::PathBuf>>>,
}

impl JembatanMcp {
    /// Membuat jembatan untuk `Context` egui milik GUI.
    pub fn baru(ctx: Context) -> Self {
        Self {
            ctx,
            info: Arc::new(Mutex::new(InfoViewportMcp::default())),
            permintaan: Arc::new(Mutex::new(None)),
            rig_dimuat_mcp: Arc::new(Mutex::new(None)),
            sesi: Arc::new(Mutex::new(())),
        }
    }

    /// Menyalin snapshot state Viewport terakhir (dibaca thread MCP).
    pub fn info(&self) -> InfoViewportMcp {
        self.info
            .lock()
            .map(|i| i.clone())
            .unwrap_or_default()
    }

    /// Tandai bahwa sebuah file Rig baru saja dimuat lewat MCP (tool `open_rig`).
    ///
    /// Loop utama GUI mengambil tanda ini sekali per frame
    /// ([`ambil_rig_dimuat_mcp`](Self::ambil_rig_dimuat_mcp)) lalu mereset cache
    /// tekstur, membersihkan riwayat undo, dan menjadikan file ini file aktif.
    pub fn tandai_rig_dimuat_mcp(&self, jalur: std::path::PathBuf) {
        if let Ok(mut slot) = self.rig_dimuat_mcp.lock() {
            *slot = Some(jalur);
        }
        self.ctx.request_repaint();
    }

    /// Ambil (dan kosongkan) path Rig yang dimuat lewat MCP sejak frame terakhir.
    pub fn ambil_rig_dimuat_mcp(&self) -> Option<std::path::PathBuf> {
        self.rig_dimuat_mcp.lock().ok().and_then(|mut s| s.take())
    }

    /// Mode tangkapan yang sedang menunggu (dipakai GUI untuk menyembunyikan overlay).
    pub fn mode_menunggu(&self) -> Option<ModeTangkapan> {
        self.permintaan
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.mode))
    }

    /// Menulis snapshot camera & kursor Viewport setiap frame GUI.
    pub fn perbarui_info(&self, ctx: &Context, state_vp: &StateViewport, proyek: &ProyekAnimus) {
        let (min_x, max_x, min_y, max_y) = batas_dunia_kanvas(proyek.lebar_kanvas, proyek.tinggi_kanvas);
        let rect_kerja = state_vp.rect_kerja_terakhir;
        let rect_kanvas = state_vp.rect_kanvas_terakhir;
        let info = InfoViewportMcp {
            lebar_kanvas: proyek.lebar_kanvas,
            tinggi_kanvas: proyek.tinggi_kanvas,
            zoom: state_vp.zoom,
            pan: [state_vp.pan.x, state_vp.pan.y],
            pixels_per_point: ctx.pixels_per_point(),
            viewport_rect: [
                rect_kerja.min.x,
                rect_kerja.min.y,
                rect_kerja.width(),
                rect_kerja.height(),
            ],
            canvas_rect: [
                rect_kanvas.min.x,
                rect_kanvas.min.y,
                rect_kanvas.width(),
                rect_kanvas.height(),
            ],
            min_x,
            max_x,
            min_y,
            max_y,
            kursor_dunia: state_vp.posisi_kursor_dunia,
            kursor_piksel: state_vp.posisi_kursor_piksel_kanvas,
            kursor_uv: state_vp
                .posisi_kursor_dunia
                .map(|d| uv_kanvas(d, proyek.lebar_kanvas, proyek.tinggi_kanvas)),
            kursor_di_viewport: state_vp.posisi_kursor_dunia.is_some(),
            di_dalam_kanvas: state_vp.kursor_di_dalam_kanvas,
            kanvas_tampak_penuh: rect_kerja.width() > 1.0
                && rect_kerja.height() > 1.0
                && rect_kerja.contains_rect(rect_kanvas),
        };
        if let Ok(mut slot) = self.info.lock() {
            *slot = info;
        }
    }

    /// Meminta tangkapan gambar ke GUI dan menunggu hasilnya (memblokir thread MCP).
    pub fn tangkap(&self, mode: ModeTangkapan) -> Result<HasilTangkap, String> {
        let _sesi = self
            .sesi
            .lock()
            .map_err(|_| "Capture session lock is poisoned".to_string())?;
        let (tx, rx) = channel::<Result<HasilTangkap, String>>();
        {
            let info = self
                .info
                .lock()
                .map_err(|_| "Viewport info lock is poisoned".to_string())?
                .clone();
            let geometri = GeometriTangkap::dari_info(&info)?;
            let mut slot = self
                .permintaan
                .lock()
                .map_err(|_| "Capture request lock is poisoned".to_string())?;
            if slot.is_some() {
                return Err("Another screenshot request is still pending".to_string());
            }
            *slot = Some(PermintaanTangkapan {
                mode,
                geometri,
                pengirim: tx,
                sudah_diminta: false,
            });
        }
        self.ctx.request_repaint();

        match rx.recv_timeout(BATAS_WAKTU_TANGKAP) {
            Ok(hasil) => hasil,
            Err(_) => {
                if let Ok(mut slot) = self.permintaan.lock() {
                    *slot = None;
                }
                Err(
                    "The Animus window did not answer the capture request. Keep the editor window open and visible, then retry."
                        .to_string(),
                )
            }
        }
    }

    /// Dipanggil di awal setiap frame GUI: mengirim permintaan screenshot dan
    /// memproses `egui::Event::Screenshot` yang datang satu frame kemudian.
    pub fn tangani_frame(&self, ctx: &Context) {
        let gambar = ctx.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(Arc::clone(image)),
                _ => None,
            })
        });

        let mut perlu_perintah = false;
        if let Ok(mut slot) = self.permintaan.lock() {
            if slot.is_some() {
                if let Some(image) = gambar {
                    if let Some(permintaan) = slot.take() {
                        let hasil = proses_gambar(&image, &permintaan);
                        let _ = permintaan.pengirim.send(hasil);
                    }
                } else if let Some(permintaan) = slot.as_mut() {
                    if !permintaan.sudah_diminta {
                        permintaan.sudah_diminta = true;
                        perlu_perintah = true;
                    }
                }
            }
        }

        if perlu_perintah {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn uji_serialisasi_info_spasial_kursor() {
        let info = InfoViewportMcp {
            lebar_kanvas: 4000,
            tinggi_kanvas: 4096,
            zoom: 0.23,
            pan: [10.0, -4.0],
            pixels_per_point: 1.5,
            viewport_rect: [200.0, 40.0, 900.0, 700.0],
            canvas_rect: [250.0, 80.0, 920.0, 942.0],
            min_x: -2000.0,
            max_x: 2000.0,
            min_y: -2048.0,
            max_y: 2048.0,
            kursor_dunia: Some([124.5, -86.0]),
            kursor_piksel: Some([2124.5, 1962.0]),
            kursor_uv: Some([0.5311, 0.479]),
            kursor_di_viewport: true,
            di_dalam_kanvas: true,
            kanvas_tampak_penuh: false,
        };
        let json = serde_json::to_value(&info).expect("info spasial harus bisa diserialisasi");
        assert_eq!(json["lebar_kanvas"], 4000);
        assert_eq!(json["tinggi_kanvas"], 4096);
        assert_eq!(json["min_x"], -2000.0);
        assert_eq!(json["max_x"], 2000.0);
        assert_eq!(json["kursor_dunia"][0], 124.5);
        assert_eq!(json["kursor_piksel"][1], 1962.0);
        assert_eq!(json["di_dalam_kanvas"], true);

        let kembali: InfoViewportMcp =
            serde_json::from_value(json).expect("info spasial harus bisa dibaca kembali");
        assert_eq!(kembali, info);
    }

    #[test]
    fn uji_geometri_tangkap_menolak_viewport_belum_siap() {
        let kosong = InfoViewportMcp::default();
        assert!(GeometriTangkap::dari_info(&kosong).is_err());

        let siap = InfoViewportMcp {
            viewport_rect: [0.0, 0.0, 400.0, 300.0],
            canvas_rect: [50.0, 50.0, 200.0, 150.0],
            ..InfoViewportMcp::default()
        };
        let geometri = GeometriTangkap::dari_info(&siap).expect("viewport siap harus diterima");
        assert_eq!(geometri.pusat_viewport, Pos2::new(200.0, 150.0));
        assert_eq!(geometri.rect_kanvas.width(), 200.0);
    }

    #[test]
    fn uji_proses_gambar_canvas_only_dan_full_window() {
        let mut gambar = ColorImage::new([100, 80], Color32::from_rgba_unmultiplied(9, 9, 9, 255));
        for y in 0..80 {
            for x in 0..100 {
                gambar.pixels[y * 100 + x] = Color32::from_rgba_unmultiplied(200, 100, 50, 255);
            }
        }
        // Kanvas 100x80 unit pada zoom 50% = 50x40 point, tepat di tengah area kerja.
        let geometri = GeometriTangkap {
            pixels_per_point: 1.0,
            zoom: 0.5,
            pan: [0.0, 0.0],
            pusat_viewport: Pos2::new(50.0, 40.0),
            rect_kerja: Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 80.0)),
            rect_kanvas: Rect::from_min_size(Pos2::new(25.0, 20.0), Vec2::new(50.0, 40.0)),
            lebar_kanvas: 100,
            tinggi_kanvas: 80,
        };
        let (tx, _rx) = channel();
        let permintaan = PermintaanTangkapan {
            mode: ModeTangkapan::CanvasOnly,
            geometri,
            pengirim: tx,
            sudah_diminta: false,
        };
        let hasil = proses_gambar(&gambar, &permintaan).expect("crop canvas harus berhasil");
        assert_eq!((hasil.lebar_gambar, hasil.tinggi_gambar), (50, 40));
        assert_eq!(hasil.mode, ModeTangkapan::CanvasOnly);

        let pemetaan = hasil.pemetaan.expect("canvas_only wajib punya pemetaan");
        assert!((pemetaan.skala_piksel_per_unit - 0.5).abs() < 1e-6);
        // Piksel gambar (0,0) = pojok kiri-atas kanvas → dunia (-50, -40).
        assert!((pemetaan.asal_dunia[0] + 50.0).abs() < 1e-6, "{:?}", pemetaan.asal_dunia);
        assert!((pemetaan.asal_dunia[1] + 40.0).abs() < 1e-6, "{:?}", pemetaan.asal_dunia);
        // Tengah gambar = pusat kanvas = dunia (0, 0).
        let tengah = pemetaan.piksel_gambar_ke_dunia([25.0, 20.0]);
        assert!(tengah[0].abs() < 1e-6 && tengah[1].abs() < 1e-6, "{:?}", tengah);
        assert_eq!(pemetaan.piksel_gambar_ke_piksel_kanvas([0.0, 0.0]), [0.0, 0.0]);

        let (lebar_png, tinggi_png, rgba) =
            crate::model::kompresi_gambar::decode_png(&hasil.png).expect("PNG harus ter-decode");
        assert_eq!((lebar_png, tinggi_png), (50, 40));
        assert_eq!(&rgba[0..4], &[200, 100, 50, 255]);

        // Full window: seluruh frame, tanpa pemetaan kanvas.
        let (tx_full, _rx_full) = channel();
        let permintaan_penuh = PermintaanTangkapan {
            mode: ModeTangkapan::FullWindow,
            geometri,
            pengirim: tx_full,
            sudah_diminta: false,
        };
        let penuh = proses_gambar(&gambar, &permintaan_penuh).expect("full window harus berhasil");
        assert_eq!((penuh.lebar_gambar, penuh.tinggi_gambar), (100, 80));
        assert!(penuh.pemetaan.is_none());
        assert_eq!(penuh.piksel_asal, [0, 0]);
    }

    #[test]
    fn uji_potong_piksel_menghormati_batas_gambar() {
        let gambar = ColorImage::new([4, 3], Color32::from_rgba_unmultiplied(10, 20, 30, 255));
        let potong = potong_piksel(&gambar, 1, 1, 2, 2).expect("crop di dalam gambar harus berhasil");
        assert_eq!(potong.len(), 2 * 2 * 4);
        assert_eq!(&potong[0..4], &[10, 20, 30, 255]);
        assert!(potong_piksel(&gambar, 3, 0, 2, 1).is_none(), "crop melewati tepi harus gagal");
        assert!(potong_piksel(&gambar, 0, 0, 0, 1).is_none());
    }
}
