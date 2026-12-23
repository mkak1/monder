//! Deterministic frame-by-frame exporter for Monder.
//! Supports pure-Rust PNG sequences (zero external tools) and direct FFmpeg stdin piping
//! for MP4 (H.264) and WebM (VP9) with near-zero RAM usage.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use monder_core::{evaluate_frame, Project};

use crate::svg_cache::CachedSvgMesh;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Mp4,
    WebM,
    PngSequence,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 3] = [
        ExportFormat::Mp4,
        ExportFormat::WebM,
        ExportFormat::PngSequence,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Mp4 => "MP4 (H.264 via FFmpeg)",
            ExportFormat::WebM => "WebM (VP9 via FFmpeg)",
            ExportFormat::PngSequence => "PNG Sequence (Built-in)",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Mp4 => "mp4",
            ExportFormat::WebM => "webm",
            ExportFormat::PngSequence => "png",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub format: ExportFormat,
    pub output_path: PathBuf,
    pub transparent_bg: bool,
}

pub fn ffmpeg_available() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Renders the entire project deterministically into either a PNG sequence folder
/// or directly into FFmpeg stdin to produce an MP4/WebM file.
pub fn export_project(
    project: &Project,
    svg_cache: &HashMap<u64, CachedSvgMesh>,
    opts: &ExportOptions,
) -> Result<String, String> {
    let w = opts.width.max(16);
    let h = opts.height.max(16);
    let fps = opts.fps.max(1);
    let total_frames = (project.duration_sec.max(0.1) * fps as f32).round() as u64;

    // Single reusable RGBA frame buffer keeps RAM footprint tiny!
    let mut fb = vec![0u8; (w as usize) * (h as usize) * 4];

    match opts.format {
        ExportFormat::PngSequence => {
            let dir = &opts.output_path;
            fs::create_dir_all(dir).map_err(|e| format!("Failed to create folder: {e}"))?;
            for frame_idx in 0..total_frames {
                render_frame_rgba(
                    project,
                    svg_cache,
                    frame_idx,
                    fps,
                    w,
                    h,
                    opts.transparent_bg,
                    &mut fb,
                );
                let frame_path = dir.join(format!("frame_{frame_idx:05}.png"));
                write_png(&frame_path, w, h, &fb)?;
            }
            Ok(format!("Exported {total_frames} PNG frames"))
        }
        ExportFormat::Mp4 | ExportFormat::WebM => {
            if !ffmpeg_available() {
                return Err(
                    "FFmpeg not found on PATH. Install FFmpeg or choose PNG Sequence.".into(),
                );
            }
            let size_arg = format!("{w}x{h}");
            let fps_arg = fps.to_string();
            let mut cmd = Command::new("ffmpeg");
            cmd.args([
                "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size_arg, "-r", &fps_arg, "-i",
                "-",
            ]);
            if opts.format == ExportFormat::Mp4 {
                cmd.args([
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    "-movflags",
                    "+faststart",
                ]);
            } else {
                cmd.args(["-c:v", "libvpx-vp9", "-pix_fmt", "yuv420p", "-b:v", "2M"]);
            }
            cmd.arg(&opts.output_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null());

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Failed to launch FFmpeg: {e}"))?;
            {
                let stdin = child
                    .stdin
                    .as_mut()
                    .ok_or_else(|| "Failed to open FFmpeg stdin".to_string())?;
                for frame_idx in 0..total_frames {
                    render_frame_rgba(project, svg_cache, frame_idx, fps, w, h, false, &mut fb);
                    stdin
                        .write_all(&fb)
                        .map_err(|e| format!("FFmpeg pipe error at frame {frame_idx}: {e}"))?;
                }
            }
            let status = child
                .wait()
                .map_err(|e| format!("FFmpeg wait failed: {e}"))?;
            if !status.success() {
                return Err(format!("FFmpeg exited with status {status}"));
            }
            Ok(format!("Exported {total_frames} frames via FFmpeg"))
        }
    }
}

