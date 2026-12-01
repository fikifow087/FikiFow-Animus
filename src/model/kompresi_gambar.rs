//! Kompresi data gambar layer untuk file `.animus_rig`.
//!
//! Piksel RGBA layer di-encode menjadi **PNG** (crate `image`, fitur `png`) lalu
//! disimpan sebagai **Base64** di dalam JSON. Sebelumnya buffer RGBA ditulis sebagai
//! array integer JSON mentah sehingga file membengkak (PSD 5 MB menjadi 1.88 GB).
//!
//! Base64 ditulis manual di sini agar tidak menambah dependensi baru ke `Cargo.toml`.

const TABEL_BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Nilai 6-bit sebuah karakter Base64 (mengabaikan padding & spasi/newline).
fn nilai_base64(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Mengubah byte biner menjadi string Base64 standar (dengan padding `=`).
pub fn ke_base64(data: &[u8]) -> String {
    let mut hasil = String::with_capacity((data.len() + 2) / 3 * 4);
    for potongan in data.chunks(3) {
        let b0 = potongan[0] as u32;
        let b1 = *potongan.get(1).unwrap_or(&0) as u32;
        let b2 = *potongan.get(2).unwrap_or(&0) as u32;
        let gabungan = (b0 << 16) | (b1 << 8) | b2;
        hasil.push(TABEL_BASE64[((gabungan >> 18) & 63) as usize] as char);
        hasil.push(TABEL_BASE64[((gabungan >> 12) & 63) as usize] as char);
        hasil.push(if potongan.len() > 1 {
            TABEL_BASE64[((gabungan >> 6) & 63) as usize] as char
        } else {
            '='
        });
        hasil.push(if potongan.len() > 2 {
            TABEL_BASE64[(gabungan & 63) as usize] as char
        } else {
            '='
        });
    }
    hasil
}

/// Mengembalikan byte asli dari string Base64; `None` bila ada karakter tidak sah.
pub fn dari_base64(teks: &str) -> Option<Vec<u8>> {
    let mut hasil = Vec::with_capacity(teks.len() / 4 * 3);
    let mut akumulasi: u32 = 0;
    let mut bit_tersisa: u32 = 0;
    for byte in teks.bytes() {
        // Padding & whitespace (base64 boleh dibungkus baris baru) dilewati.
        if byte == b'=' || byte.is_ascii_whitespace() {
            continue;
        }
        let nilai = nilai_base64(byte)?;
        akumulasi = (akumulasi << 6) | nilai as u32;
        bit_tersisa += 6;
        if bit_tersisa >= 8 {
            bit_tersisa -= 8;
            hasil.push((akumulasi >> bit_tersisa) as u8);
            akumulasi &= if bit_tersisa == 0 {
                0
            } else {
                (1 << bit_tersisa) - 1
            };
        }
    }
    Some(hasil)
}

/// Meng-encode buffer RGBA8 menjadi PNG terkompresi.
pub fn encode_png(rgba: &[u8], lebar: u32, tinggi: u32) -> Result<Vec<u8>, String> {
    if lebar == 0 || tinggi == 0 || rgba.is_empty() {
        return Err("Layer image is empty (0x0)".to_string());
    }
    let dibutuhkan = lebar as usize * tinggi as usize * 4;
    if rgba.len() < dibutuhkan {
        return Err(format!(
            "Layer pixel buffer is too small: {} bytes for {}x{} RGBA",
            rgba.len(),
            lebar,
            tinggi
        ));
    }
    use image::ImageEncoder;
    let mut keluaran: Vec<u8> = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut keluaran);
    encoder
        .write_image(
            &rgba[..dibutuhkan],
            lebar,
            tinggi,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| format!("Failed to encode layer PNG: {e}"))?;
    Ok(keluaran)
}

/// Men-decode PNG menjadi `(lebar, tinggi, buffer RGBA8)`.
pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let gambar = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| format!("Failed to decode layer PNG: {e}"))?;
    let rgba = gambar.to_rgba8();
    let lebar = rgba.width();
    let tinggi = rgba.height();
    Ok((lebar, tinggi, rgba.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::{dari_base64, decode_png, encode_png, ke_base64};

    #[test]
    fn uji_base64_bolak_balik_semua_panjang() {
        for panjang in 0..40usize {
            let data: Vec<u8> = (0..panjang).map(|i| (i * 37 % 251) as u8).collect();
            let terenkode = ke_base64(&data);
            assert_eq!(terenkode.len() % 4, 0, "panjang Base64 harus kelipatan 4");
            assert_eq!(dari_base64(&terenkode).unwrap(), data);
        }
    }

    #[test]
    fn uji_png_bolak_balik_mengecilkan_buffer() {
        let lebar = 96u32;
        let tinggi = 96u32;
        let mut rgba = vec![0u8; (lebar * tinggi * 4) as usize];
        for y in 0..tinggi {
            for x in 0..lebar {
                let idx = ((y * lebar + x) * 4) as usize;
                // Bidang warna rata (kasus terbaik kompresi) + alfa bergradasi.
                rgba[idx] = (x % 8) as u8;
                rgba[idx + 1] = 200;
                rgba[idx + 2] = 120;
                rgba[idx + 3] = if (x + y) % 2 == 0 { 255 } else { 0 };
            }
        }
        let png = encode_png(&rgba, lebar, tinggi).expect("PNG harus ter-encode");
        // Pembanding yang benar adalah format JSON lama (array integer mentah),
        // karena itulah yang membuat file membengkak hingga 1.88 GB.
        let ukuran_json_lama = serde_json::to_string(&rgba).unwrap().len();
        assert!(
            png.len() * 2 < ukuran_json_lama,
            "PNG {} byte harus jauh lebih kecil dari array JSON mentah {} byte",
            png.len(),
            ukuran_json_lama
        );

        let (w, h, kembali) = decode_png(&png).expect("PNG harus ter-decode");
        assert_eq!((w, h), (lebar, tinggi));
        assert_eq!(kembali, rgba);
    }
}
