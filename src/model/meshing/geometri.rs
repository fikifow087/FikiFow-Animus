//! Kalkulasi geometri 2D murni (polygon utuh, titik, jarak, resampling, ekspansi).
//!
//! Semua fungsi di sini bekerja pada `[f32; 2]` dan tidak mengenal `DataMesh`,
//! sehingga aman diubah/diimprovisasi tanpa menyentuh model data.

/// Ambang sudut belokan default (derajat) untuk mendeteksi sudut tajam (feature corners).
pub const AMBANG_SUDUT_TAJAM_DERAJAT: f32 = 32.0;

/// Kontur persegi penuh layer; dipakai saat `Auto Outline` mati / kontur alfa gagal dilacak.
pub fn bangkitkan_kontur_persegi(lebar: f32, tinggi: f32, expand: f32) -> Vec<[f32; 2]> {
    let sw = (lebar * 0.5).max(4.0) + expand.max(0.0);
    let sh = (tinggi * 0.5).max(4.0) + expand.max(0.0);
    vec![[-sw, -sh], [sw, -sh], [sw, sh], [-sw, sh]]
}

/// Menghitung luas bertanda (shoelace formula).
/// Positif berarti urutan titik searah jarum jam di koordinat layar (Y ke bawah).
pub fn luas_bertanda(poligon: &[[f32; 2]]) -> f32 {
    let n = poligon.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0f32;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

/// Menghitung panjang keliling poligon tertutup.
fn keliling_poligon(poligon: &[[f32; 2]]) -> f32 {
    let n = poligon.len();
    if n < 2 {
        return 0.0;
    }
    let mut total = 0.0f32;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        total += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    total
}

/// Mendeteksi indeks vertex yang merupakan sudut tajam (*feature corners*) pada poligon tertutup.
///
/// Menggunakan jarak chord adaptif agar gerigi piksel kecil pada kurva halus tidak salah
/// terdeteksi, lalu menerapkan Non-Maximum Suppression agar hanya puncak sudut yang ditandai.
pub fn deteksi_sudut_tajam(poligon: &[[f32; 2]], ambang_derajat: f32) -> Vec<bool> {
    let n = poligon.len();
    let mut hasil = vec![false; n];
    if n < 3 {
        return hasil;
    }

    let ambang_rad = ambang_derajat.to_radians();
    let total_keliling = keliling_poligon(poligon);
    let min_chord = if n <= 12 {
        0.0
    } else {
        (total_keliling * 0.018).max(2.5)
    };
    let max_langkah = (n / 10).max(1);

    let mut sudut_mentah = vec![0.0f32; n];
    for i in 0..n {
        let curr = poligon[i];

        // Jalan mundur hingga mencapai jarak chord minimum
        let mut p_prev = poligon[(i + n - 1) % n];
        let mut langkah = 1usize;
        while langkah < max_langkah {
            let cand = poligon[(i + n - langkah) % n];
            let d = ((curr[0] - cand[0]).powi(2) + (curr[1] - cand[1]).powi(2)).sqrt();
            p_prev = cand;
            if d >= min_chord {
                break;
            }
            langkah += 1;
        }

        // Jalan maju hingga mencapai jarak chord minimum
        let mut p_next = poligon[(i + 1) % n];
        let mut langkah_maju = 1usize;
        while langkah_maju < max_langkah {
            let cand = poligon[(i + langkah_maju) % n];
            let d = ((cand[0] - curr[0]).powi(2) + (cand[1] - curr[1]).powi(2)).sqrt();
            p_next = cand;
            if d >= min_chord {
                break;
            }
            langkah_maju += 1;
        }

        let v_in = [curr[0] - p_prev[0], curr[1] - p_prev[1]];
        let v_out = [p_next[0] - curr[0], p_next[1] - curr[1]];
        let l_in = (v_in[0] * v_in[0] + v_in[1] * v_in[1]).sqrt();
        let l_out = (v_out[0] * v_out[0] + v_out[1] * v_out[1]).sqrt();
        if l_in > 1e-5 && l_out > 1e-5 {
            let cos_t = ((v_in[0] * v_out[0] + v_in[1] * v_out[1]) / (l_in * l_out))
                .clamp(-1.0, 1.0);
            let sudut = cos_t.acos();
            if sudut > ambang_rad {
                // Gunakan belokan lokal (1 langkah) untuk mengidentifikasi vertex puncak paling lancip
                let a_lokal = sudut_lokal(
                    poligon[(i + n - 1) % n],
                    curr,
                    poligon[(i + 1) % n],
                );
                sudut_mentah[i] = sudut * 0.5 + a_lokal * 0.5;
            }
        }
    }

    // Non-Maximum Suppression agar hanya puncak sudut yang dipertahankan
    let radius_nms = if n <= 12 { 0 } else { (n / 36).clamp(1, 3) };
    for i in 0..n {
        if sudut_mentah[i] <= 0.0 {
            continue;
        }
        let mut adalah_puncak = true;
        for offset in 1..=radius_nms {
            let k_kiri = (i + n - offset) % n;
            let k_kanan = (i + offset) % n;
            if sudut_mentah[k_kiri] > sudut_mentah[i] || sudut_mentah[k_kanan] > sudut_mentah[i] {
                adalah_puncak = false;
                break;
            }
            // Jika sama persis, pilih indeks yang lebih kecil agar tidak ganda
            if (sudut_mentah[k_kiri] - sudut_mentah[i]).abs() < 1e-6 && k_kiri < i {
                adalah_puncak = false;
                break;
            }
            if (sudut_mentah[k_kanan] - sudut_mentah[i]).abs() < 1e-6 && k_kanan < i {
                adalah_puncak = false;
                break;
            }
        }
        hasil[i] = adalah_puncak;
    }

    hasil
}

fn sudut_lokal(prev: [f32; 2], curr: [f32; 2], next: [f32; 2]) -> f32 {
    let v_in = [curr[0] - prev[0], curr[1] - prev[1]];
    let v_out = [next[0] - curr[0], next[1] - curr[1]];
    let l_in = (v_in[0] * v_in[0] + v_in[1] * v_in[1]).sqrt();
    let l_out = (v_out[0] * v_out[0] + v_out[1] * v_out[1]).sqrt();
    if l_in <= 1e-5 || l_out <= 1e-5 {
        return 0.0;
    }
    let cos_t = ((v_in[0] * v_out[0] + v_in[1] * v_out[1]) / (l_in * l_out)).clamp(-1.0, 1.0);
    cos_t.acos()
}

/// Penghalusan polygon tertutup (bobot 0.25 / 0.5 / 0.25 per pass) yang menjaga sudut tajam
/// agar ujung lancip tidak tumpul atau menyusut ke dalam.
pub fn haluskan_poligon_tertutup(poligon: &[[f32; 2]], jumlah_pass: usize) -> Vec<[f32; 2]> {
    haluskan_poligon_tertutup_jaga_sudut(poligon, jumlah_pass, AMBANG_SUDUT_TAJAM_DERAJAT)
}

/// Penghalusan polygon tertutup dengan ambang sudut tajam yang dapat dikonfigurasi.
pub fn haluskan_poligon_tertutup_jaga_sudut(
    poligon: &[[f32; 2]],
    jumlah_pass: usize,
    ambang_sudut_derajat: f32,
) -> Vec<[f32; 2]> {
    let mut hasil = poligon.to_vec();
    if hasil.len() < 3 || jumlah_pass == 0 {
        return hasil;
    }
    let terkunci = deteksi_sudut_tajam(&hasil, ambang_sudut_derajat);
    for _ in 0..jumlah_pass {
        let n = hasil.len();
        let mut halus = Vec::with_capacity(n);
        for i in 0..n {
            if terkunci[i] {
                halus.push(hasil[i]);
                continue;
            }
            let prev = hasil[(i + n - 1) % n];
            let curr = hasil[i];
            let next = hasil[(i + 1) % n];
            halus.push([
                prev[0] * 0.25 + curr[0] * 0.5 + next[0] * 0.25,
                prev[1] * 0.25 + curr[1] * 0.5 + next[1] * 0.25,
            ]);
        }
        hasil = halus;
    }
    hasil
}

/// Menyebar ulang titik polygon tertutup secara merata berdasarkan panjang busur,
/// sambil **wajib mempertahankan** setiap titik sudut tajam sebagai vertex hasil.
pub fn resample_poligon_tertutup(poligon: &[[f32; 2]], jumlah: usize) -> Vec<[f32; 2]> {
    let n = poligon.len();
    if n < 3 || jumlah < 3 {
        return poligon.to_vec();
    }

    let sudut = deteksi_sudut_tajam(poligon, AMBANG_SUDUT_TAJAM_DERAJAT);
    let indeks_sudut: Vec<usize> = sudut
        .iter()
        .enumerate()
        .filter_map(|(i, &is_corner)| if is_corner { Some(i) } else { None })
        .collect();

    if indeks_sudut.is_empty() || jumlah <= indeks_sudut.len() {
        return resample_busur_seragam(poligon, jumlah);
    }

    // Bagi keliling menjadi sub-busur di antara pasangan sudut tajam berurutan
    let k = indeks_sudut.len();
    let mut panjang_busur = vec![0.0f32; k];
    let mut total = 0.0f32;
    for m in 0..k {
        let start = indeks_sudut[m];
        let end = indeks_sudut[(m + 1) % k];
        let mut len = 0.0f32;
        let mut idx = start;
        loop {
            let next = (idx + 1) % n;
            let a = poligon[idx];
            let b = poligon[next];
            len += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            idx = next;
            if idx == end {
                break;
            }
        }
        panjang_busur[m] = len;
        total += len;
    }

    if total <= 1e-4 {
        return poligon.to_vec();
    }

    // Alokasikan jumlah segmen per sub-busur (minimal 1 segmen per sub-busur, total == jumlah)
    let mut jumlah_segmen = vec![1usize; k];
    let sisa = jumlah - k;
    let mut alokasi_sisa = vec![0usize; k];
    let mut pecahan: Vec<(usize, f32)> = Vec::with_capacity(k);
    let mut terpakai = 0usize;
    for m in 0..k {
        let ideal = sisa as f32 * (panjang_busur[m] / total);
        let dasar = ideal.floor() as usize;
        alokasi_sisa[m] = dasar;
        terpakai += dasar;
        pecahan.push((m, ideal - dasar as f32));
    }
    pecahan.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for &(m, _) in pecahan.iter().take(sisa.saturating_sub(terpakai)) {
        alokasi_sisa[m] += 1;
    }
    for m in 0..k {
        jumlah_segmen[m] += alokasi_sisa[m];
    }

    // Resample tiap sub-busur dengan mempertahankan titik sudut awal persis di tempatnya
    let mut hasil = Vec::with_capacity(jumlah);
    for m in 0..k {
        let start = indeks_sudut[m];
        let end = indeks_sudut[(m + 1) % k];
        let mut sub = Vec::new();
        let mut idx = start;
        sub.push(poligon[idx]);
        loop {
            let next = (idx + 1) % n;
            sub.push(poligon[next]);
            idx = next;
            if idx == end {
                break;
            }
        }
        let segs = jumlah_segmen[m];
        // Titik awal sub-busur (sudut tajam) wajib dipertahankan persis
        hasil.push(sub[0]);
        if segs > 1 {
            let mut kum = Vec::with_capacity(sub.len());
            kum.push(0.0f32);
            let mut sub_total = 0.0f32;
            for s in 0..(sub.len() - 1) {
                let a = sub[s];
                let b = sub[s + 1];
                sub_total += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                kum.push(sub_total);
            }
            let langkah = sub_total / segs as f32;
            let mut cur_s = 0usize;
            for t_idx in 1..segs {
                let target = t_idx as f32 * langkah;
                while cur_s + 1 < sub.len() - 1 && kum[cur_s + 1] < target {
                    cur_s += 1;
                }
                let s0 = kum[cur_s];
                let s1 = kum[cur_s + 1];
                let frac = if (s1 - s0) > 1e-6 {
                    ((target - s0) / (s1 - s0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let a = sub[cur_s];
                let b = sub[cur_s + 1];
                hasil.push([a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac]);
            }
        }
    }

    hasil
}

fn resample_busur_seragam(poligon: &[[f32; 2]], jumlah: usize) -> Vec<[f32; 2]> {
    let n = poligon.len();
    let mut kumulatif = Vec::with_capacity(n + 1);
    kumulatif.push(0.0f32);
    let mut total = 0.0f32;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        total += d;
        kumulatif.push(total);
    }
    if total <= 1e-4 {
        return poligon.to_vec();
    }

    let mut hasil = Vec::with_capacity(jumlah);
    let langkah = total / jumlah as f32;
    let mut seg = 0usize;
    for k in 0..jumlah {
        let target = k as f32 * langkah;
        while seg + 1 < n && kumulatif[seg + 1] < target {
            seg += 1;
        }
        let s0 = kumulatif[seg];
        let s1 = kumulatif[seg + 1];
        let t = if (s1 - s0) > 1e-6 {
            ((target - s0) / (s1 - s0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = poligon[seg];
        let b = poligon[(seg + 1) % n];
        hasil.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    hasil
}

/// Mengekspansi poligon tertutup keluar sejauh `jarak` sepanjang normal luar tiap vertex
/// (dengan *miter limit* aman agar tidak meledak di sudut tajam).
///
/// Jumlah dan urutan titik keluaran sama persis 1-to-1 dengan `poligon`, sehingga bisa
/// langsung dihubungkan menjadi pita quad-strip antara Cincin Siluet dan Cincin Auto Outline.
pub fn ekspansi_poligon_keluar(poligon: &[[f32; 2]], jarak: f32) -> Vec<[f32; 2]> {
    let n = poligon.len();
    if n < 3 || jarak.abs() < 1e-4 {
        return poligon.to_vec();
    }

    // Jika signed_area >= 0, normal luar dari segmen (dx, dy) adalah (dy, -dx).
    // Jika signed_area < 0, normal luar adalah (-dy, dx).
    let tanda_luar = if luas_bertanda(poligon) >= 0.0 {
        1.0f32
    } else {
        -1.0f32
    };

    let mut hasil = Vec::with_capacity(n);
    for i in 0..n {
        let prev = poligon[(i + n - 1) % n];
        let curr = poligon[i];
        let next = poligon[(i + 1) % n];

        let n_prev = normal_segmen(prev, curr, tanda_luar);
        let n_next = normal_segmen(curr, next, tanda_luar);

        // Titik awal & arah kedua garis offset yang sejajar dengan segmen masuk dan keluar
        let p1 = [curr[0] + n_prev[0] * jarak, curr[1] + n_prev[1] * jarak];
        let d1 = [curr[0] - prev[0], curr[1] - prev[1]];
        let p2 = [curr[0] + n_next[0] * jarak, curr[1] + n_next[1] * jarak];
        let d2 = [next[0] - curr[0], next[1] - curr[1]];

        let det = d1[0] * d2[1] - d1[1] * d2[0];
        let len1 = (d1[0] * d1[0] + d1[1] * d1[1]).sqrt();
        let len2 = (d2[0] * d2[0] + d2[1] * d2[1]).sqrt();

        let titik_luar = if len1 > 1e-5 && len2 > 1e-5 && (det / (len1 * len2)).abs() > 1e-3 {
            // Perpotongan tepat dua garis offset sejajar: p1 + t * d1 = p2 + s * d2
            let dx = p2[0] - p1[0];
            let dy = p2[1] - p1[1];
            let t = (dx * d2[1] - dy * d2[0]) / det;
            let cand = [p1[0] + t * d1[0], p1[1] + t * d1[1]];

            // Batasi miter agar sudut sangat lancip tidak meledak terlalu jauh
            let off_x = cand[0] - curr[0];
            let off_y = cand[1] - curr[1];
            let off_len = (off_x * off_x + off_y * off_y).sqrt();
            let batas_maks = jarak * 2.2;
            if off_len > batas_maks && off_len > 1e-5 {
                let s = batas_maks / off_len;
                [curr[0] + off_x * s, curr[1] + off_y * s]
            } else {
                cand
            }
        } else {
            // Segmen hampir sejajar: pakai rata-rata normal langsung
            let mut nx = n_prev[0] + n_next[0];
            let mut ny = n_prev[1] + n_next[1];
            let len = (nx * nx + ny * ny).sqrt();
            if len > 1e-5 {
                nx /= len;
                ny /= len;
            } else {
                nx = n_prev[0];
                ny = n_prev[1];
            }
            [curr[0] + nx * jarak, curr[1] + ny * jarak]
        };

        hasil.push(titik_luar);
    }

    hasil
}

fn normal_segmen(a: [f32; 2], b: [f32; 2], tanda_luar: f32) -> [f32; 2] {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1e-6 {
        return [0.0, 0.0];
    }
    [(dy / len) * tanda_luar, (-dx / len) * tanda_luar]
}

/// Uji titik di dalam polygon (ray casting / even-odd rule).
pub fn titik_di_dalam_poligon(p: [f32; 2], poligon: &[[f32; 2]]) -> bool {
    let n = poligon.len();
    if n < 3 {
        return false;
    }
    let mut di_dalam = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poligon[i];
        let pj = poligon[j];
        if ((pi[1] > p[1]) != (pj[1] > p[1]))
            && (p[0] < (pj[0] - pi[0]) * (p[1] - pi[1]) / ((pj[1] - pi[1]) + 1e-9) + pi[0])
        {
            di_dalam = !di_dalam;
        }
        j = i;
    }
    di_dalam
}

/// Jarak tegak lurus titik ke tepi polygon terdekat (selalu positif).
pub fn jarak_ke_poligon(p: [f32; 2], poligon: &[[f32; 2]]) -> f32 {
    let n = poligon.len();
    if n == 0 {
        return 0.0;
    }
    let mut min_d2 = f32::MAX;
    for i in 0..n {
        let a = poligon[i];
        let b = poligon[(i + 1) % n];
        let abx = b[0] - a[0];
        let aby = b[1] - a[1];
        let len2 = abx * abx + aby * aby;
        let t = if len2 > 1e-6 {
            (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = a[0] + abx * t;
        let cy = a[1] + aby * t;
        let d2 = (p[0] - cx).powi(2) + (p[1] - cy).powi(2);
        if d2 < min_d2 {
            min_d2 = d2;
        }
    }
    min_d2.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_resample_menyebar_merata_di_keliling() {
        let persegi = bangkitkan_kontur_persegi(100.0, 100.0, 0.0);
        let hasil = resample_poligon_tertutup(&persegi, 32);
        assert_eq!(hasil.len(), 32);
        // Semua titik hasil resampling harus persis di tepi persegi, dan 4 sudut wajib ada.
        for p in &hasil {
            let di_tepi = (p[0].abs() - 50.0).abs() < 1.0 || (p[1].abs() - 50.0).abs() < 1.0;
            assert!(di_tepi, "titik {p:?} harus berada di tepi persegi");
        }
        for sudut in &persegi {
            assert!(
                hasil.iter().any(|p| (p[0] - sudut[0]).abs() < 0.01 && (p[1] - sudut[1]).abs() < 0.01),
                "sudut {sudut:?} wajib dipertahankan"
            );
        }
    }

    #[test]
    fn uji_ekspansi_keluar_membesar_dari_pusat() {
        let persegi = bangkitkan_kontur_persegi(100.0, 100.0, 0.0);
        let luar = ekspansi_poligon_keluar(&persegi, 10.0);
        assert_eq!(luar.len(), persegi.len());
        for p in &luar {
            assert!((p[0].abs() - 60.0).abs() < 0.1, "x harus 60, dapat {}", p[0]);
            assert!((p[1].abs() - 60.0).abs() < 0.1, "y harus 60, dapat {}", p[1]);
        }
    }

    #[test]
    fn uji_titik_di_dalam_dan_jarak_ke_tepi() {
        let persegi = bangkitkan_kontur_persegi(100.0, 100.0, 0.0);
        assert!(titik_di_dalam_poligon([0.0, 0.0], &persegi));
        assert!(titik_di_dalam_poligon([40.0, -40.0], &persegi));
        assert!(!titik_di_dalam_poligon([80.0, 0.0], &persegi));
        assert!((jarak_ke_poligon([0.0, 0.0], &persegi) - 50.0).abs() < 0.01);
        assert!(jarak_ke_poligon([50.0, 0.0], &persegi) < 0.01);
    }
}
