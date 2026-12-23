//! Renderer abstraction for Monder.
//! Milestone 1 targets OpenGL 3.3 Core via `eframe`/`glow` for maximum compatibility
//! and low memory bandwidth usage on integrated GPUs (e.g., Intel HD Graphics 520).
//! Milestone 2 will add `lyon` tessellation buffers and static-group texture caching here.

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
