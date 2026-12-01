//! Kalkulasi geometri 2D murni (polygon utuh, titik, jarak, resampling).
//!
//! Semua fungsi di sini bekerja pada `[f32; 2]` dan tidak mengenal `DataMesh`,
//! sehingga aman diubah/diimprovisasi tanpa menyentuh model data.

/// Kontur persegi penuh layer; dipakai saat `Auto Outline` mati / kontur alfa gagal dilacak.
pub fn bangkitkan_kontur_persegi(lebar: f32, tinggi: f32, expand: f32) -> Vec<[f32; 2]> {
    let sw = (lebar * 0.5).max(4.0) + expand.max(0.0);
    let sh = (tinggi * 0.5).max(4.0) + expand.max(0.0);
    vec![[-sw, -sh], [sw, -sh], [sw, sh], [-sw, sh]]
}

/// Menyebar ulang titik polygon tertutup secara merata berdasarkan panjang busur.
///
/// Inilah yang mengubah hasil tracing piksel (kasar, bergerigi) menjadi
/// `outline_density` titik yang rapi.
pub fn resample_poligon_tertutup(poligon: &[[f32; 2]], jumlah: usize) -> Vec<[f32; 2]> {
    let n = poligon.len();
    if n < 3 || jumlah < 3 {
        return poligon.to_vec();
    }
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

/// Penghalusan polygon tertutup (bobot 0.25 / 0.5 / 0.25 per pass).
pub fn haluskan_poligon_tertutup(poligon: &[[f32; 2]], jumlah_pass: usize) -> Vec<[f32; 2]> {
    let mut hasil = poligon.to_vec();
    for _ in 0..jumlah_pass {
        let n = hasil.len();
        if n < 3 {
            break;
        }
        let mut halus = Vec::with_capacity(n);
        for i in 0..n {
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
        // Semua titik hasil resampling harus persis di tepi persegi.
        for p in &hasil {
            let di_tepi = (p[0].abs() - 50.0).abs() < 1.0 || (p[1].abs() - 50.0).abs() < 1.0;
            assert!(di_tepi, "titik {p:?} harus berada di tepi persegi");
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
