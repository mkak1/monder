use crate::motion::MotionKind;
use crate::project::Project;

/// Evaluated transform state for a single layer at an exact deterministic timestamp.
#[derive(Debug, Clone)]
pub struct EvaluatedLayer {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation_deg: f32,
    pub opacity: f32,
    pub pulse: f32,
}

#[derive(Debug, Clone)]
pub struct EvaluatedFrame {
    pub frame_index: u64,
    pub time_sec: f32,
    pub layers: Vec<EvaluatedLayer>,
}

/// Pure function: `evaluate_frame(project, frame_index)` always returns the exact same output.
/// Guarantees live preview and exported video frames match pixel-for-pixel.
pub fn evaluate_frame(project: &Project, frame_index: u64) -> EvaluatedFrame {
    let fps = project.fps.max(1) as f32;
    let time_sec = (frame_index as f32 / fps).clamp(0.0, project.duration_sec.max(0.01));

    let mut layers = Vec::with_capacity(project.layers.len());
    for layer in &project.layers {
        if !layer.visible {
            continue;
        }
        let mut x = layer.x;
        let mut y = layer.y;
        let mut scale = layer.scale;
        let mut rotation_deg = layer.rotation_deg;
        let mut opacity = layer.opacity;
        let mut pulse = 0.0_f32;

        for block in &layer.motion_blocks {
            if time_sec >= block.start_sec && time_sec <= block.end_sec() {
                let raw_t = (time_sec - block.start_sec) / block.duration_sec.max(0.05);
                let eased = block.easing.sample(raw_t);
                match block.kind {
                    MotionKind::PopIn => {
                        scale *= 0.65 + 0.35 * eased;
                    }
                    MotionKind::Slide => {
                        y += (1.0 - eased) * 18.0;
                    }
                    MotionKind::Float => {
                        y += (raw_t * std::f32::consts::TAU).sin() * 6.0;
                    }
                    MotionKind::Fade => {
                        let wave = (raw_t * std::f32::consts::PI).sin();
                        pulse = wave;
                        opacity = (opacity * (0.4 + 0.6 * wave)).clamp(0.0, 1.0);
                    }
                    MotionKind::DrawOn => {
                        pulse = eased;
                    }
                    MotionKind::Rotate => {
                        rotation_deg += eased * 360.0;
                    }
                }
            }
        }

        layers.push(EvaluatedLayer {
            id: layer.id,
            x,
            y,
            scale,
            rotation_deg,
            opacity,
            pulse,
        });
    }

    EvaluatedFrame {
        frame_index,
        time_sec,
        layers,
    }
}
