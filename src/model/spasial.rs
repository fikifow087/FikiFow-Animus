//! Konversi koordinat kanvas dan pemetaan tangkapan gambar MCP.
//!
//! Dua sistem koordinat dipakai di Animus:
//! - **Dunia (world)**: pusat kanvas = `(0.0, 0.0)`, dipakai layer, bone, pin, dan gizmo.
//! - **Piksel kanvas (document pixel)**: pojok kiri-atas kanvas = `(0, 0)`,
//!   rentang `0..lebar_kanvas` dan `0..tinggi_kanvas` (angka ruler Viewport).
//!
//! Tangkapan `canvas_only` dari MCP menyimpan [`PemetaanTangkapanKanvas`] agar agen AI
//! dapat mengubah piksel gambar menjadi koordinat dunia dengan akurasi sub-piksel.

use serde::{Deserialize, Serialize};

/// Setengah ukuran kanvas `[x, y]` (offset dunia ↔ piksel kanvas).
pub fn setengah_kanvas(lebar: u32, tinggi: u32) -> [f32; 2] {
    [lebar as f32 * 0.5, tinggi as f32 * 0.5]
}

/// Batas koordinat dunia kanvas `(min_x, max_x, min_y, max_y)`.
pub fn batas_dunia_kanvas(lebar: u32, tinggi: u32) -> (f32, f32, f32, f32) {
    let [setengah_x, setengah_y] = setengah_kanvas(lebar, tinggi);
    (-setengah_x, setengah_x, -setengah_y, setengah_y)
}

/// Koordinat dunia → piksel kanvas (0 = pojok kiri-atas).
pub fn dunia_ke_piksel_kanvas(dunia: [f32; 2], lebar: u32, tinggi: u32) -> [f32; 2] {
    let [setengah_x, setengah_y] = setengah_kanvas(lebar, tinggi);
    [dunia[0] + setengah_x, dunia[1] + setengah_y]
}

/// Koordinat dunia → UV ternormalisasi (`0.0..=1.0`, pojok kiri-atas = 0,0).
pub fn uv_kanvas(dunia: [f32; 2], lebar: u32, tinggi: u32) -> [f32; 2] {
    let piksel = dunia_ke_piksel_kanvas(dunia, lebar, tinggi);
    [
        piksel[0] / lebar.max(1) as f32,
        piksel[1] / tinggi.max(1) as f32,
    ]
}

/// Apakah titik dunia berada di dalam batas kanvas (tepi dihitung masuk).
pub fn titik_di_dalam_kanvas(dunia: [f32; 2], lebar: u32, tinggi: u32) -> bool {
    let (min_x, max_x, min_y, max_y) = batas_dunia_kanvas(lebar, tinggi);
    dunia[0] >= min_x && dunia[0] <= max_x && dunia[1] >= min_y && dunia[1] <= max_y
}

/// Pemetaan afinitas piksel gambar `canvas_only` → koordinat dunia Animus.
///
/// Tangkapan hanya mencakup area kanvas yang terlihat di Viewport, jadi gambar
/// tidak selalu seukuran kanvas penuh. `asal_dunia` adalah koordinat dunia pada
/// piksel gambar `(0, 0)` dan `skala_piksel_per_unit` adalah jumlah piksel gambar
/// per satu unit dunia (`zoom × pixels_per_point` pada saat tangkap).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PemetaanTangkapanKanvas {
    pub lebar_gambar: u32,
    pub tinggi_gambar: u32,
    pub skala_piksel_per_unit: f32,
    pub asal_dunia: [f32; 2],
    pub lebar_kanvas: u32,
    pub tinggi_kanvas: u32,
}

