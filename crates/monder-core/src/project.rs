use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::MonderError;
use crate::limits::Limits;
use crate::motion::{Easing, MotionBlock, MotionKind};

pub const SCHEMA_VERSION: u32 = 1;

fn default_bg_rgb() -> [u8; 3] {
    [0x1A, 0x1D, 0x24]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    SvgGroup,
    VectorShape,
    Cloner,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub kind: LayerKind,
    pub visible: bool,
    pub locked: bool,
    pub instance_count: u32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation_deg: f32,
    pub opacity: f32,
    pub loop_motion: bool,
    pub motion_blocks: Vec<MotionBlock>,
    #[serde(default)]
    pub svg_source: Option<String>,
    #[serde(default)]
    pub svg_part_index: Option<usize>,
    #[serde(default)]
    pub parent_name: Option<String>,
}

/// Self-contained `.mond` project document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_sec: f32,
    #[serde(default = "default_bg_rgb")]
    pub background_rgb: [u8; 3],
    pub layers: Vec<Layer>,
}

impl Project {
    pub fn total_objects(&self) -> u64 {
        self.layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| u64::from(l.instance_count.max(1)))
            .sum()
    }

    pub fn total_frames(&self) -> u64 {
        (self.duration_sec * self.fps as f32).round().max(1.0) as u64
    }

    /// Clean empty project opened by default on launch or `File -> New`.
    pub fn new_blank() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: "Untitled".to_string(),
            width: 1920,
            height: 1080,
            fps: 30,
            duration_sec: 5.0,
            background_rgb: default_bg_rgb(),
            layers: Vec::new(),
        }
    }

    /// Optional sample scene accessible from `File -> Open Demo Scene`.
    pub fn demo_scene() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: "Hero_Scene".to_string(),
            width: 1920,
            height: 1080,
            fps: 60,
            duration_sec: 8.0,
            background_rgb: [0x16, 0x26, 0x36],
            layers: vec![
                Layer {
                    id: 1,
                    name: "Rocket".to_string(),
                    kind: LayerKind::VectorShape,
                    visible: true,
                    locked: false,
                    instance_count: 1,
                    x: 420.0,
                    y: 312.0,
                    scale: 1.05,
                    rotation_deg: -18.0,
                    opacity: 1.0,
                    loop_motion: false,
                    motion_blocks: vec![
                        MotionBlock {
                            label: "Enter".to_string(),
                            kind: MotionKind::Slide,
                            start_sec: 0.0,
                            duration_sec: 1.5,
                            easing: Easing::Spring,
                            stagger_sec: 0.08,
                        },
                        MotionBlock {
                            label: "Hold".to_string(),
                            kind: MotionKind::Float,
                            start_sec: 1.5,
                            duration_sec: 3.0,
                            easing: Easing::Silky,
                            stagger_sec: 0.0,
                        },
                        MotionBlock {
                            label: "Exit".to_string(),
                            kind: MotionKind::Slide,
                            start_sec: 6.0,
                            duration_sec: 1.5,
                            easing: Easing::Silky,
                            stagger_sec: 0.0,
                        },
                    ],
                    svg_source: None,
                    svg_part_index: None,
                    parent_name: None,
                },
                Layer {
                    id: 2,
                    name: "Clouds".to_string(),
                    kind: LayerKind::SvgGroup,
                    visible: true,
                    locked: true,
                    instance_count: 147,
                    x: 0.0,
                    y: 0.0,
                    scale: 1.0,
                    rotation_deg: 0.0,
                    opacity: 0.85,
                    loop_motion: true,
                    motion_blocks: vec![
                        MotionBlock {
                            label: "Enter".to_string(),
                            kind: MotionKind::Fade,
                            start_sec: 0.0,
                            duration_sec: 1.5,
                            easing: Easing::Silky,
                            stagger_sec: 0.04,
                        },
                        MotionBlock {
                            label: "Hold".to_string(),
                            kind: MotionKind::Float,
                            start_sec: 1.5,
                            duration_sec: 3.0,
                            easing: Easing::Linear,
                            stagger_sec: 0.0,
                        },
                    ],
                    svg_source: None,
                    svg_part_index: None,
                    parent_name: None,
                },
                Layer {
                    id: 3,
                    name: "Mountains".to_string(),
                    kind: LayerKind::SvgGroup,
                    visible: true,
                    locked: false,
                    instance_count: 600,
                    x: 0.0,
                    y: 0.0,
                    scale: 1.0,
                    rotation_deg: 0.0,
                    opacity: 1.0,
                    loop_motion: false,
                    motion_blocks: vec![MotionBlock {
                        label: "Hold".to_string(),
                        kind: MotionKind::PopIn,
                        start_sec: 0.0,
                        duration_sec: 8.0,
                        easing: Easing::Silky,
                        stagger_sec: 0.02,
                    }],
                    svg_source: None,
                    svg_part_index: None,
                    parent_name: None,
                },
                Layer {
                    id: 4,
                    name: "Stars".to_string(),
                    kind: LayerKind::Cloner,
                    visible: true,
                    locked: false,
                    instance_count: 500,
                    x: 0.0,
                    y: 0.0,
                    scale: 1.0,
                    rotation_deg: 0.0,
                    opacity: 1.0,
                    loop_motion: true,
                    motion_blocks: vec![
                        MotionBlock {
                            label: "Pulsing".to_string(),
                            kind: MotionKind::Fade,
                            start_sec: 1.0,
                            duration_sec: 1.0,
                            easing: Easing::Silky,
                            stagger_sec: 0.01,
                        },
                        MotionBlock {
                            label: "Pulsing".to_string(),
                            kind: MotionKind::Fade,
                            start_sec: 3.0,
                            duration_sec: 1.0,
                            easing: Easing::Silky,
                            stagger_sec: 0.01,
                        },
                        MotionBlock {
                            label: "Pulsing".to_string(),
                            kind: MotionKind::Fade,
                            start_sec: 5.0,
                            duration_sec: 1.0,
                            easing: Easing::Silky,
                            stagger_sec: 0.01,
                        },
                        MotionBlock {
                            label: "Pulsing".to_string(),
                            kind: MotionKind::Fade,
                            start_sec: 7.0,
                            duration_sec: 0.9,
                            easing: Easing::Silky,
                            stagger_sec: 0.01,
                        },
                    ],
                    svg_source: None,
                    svg_part_index: None,
                    parent_name: None,
                },
            ],
        }
    }

    pub fn save_atomic(&self, path: &Path) -> Result<(), MonderError> {
        let json = serde_json::to_vec_pretty(self)?;
        let tmp_path = path.with_extension("mond.tmp");

        {
            let mut file = File::create(&tmp_path).map_err(|source| MonderError::Io {
                path: tmp_path.clone(),
                source,
            })?;
            file.write_all(&json).map_err(|source| MonderError::Io {
                path: tmp_path.clone(),
                source,
            })?;
            file.sync_all().map_err(|source| MonderError::Io {
                path: tmp_path.clone(),
                source,
            })?;
        }

        fs::rename(&tmp_path, path).map_err(|source| MonderError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    pub fn load_checked(path: &Path, limits: &Limits) -> Result<Self, MonderError> {
        let meta = fs::metadata(path).map_err(|source| MonderError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let file_len = meta.len() as usize;
        if file_len > limits.max_project_bytes {
            return Err(MonderError::LimitExceeded {
                label: "project_bytes",
                actual: file_len,
                max: limits.max_project_bytes,
            });
        }

        let bytes = fs::read(path).map_err(|source| MonderError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let project: Project = serde_json::from_slice(&bytes)?;

        if project.schema_version > SCHEMA_VERSION {
            return Err(MonderError::UnsupportedSchema {
                found: project.schema_version,
                max_supported: SCHEMA_VERSION,
            });
        }
        if project.layers.len() > limits.max_layers {
            return Err(MonderError::LimitExceeded {
                label: "layers",
                actual: project.layers.len(),
                max: limits.max_layers,
            });
        }
        if project.width > limits.max_canvas_dim || project.height > limits.max_canvas_dim {
            return Err(MonderError::LimitExceeded {
                label: "canvas_dim",
                actual: project.width.max(project.height) as usize,
                max: limits.max_canvas_dim as usize,
            });
        }
        for layer in &project.layers {
            if layer.instance_count > limits.max_cloner_count {
                return Err(MonderError::LimitExceeded {
                    label: "instance_count",
                    actual: layer.instance_count as usize,
                    max: limits.max_cloner_count as usize,
                });
            }
        }
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_project_starts_empty() {
        let project = Project::new_blank();
        assert_eq!(project.layers.len(), 0);
        assert_eq!(project.name, "Untitled");
    }

    #[test]
    fn demo_scene_counts_1248_objects() {
        let project = Project::demo_scene();
        assert_eq!(project.total_objects(), 1248);
    }

    #[test]
    fn atomic_save_and_load_round_trip() {
        let project = Project::demo_scene();
        let path = std::env::temp_dir().join("monder_test_roundtrip_v11.mond");
        project.save_atomic(&path).expect("save should succeed");
        let loaded = Project::load_checked(&path, &Limits::default()).expect("load should succeed");
        assert_eq!(loaded.name, project.name);
        assert_eq!(loaded.layers.len(), project.layers.len());
        let _ = fs::remove_file(path);
    }
}
