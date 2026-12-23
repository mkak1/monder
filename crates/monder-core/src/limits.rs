/// Hard safety caps applied whenever loading untrusted `.mond` or `.svg` files.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_project_bytes: usize,
    pub max_svg_bytes: usize,
    pub max_layers: usize,
    pub max_cloner_count: u32,
    pub max_canvas_dim: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_project_bytes: 64 * 1024 * 1024,
            max_svg_bytes: 16 * 1024 * 1024,
            max_layers: 10_000,
            max_cloner_count: 50_000,
            max_canvas_dim: 8_192,
        }
    }
}
