//! Offline `usvg` + `lyon_tessellation` one-time SVG-to-mesh pipeline.
//! Keeps each vector path as a separate `SvgPart` so users can unpack an SVG
//! and select/animate individual shapes like in After Effects or EffectCraft.

use lyon_tessellation::math::point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};
use usvg::tiny_skia_path::PathSegment;

/// Compact pre-tessellated triangle ready for single-call GPU mesh submission.
#[derive(Debug, Clone, Copy)]
pub struct SvgTriangle {
    pub vertices: [[f32; 2]; 3],
    pub color: [u8; 4],
}

/// An individual selectable/animatable path inside an imported SVG.
#[derive(Debug, Clone)]
pub struct SvgPart {
    pub name: String,
    pub triangles: Vec<SvgTriangle>,
    /// `[min_x, min_y, max_x, max_y]` in SVG coordinate space.
    pub bounds: [f32; 4],
}

impl SvgPart {
    pub fn center(&self) -> [f32; 2] {
        [
            (self.bounds[0] + self.bounds[2]) * 0.5,
            (self.bounds[1] + self.bounds[3]) * 0.5,
        ]
    }
}

/// Cached geometry for an imported SVG, preserving individual parts.
#[derive(Debug, Clone)]
pub struct CachedSvgMesh {
    pub width: f32,
    pub height: f32,
    pub parts: Vec<SvgPart>,
}

impl CachedSvgMesh {
    pub fn total_triangles(&self) -> usize {
        self.parts.iter().map(|p| p.triangles.len()).sum()
    }

    /// Parses SVG bytes completely offline (external image/file links disabled)
    /// and tessellates each path once into its own `SvgPart`.
    pub fn from_svg_str(svg_data: &str, tolerance: f32) -> Result<Self, String> {
        let mut options = usvg::Options::default();
        options.image_href_resolver.resolve_string = Box::new(|_, _| None);
        options.image_href_resolver.resolve_data = Box::new(|_, _, _| None);

        let tree =
            usvg::Tree::from_data(svg_data.as_bytes(), &options).map_err(|e| e.to_string())?;
        let size = tree.size();
        let width = size.width().max(1.0);
        let height = size.height().max(1.0);

        let mut parts = Vec::new();
        let mut fill_tess = FillTessellator::new();
        let mut stroke_tess = StrokeTessellator::new();

        collect_group(
            tree.root(),
            tolerance.max(0.2),
            &mut fill_tess,
            &mut stroke_tess,
            &mut parts,
        );

        Ok(Self {
            width,
            height,
            parts,
        })
    }
}

fn collect_group(
    group: &usvg::Group,
    tolerance: f32,
    fill_tess: &mut FillTessellator,
    stroke_tess: &mut StrokeTessellator,
    out: &mut Vec<SvgPart>,
) {
    for node in group.children() {
        match node {
            usvg::Node::Group(sub) => {
                collect_group(sub, tolerance, fill_tess, stroke_tess, out);
            }
            usvg::Node::Path(path) => {
                let Some(lyon_path) = convert_path(path.data(), path.abs_transform()) else {
                    continue;
                };

                let mut triangles = Vec::new();
                if let Some(fill) = path.fill() {
                    let color = paint_to_rgba(fill.paint(), fill.opacity().get());
                    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
                    let opts = FillOptions::default().with_tolerance(tolerance);
                    if fill_tess
                        .tessellate_path(
                            &lyon_path,
                            &opts,
                            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| {
                                let p = v.position();
                                [p.x, p.y]
                            }),
                        )
                        .is_ok()
                    {
                        push_triangles(&buffers, color, &mut triangles);
                    }
                }

                if let Some(stroke) = path.stroke() {
                    let color = paint_to_rgba(stroke.paint(), stroke.opacity().get());
                    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
                    let stroke_width = stroke.width().get().max(0.5);
                    let opts = StrokeOptions::default()
                        .with_line_width(stroke_width)
                        .with_tolerance(tolerance);
                    if stroke_tess
                        .tessellate_path(
                            &lyon_path,
                            &opts,
                            &mut BuffersBuilder::new(&mut buffers, |v: StrokeVertex| {
                                let p = v.position();
                                [p.x, p.y]
                            }),
                        )
                        .is_ok()
                    {
                        push_triangles(&buffers, color, &mut triangles);
                    }
                }

                if !triangles.is_empty() {
                    let bounds = compute_bounds(&triangles);
                    let raw_id = path.id();
                    let name = if raw_id.is_empty() {
                        format!("Shape {}", out.len() + 1)
                    } else {
                        raw_id.to_string()
                    };
                    out.push(SvgPart {
                        name,
                        triangles,
                        bounds,
                    });
                }
            }
            _ => {}
        }
    }
}

