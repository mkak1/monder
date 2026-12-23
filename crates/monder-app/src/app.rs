use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use eframe::egui::epaint::Vertex;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Margin, Mesh, Pos2, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2,
};
use monder_core::shapes::PrimitiveShape;
use monder_core::svg::import_svg_as_layer;
use monder_core::{
    evaluate_frame, Easing, Layer, LayerKind, Limits, MotionBlock, MotionKind, Project, UndoHistory,
};
use monder_render::{
    export_project, ffmpeg_available, CachedSvgMesh, ExportFormat, ExportOptions, PreviewQuality,
    RenderStats,
};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PillDragMode {
    Move,
    ResizeEnd,
}

pub struct MonderApp {
    project: Project,
    current_file: Option<PathBuf>,
    history: UndoHistory,
    selected_layer_id: Option<u64>,
    selected_block_idx: usize,
    pill_drag_mode: Option<(u64, usize, PillDragMode)>,
    canvas_drag_layer: Option<u64>,
    is_playing: bool,
    current_time_sec: f32,
    last_tick: Instant,
    last_autosave: Instant,
    preview_quality: PreviewQuality,
    stats: RenderStats,
    limits: Limits,
    status_toast: Option<(String, Instant)>,
    star_positions: Vec<(f32, f32, f32)>,
    svg_cache: HashMap<u64, CachedSvgMesh>,
    hit_boxes: Vec<(u64, Rect)>,
    show_export_modal: bool,
    show_about_modal: bool,
    show_shortcuts_modal: bool,
    export_format: ExportFormat,
    export_width: u32,
    export_height: u32,
    export_fps: u32,
    export_transparent: bool,
    has_ffmpeg: bool,
}

