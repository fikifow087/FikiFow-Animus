//! Konfigurasi Keybinds yang dipakai aplikasi (Preferences → Keybinds) dan disimpan
//! di `Preferences/settings.json`.
//!
//! Setiap aksi memiliki satu kombinasi tombol (`KeybindKombinasi`) yang dirender
//! sebagai deretan slot `[ CTRL ] + [ S ] (+)`. Slot yang belum diisi disimpan
//! sebagai `None` sehingga user bisa menambah slot kosong lalu merekam tombolnya.

use serde::{Deserialize, Serialize};

/// Satu tombol pada slot keybind (modifier maupun tombol keyboard biasa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TombolKeybind {
    Ctrl,
    Shift,
    Alt,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Space,
    Enter,
    Tab,
    Backspace,
    Delete,
    Escape,
    Left,
    Right,
    Up,
    Down,
}

impl TombolKeybind {
    /// Seluruh tombol yang bisa direkam ke slot (dipakai mode Listening).
    pub const SEMUA: &'static [TombolKeybind] = &[
        TombolKeybind::Ctrl,
        TombolKeybind::Shift,
        TombolKeybind::Alt,
        TombolKeybind::A,
        TombolKeybind::B,
        TombolKeybind::C,
        TombolKeybind::D,
        TombolKeybind::E,
        TombolKeybind::F,
        TombolKeybind::G,
        TombolKeybind::H,
        TombolKeybind::I,
        TombolKeybind::J,
        TombolKeybind::K,
        TombolKeybind::L,
        TombolKeybind::M,
        TombolKeybind::N,
        TombolKeybind::O,
        TombolKeybind::P,
        TombolKeybind::Q,
        TombolKeybind::R,
        TombolKeybind::S,
        TombolKeybind::T,
        TombolKeybind::U,
        TombolKeybind::V,
        TombolKeybind::W,
        TombolKeybind::X,
        TombolKeybind::Y,
        TombolKeybind::Z,
        TombolKeybind::Num0,
        TombolKeybind::Num1,
        TombolKeybind::Num2,
        TombolKeybind::Num3,
        TombolKeybind::Num4,
        TombolKeybind::Num5,
        TombolKeybind::Num6,
        TombolKeybind::Num7,
        TombolKeybind::Num8,
        TombolKeybind::Num9,
        TombolKeybind::F1,
        TombolKeybind::F2,
        TombolKeybind::F3,
        TombolKeybind::F4,
        TombolKeybind::F5,
        TombolKeybind::F6,
        TombolKeybind::F7,
        TombolKeybind::F8,
        TombolKeybind::F9,
        TombolKeybind::F10,
        TombolKeybind::F11,
        TombolKeybind::F12,
        TombolKeybind::Space,
        TombolKeybind::Enter,
        TombolKeybind::Tab,
        TombolKeybind::Backspace,
        TombolKeybind::Delete,
        TombolKeybind::Escape,
        TombolKeybind::Left,
        TombolKeybind::Right,
        TombolKeybind::Up,
        TombolKeybind::Down,
    ];

    /// `true` untuk tombol modifier (Ctrl / Shift / Alt).
    pub fn modifier(&self) -> bool {
        matches!(
            self,
            TombolKeybind::Ctrl | TombolKeybind::Shift | TombolKeybind::Alt
        )
    }

    /// Label English untuk ditampilkan pada slot.
    pub fn label(&self) -> &'static str {
        match self {
            TombolKeybind::Ctrl => "CTRL",
            TombolKeybind::Shift => "SHIFT",
            TombolKeybind::Alt => "ALT",
            TombolKeybind::A => "A",
            TombolKeybind::B => "B",
            TombolKeybind::C => "C",
            TombolKeybind::D => "D",
            TombolKeybind::E => "E",
            TombolKeybind::F => "F",
            TombolKeybind::G => "G",
            TombolKeybind::H => "H",
            TombolKeybind::I => "I",
            TombolKeybind::J => "J",
            TombolKeybind::K => "K",
            TombolKeybind::L => "L",
            TombolKeybind::M => "M",
            TombolKeybind::N => "N",
            TombolKeybind::O => "O",
            TombolKeybind::P => "P",
            TombolKeybind::Q => "Q",
            TombolKeybind::R => "R",
            TombolKeybind::S => "S",
            TombolKeybind::T => "T",
            TombolKeybind::U => "U",
            TombolKeybind::V => "V",
            TombolKeybind::W => "W",
            TombolKeybind::X => "X",
            TombolKeybind::Y => "Y",
            TombolKeybind::Z => "Z",
            TombolKeybind::Num0 => "0",
            TombolKeybind::Num1 => "1",
            TombolKeybind::Num2 => "2",
            TombolKeybind::Num3 => "3",
            TombolKeybind::Num4 => "4",
            TombolKeybind::Num5 => "5",
            TombolKeybind::Num6 => "6",
            TombolKeybind::Num7 => "7",
            TombolKeybind::Num8 => "8",
            TombolKeybind::Num9 => "9",
            TombolKeybind::F1 => "F1",
            TombolKeybind::F2 => "F2",
            TombolKeybind::F3 => "F3",
            TombolKeybind::F4 => "F4",
            TombolKeybind::F5 => "F5",
            TombolKeybind::F6 => "F6",
            TombolKeybind::F7 => "F7",
            TombolKeybind::F8 => "F8",
            TombolKeybind::F9 => "F9",
            TombolKeybind::F10 => "F10",
            TombolKeybind::F11 => "F11",
            TombolKeybind::F12 => "F12",
            TombolKeybind::Space => "SPACE",
            TombolKeybind::Enter => "ENTER",
            TombolKeybind::Tab => "TAB",
            TombolKeybind::Backspace => "BACKSPACE",
            TombolKeybind::Delete => "DELETE",
            TombolKeybind::Escape => "ESC",
            TombolKeybind::Left => "LEFT",
            TombolKeybind::Right => "RIGHT",
            TombolKeybind::Up => "UP",
            TombolKeybind::Down => "DOWN",
        }
    }

    /// Tombol egui yang setara; `None` untuk modifier (dibaca dari `Modifiers`).
    pub fn ke_egui(&self) -> Option<egui::Key> {
        use egui::Key;
        Some(match self {
            TombolKeybind::Ctrl | TombolKeybind::Shift | TombolKeybind::Alt => return None,
            TombolKeybind::A => Key::A,
            TombolKeybind::B => Key::B,
            TombolKeybind::C => Key::C,
            TombolKeybind::D => Key::D,
            TombolKeybind::E => Key::E,
            TombolKeybind::F => Key::F,
            TombolKeybind::G => Key::G,
            TombolKeybind::H => Key::H,
            TombolKeybind::I => Key::I,
            TombolKeybind::J => Key::J,
            TombolKeybind::K => Key::K,
            TombolKeybind::L => Key::L,
            TombolKeybind::M => Key::M,
            TombolKeybind::N => Key::N,
            TombolKeybind::O => Key::O,
            TombolKeybind::P => Key::P,
            TombolKeybind::Q => Key::Q,
            TombolKeybind::R => Key::R,
            TombolKeybind::S => Key::S,
            TombolKeybind::T => Key::T,
            TombolKeybind::U => Key::U,
            TombolKeybind::V => Key::V,
            TombolKeybind::W => Key::W,
            TombolKeybind::X => Key::X,
            TombolKeybind::Y => Key::Y,
            TombolKeybind::Z => Key::Z,
            TombolKeybind::Num0 => Key::Num0,
            TombolKeybind::Num1 => Key::Num1,
            TombolKeybind::Num2 => Key::Num2,
            TombolKeybind::Num3 => Key::Num3,
            TombolKeybind::Num4 => Key::Num4,
            TombolKeybind::Num5 => Key::Num5,
            TombolKeybind::Num6 => Key::Num6,
            TombolKeybind::Num7 => Key::Num7,
            TombolKeybind::Num8 => Key::Num8,
            TombolKeybind::Num9 => Key::Num9,
            TombolKeybind::F1 => Key::F1,
            TombolKeybind::F2 => Key::F2,
            TombolKeybind::F3 => Key::F3,
            TombolKeybind::F4 => Key::F4,
            TombolKeybind::F5 => Key::F5,
            TombolKeybind::F6 => Key::F6,
            TombolKeybind::F7 => Key::F7,
            TombolKeybind::F8 => Key::F8,
            TombolKeybind::F9 => Key::F9,
            TombolKeybind::F10 => Key::F10,
            TombolKeybind::F11 => Key::F11,
            TombolKeybind::F12 => Key::F12,
            TombolKeybind::Space => Key::Space,
            TombolKeybind::Enter => Key::Enter,
            TombolKeybind::Tab => Key::Tab,
            TombolKeybind::Backspace => Key::Backspace,
            TombolKeybind::Delete => Key::Delete,
            TombolKeybind::Escape => Key::Escape,
            TombolKeybind::Left => Key::ArrowLeft,
            TombolKeybind::Right => Key::ArrowRight,
            TombolKeybind::Up => Key::ArrowUp,
            TombolKeybind::Down => Key::ArrowDown,
        })
    }
}

