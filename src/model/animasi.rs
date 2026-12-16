use serde::{Deserialize, Serialize};

/// Jenis interpolasi tweening pada Keyframe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipeInterpolasi {
    Linear,
    EaseInOut,
    Step,
}

/// Satu Keyframe pada timeline Dopesheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub frame: u32,
    pub nilai: f32,
    pub interpolasi: TipeInterpolasi,
}

/// Satu Track animasi untuk properti tertentu (mis. rotasi bone, posisi X/Y, opasitas).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackAnimasi {
    pub id_target: String,
    pub nama_properti: String,
    pub daftar_keyframe: Vec<Keyframe>,
}

impl TrackAnimasi {
    pub fn tambah_atau_perbarui_keyframe(
        &mut self,
        frame: u32,
        nilai: f32,
        interpolasi: TipeInterpolasi,
    ) {
        if let Some(kf) = self.daftar_keyframe.iter_mut().find(|k| k.frame == frame) {
            kf.nilai = nilai;
            kf.interpolasi = interpolasi;
        } else {
            self.daftar_keyframe.push(Keyframe {
                frame,
                nilai,
                interpolasi,
            });
            self.daftar_keyframe.sort_by_key(|k| k.frame);
        }
    }

    pub fn evaluasi(&self, frame_saat_ini: f32) -> Option<f32> {
        if self.daftar_keyframe.is_empty() {
            return None;
        }
        if frame_saat_ini <= self.daftar_keyframe[0].frame as f32 {
            return Some(self.daftar_keyframe[0].nilai);
        }
        let terakhir = self.daftar_keyframe.last().unwrap();
        if frame_saat_ini >= terakhir.frame as f32 {
            return Some(terakhir.nilai);
        }

        for pasangan in self.daftar_keyframe.windows(2) {
            let k1 = &pasangan[0];
            let k2 = &pasangan[1];
            if frame_saat_ini >= k1.frame as f32 && frame_saat_ini <= k2.frame as f32 {
                let rentang = (k2.frame - k1.frame) as f32;
                if rentang <= 0.0 {
                    return Some(k1.nilai);
                }
                let t = (frame_saat_ini - k1.frame as f32) / rentang;
                let faktor = match k1.interpolasi {
                    TipeInterpolasi::Linear => t,
                    TipeInterpolasi::Step => 0.0,
                    TipeInterpolasi::EaseInOut => t * t * (3.0 - 2.0 * t),
                };
                return Some(k1.nilai + (k2.nilai - k1.nilai) * faktor);
            }
        }
        None
    }
}

/// Data Dopesheet & Playback untuk Animating Mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataDopesheet {
    pub nama_klip: String,
    pub fps: f32,
    pub total_frame: u32,
    pub frame_saat_ini: f32,
    pub sedang_diputar: bool,
    pub ulangi_loop: bool,
    pub daftar_track: Vec<TrackAnimasi>,
}

impl Default for DataDopesheet {
    fn default() -> Self {
        Self {
            nama_klip: "Idle".to_string(),
            fps: 30.0,
            total_frame: 120,
            frame_saat_ini: 0.0,
            sedang_diputar: false,
            ulangi_loop: true,
            daftar_track: Vec::new(),
        }
    }
}

impl DataDopesheet {
    /// Menambah atau memperbarui keyframe pada track `(id_target, nama_properti)`.
    pub fn tambah_atau_perbarui_keyframe(
        &mut self,
        id_target: &str,
        nama_properti: &str,
        frame: u32,
        nilai: f32,
        interpolasi: TipeInterpolasi,
    ) {
        if let Some(track) = self
            .daftar_track
            .iter_mut()
            .find(|t| t.id_target == id_target && t.nama_properti == nama_properti)
        {
            track.tambah_atau_perbarui_keyframe(frame, nilai, interpolasi);
        } else {
            let mut track = TrackAnimasi {
                id_target: id_target.to_string(),
                nama_properti: nama_properti.to_string(),
                daftar_keyframe: Vec::new(),
            };
            track.tambah_atau_perbarui_keyframe(frame, nilai, interpolasi);
            self.daftar_track.push(track);
        }
    }
}