impl MonderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_monder_theme(&cc.egui_ctx);
        let project = Project::new_blank();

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

        let has_ffmpeg = ffmpeg_available();
        let export_format = if has_ffmpeg {
            ExportFormat::Mp4
        } else {
            ExportFormat::PngSequence
        };

        Self {
            project,
            current_file: None,
            history: UndoHistory::default(),
            selected_layer_id: None,
            selected_block_idx: 0,
            pill_drag_mode: None,
            canvas_drag_layer: None,
            // Never auto-start animation on launch; start paused at 00:00.00
            is_playing: false,
            current_time_sec: 0.0,
            last_tick: Instant::now(),
            last_autosave: Instant::now(),
            preview_quality: PreviewQuality::Full,
            stats: RenderStats::default(),
            limits: Limits::default(),
            status_toast: None,
            star_positions,
            svg_cache: HashMap::new(),
            hit_boxes: Vec::new(),
            show_export_modal: false,
            show_about_modal: false,
            show_shortcuts_modal: false,
            export_format,
            export_width: 1920,
            export_height: 1080,
            export_fps: 30,
            export_transparent: false,
            has_ffmpeg,
        }
    }

    fn is_demo_project(&self) -> bool {
        self.project.name == "Hero_Scene"
            && self
                .project
                .layers
                .iter()
                .any(|l| l.id == 1 && l.svg_source.is_none())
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

    fn next_layer_id(&self) -> u64 {
        self.project.layers.iter().map(|l| l.id).max().unwrap_or(0) + 1
    }

    fn push_undo(&mut self) {
        self.history.push(&self.project);
    }

    fn new_project(&mut self) {
        self.push_undo();
        self.project = Project::new_blank();
        self.current_file = None;
        self.selected_layer_id = None;
        self.selected_block_idx = 0;
        self.is_playing = false;
        self.current_time_sec = 0.0;
        self.svg_cache.clear();
        self.set_toast("Created new blank project");
    }

    fn open_demo_scene(&mut self) {
        self.push_undo();
        self.project = Project::demo_scene();
        self.current_file = None;
        self.selected_layer_id = self.project.layers.first().map(|l| l.id);
        self.selected_block_idx = 0;
        self.is_playing = false;
        self.current_time_sec = 0.0;
        self.rebuild_svg_cache();
        self.set_toast("Loaded Hero_Scene demo");
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Monder Project", &["mond"])
            .pick_file()
        {
            match Project::load_checked(&path, &self.limits) {
                Ok(proj) => {
                    self.push_undo();
                    self.selected_layer_id = proj.layers.first().map(|l| l.id);
                    self.selected_block_idx = 0;
                    self.project = proj;
                    self.current_file = Some(path);
                    self.is_playing = false;
                    self.current_time_sec = 0.0;
                    self.rebuild_svg_cache();
                    self.set_toast("Opened .mond project");
                }
                Err(err) => self.set_toast(format!("Open failed: {err}")),
            }
        }
    }

    fn save_project(&mut self, force_save_as: bool) {
        let target = if force_save_as {
            None
        } else {
            self.current_file.clone()
        };
        let path = target.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Monder Project", &["mond"])
                .set_file_name(format!("{}.mond", self.project.name))
                .save_file()
        });
        if let Some(path) = path {
            match self.project.save_atomic(&path) {
                Ok(()) => {
                    self.current_file = Some(path);
                    self.set_toast("Saved .mond");
                }
                Err(err) => self.set_toast(format!("Save failed: {err}")),
            }
        }
    }

    fn import_svg_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("SVG Vector", &["svg"])
            .pick_file()
        {
            let next_id = self.next_layer_id();
            match import_svg_as_layer(&path, next_id, &self.limits) {
                Ok(layer) => {
                    self.push_undo();
                    let name = layer.name.clone();
                    let tol = self.preview_quality.tessellation_tolerance();
                    let mut parts_count = 0usize;
                    if let Some(src) = &layer.svg_source {
                        match CachedSvgMesh::from_svg_str(src, tol) {
                            Ok(mesh) => {
                                parts_count = mesh.parts.len();
                                self.svg_cache.insert(layer.id, mesh);
                            }
                            Err(e) => {
                                self.set_toast(format!("Tessellate failed: {e}"));
                            }
                        }
                    }
                    self.selected_layer_id = Some(layer.id);
                    self.selected_block_idx = 0;
                    self.project.layers.push(layer);
                    self.set_toast(format!("Imported {name} ({parts_count} parts)"));
                }
                Err(err) => self.set_toast(format!("SVG error: {err}")),
            }
        }
    }

    fn do_undo(&mut self) {
        if let Some(prev) = self.history.undo(&self.project) {
            self.project = prev;
            if self
                .selected_layer_id
                .is_some_and(|id| !self.project.layers.iter().any(|l| l.id == id))
            {
                self.selected_layer_id = self.project.layers.first().map(|l| l.id);
            }
            self.rebuild_svg_cache();
            self.set_toast("Undid last change");
        }
    }

    fn do_redo(&mut self) {
        if let Some(next) = self.history.redo(&self.project) {
            self.project = next;
            if self
                .selected_layer_id
                .is_some_and(|id| !self.project.layers.iter().any(|l| l.id == id))
            {
                self.selected_layer_id = self.project.layers.first().map(|l| l.id);
            }
            self.rebuild_svg_cache();
            self.set_toast("Redid change");
        }
    }

    fn duplicate_selected_layer(&mut self) {
        let Some(sel_id) = self.selected_layer_id else {
            return;
        };
        let Some(pos) = self.project.layers.iter().position(|l| l.id == sel_id) else {
            return;
        };
        self.push_undo();
        let mut copy = self.project.layers[pos].clone();
        copy.id = self.next_layer_id();
        copy.name = format!("{} Copy", copy.name);
        copy.x += 24.0;
        copy.y += 24.0;
        if let Some(mesh) = self.svg_cache.get(&sel_id).cloned() {
            self.svg_cache.insert(copy.id, mesh);
        }
        let new_id = copy.id;
        self.project.layers.insert(pos + 1, copy);
        self.selected_layer_id = Some(new_id);
        self.selected_block_idx = 0;
        self.set_toast("Duplicated layer");
    }

    fn delete_selected_layer(&mut self) {
        let Some(sel_id) = self.selected_layer_id else {
            return;
        };
        if let Some(pos) = self.project.layers.iter().position(|l| l.id == sel_id) {
            self.push_undo();
            let removed = self.project.layers.remove(pos);
            self.svg_cache.remove(&removed.id);
            self.selected_layer_id = if self.project.layers.is_empty() {
                None
            } else {
                let new_idx = pos.min(self.project.layers.len() - 1);
                Some(self.project.layers[new_idx].id)
            };
            self.selected_block_idx = 0;
            self.set_toast(format!("Deleted {}", removed.name));
        }
    }

    fn add_primitive_shape(&mut self, shape: PrimitiveShape) {
        self.push_undo();
        let id = self.next_layer_id();
        let layer = shape.into_layer(id);
        let tol = self.preview_quality.tessellation_tolerance();
        if let Some(src) = &layer.svg_source {
            if let Ok(mesh) = CachedSvgMesh::from_svg_str(src, tol) {
                self.svg_cache.insert(id, mesh);
            }
        }
        let name = layer.name.clone();
        self.project.layers.push(layer);
        self.selected_layer_id = Some(id);
        self.selected_block_idx = 0;
        self.set_toast(format!("Added {name}"));
    }

    fn unpack_selected_svg(&mut self) {
        let Some(sel_id) = self.selected_layer_id else {
            return;
        };
        let Some(pos) = self.project.layers.iter().position(|l| l.id == sel_id) else {
            return;
        };
        let parent = self.project.layers[pos].clone();
        if parent.svg_part_index.is_some() {
            self.set_toast("Layer is already an unpacked SVG part");
            return;
        }
        let Some(svg_src) = parent.svg_source.clone() else {
            return;
        };
        let Some(cached) = self.svg_cache.get(&parent.id).cloned() else {
            return;
        };
        if cached.parts.len() <= 1 {
            self.set_toast("SVG only has 1 shape");
            return;
        }

        self.push_undo();
        let stagger = parent
            .motion_blocks
            .first()
            .map(|b| b.stagger_sec)
            .unwrap_or(0.06);
        let base_easing = parent
            .motion_blocks
            .first()
            .map(|b| b.easing)
            .unwrap_or(Easing::Spring);
        let base_kind = parent
            .motion_blocks
            .first()
            .map(|b| b.kind)
            .unwrap_or(MotionKind::PopIn);

        let mut next_id = self.next_layer_id();
        let mut new_layers = Vec::with_capacity(cached.parts.len());
        for (idx, part) in cached.parts.iter().enumerate() {
            let start = (idx as f32 * stagger).min((self.project.duration_sec - 0.5).max(0.0));
            let layer = Layer {
                id: next_id,
                name: part.name.clone(),
                kind: LayerKind::VectorShape,
                visible: true,
                locked: false,
                instance_count: 1,
                x: parent.x,
                y: parent.y,
                scale: parent.scale,
                rotation_deg: parent.rotation_deg,
                opacity: parent.opacity,
                loop_motion: parent.loop_motion,
                motion_blocks: vec![MotionBlock {
                    label: "Enter".to_string(),
                    kind: base_kind,
                    start_sec: start,
                    duration_sec: 1.0,
                    easing: base_easing,
                    stagger_sec: stagger,
                }],
                svg_source: Some(svg_src.clone()),
                svg_part_index: Some(idx),
                parent_name: Some(parent.name.clone()),
            };
            self.svg_cache.insert(next_id, cached.clone());
            new_layers.push(layer);
            next_id += 1;
        }

        let count = new_layers.len();
        self.project.layers.remove(pos);
        self.svg_cache.remove(&parent.id);
        let first_new_id = new_layers[0].id;
        for (offset, nl) in new_layers.into_iter().enumerate() {
            self.project.layers.insert(pos + offset, nl);
        }
        self.selected_layer_id = Some(first_new_id);
        self.selected_block_idx = 0;
        self.set_toast(format!("Unpacked {} into {count} parts", parent.name));
    }

    fn open_export_dialog(&mut self) {
        self.export_width = self.project.width;
        self.export_height = self.project.height;
        self.export_fps = self.project.fps.min(60);
        self.show_export_modal = true;
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (space, home, del, new_f, open_f, imp_f, exp_f, undo, redo, save, dup) =
            ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Space),
                    i.key_pressed(egui::Key::Home),
                    i.key_pressed(egui::Key::Delete),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::N),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::O),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::I),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::E),
                    i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                    i.modifiers.ctrl
                        && (i.key_pressed(egui::Key::Y)
                            || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::S),
                    i.modifiers.ctrl && i.key_pressed(egui::Key::D),
                )
            });
        if space {
            self.is_playing = !self.is_playing;
        }
        if home {
            self.current_time_sec = 0.0;
        }
        if del {
            self.delete_selected_layer();
        }
        if new_f {
            self.new_project();
        }
        if open_f {
            self.open_dialog();
        }
        if imp_f {
            self.import_svg_dialog();
        }
        if exp_f {
            self.open_export_dialog();
        }
        if undo {
            self.do_undo();
        }
        if redo {
            self.do_redo();
        }
        if save {
            self.save_project(false);
        }
        if dup {
            self.duplicate_selected_layer();
        }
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

        if self.last_autosave.elapsed().as_secs() >= 60 {
            let autosave_path = std::env::temp_dir().join("monder_autosave.mond");
            let _ = self.project.save_atomic(&autosave_path);
            self.last_autosave = Instant::now();
        }
    }

    fn menu_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu_bar")
            .exact_height(26.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_DEEP)
                    .inner_margin(Margin::symmetric(8, 2))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("New Project            Ctrl+N").clicked() {
                            self.new_project();
                            ui.close_menu();
                        }
                        if ui.button("Open .mond...          Ctrl+O").clicked() {
                            self.open_dialog();
                            ui.close_menu();
                        }
                        if ui.button("Open Demo Scene").clicked() {
                            self.open_demo_scene();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Save                   Ctrl+S").clicked() {
                            self.save_project(false);
                            ui.close_menu();
                        }
                        if ui.button("Save As...").clicked() {
                            self.save_project(true);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Import SVG...          Ctrl+I").clicked() {
                            self.import_svg_dialog();
                            ui.close_menu();
                        }
                        if ui.button("Export Video...        Ctrl+E").clicked() {
                            self.open_export_dialog();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Quit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    ui.menu_button("Edit", |ui| {
                        if ui
                            .add_enabled(
                                self.history.can_undo(),
                                egui::Button::new("Undo                   Ctrl+Z"),
                            )
                            .clicked()
                        {
                            self.do_undo();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.history.can_redo(),
                                egui::Button::new("Redo                   Ctrl+Y"),
                            )
                            .clicked()
                        {
                            self.do_redo();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.selected_layer_id.is_some(),
                                egui::Button::new("Duplicate Layer        Ctrl+D"),
                            )
                            .clicked()
                        {
                            self.duplicate_selected_layer();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.selected_layer_id.is_some(),
                                egui::Button::new("Delete Layer           Del"),
                            )
                            .clicked()
                        {
                            self.delete_selected_layer();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Layer", |ui| {
                        for shape in PrimitiveShape::ALL {
                            if ui.button(format!("Add {}", shape.label())).clicked() {
                                self.add_primitive_shape(shape);
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Unpack SVG into Parts").clicked() {
                            self.unpack_selected_svg();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Timeline", |ui| {
                        let lbl = if self.is_playing {
                            "Pause                  Space"
                        } else {
                            "Play                   Space"
                        };
                        if ui.button(lbl).clicked() {
                            self.is_playing = !self.is_playing;
                            ui.close_menu();
                        }
                        if ui.button("Go to Start            Home").clicked() {
                            self.current_time_sec = 0.0;
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.label(
                            egui::RichText::new("Duration")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                        for secs in [4.0, 5.0, 8.0, 12.0, 20.0] {
                            if ui
                                .selectable_label(
                                    (self.project.duration_sec - secs).abs() < 0.01,
                                    format!("{secs:.0} seconds"),
                                )
                                .clicked()
                            {
                                self.project.duration_sec = secs;
                                ui.close_menu();
                            }
                        }
                    });

                    ui.menu_button("View", |ui| {
                        let prev_q = self.preview_quality;
                        if ui
                            .selectable_value(
                                &mut self.preview_quality,
                                PreviewQuality::Full,
                                "Preview: Full",
                            )
                            .clicked()
                        {
                            ui.close_menu();
                        }
                        if ui
                            .selectable_value(
                                &mut self.preview_quality,
                                PreviewQuality::Half,
                                "Preview: Half (Fast)",
                            )
                            .clicked()
                        {
                            ui.close_menu();
                        }
                        if self.preview_quality != prev_q {
                            self.rebuild_svg_cache();
                        }
                        ui.separator();
                        for (label, w, h) in [
                            ("16:9 1080p (1920x1080)", 1920, 1080),
                            ("9:16 Vertical (1080x1920)", 1080, 1920),
                            ("1:1 Square (1080x1080)", 1080, 1080),
                            ("720p Fast (1280x720)", 1280, 720),
                        ] {
                            if ui.button(label).clicked() {
                                self.project.width = w;
                                self.project.height = h;
                                ui.close_menu();
                            }
                        }
                    });

                    ui.menu_button("Help", |ui| {
                        if ui.button("Keyboard Shortcuts").clicked() {
                            self.show_shortcuts_modal = true;
                            ui.close_menu();
                        }
                        if ui.button("About Monder").clicked() {
                            self.show_about_modal = true;
                            ui.close_menu();
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}.mond", self.project.name))
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });
            });
    }

    fn tool_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("tool_bar")
            .exact_height(40.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::symmetric(12, 4))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new("M")
                            .strong()
                            .size(16.0)
                            .color(theme::TEAL),
                    );
                    ui.label(
                        egui::RichText::new("Monder")
                            .strong()
                            .size(14.0)
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.separator();

                    if ui
                        .button("New")
                        .on_hover_text("New blank project (Ctrl+N)")
                        .clicked()
                    {
                        self.new_project();
                    }
                    if ui
                        .button("Open")
                        .on_hover_text("Open .mond (Ctrl+O)")
                        .clicked()
                    {
                        self.open_dialog();
                    }
                    if ui
                        .button("Save")
                        .on_hover_text("Save .mond (Ctrl+S)")
                        .clicked()
                    {
                        self.save_project(false);
                    }
                    if ui
                        .button("Import SVG")
                        .on_hover_text("Import SVG file (Ctrl+I)")
                        .clicked()
                    {
                        self.import_svg_dialog();
                    }

                    ui.menu_button("+ Shape", |ui| {
                        for shape in PrimitiveShape::ALL {
                            if ui.button(shape.label()).clicked() {
                                self.add_primitive_shape(shape);
                                ui.close_menu();
                            }
                        }
                    });

                    ui.separator();

                    let play_label = if self.is_playing { "Pause" } else { "Play" };
                    if ui.button(play_label).on_hover_text("Space").clicked() {
                        self.is_playing = !self.is_playing;
                    }
                    if ui
                        .button("|<")
                        .on_hover_text("Go to start (Home)")
                        .clicked()
                    {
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
                            self.open_export_dialog();
                        }
                    });
                });
            });
    }

    fn info_modals(&mut self, ctx: &egui::Context) {
        if self.show_about_modal {
            let mut open = self.show_about_modal;
            egui::Window::new("About Monder")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("Monder v1.1.0").strong().size(16.0));
                    ui.label("Lightweight pure-Rust 2D vector animation app (OpenGL 3.3).");
                    ui.label(
                        egui::RichText::new("License: Apache-2.0  |  github.com/mkak1/monder")
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                });
            self.show_about_modal = open;
        }
        if self.show_shortcuts_modal {
            let mut open = self.show_shortcuts_modal;
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    for (k, d) in [
                        ("Ctrl+N", "New blank project"),
                        ("Ctrl+O", "Open .mond project"),
                        ("Ctrl+S", "Save .mond project"),
                        ("Ctrl+I", "Import SVG"),
                        ("Ctrl+E", "Export video / PNG sequence"),
                        ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
                        ("Ctrl+D", "Duplicate selected layer"),
                        ("Delete", "Delete selected layer"),
                        ("Space", "Play / Pause"),
                        ("Home", "Go to 00:00"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{k:16}"))
                                    .monospace()
                                    .color(theme::TEAL),
                            );
                            ui.label(d);
                        });
                    }
                });
            self.show_shortcuts_modal = open;
        }
    }

    fn export_modal(&mut self, ctx: &egui::Context) {
        if !self.show_export_modal {
            return;
        }
        let mut open = self.show_export_modal;
        egui::Window::new("Export Video")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(340.0);
                ui.label(
                    egui::RichText::new("Format")
                        .color(theme::TEXT_MUTED)
                        .size(12.0),
                );
                egui::ComboBox::from_id_salt("export_format_combo")
                    .selected_text(self.export_format.label())
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for fmt in ExportFormat::ALL {
                            ui.selectable_value(&mut self.export_format, fmt, fmt.label());
                        }
                    });

                ui.add_space(6.0);
                let ff_note = if self.has_ffmpeg {
                    "FFmpeg detected: MP4 & WebM ready."
                } else {
                    "FFmpeg not found: use PNG Sequence (built-in) or install FFmpeg."
                };
                ui.label(egui::RichText::new(ff_note).size(11.0).color(theme::TEAL));

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Resolution:");
                    ui.add(egui::DragValue::new(&mut self.export_width).range(320..=3840));
                    ui.label("x");
                    ui.add(egui::DragValue::new(&mut self.export_height).range(320..=3840));
                });
                ui.horizontal(|ui| {
                    ui.label("FPS:");
                    ui.selectable_value(&mut self.export_fps, 24, "24");
                    ui.selectable_value(&mut self.export_fps, 30, "30");
                    ui.selectable_value(&mut self.export_fps, 60, "60");
                });
                if self.export_format == ExportFormat::PngSequence {
                    ui.checkbox(&mut self.export_transparent, "Transparent background");
                }

                ui.add_space(12.0);
                let total_frames =
                    (self.project.duration_sec.max(0.1) * self.export_fps as f32).round() as u64;
                ui.label(
                    egui::RichText::new(format!(
                        "Will render {total_frames} frames deterministically."
                    ))
                    .size(11.0)
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new("Start Export")
                            .strong()
                            .color(theme::BG_DEEP),
                    )
                    .fill(theme::TEAL);
                    if ui.add(btn).clicked() {
                        let picked = match self.export_format {
                            ExportFormat::PngSequence => rfd::FileDialog::new().pick_folder(),
                            ExportFormat::Mp4 | ExportFormat::WebM => rfd::FileDialog::new()
                                .set_file_name(format!(
                                    "{}.{}",
                                    self.project.name,
                                    self.export_format.extension()
                                ))
                                .save_file(),
                        };
                        if let Some(output_path) = picked {
                            let opts = ExportOptions {
                                width: self.export_width,
                                height: self.export_height,
                                fps: self.export_fps,
                                format: self.export_format,
                                output_path,
                                transparent_bg: self.export_transparent,
                            };
                            match export_project(&self.project, &self.svg_cache, &opts) {
                                Ok(msg) => {
                                    self.set_toast(msg);
                                    self.show_export_modal = false;
                                }
                                Err(err) => {
                                    self.set_toast(format!("Export failed: {err}"));
                                }
                            }
                        }
                    }
                    if ui.button("Close").clicked() {
                        self.show_export_modal = false;
                    }
                });
            });
        if !open {
            self.show_export_modal = false;
        }
    }

    fn layers_panel(&mut self, ctx: &egui::Context) {
        let mut do_unpack = false;
        let mut do_delete = false;
        let mut do_duplicate = false;

        egui::SidePanel::left("layers_panel")
            .resizable(true)
            .default_width(235.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Layers")
                            .strong()
                            .size(13.0)
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.selected_layer_id.is_some(),
                                egui::Button::new("Del").small(),
                            )
                            .clicked()
                        {
                            do_delete = true;
                        }
                        if ui
                            .add_enabled(
                                self.selected_layer_id.is_some(),
                                egui::Button::new("Dup").small(),
                            )
                            .clicked()
                        {
                            do_duplicate = true;
                        }
                        let can_unpack = self
                            .selected_layer_id
                            .and_then(|id| self.project.layers.iter().find(|l| l.id == id))
                            .and_then(|l| {
                                if l.svg_part_index.is_some() {
                                    return None;
                                }
                                self.svg_cache.get(&l.id).map(|m| m.parts.len() > 1)
                            })
                            .unwrap_or(false);
                        if can_unpack && ui.small_button("Unpack").clicked() {
                            do_unpack = true;
                        }
                    });
                });

                ui.add_space(8.0);

                if self.project.layers.is_empty() {
                    ui.label(
                        egui::RichText::new("No layers yet.")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.label(
                        egui::RichText::new("Use Import SVG or + Shape.")
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                    return;
                }

                ScrollArea::vertical()
                    .id_salt("layers_scroll")
                    .show(ui, |ui| {
                        for layer in &mut self.project.layers {
                            ui.horizontal(|ui| {
                                if layer.svg_part_index.is_some() {
                                    ui.add_space(14.0);
                                }
                                let selected = self.selected_layer_id == Some(layer.id);
                                let name = if layer.instance_count > 1 {
                                    format!("{} ({}x)", layer.name, layer.instance_count)
                                } else {
                                    layer.name.clone()
                                };
                                let text_color = if selected {
                                    theme::TEAL
                                } else if layer.visible {
                                    theme::TEXT_PRIMARY
                                } else {
                                    theme::TEXT_MUTED
                                };
                                if ui
                                    .selectable_label(
                                        selected,
                                        egui::RichText::new(name).color(text_color),
                                    )
                                    .clicked()
                                {
                                    self.selected_layer_id = Some(layer.id);
                                    self.selected_block_idx = 0;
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
                    });
            });

        if do_unpack {
            self.unpack_selected_svg();
        }
        if do_duplicate {
            self.duplicate_selected_layer();
        }
        if do_delete {
            self.delete_selected_layer();
        }
    }

    fn inspector_panel(&mut self, ctx: &egui::Context) {
        let dur = self.project.duration_sec;
        egui::SidePanel::right("inspector_panel")
            .resizable(true)
            .default_width(255.0)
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
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Canvas BG")
                            .color(theme::TEXT_MUTED)
                            .size(12.0),
                    );
                    ui.color_edit_button_srgb(&mut self.project.background_rgb);
                });
                ui.add_space(6.0);

                let Some(sel_id) = self.selected_layer_id else {
                    ui.label(
                        egui::RichText::new("Select or add a layer to edit its properties.")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                    return;
                };
                let Some(layer) = self.project.layers.iter_mut().find(|l| l.id == sel_id) else {
                    return;
                };

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Name")
                            .color(theme::TEXT_MUTED)
                            .size(12.0),
                    );
                    ui.text_edit_singleline(&mut layer.name);
                });
                ui.add_space(6.0);

                ui.label(
                    egui::RichText::new("Transform")
                        .color(theme::TEXT_MUTED)
                        .size(12.0),
                );
                ui.add(egui::Slider::new(&mut layer.x, -960.0..=1200.0).text("X"));
                ui.add(egui::Slider::new(&mut layer.y, -540.0..=800.0).text("Y"));
                ui.add(egui::Slider::new(&mut layer.scale, 0.1..=4.0).text("Scale"));
                ui.add(egui::Slider::new(&mut layer.rotation_deg, -180.0..=180.0).text("Angle"));
                ui.add(egui::Slider::new(&mut layer.opacity, 0.0..=1.0).text("Opacity"));

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Motion Pills")
                            .color(theme::TEXT_MUTED)
                            .size(12.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("- Pill").clicked() && layer.motion_blocks.len() > 1 {
                            let idx = self.selected_block_idx.min(layer.motion_blocks.len() - 1);
                            layer.motion_blocks.remove(idx);
                            self.selected_block_idx =
                                self.selected_block_idx.min(layer.motion_blocks.len() - 1);
                        }
                        if ui.small_button("+ Pill").clicked() {
                            let start = layer
                                .motion_blocks
                                .last()
                                .map(|b| b.end_sec())
                                .unwrap_or(0.0)
                                .min((dur - 0.5).max(0.0));
                            layer.motion_blocks.push(MotionBlock {
                                label: "Hold".to_string(),
                                kind: MotionKind::Float,
                                start_sec: start,
                                duration_sec: 1.0_f32.min((dur - start).max(0.2)),
                                easing: Easing::Silky,
                                stagger_sec: 0.0,
                            });
                            self.selected_block_idx = layer.motion_blocks.len() - 1;
                        }
                    });
                });

                ui.add_space(4.0);
                let block_idx = self
                    .selected_block_idx
                    .min(layer.motion_blocks.len().saturating_sub(1));

                if let Some(block) = layer.motion_blocks.get_mut(block_idx) {
                    egui::Grid::new("motion_pills_grid")
                        .num_columns(3)
                        .spacing([6.0, 6.0])
                        .show(ui, |ui| {
                            for (i, kind) in MotionKind::ALL.iter().enumerate() {
                                let active = block.kind == *kind;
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
                                    block.kind = *kind;
                                }
                                if (i + 1) % 3 == 0 {
                                    ui.end_row();
                                }
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Easing")
                            .color(theme::TEXT_MUTED)
                            .size(12.0),
                    );
                    egui::ComboBox::from_id_salt("easing_combo")
                        .selected_text(block.easing.label())
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for easing in Easing::ALL {
                                ui.selectable_value(&mut block.easing, easing, easing.label());
                            }
                        });

                    ui.add_space(6.0);
                    ui.add(egui::Slider::new(&mut block.stagger_sec, 0.0..=0.5).text("Stagger"));
                }

                ui.add_space(8.0);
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
                    let cached_tris: usize =
                        self.svg_cache.values().map(|m| m.total_triangles()).sum();
                    let text = format!(
                        "{:.0} FPS  |  {}  |  {} objects  |  SVG tris: {}  |  {}x{}  |  {} FPS proj",
                        self.stats.fps,
                        self.stats.backend_label,
                        self.project.total_objects(),
                        cached_tris,
                        self.project.width,
                        self.project.height,
                        self.project.fps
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

        egui::TopBottomPanel::bottom("timeline_panel")
            .resizable(true)
            .default_height(195.0)
            .min_height(115.0)
            .max_height(420.0)
            .frame(
                Frame::new()
                    .fill(theme::BG_PANEL)
                    .inner_margin(Margin::same(10))
                    .stroke(Stroke::new(1.0, theme::BORDER)),
            )
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Timeline")
                        .strong()
                        .size(13.0)
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(4.0);

                let dur = self.project.duration_sec.max(1.0);
                let avail_w = ui.available_width();
                let label_w = 155.0;
                let track_w = (avail_w - label_w - 22.0).max(200.0);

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

                let mut bottom_y = ruler_rect.bottom();
                if ctx.input(|i| i.pointer.any_released()) {
                    self.pill_drag_mode = None;
                }

                ScrollArea::vertical()
                    .id_salt("timeline_tracks_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let track_clip = ui.clip_rect();
                        for layer in &mut self.project.layers {
                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(avail_w - 8.0, 26.0),
                                Sense::click(),
                            );
                            bottom_y = row_rect.bottom().min(track_clip.bottom());

                            if row_resp.clicked() {
                                self.selected_layer_id = Some(layer.id);
                                self.selected_block_idx = 0;
                            }

                            let row_painter = ui.painter();
                            let is_sel_layer = self.selected_layer_id == Some(layer.id);
                            let title_color = if is_sel_layer {
                                theme::TEAL
                            } else if layer.visible {
                                theme::TEXT_PRIMARY
                            } else {
                                theme::TEXT_MUTED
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
                                Pos2::new(
                                    row_rect.left() + label_w + track_w,
                                    row_rect.bottom() - 3.0,
                                ),
                            );
                            row_painter.rect_filled(
                                track_rect,
                                CornerRadius::same(4),
                                theme::BG_DEEP,
                            );

                            for (bi, block) in layer.motion_blocks.iter_mut().enumerate() {
                                let x0 = track_rect.left() + (block.start_sec / dur) * track_w;
                                let x1 = track_rect.left() + (block.end_sec() / dur) * track_w;
                                let pill = Rect::from_min_max(
                                    Pos2::new(x0, track_rect.top() + 2.0),
                                    Pos2::new(x1.max(x0 + 20.0), track_rect.bottom() - 2.0),
                                );

                                let pill_resp = ui.interact(
                                    pill,
                                    egui::Id::new(("pill", layer.id, bi)),
                                    Sense::click_and_drag(),
                                );
                                if pill_resp.clicked() || pill_resp.drag_started() {
                                    self.selected_layer_id = Some(layer.id);
                                    self.selected_block_idx = bi;
                                    if let Some(p) = pill_resp.interact_pointer_pos() {
                                        let mode = if (pill.right() - p.x) < 10.0 {
                                            PillDragMode::ResizeEnd
                                        } else {
                                            PillDragMode::Move
                                        };
                                        self.pill_drag_mode = Some((layer.id, bi, mode));
                                    }
                                }
                                if pill_resp.dragged() {
                                    let dt_sec = (pill_resp.drag_delta().x / track_w) * dur;
                                    if let Some((lid, idx, mode)) = self.pill_drag_mode {
                                        if lid == layer.id && idx == bi {
                                            match mode {
                                                PillDragMode::Move => {
                                                    let max_start =
                                                        (dur - block.duration_sec).max(0.0);
                                                    block.start_sec = (block.start_sec + dt_sec)
                                                        .clamp(0.0, max_start);
                                                }
                                                PillDragMode::ResizeEnd => {
                                                    let max_dur = (dur - block.start_sec).max(0.15);
                                                    block.duration_sec = (block.duration_sec
                                                        + dt_sec)
                                                        .clamp(0.15, max_dur);
                                                }
                                            }
                                        }
                                    }
                                }

                                let color = if block.label == "Hold" {
                                    theme::CORAL
                                } else {
                                    theme::TEAL
                                };
                                row_painter.rect_filled(pill, CornerRadius::same(6), color);
                                if is_sel_layer && self.selected_block_idx == bi {
                                    row_painter.rect_stroke(
                                        pill,
                                        CornerRadius::same(6),
                                        Stroke::new(1.5, Color32::WHITE),
                                        StrokeKind::Outside,
                                    );
                                }
                                row_painter.text(
                                    Pos2::new(pill.left() + 8.0, pill.center().y),
                                    Align2::LEFT_CENTER,
                                    &block.label,
                                    FontId::proportional(11.0),
                                    theme::BG_DEEP,
                                );
                            }
                        }
                    });

                let px =
                    ruler_rect.left() + (self.current_time_sec / dur).clamp(0.0, 1.0) * track_w;
                let head_painter = ui.painter();
                head_painter.line_segment(
                    [
                        Pos2::new(px, ruler_rect.bottom() - 2.0),
                        Pos2::new(px, bottom_y.max(ruler_rect.bottom()) + 2.0),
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
        let is_demo = self.is_demo_project();
        self.hit_boxes.clear();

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

                let (rect, canvas_resp) = ui.allocate_centered_rect(Vec2::new(w, h));
                let painter = ui.painter_at(rect);

                let bg = Color32::from_rgb(
                    self.project.background_rgb[0],
                    self.project.background_rgb[1],
                    self.project.background_rgb[2],
                );
                painter.rect_filled(rect, CornerRadius::same(6), bg);

                // Subtle empty-state guide on blank new project
                if self.project.layers.is_empty() {
                    painter.text(
                        rect.center() - Vec2::new(0.0, 10.0),
                        Align2::CENTER_CENTER,
                        "Empty Canvas",
                        FontId::proportional(18.0),
                        theme::TEXT_MUTED,
                    );
                    painter.text(
                        rect.center() + Vec2::new(0.0, 14.0),
                        Align2::CENTER_CENTER,
                        "Click Import SVG, + Shape, or File -> Open Demo Scene",
                        FontId::proportional(12.0),
                        Color32::from_rgb(0x6B, 0x72, 0x80),
                    );
                }

                if is_demo {
                    if let Some(stars_eval) = evaluated.layers.iter().find(|l| l.id == 4) {
                        let star_pulse = stars_eval.opacity;
                        for (i, &(sx, sy, r)) in self.star_positions.iter().enumerate() {
                            let flicker =
                                0.45 + 0.55 * ((self.current_time_sec * 3.0 + i as f32).sin());
                            let alpha = (flicker * star_pulse * 210.0) as u8;
                            let pos = Pos2::new(rect.left() + sx * w, rect.top() + sy * h);
                            painter.circle_filled(
                                pos,
                                r,
                                Color32::from_rgba_unmultiplied(235, 246, 255, alpha),
                            );
                        }
                    }

                    if evaluated.layers.iter().any(|l| l.id == 3) {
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
                                .map(|&(px, py)| {
                                    Pos2::new(rect.left() + w * px, rect.top() + h * py)
                                })
                                .collect();
                            painter.add(egui::Shape::convex_polygon(
                                screen_pts,
                                color,
                                Stroke::NONE,
                            ));
                        }
                    }

                    if let Some(rocket_eval) = evaluated.layers.iter().find(|l| l.id == 1) {
                        let t = (self.current_time_sec / self.project.duration_sec).clamp(0.0, 1.0);
                        let rx_off = rocket_eval.x - 420.0;
                        let ry_off = rocket_eval.y - 312.0;
                        let r_scale = rocket_eval.scale;

                        let rc = Pos2::new(
                            rect.left() + w * (0.16 + 0.68 * t) + rx_off * 0.25,
                            rect.top()
                                + h * (0.64 - 0.30 * (t * std::f32::consts::PI).sin())
                                + ry_off * 0.25,
                        );
                        let rsz = 26.0 * r_scale;
                        let sel_rect = Rect::from_center_size(rc, Vec2::splat(rsz * 2.5));
                        self.hit_boxes.push((1, sel_rect));

                        if self.selected_layer_id == Some(1) {
                            painter.rect_stroke(
                                sel_rect,
                                CornerRadius::same(2),
                                Stroke::new(1.5, theme::TEAL),
                                StrokeKind::Outside,
                            );
                        }

                        let tail = Pos2::new(rc.x - rsz * 0.7, rc.y + rsz * 0.55);
                        painter.circle_filled(
                            tail,
                            rsz * 0.38,
                            Color32::from_rgba_unmultiplied(0x2D, 0xD4, 0xBF, 110),
                        );
                        painter.circle_filled(tail, rsz * 0.2, theme::TEAL);

                        let nose = Pos2::new(rc.x + rsz * 0.9, rc.y - rsz * 0.6);
                        let left_wing = Pos2::new(rc.x - rsz * 0.7, rc.y + rsz * 0.1);
                        let right_wing = Pos2::new(rc.x - rsz * 0.2, rc.y + rsz * 0.8);
                        painter.add(egui::Shape::convex_polygon(
                            vec![nose, left_wing, right_wing],
                            Color32::from_rgb(245, 245, 248),
                            Stroke::new(1.5, theme::CORAL),
                        ));
                        painter.circle_filled(rc, rsz * 0.22, Color32::from_rgb(56, 130, 165));
                    }
                }

                // Render imported SVGs, shapes & unpacked parts
                for eval in &evaluated.layers {
                    let Some(layer) = self.project.layers.iter().find(|l| l.id == eval.id) else {
                        continue;
                    };
                    let Some(cached) = self.svg_cache.get(&eval.id) else {
                        continue;
                    };
                    if eval.opacity <= 0.01 {
                        continue;
                    }

                    let fit_scale = ((w * 0.55) / cached.width).min((h * 0.55) / cached.height);
                    let final_scale = fit_scale * eval.scale;
                    let cx = rect.center().x + eval.x * 0.5;
                    let cy = rect.center().y + eval.y * 0.5;
                    let (sin_r, cos_r) = eval.rotation_deg.to_radians().sin_cos();

                    let mut mesh = Mesh::default();
                    let mut min_sx = f32::INFINITY;
                    let mut min_sy = f32::INFINITY;
                    let mut max_sx = f32::NEG_INFINITY;
                    let mut max_sy = f32::NEG_INFINITY;

                    let part_slice: Vec<_> = match layer.svg_part_index {
                        Some(idx) => cached.parts.get(idx).into_iter().collect(),
                        None => cached.parts.iter().collect(),
                    };

                    for part in part_slice {
                        let draw_count = if eval.pulse > 0.001 && eval.pulse < 0.999 {
                            ((part.triangles.len() as f32 * eval.pulse).ceil() as usize)
                                .min(part.triangles.len())
                        } else {
                            part.triangles.len()
                        };
                        for tri in &part.triangles[..draw_count] {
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
                                let sx = cx + lx * cos_r - ly * sin_r;
                                let sy = cy + lx * sin_r + ly * cos_r;
                                min_sx = min_sx.min(sx);
                                min_sy = min_sy.min(sy);
                                max_sx = max_sx.max(sx);
                                max_sy = max_sy.max(sy);
                                mesh.vertices.push(Vertex {
                                    pos: Pos2::new(sx, sy),
                                    uv: Pos2::ZERO,
                                    color: col,
                                });
                            }
                            mesh.indices.extend_from_slice(&[base, base + 1, base + 2]);
                        }
                    }

                    if !mesh.vertices.is_empty() {
                        painter.add(egui::Shape::mesh(mesh));
                        let bbox = Rect::from_min_max(
                            Pos2::new(min_sx, min_sy),
                            Pos2::new(max_sx, max_sy),
                        );
                        self.hit_boxes.push((eval.id, bbox));
                        if self.selected_layer_id == Some(eval.id) {
                            painter.rect_stroke(
                                bbox,
                                CornerRadius::same(2),
                                Stroke::new(1.5, theme::TEAL),
                                StrokeKind::Outside,
                            );
                        }
                    }
                }

                // Canvas click-to-select & drag-to-move
                if canvas_resp.clicked() || canvas_resp.drag_started() {
                    if let Some(pos) = canvas_resp.interact_pointer_pos() {
                        let picked = self
                            .hit_boxes
                            .iter()
                            .rev()
                            .find(|(_, r)| r.contains(pos))
                            .map(|(id, _)| *id);
                        if let Some(id) = picked {
                            if canvas_resp.drag_started() {
                                self.push_undo();
                            }
                            self.selected_layer_id = Some(id);
                            self.selected_block_idx = 0;
                            self.canvas_drag_layer = Some(id);
                        } else if canvas_resp.clicked() {
                            self.selected_layer_id = None;
                        }
                    }
                }
                if canvas_resp.dragged() {
                    if let Some(id) = self.canvas_drag_layer {
                        let delta = canvas_resp.drag_delta();
                        if let Some(layer) = self.project.layers.iter_mut().find(|l| l.id == id) {
                            let mult = if id == 1 && is_demo { 4.0 } else { 2.0 };
                            layer.x += delta.x * mult;
                            layer.y += delta.y * mult;
                        }
                    }
                }
                if canvas_resp.drag_stopped() {
                    self.canvas_drag_layer = None;
                }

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
        let resp = self.allocate_rect(rect, Sense::click_and_drag());
        (rect, resp)
    }
}

impl eframe::App for MonderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.tick_playback(ctx);
        self.menu_bar(ctx);
        self.tool_bar(ctx);
        self.layers_panel(ctx);
        self.inspector_panel(ctx);
        self.timeline_and_status(ctx);
        self.canvas_viewport(ctx);
        self.export_modal(ctx);
        self.info_modals(ctx);
    }
}
