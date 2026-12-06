//! # Universal Transform Gizmo
//!
//! Kalkulasi murni untuk *Universal Transform Gizmo* di Viewport: mengubah
//! `transformasi.posisi` (geser sumbu X / sumbu Y / bebas XY) dan
//! `transformasi.rotasi_derajat` (cincin rotasi) milik node yang sedang terpilih.
//!
//! Dipisah dari `src/ui/viewport.rs` supaya geometri handle dan rumus drag bisa
//! diuji tanpa GUI. Hit-test memakai koordinat **layar** (ukuran handle tetap,
//! tidak ikut zoom), sedangkan perubahan transformasi memakai koordinat **dunia**.

use crate::model::Transformasi2D;

/// Panjang garis panah sumbu X / Y pada layar (piksel). Tidak ikut zoom.
pub const PANJANG_SUMBU_GIZMO: f32 = 55.0;
/// Jari-jari cincin rotasi pada layar (piksel). Tidak ikut zoom.
pub const RADIUS_CINCIN_GIZMO: f32 = 42.0;
/// Toleransi klik handle pusat (geser bebas XY).
pub const TOLERANSI_HANDLE_PUSAT: f32 = 10.0;
/// Toleransi klik garis panah sumbu.
pub const TOLERANSI_SUMBU: f32 = 7.0;
/// Toleransi klik cincin rotasi.
pub const TOLERANSI_CINCIN: f32 = 8.0;

/// Pengaturan snapping Universal Transform Gizmo (`Snap (Tab)` di toolbar Viewport).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGizmo {
    pub aktif: bool,
    /// Kelipatan snap posisi dalam piksel layar (default 5 px).
    pub pixel: f32,
    /// Kelipatan snap rotasi dalam derajat (default 5°).
    pub derajat: f32,
}

impl Default for SnapGizmo {
    fn default() -> Self {
        Self {
            aktif: false,
            pixel: 5.0,
            derajat: 5.0,
        }
    }
}

impl SnapGizmo {
    /// Snapping nonaktif (dipakai saat `Snap (Tab)` mati).
    pub fn mati() -> Self {
        Self::default()
    }

    /// Membulatkan `nilai` ke kelipatan `langkah` (langkah <= 0 = tanpa snap).
    pub fn snap_nilai(&self, nilai: f32, langkah: f32) -> f32 {
        if !self.aktif || langkah <= 0.0 || !nilai.is_finite() {
            return nilai;
        }
        (nilai / langkah).round() * langkah
    }

    /// Snap untuk posisi, memakai kelipatan `pixel`.
    pub fn snap_posisi(&self, nilai: f32) -> f32 {
        self.snap_nilai(nilai, self.pixel)
    }

    /// Snap untuk sudut derajat, memakai kelipatan `derajat`.
    pub fn snap_rotasi(&self, derajat: f32) -> f32 {
        normalisasi_sudut_derajat(self.snap_nilai(derajat, self.derajat))
    }
}

/// Bagian gizmo yang sedang diseret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeDragGizmo {
    /// Panah horizontal merah: hanya `posisi[0]`.
    GeserX,
    /// Panah vertikal hijau: hanya `posisi[1]`.
    GeserY,
    /// Handle pusat: `posisi[0]` dan `posisi[1]` bebas.
    GeserBebasXY,
    /// Cincin cyan: `rotasi_derajat`.
    PutarRotasi,
}

/// State satu drag gizmo yang sedang berjalan.
///
/// Nilai awal disimpan agar posisi/rotasi baru dihitung dari kondisi saat tombol
/// ditekan (bukan menumpuk delta tiap frame), sehingga gambar tidak melompat
/// (*snap*) pada klik pertama dan tidak melayang saat kursor bergerak cepat.
#[derive(Debug, Clone, PartialEq)]
pub struct DragGizmo {
    pub id_node: String,
    pub mode: ModeDragGizmo,
    /// `transformasi.posisi` node saat drag dimulai.
    pub posisi_awal: [f32; 2],
    /// `transformasi.rotasi_derajat` node saat drag dimulai.
    pub rotasi_awal_derajat: f32,
    /// Titik dunia tempat tombol mouse ditekan.
    pub titik_mulai_dunia: [f32; 2],
    /// Sudut (radian) kursor terhadap pusat gizmo saat drag dimulai.
    pub sudut_mulai_rad: f32,
}