/// Aksi yang bisa dipicu lewat keybind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AksiKeybind {
    /// Save Rig ke file aktif (tanpa dialog bila sudah punya path).
    SimpanRig,
    /// Save Rig As... (selalu membuka File Explorer).
    SimpanSebagai,
    /// Load Rig.
    MuatRig,
    /// Toggle Universal Transform Gizmo di Viewport.
    ToggleGizmoTransform,
    /// Toggle mode Vertex God (deformasi/edit vertex mesh).
    ToggleVertexGod,
    /// Toggle tampilan & kontrol Spline Deformer.
    ToggleSplineGod,
    /// Toggle mode Bone God (membuat Bone baru langsung di Viewport).
    ToggleBoneGod,
    /// Membatalkan aksi terakhir (Undo).
    Undo,
    /// Mengulang aksi yang dibatalkan (Redo).
    Redo,
}

impl AksiKeybind {
    pub const SEMUA: [AksiKeybind; 9] = [
        AksiKeybind::SimpanRig,
        AksiKeybind::SimpanSebagai,
        AksiKeybind::MuatRig,
        AksiKeybind::ToggleGizmoTransform,
        AksiKeybind::ToggleVertexGod,
        AksiKeybind::ToggleSplineGod,
        AksiKeybind::ToggleBoneGod,
        AksiKeybind::Undo,
        AksiKeybind::Redo,
    ];

