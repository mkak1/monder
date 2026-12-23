//! Renderer and deterministic software video exporter for Monder.

pub mod exporter;
pub mod svg_cache;

pub use exporter::{export_project, ffmpeg_available, ExportFormat, ExportOptions};
pub use svg_cache::{CachedSvgMesh, SvgPart, SvgTriangle};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewQuality {
    Half,
    Full,
}

impl PreviewQuality {
    pub fn scale_factor(self) -> f32 {
        match self {
            PreviewQuality::Half => 0.5,
            PreviewQuality::Full => 1.0,
        }
    }

    pub fn tessellation_tolerance(self) -> f32 {
        match self {
            PreviewQuality::Half => 1.25,
            PreviewQuality::Full => 0.45,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderStats {
    pub backend_label: &'static str,
    pub fps: f32,
    pub draw_calls: u32,
}

impl Default for RenderStats {
    fn default() -> Self {
        Self {
            backend_label: "OpenGL 3.3",
            fps: 60.0,
            draw_calls: 4,
        }
    }
}
