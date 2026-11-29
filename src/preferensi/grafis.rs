use serde::{Deserialize, Serialize};

/// Pilihan Graphics API yang dapat dipilih user di Preferences (Section 1 PRD).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApiGrafis {
    OpenGL,
    DirectX,
    Vulkan,
}

impl Default for ApiGrafis {
    fn default() -> Self {
        ApiGrafis::OpenGL
    }
}

impl ApiGrafis {
    /// Urutan pilihan pada dropdown `Graphics API`.
    pub const SEMUA: [ApiGrafis; 3] = [ApiGrafis::OpenGL, ApiGrafis::DirectX, ApiGrafis::Vulkan];

    /// Label yang ditampilkan di dropdown (English, sesuai Section 2 PRD).
    pub fn label(&self) -> &'static str {
        match self {
            ApiGrafis::OpenGL => "OpenGL",
            ApiGrafis::DirectX => "DirectX",
            ApiGrafis::Vulkan => "Vulkan",
        }
    }

    /// Opsi versi yang valid untuk API terpilih (dropdown dinamis).
    pub fn opsi_versi(&self) -> &'static [&'static str] {
        match self {
            ApiGrafis::OpenGL => &["2.0"],
            ApiGrafis::DirectX => &["12.0"],
            ApiGrafis::Vulkan => &["1.1", "1.2"],
        }
    }

    /// Versi bawaan saat API ini dipilih.
    pub fn versi_bawaan(&self) -> &'static str {
        self.opsi_versi()[0]
    }

    /// Backend `eframe::wgpu` untuk API ini; `None` berarti memakai jalur `Glow` (OpenGL).
    pub fn backend_wgpu(&self) -> Option<eframe::wgpu::Backends> {
        match self {
            ApiGrafis::OpenGL => None,
            ApiGrafis::DirectX => Some(eframe::wgpu::Backends::DX12),
            ApiGrafis::Vulkan => Some(eframe::wgpu::Backends::VULKAN),
        }
    }

    /// Keterangan backend untuk log startup & UI Preferences.
    pub fn deskripsi_backend(&self) -> &'static str {
        match self {
            ApiGrafis::OpenGL => "eframe Renderer::Glow (OpenGL 2.0)",
            ApiGrafis::DirectX => "eframe Renderer::Wgpu (DX12 backend)",
            ApiGrafis::Vulkan => "eframe Renderer::Wgpu (Vulkan backend)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uji_opsi_versi_per_api() {
        assert_eq!(ApiGrafis::default(), ApiGrafis::OpenGL);
        assert_eq!(ApiGrafis::OpenGL.opsi_versi(), &["2.0"][..]);
        assert_eq!(ApiGrafis::DirectX.opsi_versi(), &["12.0"][..]);
        assert_eq!(ApiGrafis::Vulkan.opsi_versi(), &["1.1", "1.2"][..]);
        assert_eq!(ApiGrafis::Vulkan.versi_bawaan(), "1.1");
        assert!(ApiGrafis::OpenGL.backend_wgpu().is_none());
        assert_eq!(
            ApiGrafis::DirectX.backend_wgpu(),
            Some(eframe::wgpu::Backends::DX12)
        );
        assert_eq!(
            ApiGrafis::Vulkan.backend_wgpu(),
            Some(eframe::wgpu::Backends::VULKAN)
        );
    }
}