    /// Label English yang tampil di Preferences → Keybinds.
    pub fn label(&self) -> &'static str {
        match self {
            AksiKeybind::SimpanRig => "Save",
            AksiKeybind::SimpanSebagai => "Save As",
            AksiKeybind::MuatRig => "Load",
            AksiKeybind::ToggleGizmoTransform => "Transform Gizmo",
            AksiKeybind::ToggleVertexGod => "Vertex God",
            AksiKeybind::ToggleSplineGod => "Spline God",
            AksiKeybind::ToggleBoneGod => "Bone God",
            AksiKeybind::Undo => "Undo",
            AksiKeybind::Redo => "Redo",
        }
    }
}

/// Kombinasi tombol untuk satu aksi; setiap entri adalah satu slot.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct KeybindKombinasi {
    /// Slot tombol; `None` = slot kosong yang menunggu direkam user.
    pub tombol: Vec<Option<TombolKeybind>>,
}

impl KeybindKombinasi {
    pub fn baru(tombol: Vec<TombolKeybind>) -> Self {
        Self {
            tombol: tombol.into_iter().map(Some).collect(),
        }
    }

    /// Tombol yang benar-benar terisi (slot kosong diabaikan).
    pub fn tombol_aktif(&self) -> Vec<TombolKeybind> {
        self.tombol.iter().flatten().copied().collect()
    }

    /// Jumlah slot yang ditampilkan; kombinasi kosong tetap menampilkan satu slot kosong.
    pub fn jumlah_slot_tampil(&self) -> usize {
        self.tombol.len().max(1)
    }

