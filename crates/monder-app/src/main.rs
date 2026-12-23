mod app;
mod icon;
mod theme;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    let icon_data = icon::build_monder_icon();
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("Monder")
            .with_icon(Arc::new(icon_data))
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([960.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Monder",
        options,
        Box::new(|cc| Ok(Box::new(app::MonderApp::new(cc)))),
    )
}
