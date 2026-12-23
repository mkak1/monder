use crate::motion::{Easing, MotionBlock, MotionKind};
use crate::project::{Layer, LayerKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveShape {
    Circle,
    RoundedRect,
    Star,
    Triangle,
}

impl PrimitiveShape {
    pub const ALL: [PrimitiveShape; 4] = [
        PrimitiveShape::Circle,
        PrimitiveShape::RoundedRect,
        PrimitiveShape::Star,
        PrimitiveShape::Triangle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PrimitiveShape::Circle => "Circle",
            PrimitiveShape::RoundedRect => "Rounded Rect",
            PrimitiveShape::Star => "Star",
            PrimitiveShape::Triangle => "Triangle",
        }
    }

    pub fn svg_markup(self) -> String {
        match self {
            PrimitiveShape::Circle => concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">"##,
                r##"<circle id="circle" cx="100" cy="100" r="82" fill="#2dd4bf" stroke="#f0f3f8" stroke-width="6"/></svg>"##
            ).to_string(),
            PrimitiveShape::RoundedRect => concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 160" width="240" height="160">"##,
                r##"<rect id="card" x="16" y="16" width="208" height="128" rx="28" fill="#ff7a59" stroke="#f0f3f8" stroke-width="5"/></svg>"##
            ).to_string(),
            PrimitiveShape::Star => concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">"##,
                r##"<polygon id="star" points="100,14 126,72 188,78 140,120 154,182 100,148 46,182 60,120 12,78 74,72" fill="#facc15" stroke="#ff7a59" stroke-width="4"/></svg>"##
            ).to_string(),
            PrimitiveShape::Triangle => concat!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">"##,
                r##"<polygon id="triangle" points="100,20 184,174 16,174" fill="#38bdf8" stroke="#f0f3f8" stroke-width="5"/></svg>"##
            ).to_string(),
        }
    }

    pub fn into_layer(self, next_id: u64) -> Layer {
        Layer {
            id: next_id,
            name: self.label().to_string(),
            kind: LayerKind::VectorShape,
            visible: true,
            locked: false,
            instance_count: 1,
            x: 0.0,
            y: 0.0,
            scale: 0.85,
            rotation_deg: 0.0,
            opacity: 1.0,
            loop_motion: false,
            motion_blocks: vec![MotionBlock {
                label: "Enter".to_string(),
                kind: MotionKind::PopIn,
                start_sec: 0.0,
                duration_sec: 1.0,
                easing: Easing::Spring,
                stagger_sec: 0.0,
            }],
            svg_source: Some(self.svg_markup()),
            svg_part_index: None,
            parent_name: None,
        }
    }
}