impl PemetaanTangkapanKanvas {
    /// Membuat pemetaan; `None` bila ukuran gambar/skala tidak valid.
    pub fn baru(
        lebar_gambar: u32,
        tinggi_gambar: u32,
        skala_piksel_per_unit: f32,
        asal_dunia: [f32; 2],
        lebar_kanvas: u32,
        tinggi_kanvas: u32,
    ) -> Option<Self> {
        if lebar_gambar == 0
            || tinggi_gambar == 0
            || !skala_piksel_per_unit.is_finite()
            || skala_piksel_per_unit <= 0.0
            || !asal_dunia[0].is_finite()
            || !asal_dunia[1].is_finite()
        {
            return None;
        }
        Some(Self {
            lebar_gambar,
            tinggi_gambar,
            skala_piksel_per_unit,
            asal_dunia,
            lebar_kanvas,
            tinggi_kanvas,
        })
    }

    /// Piksel gambar → koordinat dunia (dipakai untuk menempatkan Bone / Spline Pin).
    pub fn piksel_gambar_ke_dunia(&self, piksel: [f32; 2]) -> [f32; 2] {
        [
            self.asal_dunia[0] + piksel[0] / self.skala_piksel_per_unit,
            self.asal_dunia[1] + piksel[1] / self.skala_piksel_per_unit,
        ]
    }

    /// Koordinat dunia → piksel gambar (kebalikan [`Self::piksel_gambar_ke_dunia`]).
    pub fn dunia_ke_piksel_gambar(&self, dunia: [f32; 2]) -> [f32; 2] {
        [
            (dunia[0] - self.asal_dunia[0]) * self.skala_piksel_per_unit,
            (dunia[1] - self.asal_dunia[1]) * self.skala_piksel_per_unit,
        ]
    }

