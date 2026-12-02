//! Pelacakan kontur siluet layer dari `MaskAlfa` (channel alpha PSD).
//!
//! Urutan tahap:
//! 1. Grid alpha berpadding (atau dilasi elips bila `expand_px > 0.0`).
//! 2. Sub-Pixel Marching Squares: kumpulkan segmen batas dengan interpolasi linier alpha
//!    pada tiap tepi sel agar kurva halus tanpa efek tangga piksel.
//! 3. Rangkai segmen berdasarkan kunci tepi integer menjadi loop tertutup terpanjang.
//! 4. Konversi ke koordinat lokal layer + corner-preserving smoothing.

use super::geometri::haluskan_poligon_tertutup;
use crate::model::MaskAlfa;
use std::collections::HashMap;

/// Nilai alpha minimum agar piksel dianggap bagian dari siluet.
const AMBANG_ALFA: u8 = 12;
/// Jumlah pass penghalusan polygon hasil tracing (sudut tajam tetap terkunci).
const PASS_HALUS_KONTUR: usize = 2;

/// Menghitung faktor interpolasi linier sub-piksel `t` di antara nilai alpha `a0` dan `a1`.
#[inline]
fn interpolasi_alfa(a0: f32, a1: f32) -> f32 {
    let diff = a1 - a0;
    if diff.abs() < 1e-4 {
        0.5
    } else {
        ((AMBANG_ALFA as f32 - a0) / diff).clamp(0.05, 0.95)
    }
}

