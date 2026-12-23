mod app;
mod theme;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow, // OpenGL default — fast & reliable on Intel HD 520
        viewport: egui::ViewportBuilder::default()
            .with_title("Monder")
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