impl DragGizmo {
    pub fn baru(
        id_node: impl Into<String>,
        transformasi: &Transformasi2D,
        mode: ModeDragGizmo,
        titik_mulai_dunia: [f32; 2],
    ) -> Self {
        Self {
            id_node: id_node.into(),
            mode,
            posisi_awal: transformasi.posisi,
            rotasi_awal_derajat: transformasi.rotasi_derajat,
            titik_mulai_dunia,
            sudut_mulai_rad: sudut_terhadap(transformasi.posisi, titik_mulai_dunia),
        }
    }
}

/// Geometri gizmo pada layar: titik pusat + ukuran handle yang konstan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometriGizmo {
    pub pusat: [f32; 2],
    pub panjang_sumbu: f32,
    pub radius_cincin: f32,
}

impl GeometriGizmo {
    pub fn dari_pusat(pusat: [f32; 2]) -> Self {
        Self {
            pusat,
            panjang_sumbu: PANJANG_SUMBU_GIZMO,
            radius_cincin: RADIUS_CINCIN_GIZMO,
        }
    }

    /// Ujung panah sumbu X (ke kanan) pada layar.
    pub fn ujung_x(&self) -> [f32; 2] {
        [self.pusat[0] + self.panjang_sumbu, self.pusat[1]]
    }

    /// Ujung panah sumbu Y (ke atas) pada layar.
    pub fn ujung_y(&self) -> [f32; 2] {
        [self.pusat[0], self.pusat[1] - self.panjang_sumbu]
    }
}

/// Handle gizmo mana yang berada di bawah titik layar `titik`.
///
/// Urutan prioritas: handle pusat → panah X → panah Y → cincin rotasi. Panah
/// diperiksa sebelum cincin supaya titik potong panah & cincin tetap menggeser,
/// bukan memutar.
pub fn mode_di_titik(geometri: &GeometriGizmo, titik: [f32; 2]) -> Option<ModeDragGizmo> {
    let dx = titik[0] - geometri.pusat[0];
    let dy = titik[1] - geometri.pusat[1];
    if (dx * dx + dy * dy).sqrt() <= TOLERANSI_HANDLE_PUSAT {
        return Some(ModeDragGizmo::GeserBebasXY);
    }
    if jarak_ke_segmen(titik, geometri.pusat, geometri.ujung_x()) <= TOLERANSI_SUMBU {
        return Some(ModeDragGizmo::GeserX);
    }
    if jarak_ke_segmen(titik, geometri.pusat, geometri.ujung_y()) <= TOLERANSI_SUMBU {
        return Some(ModeDragGizmo::GeserY);
    }
    let jarak_pusat = (dx * dx + dy * dy).sqrt();
    if (jarak_pusat - geometri.radius_cincin).abs() <= TOLERANSI_CINCIN {
        return Some(ModeDragGizmo::PutarRotasi);
    }
    None
}

/// Sudut (radian) dari `pusat` ke `titik`, memakai konvensi `atan2(y, x)`.
pub fn sudut_terhadap(pusat: [f32; 2], titik: [f32; 2]) -> f32 {
    (titik[1] - pusat[1]).atan2(titik[0] - pusat[0])
}

/// Menormalkan sudut derajat ke rentang `(-180, 180]` agar nilai di Inspector
/// tetap kecil saat diputar berulang kali.
pub fn normalisasi_sudut_derajat(derajat: f32) -> f32 {
    if !derajat.is_finite() {
        return 0.0;
    }
    let mut d = derajat % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d <= -180.0 {
        d += 360.0;
    }
    d
}

/// Selisih sudut (derajat) antara posisi kursor sekarang dan saat drag dimulai.
/// Dipakai bersama oleh rotasi node dan rotasi bone (Fake / True Rotation).
pub fn delta_rotasi_derajat(drag: &DragGizmo, titik_sekarang: [f32; 2]) -> f32 {
    let sudut_sekarang = sudut_terhadap(drag.posisi_awal, titik_sekarang);
    (sudut_sekarang - drag.sudut_mulai_rad).to_degrees()
}