    /// Tombol `(+)`: menambah satu slot kosong di ujung kanan.
    pub fn tambah_slot(&mut self) {
        if self.tombol.is_empty() {
            self.tombol.push(None);
        }
        self.tombol.push(None);
    }

    /// Mengisi / mengosongkan satu slot (slot baru otomatis dibuat bila perlu).
    pub fn atur_slot(&mut self, indeks: usize, nilai: Option<TombolKeybind>) {
        while self.tombol.len() <= indeks {
            self.tombol.push(None);
        }
        self.tombol[indeks] = nilai;
    }

    pub fn nilai_slot(&self, indeks: usize) -> Option<TombolKeybind> {
        self.tombol.get(indeks).copied().flatten()
    }

    /// Ringkasan untuk tooltip/log, mis. `CTRL + S`.
    pub fn ringkasan(&self) -> String {
        self.tombol_aktif()
            .iter()
            .map(|t| t.label())
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// Modifier & tombol utama untuk `egui::InputState::consume_key`.
    ///
    /// Kombinasi tanpa tombol keyboard (mis. hanya `CTRL`) tidak bisa dikonsumsi.
    pub fn modifiers_dan_tombol(&self) -> Option<(egui::Modifiers, egui::Key)> {
        let aktif = self.tombol_aktif();
        let kunci = aktif.iter().find_map(|t| t.ke_egui())?;
        let mut modifiers = egui::Modifiers::NONE;
        modifiers.ctrl = aktif.contains(&TombolKeybind::Ctrl);
        modifiers.shift = aktif.contains(&TombolKeybind::Shift);
        modifiers.alt = aktif.contains(&TombolKeybind::Alt);
        Some((modifiers, kunci))
    }

    /// Mengonsumsi kombinasi ini dari input frame ini (event tidak bocor ke handler lain).
    pub fn konsumsi(&self, input: &mut egui::InputState) -> bool {
        match self.modifiers_dan_tombol() {
            Some((modifiers, kunci)) => input.consume_key(modifiers, kunci),
            None => false,
        }
    }

    /// `true` bila kombinasi ini cocok dengan input frame ini.
    ///
    /// Syarat: semua tombol non-kosong sedang ditahan, minimal satu di antaranya
    /// baru ditekan frame ini, dan tidak ada modifier ekstra yang tidak diminta
    /// (mis. `CTRL + SHIFT + S` tidak memicu `CTRL + S`).
    pub fn cocok(&self, ditahan: &[TombolKeybind], baru_ditekan: &[TombolKeybind]) -> bool {
        let kombinasi = self.tombol_aktif();
        if kombinasi.is_empty() {
            return false;
        }
        if !kombinasi.iter().all(|t| ditahan.contains(t)) {
            return false;
        }
        if !kombinasi.iter().any(|t| baru_ditekan.contains(t)) {
            return false;
        }
        !ditahan
            .iter()
            .any(|t| t.modifier() && !kombinasi.contains(t))
    }
}

/// Kumpulan keybind yang disimpan di `Preferences/settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetaKeybind {
    pub simpan_rig: KeybindKombinasi,
    pub simpan_sebagai: KeybindKombinasi,
    pub muat_rig: KeybindKombinasi,
    pub toggle_gizmo_transform: KeybindKombinasi,
    /// Alias lama `toggle_vertices_god` tetap dibaca dari `settings.json` versi sebelumnya.
    #[serde(alias = "toggle_vertices_god")]
    pub toggle_vertex_god: KeybindKombinasi,
    pub toggle_spline_god: KeybindKombinasi,
    pub toggle_bone_god: KeybindKombinasi,
    pub undo: KeybindKombinasi,
    pub redo: KeybindKombinasi,
}