fn compute_bounds(tris: &[SvgTriangle]) -> [f32; 4] {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for t in tris {
        for &[x, y] in &t.vertices {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    [min_x, min_y, max_x, max_y]
}

fn convert_path(data: &usvg::tiny_skia_path::Path, transform: usvg::Transform) -> Option<Path> {
    let mut builder = Path::builder();
    let mut in_subpath = false;
    let mut has_any = false;

    for seg in data.segments() {
        match seg {
            PathSegment::MoveTo(mut p) => {
                if in_subpath {
                    builder.end(false);
                }
                transform.map_point(&mut p);
                builder.begin(point(p.x, p.y));
                in_subpath = true;
                has_any = true;
            }
            PathSegment::LineTo(mut p) => {
                if in_subpath {
                    transform.map_point(&mut p);
                    builder.line_to(point(p.x, p.y));
                }
            }
            PathSegment::QuadTo(mut c, mut p) => {
                if in_subpath {
                    transform.map_point(&mut c);
                    transform.map_point(&mut p);
                    builder.quadratic_bezier_to(point(c.x, c.y), point(p.x, p.y));
                }
            }
            PathSegment::CubicTo(mut c1, mut c2, mut p) => {
                if in_subpath {
                    transform.map_point(&mut c1);
                    transform.map_point(&mut c2);
                    transform.map_point(&mut p);
                    builder.cubic_bezier_to(point(c1.x, c1.y), point(c2.x, c2.y), point(p.x, p.y));
                }
            }
            PathSegment::Close => {
                if in_subpath {
                    builder.end(true);
                    in_subpath = false;
                }
            }
        }
    }

    if in_subpath {
        builder.end(false);
    }

    if has_any {
        Some(builder.build())
    } else {
        None
    }
}

fn push_triangles(
    buffers: &VertexBuffers<[f32; 2], u32>,
    color: [u8; 4],
    out: &mut Vec<SvgTriangle>,
) {
    for chunk in buffers.indices.chunks_exact(3) {
        let a = buffers.vertices[chunk[0] as usize];
        let b = buffers.vertices[chunk[1] as usize];
        let c = buffers.vertices[chunk[2] as usize];
        out.push(SvgTriangle {
            vertices: [a, b, c],
            color,
        });
    }
}

fn paint_to_rgba(paint: &usvg::Paint, opacity: f32) -> [u8; 4] {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    match paint {
        usvg::Paint::Color(c) => [c.red, c.green, c.blue, alpha],
        usvg::Paint::LinearGradient(g) => g
            .stops()
            .first()
            .map(|s| {
                let c = s.color();
                [c.red, c.green, c.blue, alpha]
            })
            .unwrap_or([220, 230, 240, alpha]),
        usvg::Paint::RadialGradient(g) => g
            .stops()
            .first()
            .map(|s| {
                let c = s.color();
                [c.red, c.green, c.blue, alpha]
            })
            .unwrap_or([220, 230, 240, alpha]),
        usvg::Paint::Pattern(_) => [200, 210, 220, alpha],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_svg_into_parts() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
            <circle id="ring" cx="50" cy="50" r="40" fill="#2dd4bf"/>
            <rect id="box" x="10" y="10" width="20" height="20" fill="#ff7a59"/>
        </svg>"##;
        let mesh = CachedSvgMesh::from_svg_str(svg, 0.5).expect("SVG should tessellate");
        assert_eq!(mesh.parts.len(), 2);
        assert!(mesh.total_triangles() > 0);
    }
}