/// Menerapkan drag gizmo pada transformasi node, mengikuti pengaturan snapping.
pub fn terapkan_drag_gizmo(
    transformasi: &mut Transformasi2D,
    drag: &DragGizmo,
    titik_sekarang: [f32; 2],
    snap: SnapGizmo,
) {
    let delta = [
        titik_sekarang[0] - drag.titik_mulai_dunia[0],
        titik_sekarang[1] - drag.titik_mulai_dunia[1],
    ];
    match drag.mode {
        ModeDragGizmo::GeserX => {
            transformasi.posisi = [
                snap.snap_posisi(drag.posisi_awal[0] + delta[0]),
                drag.posisi_awal[1],
            ];
        }
        ModeDragGizmo::GeserY => {
            transformasi.posisi = [
                drag.posisi_awal[0],
                snap.snap_posisi(drag.posisi_awal[1] + delta[1]),
            ];
        }
        ModeDragGizmo::GeserBebasXY => {
            transformasi.posisi = [
                snap.snap_posisi(drag.posisi_awal[0] + delta[0]),
                snap.snap_posisi(drag.posisi_awal[1] + delta[1]),
            ];
        }
        ModeDragGizmo::PutarRotasi => {
            let derajat = drag.rotasi_awal_derajat + delta_rotasi_derajat(drag, titik_sekarang);
            transformasi.rotasi_derajat = snap.snap_rotasi(derajat);
        }
    }
}