impl Default for PetaKeybind {
    fn default() -> Self {
        Self {
            simpan_rig: KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::S]),
            simpan_sebagai: KeybindKombinasi::default(),
            muat_rig: KeybindKombinasi::default(),
            toggle_gizmo_transform: KeybindKombinasi::baru(vec![TombolKeybind::Q]),
            toggle_vertex_god: KeybindKombinasi::baru(vec![TombolKeybind::E]),
            toggle_spline_god: KeybindKombinasi::baru(vec![TombolKeybind::R]),
            toggle_bone_god: KeybindKombinasi::baru(vec![TombolKeybind::B]),
            undo: KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::Z]),
            redo: KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::X]),
        }
    }
}

impl PetaKeybind {
    pub fn kombinasi(&self, aksi: AksiKeybind) -> &KeybindKombinasi {
        match aksi {
            AksiKeybind::SimpanRig => &self.simpan_rig,
            AksiKeybind::SimpanSebagai => &self.simpan_sebagai,
            AksiKeybind::MuatRig => &self.muat_rig,
            AksiKeybind::ToggleGizmoTransform => &self.toggle_gizmo_transform,
            AksiKeybind::ToggleVertexGod => &self.toggle_vertex_god,
            AksiKeybind::ToggleSplineGod => &self.toggle_spline_god,
            AksiKeybind::ToggleBoneGod => &self.toggle_bone_god,
            AksiKeybind::Undo => &self.undo,
            AksiKeybind::Redo => &self.redo,
        }
    }

    pub fn kombinasi_mut(&mut self, aksi: AksiKeybind) -> &mut KeybindKombinasi {
        match aksi {
            AksiKeybind::SimpanRig => &mut self.simpan_rig,
            AksiKeybind::SimpanSebagai => &mut self.simpan_sebagai,
            AksiKeybind::MuatRig => &mut self.muat_rig,
            AksiKeybind::ToggleGizmoTransform => &mut self.toggle_gizmo_transform,
            AksiKeybind::ToggleVertexGod => &mut self.toggle_vertex_god,
            AksiKeybind::ToggleSplineGod => &mut self.toggle_spline_god,
            AksiKeybind::ToggleBoneGod => &mut self.toggle_bone_god,
            AksiKeybind::Undo => &mut self.undo,
            AksiKeybind::Redo => &mut self.redo,
        }
    }

    /// Mengembalikan kombinasi satu aksi ke nilai bawaan.
    pub fn reset_bawaan(&mut self, aksi: AksiKeybind) {
        let bawaan = PetaKeybind::default();
        *self.kombinasi_mut(aksi) = bawaan.kombinasi(aksi).clone();
    }

    /// Seluruh tombol yang dipakai konfigurasi ini (untuk membatasi pembacaan input).
    pub fn semua_tombol_terpakai(&self) -> Vec<TombolKeybind> {
        let mut hasil: Vec<TombolKeybind> = Vec::new();
        for aksi in AksiKeybind::SEMUA {
            for tombol in self.kombinasi(aksi).tombol_aktif() {
                if !hasil.contains(&tombol) {
                    hasil.push(tombol);
                }
            }
        }
        hasil
    }
}

/// Preset kombinasi Undo / Redo yang bisa dipilih di Preferences → Keybinds.
///
/// `Custom` tidak bisa dipilih langsung: nilainya muncul otomatis saat slot user
/// berbeda dari kedua preset bawaan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresetKeybind {
    FikifowDefault,
    Standard,
    Custom,
}

impl PresetKeybind {
    /// Preset yang bisa dipilih dari dropdown (Custom dihitung otomatis).
    pub const SEMUA: [PresetKeybind; 2] =
        [PresetKeybind::FikifowDefault, PresetKeybind::Standard];

