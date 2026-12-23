use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const BG_DEEP: Color32 = Color32::from_rgb(0x14, 0x16, 0x1B);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x18, 0x1A, 0x1F);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(0x23, 0x27, 0x30);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x35);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x4C, 0x52, 0x62);
pub const TEAL: Color32 = Color32::from_rgb(0x2D, 0xD4, 0xBF);
pub const CORAL: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x59);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xF3, 0xF8);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9A, 0xA2, 0xB2);

pub fn apply_monder_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_DEEP;
    visuals.faint_bg_color = BG_ELEVATED;
    visuals.override_text_color = None;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x2D, 0xD4, 0xBF, 60);
    visuals.selection.stroke = Stroke::new(1.0, TEAL);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x2D, 0x32, 0x3D);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2D, 0x32, 0x3D);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, TEAL);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = TEAL;
    visuals.widgets.active.weak_bg_fill = TEAL;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, TEAL);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, BG_DEEP);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, TEAL);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);
}
