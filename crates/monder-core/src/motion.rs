use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionKind {
    PopIn,
    Slide,
    Float,
    Fade,
    DrawOn,
    Rotate,
}

impl MotionKind {
    pub const ALL: [MotionKind; 6] = [
        MotionKind::PopIn,
        MotionKind::Slide,
        MotionKind::Float,
        MotionKind::Fade,
        MotionKind::DrawOn,
        MotionKind::Rotate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MotionKind::PopIn => "Pop In",
            MotionKind::Slide => "Slide",
            MotionKind::Float => "Float",
            MotionKind::Fade => "Fade",
            MotionKind::DrawOn => "Draw-On",
            MotionKind::Rotate => "Rotate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Easing {
    Spring,
    Silky,
    Bounce,
    Linear,
}

impl Easing {
    pub const ALL: [Easing; 4] = [
        Easing::Spring,
        Easing::Silky,
        Easing::Bounce,
        Easing::Linear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Easing::Spring => "Spring (Tension: 180, Damp: 14)",
            Easing::Silky => "Silky Ease Out",
            Easing::Bounce => "Playful Bounce",
            Easing::Linear => "Linear",
        }
    }

    /// Evaluates normalized time `t` in `[0.0, 1.0]`.
    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Easing::Linear => t,
            Easing::Silky => 1.0 - (1.0 - t).powi(3),
            Easing::Spring => {
                // Fast, allocation-free critically-underdamped spring approximation
                let decay = (-6.5 * t).exp();
                1.0 - decay * (10.0 * t).cos()
            }
            Easing::Bounce => {
                if t < 1.0 / 2.75 {
                    7.5625 * t * t
                } else if t < 2.0 / 2.75 {
                    let t = t - 1.5 / 2.75;
                    7.5625 * t * t + 0.75
                } else if t < 2.5 / 2.75 {
                    let t = t - 2.25 / 2.75;
                    7.5625 * t * t + 0.9375
                } else {
                    let t = t - 2.625 / 2.75;
                    7.5625 * t * t + 0.984375
                }
            }
        }
    }
}

/// A simple Enter / Hold / Exit / Pulsing motion pill shown in the Smart Timeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotionBlock {
    pub label: String,
    pub kind: MotionKind,
    pub start_sec: f32,
    pub duration_sec: f32,
    pub easing: Easing,
    /// Used when animating cloner/group children sequentially.
    pub stagger_sec: f32,
}

impl MotionBlock {
    pub fn end_sec(&self) -> f32 {
        self.start_sec + self.duration_sec.max(0.05)
    }
}
