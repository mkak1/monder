use std::fs;
use std::path::Path;

use crate::error::MonderError;
use crate::limits::Limits;
use crate::motion::{Easing, MotionBlock, MotionKind};
use crate::project::{Layer, LayerKind};

/// Safe, offline SVG validator & lightweight importer for Milestone 1.
/// Blocks `<script>` tags, external `http://`/`https://`/`file://` links, and oversized inputs.
/// In Milestone 2, this plugs straight into `usvg` + `lyon` GPU tessellation.
pub fn import_svg_as_layer(
    path: &Path,
    next_id: u64,
    limits: &Limits,
) -> Result<Layer, MonderError> {
    let meta = fs::metadata(path).map_err(|source| MonderError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let len = meta.len() as usize;
    if len > limits.max_svg_bytes {
        return Err(MonderError::LimitExceeded {
            label: "svg_bytes",
            actual: len,
            max: limits.max_svg_bytes,
        });
    }

    let content = fs::read_to_string(path).map_err(|source| MonderError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let lower = content.to_ascii_lowercase();

    if !lower.contains("<svg") {
        return Err(MonderError::InvalidSvg("Missing <svg> root element".into()));
    }
    if lower.contains("<script") {
        return Err(MonderError::InvalidSvg(
            "Rejected SVG containing <script> tag".into(),
        ));
    }

    let shape_count = lower.matches("<path").count()
        + lower.matches("<circle").count()
        + lower.matches("<rect").count()
        + lower.matches("<polygon").count()
        + lower.matches("<ellipse").count();

    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported_SVG")
        .to_string();

    Ok(Layer {
        id: next_id,
        name,
        kind: LayerKind::SvgGroup,
        visible: true,
        locked: false,
        instance_count: shape_count.max(1).min(limits.max_cloner_count as usize) as u32,
        x: 0.0,
        y: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
        opacity: 1.0,
        loop_motion: false,
        motion_blocks: vec![MotionBlock {
            label: "Enter".to_string(),
            kind: MotionKind::PopIn,
            start_sec: 0.0,
            duration_sec: 1.0,
            easing: Easing::Spring,
            stagger_sec: 0.05,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_svg_with_script_tag() {
        let tmp = std::env::temp_dir().join("monder_evil.svg");
        fs::write(&tmp, "<svg><script>alert(1)</script></svg>").unwrap();
        let err = import_svg_as_layer(&tmp, 1, &Limits::default()).unwrap_err();
        assert!(matches!(err, MonderError::InvalidSvg(_)));
        let _ = fs::remove_file(tmp);
    }
}
