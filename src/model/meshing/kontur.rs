//! Pelacakan kontur siluet layer dari `MaskAlfa` (channel alpha PSD).
//!
//! Urutan tahap (semua bisa diimprovisasi di file ini):
//! 1. Ambang alpha → grid solid (piksel dianggap bagian dari siluet bila alpha > `AMBANG_ALFA`).
//! 2. Dilasi elips selebar `outline_expand` (dalam piksel layer).
//! 3. Marching Squares: kumpulkan segmen batas antar grid.
//! 4. Rangkai segmen jadi loop tertutup, ambil loop terpanjang.
//! 5. Konversi ke koordinat lokal layer + penghalusan kurva.

use super::geometri::haluskan_poligon_tertutup;
use crate::model::MaskAlfa;
use std::collections::HashMap;

/// Nilai alpha minimum agar piksel dianggap bagian dari siluet.
const AMBANG_ALFA: u8 = 12;
/// Jumlah pass penghalusan polygon hasil tracing (0.25/0.5/0.25).
const PASS_HALUS_KONTUR: usize = 2;

/// Melacak kontur siluet piksel non-transparan menggunakan dilasi morfologi + Marching Squares.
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

    let rx = ((expand_px.max(0.0) / lebar_layer.max(1.0)) * mw as f32).max(0.5);
    let ry = ((expand_px.max(0.0) / tinggi_layer.max(1.0)) * mh as f32).max(0.5);
    let pad = (rx.max(ry).ceil() as usize).clamp(2, 16);
    let pw = mw + 2 * pad;
    let ph = mh + 2 * pad;

    // 1. Ambang alpha
    let mut solid = vec![false; pw * ph];
    let mut ada_piksel = false;
    for y in 0..mh {
        for x in 0..mw {
            if mask.alfa[y * mw + x] > AMBANG_ALFA {
                solid[(y + pad) * pw + (x + pad)] = true;
                ada_piksel = true;
            }
        }
    }
    if !ada_piksel {
        return None;
    }

    // 2. Dilasi elips sesuai Outline Expand
    let irx = rx.ceil() as isize;
    let iry = ry.ceil() as isize;
    let mut dilasi = solid.clone();
    for y in 0..ph as isize {
        for x in 0..pw as isize {
            if !solid[y as usize * pw + x as usize] {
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
                        dilasi[ny as usize * pw + nx as usize] = true;
                    }
                }
            }
        }
    }

    // 3. Marching Squares: kumpulkan segmen batas
    //    (koordinat grid dikali 2 agar titik tengah tepi tetap integer/hashable)
    let mut segmen: Vec<([i32; 2], [i32; 2])> = Vec::new();
    for y in 0..(ph - 1) {
        for x in 0..(pw - 1) {
            let tl = dilasi[y * pw + x] as u8;
            let tr = dilasi[y * pw + (x + 1)] as u8;
            let br = dilasi[(y + 1) * pw + (x + 1)] as u8;
            let bl = dilasi[(y + 1) * pw + x] as u8;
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

    // 5. Konversi ke koordinat lokal layer + penghalusan kurva
    let poligon: Vec<[f32; 2]> = loop_terbaik
        .into_iter()
        .map(|[gx2, gy2]| {
            let gx = gx2 as f32 * 0.5 - pad as f32;
            let gy = gy2 as f32 * 0.5 - pad as f32;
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
        let kontur = lacak_kontur_alfa(&mask, 200.0, 200.0, 4.0).expect("kontur harus terlacak");
        assert!(kontur.len() >= 4);
        // Siluet berada di kuadran kanan-atas (x > 0, y < 0 di koordinat layer).
        assert!(kontur.iter().all(|p| p[0] > -20.0 && p[1] < 20.0));
    }

    #[test]
    fn uji_mask_kosong_tidak_menghasilkan_kontur() {
        let mask = MaskAlfa {
            lebar: 8,
            tinggi: 8,
            alfa: vec![0u8; 64],
        };
        assert!(lacak_kontur_alfa(&mask, 100.0, 100.0, 2.0).is_none());
    }
}