    /// Label English untuk dropdown Preferences.
    pub fn label(&self) -> &'static str {
        match self {
            PresetKeybind::FikifowDefault => "FIKIFOW Default (Ctrl+Z / Ctrl+X)",
            PresetKeybind::Standard => "Standard (Ctrl+Z / Ctrl+Y)",
            PresetKeybind::Custom => "Custom",
        }
    }

    /// Kombinasi Undo milik preset ini (Custom = kombinasi kosong).
    pub fn undo(&self) -> KeybindKombinasi {
        match self {
            PresetKeybind::FikifowDefault => {
                KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::Z])
            }
            PresetKeybind::Standard => {
                KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::Z])
            }
            PresetKeybind::Custom => KeybindKombinasi::default(),
        }
    }

    /// Kombinasi Redo milik preset ini (Custom = kombinasi kosong).
    pub fn redo(&self) -> KeybindKombinasi {
        match self {
            PresetKeybind::FikifowDefault => {
                KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::X])
            }
            PresetKeybind::Standard => {
                KeybindKombinasi::baru(vec![TombolKeybind::Ctrl, TombolKeybind::Y])
            }
            PresetKeybind::Custom => KeybindKombinasi::default(),
        }
    }

    /// Menerapkan preset ke peta keybind (Custom tidak mengubah apa pun).
    pub fn terapkan(&self, peta: &mut PetaKeybind) {
        if *self == PresetKeybind::Custom {
            return;
        }
        peta.undo = self.undo();
        peta.redo = self.redo();
    }

    /// Preset yang sedang aktif menurut kombinasi Undo / Redo saat ini.
    pub fn terdeteksi(peta: &PetaKeybind) -> PresetKeybind {
        for preset in PresetKeybind::SEMUA {
            if peta.undo == preset.undo() && peta.redo == preset.redo() {
                return preset;
            }
        }
        PresetKeybind::Custom
    }
}