/// Jarak titik ke segmen garis `a`–`b`.
fn jarak_ke_segmen(titik: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [titik[0] - a[0], titik[1] - a[1]];
    let panjang_kuadrat = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if panjang_kuadrat <= 1e-9 {
        0.0
    } else {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / panjang_kuadrat).clamp(0.0, 1.0)
    };
    let proyeksi = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    ((titik[0] - proyeksi[0]).powi(2) + (titik[1] - proyeksi[1]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{NodeHierarki, TipeNode};

    fn node_uji(posisi: [f32; 2], rotasi: f32) -> NodeHierarki {
        let mut node = NodeHierarki::buat_node_baru("Layer Uji".to_string(), TipeNode::RasterLayer);
        node.transformasi.posisi = posisi;
        node.transformasi.rotasi_derajat = rotasi;
        node
    }

    #[test]
    fn uji_geser_gizmo_mengubah_posisi_sesuai_sumbu() {
        let mut node = node_uji([100.0, 50.0], 0.0);
        let titik_mulai = [100.0, 50.0];

        let drag_x = DragGizmo::baru(
            node.id_unik.clone(),
            &node.transformasi,
            ModeDragGizmo::GeserX,
            titik_mulai,
        );
        terapkan_drag_gizmo(&mut node.transformasi, &drag_x, [130.0, 90.0], SnapGizmo::mati());
        assert_eq!(
            node.transformasi.posisi,
            [130.0, 50.0],
            "sumbu X tidak boleh mengubah posisi Y"
        );

        node.transformasi.posisi = titik_mulai;
        let drag_y = DragGizmo::baru(
            node.id_unik.clone(),
            &node.transformasi,
            ModeDragGizmo::GeserY,
            titik_mulai,
        );
        terapkan_drag_gizmo(&mut node.transformasi, &drag_y, [10.0, 80.0], SnapGizmo::mati());
        assert_eq!(
            node.transformasi.posisi,
            [100.0, 80.0],
            "sumbu Y tidak boleh mengubah posisi X"
        );

        node.transformasi.posisi = titik_mulai;
        let drag_bebas = DragGizmo::baru(
            node.id_unik.clone(),
            &node.transformasi,
            ModeDragGizmo::GeserBebasXY,
            titik_mulai,
        );
        terapkan_drag_gizmo(&mut node.transformasi, &drag_bebas, [120.0, 20.0], SnapGizmo::mati());
        assert_eq!(node.transformasi.posisi, [120.0, 20.0]);
    }

    #[test]
    fn uji_putar_gizmo_mengubah_rotasi_tanpa_snap() {
        let mut node = node_uji([100.0, 50.0], 15.0);
        let titik_mulai = [200.0, 50.0]; // kursor di kanan pusat → sudut 0°
        let drag = DragGizmo::baru(
            node.id_unik.clone(),
            &node.transformasi,
            ModeDragGizmo::PutarRotasi,
            titik_mulai,
        );

        // Belum bergerak: rotasi tidak boleh berubah (tidak snap ke 0).
        terapkan_drag_gizmo(&mut node.transformasi, &drag, titik_mulai, SnapGizmo::mati());
        assert!((node.transformasi.rotasi_derajat - 15.0).abs() < 1e-4);

        // Kursor lurus ke bawah pusat (koordinat layar) → +90°.
        terapkan_drag_gizmo(&mut node.transformasi, &drag, [100.0, 150.0], SnapGizmo::mati());
        assert!(
            (node.transformasi.rotasi_derajat - 105.0).abs() < 1e-4,
            "rotasi awal 15° + putaran 90° = 105°, dapat {}",
            node.transformasi.rotasi_derajat
        );

        // Putaran > 180° dinormalkan ke rentang (-180, 180].
        terapkan_drag_gizmo(&mut node.transformasi, &drag, [0.0, 50.0], SnapGizmo::mati());
        assert!(
            (node.transformasi.rotasi_derajat + 165.0).abs() < 1e-4,
            "15° - 180° = -165°, dapat {}",
            node.transformasi.rotasi_derajat
        );
    }

    #[test]
    fn uji_snapping_gizmo_kelipatan_5px_dan_5_derajat() {
        let snap = SnapGizmo {
            aktif: true,
            pixel: 5.0,
            derajat: 5.0,
        };
        let mut node = node_uji([100.0, 50.0], 0.0);
        let drag_bebas = DragGizmo::baru(
            node.id_unik.clone(),
            &node.transformasi,
            ModeDragGizmo::GeserBebasXY,
            [100.0, 50.0],
        );
        // Delta (12.4, -7.6) → dibulatkan ke (10, -10).
        terapkan_drag_gizmo(&mut node.transformasi, &drag_bebas, [112.4, 42.4], snap);
        assert_eq!(node.transformasi.posisi, [110.0, 40.0]);

        // Rotasi: 12° → 10°, 17° → 15°.
        for (masukan, harapan) in [(12.0_f32, 10.0_f32), (17.0, 15.0)] {
            let mut node = node_uji([0.0, 0.0], 0.0);
            let drag = DragGizmo::baru(
                node.id_unik.clone(),
                &node.transformasi,
                ModeDragGizmo::PutarRotasi,
                [100.0, 0.0],
            );
            let rad = masukan.to_radians();
            let titik = [100.0 * rad.cos(), 100.0 * rad.sin()];
            terapkan_drag_gizmo(&mut node.transformasi, &drag, titik, snap);
            assert!(
                (node.transformasi.rotasi_derajat - harapan).abs() < 1e-4,
                "rotasi {}° harus snap ke {}°, dapat {}",
                masukan,
                harapan,
                node.transformasi.rotasi_derajat
            );
        }

        // Snap nonaktif: nilai dibiarkan apa adanya.
        let mati = SnapGizmo::mati();
        assert_eq!(mati.snap_posisi(112.4), 112.4);
        assert!((snap.snap_rotasi(12.0) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn uji_normalisasi_sudut_derajat() {
        assert!((normalisasi_sudut_derajat(90.0) - 90.0).abs() < 1e-6);
        assert!((normalisasi_sudut_derajat(370.0) - 10.0).abs() < 1e-6);
        assert!((normalisasi_sudut_derajat(270.0) + 90.0).abs() < 1e-6);
        assert!((normalisasi_sudut_derajat(-180.0) - 180.0).abs() < 1e-6);
        assert_eq!(normalisasi_sudut_derajat(f32::NAN), 0.0);
    }

    #[test]
    fn uji_hit_test_gizmo_memprioritaskan_handle_pusat_dan_sumbu() {
        let geometri = GeometriGizmo::dari_pusat([100.0, 100.0]);

        assert_eq!(
            mode_di_titik(&geometri, [102.0, 101.0]),
            Some(ModeDragGizmo::GeserBebasXY)
        );
        // Pertengahan panah X (sekaligus memotong cincin rotasi) → geser X.
        assert_eq!(
            mode_di_titik(&geometri, [142.0, 100.0]),
            Some(ModeDragGizmo::GeserX)
        );
        assert_eq!(
            mode_di_titik(&geometri, [100.0, 60.0]),
            Some(ModeDragGizmo::GeserY)
        );
        // Cincin pada sudut 45° (jauh dari panah) → rotasi.
        let di_cincin = [
            100.0 + RADIUS_CINCIN_GIZMO * 0.7071,
            100.0 - RADIUS_CINCIN_GIZMO * 0.7071,
        ];
        assert_eq!(
            mode_di_titik(&geometri, di_cincin),
            Some(ModeDragGizmo::PutarRotasi)
        );
        // Di luar seluruh handle.
        assert_eq!(mode_di_titik(&geometri, [400.0, 400.0]), None);
    }
}
