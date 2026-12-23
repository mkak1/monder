use std::collections::HashMap;
use std::time::Instant;

use eframe::egui::epaint::Vertex;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Mesh, Pos2, Rect, Sense, Stroke,
    StrokeKind, Vec2,
};
use monder_core::{
    evaluate_frame, svg::import_svg_as_layer, Easing, Limits, MotionKind, Project,
};
use monder_render::{CachedSvgMesh, PreviewQuality, RenderStats};

use crate::theme;

pub struct MonderApp {
    project: Project,
    selected_layer_id: u64,
    is_playing: bool,
    current_time_sec: f32,
    last_tick: Instant,
    preview_quality: PreviewQuality,
    stats: RenderStats,
    limits: Limits,
    status_toast: Option<(String, Instant)>,
    svg_folder_expanded: bool,
    star_positions: Vec<(f32, f32, f32)>,
    /// One-time tessellated SVG geometry cache keyed by layer ID.
    svg_cache: HashMap<u64, CachedSvgMesh>,
}

impl MonderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_monder_theme(&cc.egui_ctx);
        let project = Project::demo_scene();
        let selected_layer_id = project.layers.first().map(|l| l.id).unwrap_or(1);

        // Pre-compute 500 deterministic star coordinates (zero per-frame allocation)
        let mut star_positions = Vec::with_capacity(500);
        let mut seed: u32 = 0x1337_BEEF;
        for _ in 0..500 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = (seed & 0xFFFF) as f32 / 65535.0;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let y = ((seed & 0xFFFF) as f32 / 65535.0) * 0.68;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = 0.7 + ((seed & 0xFF) as f32 / 255.0) * 1.4;
            star_positions.push((x, y, r));
        }

        let mut app = Self {
            project,
            selected_layer_id,
            is_playing: true,
            current_time_sec: 2.15,
            last_tick: Instant::now(),
            preview_quality: PreviewQuality::Full,
            stats: RenderStats::default(),
            limits: Limits::default(),
            status_toast: None,
            svg_folder_expanded: true,
            star_positions,
            svg_cache: HashMap::new(),
        };
        app.rebuild_svg_cache();
        app
    }

    fn rebuild_svg_cache(&mut self) {
        self.svg_cache.clear();
        let tol = self.preview_quality.tessellation_tolerance();
        for layer in &self.project.layers {
            if let Some(svg_src) = &layer.svg_source {
                if let Ok(mesh) = CachedSvgMesh::from_svg_str(svg_src, tol) {
                    self.svg_cache.insert(layer.id, mesh);
                }
            }
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn tick_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.0001, 0.1);
        self.last_tick = now;

        let inst_fps = (1.0 / dt).clamp(1.0, 240.0);
        self.stats.fps = self.stats.fps * 0.9 + inst_fps * 0.1;

        if self.is_playing {
            self.current_time_sec += dt;
            if self.current_time_sec > self.project.duration_sec {
                self.current_time_sec = 0.0;
            }
            ctx.request_repaint();
        }
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar")
            .exact_height(46.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::symmetric(12, 6))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new("M")
                            .strong()
                            .size(18.0)
                            .color(theme::TEAL),
                    );
                    ui.label(
                        egui::RichText::new("Monder")
                            .strong()
                            .size(16.0)
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new("v0.2.0")
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(12.0);

                    if ui.button("Import SVG").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("SVG Vector", &["svg"])
                            .pick_file()
                        {
                            let next_id =
                                self.project.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1;
                            match import_svg_as_layer(&path, next_id, &self.limits) {
                                Ok(layer) => {
                                    let name = layer.name.clone();
                                    let tol = self.preview_quality.tessellation_tolerance();
                                    let mut tri_count = 0usize;
                                    if let Some(src) = &layer.svg_source {
                                        match CachedSvgMesh::from_svg_str(src, tol) {
                                            Ok(mesh) => {
                                                tri_count = mesh.triangles.len();
                                                self.svg_cache.insert(layer.id, mesh);
                                            }
                                            Err(e) => {
                                                self.set_toast(format!("Tessellate failed: {e}"));
                                            }
                                        }
                                    }
                                    self.selected_layer_id = layer.id;
                                    self.project.layers.push(layer);
                                    self.set_toast(format!(
                                        "Imported {name} ({tri_count} triangles)"
                                    ));
                                }
                                Err(err) => self.set_toast(format!("SVG error: {err}")),
                            }
                        }
                    }

                    if ui.button("Open .mond").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Monder Project", &["mond"])
                            .pick_file()
                        {
                            match Project::load_checked(&path, &self.limits) {
                                Ok(proj) => {
                                    self.selected_layer_id =
                                        proj.layers.first().map(|l| l.id).unwrap_or(1);
                                    self.project = proj;
                                    self.current_time_sec = 0.0;
                                    self.rebuild_svg_cache();
                                    self.set_toast("Opened .mond project");
                                }
                                Err(err) => self.set_toast(format!("Open failed: {err}")),
                            }
                        }
                    }

                    if ui.button("Save .mond").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Monder Project", &["mond"])
                            .set_file_name(format!("{}.mond", self.project.name))
                            .save_file()
                        {
                            match self.project.save_atomic(&path) {
                                Ok(()) => self.set_toast("Saved .mond atomically"),
                                Err(err) => self.set_toast(format!("Save failed: {err}")),
                            }
                        }
                    }

                    ui.separator();

                    let play_label = if self.is_playing { "Pause" } else { "Play" };
                    if ui.button(play_label).clicked() {
                        self.is_playing = !self.is_playing;
                    }
                    if ui.button("Reset").clicked() {
                        self.current_time_sec = 0.0;
                    }

                    ui.label(
                        egui::RichText::new(format!(
                            "{:05.2} / {:05.2}s",
                            self.current_time_sec, self.project.duration_sec
                        ))
                        .monospace()
                        .size(12.0)
                        .color(theme::TEXT_PRIMARY),
                    );

                    ui.separator();

                    let prev_q = self.preview_quality;
                    ui.selectable_value(&mut self.preview_quality, PreviewQuality::Half, "Half");
                    ui.selectable_value(&mut self.preview_quality, PreviewQuality::Full, "Full");
                    if self.preview_quality != prev_q {
                        self.rebuild_svg_cache();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let export_btn = egui::Button::new(
                            egui::RichText::new("Export").strong().color(theme::BG_DEEP),
                        )
                        .fill(theme::TEAL)
                        .corner_radius(CornerRadius::same(6));
                        if ui.add(export_btn).clicked() {
                            self.set_toast(
                                "Export pipeline ready in Milestone 4 (craft-libs encoders)",
                            );
                        }
                    });
                });
            });
    }

    fn layers_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("layers_panel")
            .resizable(true)
            .default_width(210.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Layers")
                        .strong()
                        .size(13.0)
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(6.0);

                let folder_label = if self.svg_folder_expanded {
                    format!("v  {}.svg", self.project.name)
                } else {
                    format!(">  {}.svg", self.project.name)
                };
                if ui
                    .selectable_label(
                        false,
                        egui::RichText::new(folder_label).color(theme::TEXT_PRIMARY),
                    )
                    .clicked()
                {
                    self.svg_folder_expanded = !self.svg_folder_expanded;
                }

                if self.svg_folder_expanded {
                    ui.add_space(4.0);
                    for layer in &mut self.project.layers {
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            let selected = self.selected_layer_id == layer.id;
                            let name = if layer.instance_count > 1 {
                                format!("{} ({}x)", layer.name, layer.instance_count)
                            } else {
                                layer.name.clone()
                            };
                            let text_color = if selected {
                                theme::TEAL
                            } else {
                                theme::TEXT_PRIMARY
                            };
                            if ui
                                .selectable_label(
                                    selected,
                                    egui::RichText::new(name).color(text_color),
                                )
                                .clicked()
                            {
                                self.selected_layer_id = layer.id;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let eye = if layer.visible { "ON" } else { "OFF" };
                                    if ui
                                        .small_button(eye)
                                        .on_hover_text("Toggle visibility")
                                        .clicked()
                                    {
                                        layer.visible = !layer.visible;
                                    }
                                },
                            );
                        });
                    }
                }
            });
    }

    fn inspector_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("inspector_panel")
            .resizable(true)
            .default_width(245.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::same(12))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Inspector")
                        .strong()
                        .size(13.0)
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(8.0);

                let Some(layer) = self
                    .project
                    .layers
                    .iter_mut()
                    .find(|l| l.id == self.selected_layer_id)
                else {
                    ui.label(egui::RichText::new("Select a layer").color(theme::TEXT_MUTED));
                    return;
                };

                ui.label(
                    egui::RichText::new("Transform")
                        .color(theme::TEXT_MUTED)
                        .size(12.0),
                );
                ui.add_space(2.0);
                ui.add(egui::Slider::new(&mut layer.x, -600.0..=1200.0).text("X"));
                ui.add(egui::Slider::new(&mut layer.y, -400.0..=800.0).text("Y"));
                ui.add(egui::Slider::new(&mut layer.scale, 0.1..=4.0).text("Scale"));
                ui.add(egui::Slider::new(&mut layer.rotation_deg, -180.0..=180.0).text("Angle"));
                ui.add(egui::Slider::new(&mut layer.opacity, 0.0..=1.0).text("Opacity"));

                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Motion Pills")
                        .color(theme::TEXT_MUTED)
                        .size(12.0),
                );
                ui.add_space(4.0);
                if let Some(first_block) = layer.motion_blocks.first_mut() {
                    egui::Grid::new("motion_pills_grid")
                        .num_columns(3)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            for (i, kind) in MotionKind::ALL.iter().enumerate() {
                                let active = first_block.kind == *kind;
                                let fg = if active {
                                    theme::BG_DEEP
                                } else {
                                    theme::TEXT_PRIMARY
                                };
                                let btn = egui::Button::new(
                                    egui::RichText::new(kind.label()).color(fg).size(12.0),
                                )
                                .fill(if active {
                                    theme::CORAL
                                } else {
                                    theme::BG_ELEVATED
                                })
                                .corner_radius(CornerRadius::same(6));
                                if ui.add(btn).clicked() {
                                    first_block.kind = *kind;
                                }
                                if (i + 1) % 3 == 0 {
                                    ui.end_row();
                                }
                            }
                        });

                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Easing")
                            .color(theme::TEXT_MUTED)
                            .size(12.0),
                    );
                    egui::ComboBox::from_id_salt("easing_combo")
                        .selected_text(first_block.easing.label())
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for easing in Easing::ALL {
                                ui.selectable_value(
                                    &mut first_block.easing,
                                    easing,
                                    easing.label(),
                                );
                            }
                        });

                    ui.add_space(8.0);
                    ui.add(
                        egui::Slider::new(&mut first_block.stagger_sec, 0.0..=0.5).text("Stagger"),
                    );
                }

                ui.add_space(10.0);
                ui.checkbox(
                    &mut layer.loop_motion,
                    egui::RichText::new("Loop").color(theme::TEXT_PRIMARY),
                );
            });
    }

    fn timeline_and_status(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(26.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_DEEP)
                    .inner_margin(Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let cached_tris: usize = self.svg_cache.values().map(|m| m.triangles.len()).sum();
                    let text = format!(
                        "{:.0} FPS  |  {}  |  {} objects  |  SVG tris: {}  |  {}x{}  |  Quality: {}",
                        self.stats.fps,
                        self.stats.backend_label,
                        self.project.total_objects(),
                        cached_tris,
                        self.project.width,
                        self.project.height,
                        if self.preview_quality == PreviewQuality::Full {
                            "Full"
                        } else {
                            "Half"
                        }
                    );
                    ui.label(
                        egui::RichText::new(text)
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );

                    if let Some((msg, at)) = &self.status_toast {
                        if at.elapsed().as_secs_f32() < 4.5 {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(msg).size(11.0).color(theme::TEAL),
                                    );
                                },
                            );
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("smart_timeline")
            .exact_height(190.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Smart Timeline")
                        .strong()
                        .size(13.0)
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(4.0);

                let dur = self.project.duration_sec.max(1.0);
                let avail_w = ui.available_width();
                let label_w = 140.0;
                let track_w = (avail_w - label_w - 16.0).max(200.0);

                // Interactive time ruler (00:00 .. duration)
                let (ruler_row, ruler_resp) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 20.0), Sense::click_and_drag());
                let ruler_rect = Rect::from_min_max(
                    Pos2::new(ruler_row.left() + label_w, ruler_row.top()),
                    Pos2::new(ruler_row.left() + label_w + track_w, ruler_row.bottom()),
                );

                if ruler_resp.clicked() || ruler_resp.dragged() {
                    if let Some(pos) = ruler_resp.interact_pointer_pos() {
                        let frac = ((pos.x - ruler_rect.left()) / track_w).clamp(0.0, 1.0);
                        self.current_time_sec = frac * dur;
                    }
                }

                let painter = ui.painter();
                let total_secs = dur.ceil() as i32;
                for s in 0..=total_secs {
                    let frac = (s as f32 / dur).clamp(0.0, 1.0);
                    let tx = ruler_rect.left() + frac * track_w;
                    painter.line_segment(
                        [
                            Pos2::new(tx, ruler_rect.bottom() - 5.0),
                            Pos2::new(tx, ruler_rect.bottom()),
                        ],
                        Stroke::new(1.0, theme::BORDER_STRONG),
                    );
                    let align = if s == total_secs {
                        Align2::RIGHT_TOP
                    } else {
                        Align2::LEFT_TOP
                    };
                    painter.text(
                        Pos2::new(tx, ruler_rect.top()),
                        align,
                        format!("00:{s:02}"),
                        FontId::monospace(10.0),
                        theme::TEXT_MUTED,
                    );
                }

                // Layer tracks
                let mut bottom_y = ruler_rect.bottom();
                for layer in &self.project.layers {
                    let (row_rect, _) =
                        ui.allocate_exact_size(Vec2::new(avail_w, 26.0), Sense::hover());
                    bottom_y = row_rect.bottom();
                    let row_painter = ui.painter();

                    let title_color = if layer.id == self.selected_layer_id {
                        theme::TEAL
                    } else {
                        theme::TEXT_PRIMARY
                    };
                    let title = if layer.instance_count > 1 {
                        format!("{} ({}x)", layer.name, layer.instance_count)
                    } else {
                        layer.name.clone()
                    };
                    row_painter.text(
                        Pos2::new(row_rect.left() + 4.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        title,
                        FontId::proportional(12.0),
                        title_color,
                    );

                    let track_rect = Rect::from_min_max(
                        Pos2::new(row_rect.left() + label_w, row_rect.top() + 3.0),
                        Pos2::new(row_rect.left() + label_w + track_w, row_rect.bottom() - 3.0),
                    );
                    row_painter.rect_filled(track_rect, CornerRadius::same(4), theme::BG_DEEP);

                    for block in &layer.motion_blocks {
                        let x0 = track_rect.left() + (block.start_sec / dur) * track_w;
                        let x1 = track_rect.left() + (block.end_sec() / dur) * track_w;
                        let pill = Rect::from_min_max(
                            Pos2::new(x0, track_rect.top() + 2.0),
                            Pos2::new(x1.max(x0 + 18.0), track_rect.bottom() - 2.0),
                        );
                        let color = if block.label == "Hold" {
                            theme::CORAL
                        } else {
                            theme::TEAL
                        };
                        row_painter.rect_filled(pill, CornerRadius::same(6), color);
                        row_painter.text(
                            Pos2::new(pill.left() + 8.0, pill.center().y),
                            Align2::LEFT_CENTER,
                            &block.label,
                            FontId::proportional(11.0),
                            theme::BG_DEEP,
                        );
                    }
                }

                // Single continuous playhead line across all rows + top cap handle
                let px =
                    ruler_rect.left() + (self.current_time_sec / dur).clamp(0.0, 1.0) * track_w;
                let head_painter = ui.painter();
                head_painter.line_segment(
                    [
                        Pos2::new(px, ruler_rect.bottom() - 2.0),
                        Pos2::new(px, bottom_y + 2.0),
                    ],
                    Stroke::new(2.0, theme::TEAL),
                );
                let handle = Rect::from_center_size(
                    Pos2::new(px, ruler_rect.bottom() - 4.0),
                    Vec2::new(8.0, 10.0),
                );
                head_painter.rect_filled(handle, CornerRadius::same(2), theme::TEAL);
            });
    }

    fn canvas_viewport(&mut self, ctx: &egui::Context) {
        let frame_idx = (self.current_time_sec * self.project.fps as f32) as u64;
        let evaluated = evaluate_frame(&self.project, frame_idx);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(theme::BG_DEEP)
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let aspect = self.project.width as f32 / self.project.height.max(1) as f32;
                let mut w = avail.x * 0.96;
                let mut h = w / aspect;
                if h > avail.y * 0.92 {
                    h = avail.y * 0.92;
                    w = h * aspect;
                }

                let (rect, _) = ui.allocate_centered_rect(Vec2::new(w, h));
                let painter = ui.painter_at(rect);

                // Twilight sky backdrop
                painter.rect_filled(
                    rect,
                    CornerRadius::same(6),
                    Color32::from_rgb(0x16, 0x26, 0x36),
                );

                // Stars (500 deterministic instances)
                let star_pulse = evaluated
                    .layers
                    .iter()
                    .find(|l| l.id == 4)
                    .map(|l| l.opacity)
                    .unwrap_or(1.0);
                for (i, &(sx, sy, r)) in self.star_positions.iter().enumerate() {
                    let flicker = 0.45 + 0.55 * ((self.current_time_sec * 3.0 + i as f32).sin());
                    let alpha = (flicker * star_pulse * 210.0) as u8;
                    let pos = Pos2::new(rect.left() + sx * w, rect.top() + sy * h);
                    painter.circle_filled(
                        pos,
                        r,
                        Color32::from_rgba_unmultiplied(235, 246, 255, alpha),
                    );
                }

                // Glowing sun
                let sun_pos = Pos2::new(rect.left() + w * 0.66, rect.top() + h * 0.63);
                painter.circle_filled(
                    sun_pos,
                    h * 0.19,
                    Color32::from_rgba_unmultiplied(255, 130, 100, 22),
                );
                painter.circle_filled(
                    sun_pos,
                    h * 0.145,
                    Color32::from_rgba_unmultiplied(255, 130, 100, 48),
                );
                painter.circle_filled(sun_pos, h * 0.105, Color32::from_rgb(255, 132, 104));

                // Overlapping convex mountain peaks
                let far_peaks: &[(&[(f32, f32)], Color32)] = &[
                    (
                        &[(0.0, 1.0), (0.20, 0.56), (0.48, 1.0)],
                        Color32::from_rgb(0x23, 0x45, 0x59),
                    ),
                    (
                        &[(0.34, 1.0), (0.58, 0.60), (0.86, 1.0)],
                        Color32::from_rgb(0x23, 0x45, 0x59),
                    ),
                    (
                        &[(0.66, 1.0), (0.89, 0.52), (1.0, 0.68), (1.0, 1.0)],
                        Color32::from_rgb(0x1E, 0x3C, 0x4E),
                    ),
                    (
                        &[(0.0, 0.72), (0.14, 0.66), (0.36, 1.0), (0.0, 1.0)],
                        Color32::from_rgb(0x17, 0x2F, 0x3E),
                    ),
                    (
                        &[(0.24, 1.0), (0.52, 0.72), (0.80, 1.0)],
                        Color32::from_rgb(0x14, 0x29, 0x37),
                    ),
                    (
                        &[(0.62, 1.0), (0.84, 0.68), (1.0, 0.80), (1.0, 1.0)],
                        Color32::from_rgb(0x12, 0x24, 0x31),
                    ),
                ];
                for &(pts, color) in far_peaks {
                    let screen_pts = pts
                        .iter()
                        .map(|&(px, py)| Pos2::new(rect.left() + w * px, rect.top() + h * py))
                        .collect();
                    painter.add(egui::Shape::convex_polygon(screen_pts, color, Stroke::NONE));
                }

                // Rocket along motion path
                let t = (self.current_time_sec / self.project.duration_sec).clamp(0.0, 1.0);
                let rocket_eval = evaluated.layers.iter().find(|l| l.id == 1);
                let rx_off = rocket_eval.map(|r| r.x - 420.0).unwrap_or(0.0);
                let ry_off = rocket_eval.map(|r| r.y - 312.0).unwrap_or(0.0);
                let r_scale = rocket_eval.map(|r| r.scale).unwrap_or(1.0);

                // Dashed curve hint
                let mut prev = None;
                for step in 0..=24 {
                    let s = step as f32 / 24.0;
                    let px = rect.left() + w * (0.10 + 0.78 * s);
                    let py = rect.top() + h * (0.64 - 0.30 * (s * std::f32::consts::PI).sin());
                    let cur = Pos2::new(px, py);
                    if let Some(p) = prev {
                        if step % 2 == 0 {
                            painter.line_segment(
                                [p, cur],
                                Stroke::new(1.5, Color32::from_white_alpha(120)),
                            );
                        }
                    }
                    prev = Some(cur);
                }

                let rc = Pos2::new(
                    rect.left() + w * (0.16 + 0.68 * t) + rx_off * 0.25,
                    rect.top()
                        + h * (0.64 - 0.30 * (t * std::f32::consts::PI).sin())
                        + ry_off * 0.25,
                );
                let rsz = 26.0 * r_scale;
                let sel_rect = Rect::from_center_size(rc, Vec2::splat(rsz * 2.5));
                if self.selected_layer_id == 1 {
                    painter.rect_stroke(
                        sel_rect,
                        CornerRadius::same(2),
                        Stroke::new(1.5, theme::TEAL),
                        StrokeKind::Outside,
                    );
                }

                // Rocket exhaust glow
                let tail = Pos2::new(rc.x - rsz * 0.7, rc.y + rsz * 0.55);
                painter.circle_filled(
                    tail,
                    rsz * 0.38,
                    Color32::from_rgba_unmultiplied(0x2D, 0xD4, 0xBF, 110),
                );
                painter.circle_filled(tail, rsz * 0.2, theme::TEAL);

                // Stylized rocket body + cockpit
                let nose = Pos2::new(rc.x + rsz * 0.9, rc.y - rsz * 0.6);
                let left_wing = Pos2::new(rc.x - rsz * 0.7, rc.y + rsz * 0.1);
                let right_wing = Pos2::new(rc.x - rsz * 0.2, rc.y + rsz * 0.8);
                painter.add(egui::Shape::convex_polygon(
                    vec![nose, left_wing, right_wing],
                    Color32::from_rgb(245, 245, 248),
                    Stroke::new(1.5, theme::CORAL),
                ));
                painter.circle_filled(rc, rsz * 0.22, Color32::from_rgb(56, 130, 165));

                // Render imported SVG layers from pre-tessellated cache (1 mesh draw call per SVG)
                for eval in &evaluated.layers {
                    let Some(cached) = self.svg_cache.get(&eval.id) else {
                        continue;
                    };
                    if eval.opacity <= 0.01 || cached.triangles.is_empty() {
                        continue;
                    }

                    let fit_scale = ((w * 0.55) / cached.width).min((h * 0.55) / cached.height);
                    let final_scale = fit_scale * eval.scale;
                    let cx = rect.center().x + eval.x * 0.5;
                    let cy = rect.center().y + eval.y * 0.5;
                    let rad = eval.rotation_deg.to_radians();
                    let (sin_r, cos_r) = rad.sin_cos();

                    // Support Draw-On progressive reveal if pulse > 0
                    let draw_count = if eval.pulse > 0.001 && eval.pulse < 0.999 {
                        ((cached.triangles.len() as f32 * eval.pulse).ceil() as usize)
                            .min(cached.triangles.len())
                    } else {
                        cached.triangles.len()
                    };

                    let mut mesh = Mesh::default();
                    mesh.vertices.reserve(draw_count * 3);
                    mesh.indices.reserve(draw_count * 3);

                    for tri in &cached.triangles[..draw_count] {
                        let a = (tri.color[3] as f32 * eval.opacity).clamp(0.0, 255.0) as u8;
                        let col = Color32::from_rgba_unmultiplied(
                            tri.color[0],
                            tri.color[1],
                            tri.color[2],
                            a,
                        );
                        let base = mesh.vertices.len() as u32;
                        for &[vx, vy] in &tri.vertices {
                            let lx = (vx - cached.width * 0.5) * final_scale;
                            let ly = (vy - cached.height * 0.5) * final_scale;
                            let rx = lx * cos_r - ly * sin_r;
                            let ry = lx * sin_r + ly * cos_r;
                            mesh.vertices.push(Vertex {
                                pos: Pos2::new(cx + rx, cy + ry),
                                uv: Pos2::ZERO,
                                color: col,
                            });
                        }
                        mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                    }

                    painter.add(egui::Shape::mesh(mesh));

                    if self.selected_layer_id == eval.id {
                        let bw = cached.width * final_scale;
                        let bh = cached.height * final_scale;
                        let bbox = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(bw, bh));
                        painter.rect_stroke(
                            bbox,
                            CornerRadius::same(2),
                            Stroke::new(1.5, theme::TEAL),
                            StrokeKind::Outside,
                        );
                    }
                }

                // Viewport outline
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0, theme::BORDER),
                    StrokeKind::Outside,
                );
            });
    }
}

trait AllocateCenteredExt {
    fn allocate_centered_rect(&mut self, size: Vec2) -> (Rect, egui::Response);
}

impl AllocateCenteredExt for egui::Ui {
    fn allocate_centered_rect(&mut self, size: Vec2) -> (Rect, egui::Response) {
        let avail = self.available_rect_before_wrap();
        let rect = Rect::from_center_size(avail.center(), size);
        let resp = self.allocate_rect(avail, Sense::hover());
        (rect, resp)
    }
}

impl eframe::App for MonderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick_playback(ctx);
        self.top_bar(ctx);
        self.layers_panel(ctx);
        self.inspector_panel(ctx);
        self.timeline_and_status(ctx);
        self.canvas_viewport(ctx);
    }
}