    /// Piksel gambar → piksel kanvas (`0..lebar_kanvas`, `0..tinggi_kanvas`).
    pub fn piksel_gambar_ke_piksel_kanvas(&self, piksel: [f32; 2]) -> [f32; 2] {
        dunia_ke_piksel_kanvas(
            self.piksel_gambar_ke_dunia(piksel),
            self.lebar_kanvas,
            self.tinggi_kanvas,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_dunia_ke_piksel_kanvas_dan_batas() {
        let (lebar, tinggi) = (4000u32, 4096u32);

        // Titik pusat dunia → tengah kanvas.
        assert_eq!(
            dunia_ke_piksel_kanvas([0.0, 0.0], lebar, tinggi),
            [2000.0, 2048.0]
        );
        // Pojok kiri-atas & kanan-bawah dunia → (0,0) dan (lebar, tinggi).
        assert_eq!(
            dunia_ke_piksel_kanvas([-2000.0, -2048.0], lebar, tinggi),
            [0.0, 0.0]
        );
        assert_eq!(
            dunia_ke_piksel_kanvas([2000.0, 2048.0], lebar, tinggi),
            [4000.0, 4096.0]
        );

        // Offset tetap setengah kanvas di berbagai ukuran (tidak kuadrat & tidak tertukar).
        for (l, t) in [(1280u32, 1024u32), (2048, 2048), (1024, 4096)] {
            for dunia in [[0.0f32, 0.0f32], [12.5, -86.0], [-100.0, 250.0]] {
                let piksel = dunia_ke_piksel_kanvas(dunia, l, t);
                assert!((piksel[0] - (dunia[0] + l as f32 * 0.5)).abs() < 1e-3);
                assert!((piksel[1] - (dunia[1] + t as f32 * 0.5)).abs() < 1e-3);
            }
        }

        // Pengecekan batas: pusat & tepi masuk, sedikit di luar tidak.
        assert!(titik_di_dalam_kanvas([0.0, 0.0], lebar, tinggi));
        assert!(titik_di_dalam_kanvas([-2000.0, -2048.0], lebar, tinggi));
        assert!(titik_di_dalam_kanvas([2000.0, 2048.0], lebar, tinggi));
        assert!(!titik_di_dalam_kanvas([2000.5, 0.0], lebar, tinggi));
        assert!(!titik_di_dalam_kanvas([0.0, -2049.0], lebar, tinggi));

        // UV ternormalisasi.
        assert_eq!(uv_kanvas([0.0, 0.0], 4000, 4096), [0.5, 0.5]);
        assert_eq!(uv_kanvas([-2000.0, -2048.0], 4000, 4096), [0.0, 0.0]);
    }

    #[test]
    fn uji_pemetaan_canvas_only_balik_ke_dunia() {
        // Kanvas 4000x4096 dilihat pada zoom 23% dengan layar HiDPI 1.5x:
        // 1 unit dunia = 0.23 * 1.5 = 0.345 piksel gambar.
        let lebar_kanvas = 4000u32;
        let tinggi_kanvas = 4096u32;
        let skala = 0.23f32 * 1.5;
        let setengah = setengah_kanvas(lebar_kanvas, tinggi_kanvas);
        // Tangkapan seluruh kanvas: piksel (0,0) = pojok kiri-atas kanvas.
        let pemetaan = PemetaanTangkapanKanvas::baru(
            (lebar_kanvas as f32 * skala).round() as u32,
            (tinggi_kanvas as f32 * skala).round() as u32,
            skala,
            [-setengah[0], -setengah[1]],
            lebar_kanvas,
            tinggi_kanvas,
        )
        .expect("pemetaan harus valid");

        // Piksel gambar yang tepat berada di pusat kanvas → dunia (0,0).
        let tengah = [
            lebar_kanvas as f32 * 0.5 * skala,
            tinggi_kanvas as f32 * 0.5 * skala,
        ];
        let dunia_tengah = pemetaan.piksel_gambar_ke_dunia(tengah);
        assert!(dunia_tengah[0].abs() < 1e-2, "x tengah {}", dunia_tengah[0]);
        assert!(dunia_tengah[1].abs() < 1e-2, "y tengah {}", dunia_tengah[1]);

        // Titik tengah gambar (hasil pembulatan crop) mendekati pusat kanvas (< 1/4 unit).
        let tengah_gambar = [
            pemetaan.lebar_gambar as f32 * 0.5,
            pemetaan.tinggi_gambar as f32 * 0.5,
        ];
        let dunia_tengah_gambar = pemetaan.piksel_gambar_ke_dunia(tengah_gambar);
        assert!(dunia_tengah_gambar[0].abs() < 0.25);
        assert!(dunia_tengah_gambar[1].abs() < 0.25);

        // Titik dunia tertentu harus kembali dari piksel gambarnya (sub-piksel).
        for dunia in [[124.5f32, -86.0f32], [0.0, 0.0], [-1500.0, 1200.0]] {
            let piksel = pemetaan.dunia_ke_piksel_gambar(dunia);
            let kembali = pemetaan.piksel_gambar_ke_dunia(piksel);
            assert!((kembali[0] - dunia[0]).abs() < 1e-2, "{:?}", kembali);
            assert!((kembali[1] - dunia[1]).abs() < 1e-2, "{:?}", kembali);
        }

        // Piksel kanvas hasil konversi cocok dengan konversi langsung.
        let piksel_kanvas = pemetaan.piksel_gambar_ke_piksel_kanvas(tengah);
        assert!((piksel_kanvas[0] - 2000.0).abs() < 1e-1);
        assert!((piksel_kanvas[1] - 2048.0).abs() < 1e-1);

        // Kanvas kecil (1280x1024) juga presisi pada skala berbeda.
        let kecil = PemetaanTangkapanKanvas::baru(320, 256, 0.25, [-640.0, -512.0], 1280, 1024)
            .expect("pemetaan harus valid");
        assert_eq!(kecil.piksel_gambar_ke_dunia([160.0, 128.0]), [0.0, 0.0]);
        assert_eq!(kecil.piksel_gambar_ke_dunia([0.0, 0.0]), [-640.0, -512.0]);

        // Skala 0 / dimensi 0 ditolak agar tidak ada pembagian nol di agen MCP.
        assert!(PemetaanTangkapanKanvas::baru(10, 10, 0.0, [0.0, 0.0], 100, 100).is_none());
        assert!(PemetaanTangkapanKanvas::baru(0, 10, 1.0, [0.0, 0.0], 100, 100).is_none());
    }
}