fn write_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Create PNG failed: {e}"))?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("PNG header failed: {e}"))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("PNG write failed: {e}"))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_frame_rgba(
    project: &Project,
    svg_cache: &HashMap<u64, CachedSvgMesh>,
    frame_idx: u64,
    fps: u32,
    w: u32,
    h: u32,
    transparent_bg: bool,
    fb: &mut [u8],
) {
    // Clear framebuffer
    let bg = if transparent_bg {
        [0u8, 0, 0, 0]
    } else {
        [
            project.background_rgb[0],
            project.background_rgb[1],
            project.background_rgb[2],
            255,
        ]
    };
    for px in fb.chunks_exact_mut(4) {
        px.copy_from_slice(&bg);
    }

    let mut tmp_proj = project.clone();
    tmp_proj.fps = fps;
    let evaluated = evaluate_frame(&tmp_proj, frame_idx);
    let wf = w as f32;
    let hf = h as f32;

    // Render SVG layers & unpacked parts
    for eval in &evaluated.layers {
        let Some(layer) = project.layers.iter().find(|l| l.id == eval.id) else {
            continue;
        };
        let Some(cached) = svg_cache.get(&eval.id) else {
            continue;
        };
        if eval.opacity <= 0.01 {
            continue;
        }

        let fit_scale = ((wf * 0.55) / cached.width).min((hf * 0.55) / cached.height);
        let final_scale = fit_scale * eval.scale;
        let cx = wf * 0.5 + eval.x * (wf / 1920.0);
        let cy = hf * 0.5 + eval.y * (hf / 1080.0);
        let (sin_r, cos_r) = eval.rotation_deg.to_radians().sin_cos();

        let parts: Vec<_> = match layer.svg_part_index {
            Some(idx) => cached.parts.get(idx).into_iter().collect(),
            None => cached.parts.iter().collect(),
        };
        for part in parts {
            let draw_count = if eval.pulse > 0.001 && eval.pulse < 0.999 {
                ((part.triangles.len() as f32 * eval.pulse).ceil() as usize)
                    .min(part.triangles.len())
            } else {
                part.triangles.len()
            };
            for tri in &part.triangles[..draw_count] {
                let mut pts = [[0.0f32; 2]; 3];
                for (k, &[vx, vy]) in tri.vertices.iter().enumerate() {
                    let lx = (vx - cached.width * 0.5) * final_scale;
                    let ly = (vy - cached.height * 0.5) * final_scale;
                    pts[k] = [cx + lx * cos_r - ly * sin_r, cy + lx * sin_r + ly * cos_r];
                }
                let a = (tri.color[3] as f32 * eval.opacity).clamp(0.0, 255.0) as u8;
                rasterize_triangle(fb, w, h, pts, [tri.color[0], tri.color[1], tri.color[2], a]);
            }
        }
    }
}

fn rasterize_triangle(fb: &mut [u8], w: u32, h: u32, pts: [[f32; 2]; 3], color: [u8; 4]) {
    if color[3] == 0 {
        return;
    }
    let min_x = pts[0][0].min(pts[1][0]).min(pts[2][0]).floor().max(0.0) as i32;
    let max_x = pts[0][0]
        .max(pts[1][0])
        .max(pts[2][0])
        .ceil()
        .min((w - 1) as f32) as i32;
    let min_y = pts[0][1].min(pts[1][1]).min(pts[2][1]).floor().max(0.0) as i32;
    let max_y = pts[0][1]
        .max(pts[1][1])
        .max(pts[2][1])
        .ceil()
        .min((h - 1) as f32) as i32;

    let area = edge(pts[0], pts[1], pts[2]);
    if area.abs() < 1e-4 {
        return;
    }
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    let sa = color[3] as f32 / 255.0;
    let inv_sa = 1.0 - sa;

    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let p = [px, py];
            let w0 = edge(pts[1], pts[2], p) * sign;
            let w1 = edge(pts[2], pts[0], p) * sign;
            let w2 = edge(pts[0], pts[1], p) * sign;
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let idx = ((y as usize) * (w as usize) + (x as usize)) * 4;
                fb[idx] = (color[0] as f32 * sa + fb[idx] as f32 * inv_sa) as u8;
                fb[idx + 1] = (color[1] as f32 * sa + fb[idx + 1] as f32 * inv_sa) as u8;
                fb[idx + 2] = (color[2] as f32 * sa + fb[idx + 2] as f32 * inv_sa) as u8;
                fb[idx + 3] =
                    (255.0 * (sa + (fb[idx + 3] as f32 / 255.0) * inv_sa)).min(255.0) as u8;
            }
        }
    }
}

#[inline]
fn edge(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0])
}