/// Melacak kontur siluet piksel non-transparan menggunakan Sub-Pixel Marching Squares.
pub fn lacak_kontur_alfa(
    mask: &MaskAlfa,
    lebar_layer: f32,
    tinggi_layer: f32,
    expand_px: f32,
) -> Option<Vec<[f32; 2]>> {
    if mask.lebar < 2 || mask.tinggi < 2 || mask.alfa.is_empty() {
        return None;
    }
    let mw = mask.lebar as usize;
    let mh = mask.tinggi as usize;

    let pakai_dilasi = expand_px > 0.01;
    let rx = if pakai_dilasi {
        ((expand_px / lebar_layer.max(1.0)) * mw as f32).max(0.5)
    } else {
        0.5
    };
    let ry = if pakai_dilasi {
        ((expand_px / tinggi_layer.max(1.0)) * mh as f32).max(0.5)
    } else {
        0.5
    };
    let pad = if pakai_dilasi {
        (rx.max(ry).ceil() as usize).clamp(2, 16)
    } else {
        2
    };
    let pw = mw + 2 * pad;
    let ph = mh + 2 * pad;

    // 1. Bangun grid nilai alpha (f32)
    let mut alfa_grid = vec![0.0f32; pw * ph];
    let mut ada_piksel = false;
    for y in 0..mh {
        for x in 0..mw {
            let a = mask.alfa[y * mw + x];
            if a > AMBANG_ALFA {
                ada_piksel = true;
            }
            alfa_grid[(y + pad) * pw + (x + pad)] = a as f32;
        }
    }
    if !ada_piksel {
        return None;
    }

    // 2. Opsional dilasi elips bila expand_px > 0
    if pakai_dilasi {
        let irx = rx.ceil() as isize;
        let iry = ry.ceil() as isize;
        let asli = alfa_grid.clone();
        for y in 0..ph as isize {
            for x in 0..pw as isize {
                if asli[y as usize * pw + x as usize] <= AMBANG_ALFA as f32 {
                    continue;
                }
                for dy in -iry..=iry {
                    let ny = y + dy;
                    if ny < 1 || ny >= (ph as isize - 1) {
                        continue;
                    }
                    for dx in -irx..=irx {
                        let nx = x + dx;
                        if nx < 1 || nx >= (pw as isize - 1) {
                            continue;
                        }
                        let dist = (dx as f32 / rx).powi(2) + (dy as f32 / ry).powi(2);
                        if dist <= 1.05 {
                            let idx = ny as usize * pw + nx as usize;
                            alfa_grid[idx] = alfa_grid[idx].max(255.0);
                        }
                    }
                }
            }
        }
    }

    // 3. Sub-Pixel Marching Squares:
    //    Topologi memakai kunci tepi integer [gx2, gy2] agar selalu rapat,
    //    sedangkan koordinat sub-piksel sebenarnya disimpan di `posisi_tepi`.
    let ambang = AMBANG_ALFA as f32;
    let mut segmen: Vec<([i32; 2], [i32; 2])> = Vec::new();
    let mut posisi_tepi: HashMap<[i32; 2], [f32; 2]> = HashMap::new();

    for y in 0..(ph - 1) {
        for x in 0..(pw - 1) {
            let a_tl = alfa_grid[y * pw + x];
            let a_tr = alfa_grid[y * pw + (x + 1)];
            let a_br = alfa_grid[(y + 1) * pw + (x + 1)];
            let a_bl = alfa_grid[(y + 1) * pw + x];

            let tl = (a_tl > ambang) as u8;
            let tr = (a_tr > ambang) as u8;
            let br = (a_br > ambang) as u8;
            let bl = (a_bl > ambang) as u8;
            let kode = (tl << 3) | (tr << 2) | (br << 1) | bl;
            if kode == 0 || kode == 15 {
                continue;
            }

            let cx = (x as i32) * 2;
            let cy = (y as i32) * 2;
            let top = [cx + 1, cy];
            let right = [cx + 2, cy + 1];
            let bottom = [cx + 1, cy + 2];
            let left = [cx, cy + 1];

            let xf = x as f32;
            let yf = y as f32;
            if tl != tr {
                posisi_tepi
                    .entry(top)
                    .or_insert_with(|| [xf + interpolasi_alfa(a_tl, a_tr), yf]);
            }
            if tr != br {
                posisi_tepi
                    .entry(right)
                    .or_insert_with(|| [xf + 1.0, yf + interpolasi_alfa(a_tr, a_br)]);
            }
            if bl != br {
                posisi_tepi
                    .entry(bottom)
                    .or_insert_with(|| [xf + interpolasi_alfa(a_bl, a_br), yf + 1.0]);
            }
            if tl != bl {
                posisi_tepi
                    .entry(left)
                    .or_insert_with(|| [xf, yf + interpolasi_alfa(a_tl, a_bl)]);
            }

            match kode {
                1 | 14 => segmen.push((left, bottom)),
                2 | 13 => segmen.push((bottom, right)),
                3 | 12 => segmen.push((left, right)),
                4 | 11 => segmen.push((top, right)),
                5 => {
                    segmen.push((left, top));
                    segmen.push((bottom, right));
                }
                6 | 9 => segmen.push((top, bottom)),
                7 | 8 => segmen.push((left, top)),
                10 => {
                    segmen.push((top, right));
                    segmen.push((left, bottom));
                }
                _ => {}
            }
        }
    }
    if segmen.is_empty() {
        return None;
    }

    // 4. Rangkai segmen menjadi loop tertutup dan pilih loop terpanjang
    let mut adj: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
    for (idx, &(a, b)) in segmen.iter().enumerate() {
        adj.entry(a).or_default().push(idx);
        adj.entry(b).or_default().push(idx);
    }
    let mut terpakai = vec![false; segmen.len()];
    let mut loop_terbaik: Vec<[i32; 2]> = Vec::new();

    for i in 0..segmen.len() {
        if terpakai[i] {
            continue;
        }
        terpakai[i] = true;
        let awal = segmen[i].0;
        let mut cur = segmen[i].1;
        let mut loop_pts = vec![awal, cur];
        while cur != awal {
            let mut ketemu = false;
            if let Some(kandidat) = adj.get(&cur) {
                for &s_idx in kandidat {
                    if terpakai[s_idx] {
                        continue;
                    }
                    terpakai[s_idx] = true;
                    let (a, b) = segmen[s_idx];
                    cur = if a == cur { b } else { a };
                    if cur != awal {
                        loop_pts.push(cur);
                    }
                    ketemu = true;
                    break;
                }
            }
            if !ketemu {
                break;
            }
        }
        if loop_pts.len() > loop_terbaik.len() {
            loop_terbaik = loop_pts;
        }
    }

    if loop_terbaik.len() < 4 {
        return None;
    }

    // 5. Konversi posisi sub-piksel ke koordinat lokal layer + corner-preserving smoothing
    let poligon: Vec<[f32; 2]> = loop_terbaik
        .into_iter()
        .map(|key| {
            let [gx_sub, gy_sub] = posisi_tepi
                .get(&key)
                .copied()
                .unwrap_or([key[0] as f32 * 0.5, key[1] as f32 * 0.5]);
            // Pusat piksel (0,0) berada di koordinat grid 0.5..mw+0.5 relatif terhadap padding
            let gx = gx_sub - pad as f32;
            let gy = gy_sub - pad as f32;
            [
                ((gx / mw as f32) - 0.5) * lebar_layer,
                ((gy / mh as f32) - 0.5) * tinggi_layer,
            ]
        })
        .collect();

    Some(haluskan_poligon_tertutup(&poligon, PASS_HALUS_KONTUR))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask_kuadran(mw: u32, mh: u32) -> MaskAlfa {
        let mut alfa = vec![0u8; (mw * mh) as usize];
        for y in 0..mh / 2 {
            for x in mw / 2..mw {
                alfa[(y * mw + x) as usize] = 255;
            }
        }
        MaskAlfa {
            lebar: mw,
            tinggi: mh,
            alfa,
        }
    }

    #[test]
    fn uji_kontur_alfa_mengikuti_siluet() {
        let mask = mask_kuadran(32, 32);
        let kontur = lacak_kontur_alfa(&mask, 200.0, 200.0, 0.0).expect("kontur harus terlacak");
        assert!(kontur.len() >= 4);
        // Siluet berada di kuadran kanan-atas (x >= 0, y <= 0 di koordinat layer).
        assert!(kontur.iter().all(|p| p[0] > -20.0 && p[1] < 20.0));
    }

    #[test]
    fn uji_mask_kosong_tidak_menghasilkan_kontur() {
        let mask = MaskAlfa {
            lebar: 8,
            tinggi: 8,
            alfa: vec![0u8; 64],
        };
        assert!(lacak_kontur_alfa(&mask, 100.0, 100.0, 0.0).is_none());
    }
}