/// Membaca tombol yang sedang ditahan dan yang baru ditekan pada frame ini.
///
/// `modifier_sebelum` menyimpan status modifier frame sebelumnya karena egui tidak
/// mengirim event untuk tombol modifier (Ctrl / Shift / Alt).
pub fn baca_tombol(
    ctx: &egui::Context,
    modifier_sebelum: (bool, bool, bool),
    kandidat: &[TombolKeybind],
) -> (Vec<TombolKeybind>, Vec<TombolKeybind>) {
    ctx.input(|input| {
        let mut ditahan: Vec<TombolKeybind> = Vec::new();
        let mut baru: Vec<TombolKeybind> = Vec::new();

        if input.modifiers.ctrl {
            ditahan.push(TombolKeybind::Ctrl);
            if !modifier_sebelum.0 {
                baru.push(TombolKeybind::Ctrl);
            }
        }
        if input.modifiers.shift {
            ditahan.push(TombolKeybind::Shift);
            if !modifier_sebelum.1 {
                baru.push(TombolKeybind::Shift);
            }
        }
        if input.modifiers.alt {
            ditahan.push(TombolKeybind::Alt);
            if !modifier_sebelum.2 {
                baru.push(TombolKeybind::Alt);
            }
        }

        for tombol in kandidat {
            let Some(kunci) = tombol.ke_egui() else {
                continue;
            };
            if input.key_down(kunci) {
                ditahan.push(*tombol);
            }
            if input.key_pressed(kunci) {
                baru.push(*tombol);
            }
        }
        (ditahan, baru)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferensi::{PengaturanAplikasi, TombolKeybind as T};

    #[test]
    fn uji_keybind_bawaan_save_dan_load() {
        let peta = PetaKeybind::default();
        assert_eq!(peta.simpan_rig.tombol_aktif(), vec![T::Ctrl, T::S]);
        assert_eq!(peta.simpan_rig.ringkasan(), "CTRL + S");
        assert!(peta.muat_rig.tombol_aktif().is_empty());
        assert!(peta.simpan_sebagai.tombol_aktif().is_empty());
        // Kombinasi kosong tetap menampilkan satu slot kosong di UI.
        assert_eq!(peta.muat_rig.jumlah_slot_tampil(), 1);
        assert_eq!(peta.simpan_rig.jumlah_slot_tampil(), 2);
    }

    #[test]
    fn uji_keybind_bawaan_toggle_gizmo_adalah_q() {
        let peta = PetaKeybind::default();
        assert_eq!(peta.toggle_gizmo_transform.tombol_aktif(), vec![T::Q]);
        assert_eq!(peta.toggle_gizmo_transform.ringkasan(), "Q");
        assert!(peta.toggle_gizmo_transform.cocok(&[T::Q], &[T::Q]));
        // Modifier ekstra tidak diminta → tidak memicu toggle.
        assert!(!peta.toggle_gizmo_transform.cocok(&[T::Ctrl, T::Q], &[T::Q]));
        // Tombol lain tidak memicu toggle.
        assert!(!peta.toggle_gizmo_transform.cocok(&[T::W], &[T::W]));
    }

    #[test]
    fn uji_toggle_gizmo_persisten_dan_kompatibel_settings_lama() {
        let akar = std::env::temp_dir().join(format!(
            "fikifow_uji_gizmo_keybind_{}_{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));

        let mut pengaturan = PengaturanAplikasi::default();
        pengaturan.keybinds.toggle_gizmo_transform = KeybindKombinasi::baru(vec![T::G]);
        crate::preferensi::simpan_pengaturan(&akar, &pengaturan).expect("settings.json tersimpan");

        let dimuat = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(
            dimuat.keybinds.toggle_gizmo_transform.tombol_aktif(),
            vec![T::G],
            "kombinasi ubahan user harus tersimpan"
        );

        // `settings.json` lama (tanpa field toggle_gizmo_transform) → default [ Q ].
        std::fs::write(
            crate::preferensi::jalur_settings(&akar),
            r#"{"tema_aktif":"Dark","tampilkan_rulers":false,"tampilkan_sumbu_tengah":true,"port_mcp":7420}"#,
        )
        .unwrap();
        let lama = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(
            lama.keybinds.toggle_gizmo_transform.tombol_aktif(),
            vec![T::Q],
            "settings.json lama harus otomatis mendapat default Q"
        );

        std::fs::remove_dir_all(&akar).ok();
    }

    #[test]
    fn uji_tambah_slot_kosong_menambah_satu_slot() {
        let mut kombinasi = KeybindKombinasi::default();
        assert_eq!(kombinasi.jumlah_slot_tampil(), 1);
        kombinasi.tambah_slot();
        assert_eq!(kombinasi.jumlah_slot_tampil(), 2, "klik (+) sekali: 2 slot");
        kombinasi.tambah_slot();
        kombinasi.tambah_slot();
        assert_eq!(kombinasi.jumlah_slot_tampil(), 4, "tiga klik (+): 4 slot");
        kombinasi.atur_slot(1, Some(T::L));
        assert_eq!(kombinasi.nilai_slot(1), Some(T::L));
        kombinasi.atur_slot(1, None);
        assert_eq!(kombinasi.nilai_slot(1), None);
        assert_eq!(kombinasi.tombol_aktif(), Vec::new());
    }

    #[test]
    fn uji_pencocokan_kombinasi_multi_tombol() {
        let simpan = KeybindKombinasi::baru(vec![T::Ctrl, T::S]);
        // CTRL + S ditekan bersamaan → cocok.
        assert!(simpan.cocok(&[T::Ctrl, T::S], &[T::S]));
        // Hanya CTRL ditahan tanpa S → tidak cocok.
        assert!(!simpan.cocok(&[T::Ctrl], &[T::Ctrl]));
        // S tanpa CTRL → tidak cocok.
        assert!(!simpan.cocok(&[T::S], &[T::S]));
        // Modifier ekstra (SHIFT) tidak diminta → tidak cocok.
        assert!(!simpan.cocok(&[T::Ctrl, T::Shift, T::S], &[T::S]));
        // Tidak ada tombol baru pada frame ini → tidak cocok (mencegah auto-repeat).
        assert!(!simpan.cocok(&[T::Ctrl, T::S], &[]));
        // Kombinasi kosong tidak pernah cocok.
        assert!(!KeybindKombinasi::default().cocok(&[T::Ctrl], &[T::Ctrl]));
    }

    #[test]
    fn uji_preset_undo_redo_dan_deteksi_custom() {
        let mut peta = PetaKeybind::default();
        // Default FIKIFOW: Undo CTRL+Z, Redo CTRL+X.
        assert_eq!(peta.undo.ringkasan(), "CTRL + Z");
        assert_eq!(peta.redo.ringkasan(), "CTRL + X");
        assert_eq!(PresetKeybind::terdeteksi(&peta), PresetKeybind::FikifowDefault);

        // Preset Standard: Redo CTRL+Y.
        PresetKeybind::Standard.terapkan(&mut peta);
        assert_eq!(peta.undo.ringkasan(), "CTRL + Z");
        assert_eq!(peta.redo.ringkasan(), "CTRL + Y");
        assert_eq!(PresetKeybind::terdeteksi(&peta), PresetKeybind::Standard);

        // Slot ubahan manual → Custom otomatis, dan Custom tidak mengubah apa pun.
        peta.undo = KeybindKombinasi::baru(vec![T::Alt, T::Backspace]);
        assert_eq!(PresetKeybind::terdeteksi(&peta), PresetKeybind::Custom);
        let sebelum = peta.clone();
        PresetKeybind::Custom.terapkan(&mut peta);
        assert_eq!(peta, sebelum);

        // Reset ke preset FIKIFOW mengembalikan kedua kombinasi.
        PresetKeybind::FikifowDefault.terapkan(&mut peta);
        assert_eq!(PresetKeybind::terdeteksi(&peta), PresetKeybind::FikifowDefault);
        assert_eq!(peta.undo.tombol_aktif(), vec![T::Ctrl, T::Z]);
    }

    #[test]
    fn uji_konsumsi_kombinasi_undo_di_input_egui() {
        let peta = PetaKeybind::default();
        let (modifiers, tombol) = peta
            .undo
            .modifiers_dan_tombol()
            .expect("CTRL + Z punya tombol keyboard");
        assert_eq!(tombol, egui::Key::Z);
        assert!(modifiers.ctrl && !modifiers.shift && !modifiers.alt);
        // Kombinasi hanya berisi modifier tidak bisa dikonsumsi.
        assert!(KeybindKombinasi::baru(vec![T::Ctrl])
            .modifiers_dan_tombol()
            .is_none());
    }

    #[test]
    fn uji_keybind_persisten_di_settings_json() {
        let akar = std::env::temp_dir().join(format!(
            "fikifow_uji_keybind_{}_{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
        ));

        let mut pengaturan = PengaturanAplikasi::default();
        pengaturan.keybinds.muat_rig = KeybindKombinasi::baru(vec![T::Ctrl, T::O]);
        pengaturan.keybinds.simpan_sebagai.tambah_slot();
        crate::preferensi::simpan_pengaturan(&akar, &pengaturan).expect("settings.json tersimpan");

        let dimuat = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(
            dimuat.keybinds.simpan_rig.tombol_aktif(),
            vec![T::Ctrl, T::S],
            "Save bawaan harus CTRL + S"
        );
        assert_eq!(dimuat.keybinds.muat_rig.ringkasan(), "CTRL + O");
        assert_eq!(dimuat.keybinds.simpan_sebagai.jumlah_slot_tampil(), 2);
        assert!(dimuat.keybinds.muat_rig.cocok(&[T::Ctrl, T::O], &[T::O]));

        // `settings.json` lama tanpa field `keybinds` tetap terbaca dengan nilai bawaan.
        std::fs::write(
            crate::preferensi::jalur_settings(&akar),
            r#"{"tema_aktif":"Dark","tampilkan_rulers":false,"tampilkan_sumbu_tengah":true,"port_mcp":7420}"#,
        )
        .unwrap();
        let lama = crate::preferensi::muat_pengaturan(&akar);
        assert_eq!(lama.keybinds, PetaKeybind::default());

        // Reset per baris mengembalikan kombinasi ke default.
        let mut diubah = lama.clone();
        diubah.keybinds.simpan_rig = KeybindKombinasi::baru(vec![T::F5]);
        diubah.keybinds.reset_bawaan(AksiKeybind::SimpanRig);
        assert_eq!(diubah.keybinds.simpan_rig.tombol_aktif(), vec![T::Ctrl, T::S]);

        std::fs::remove_dir_all(&akar).ok();
    }
}
