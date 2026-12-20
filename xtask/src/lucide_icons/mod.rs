use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use resvg::{tiny_skia, usvg};

mod render_kotlin;
mod render_rust;

pub(super) const TILE_SIZE: u32 = 64;
pub(super) const VIEWBOX_SIZE: f32 = 24.0;
const DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// Directional icons that should mirror automatically in RTL layouts on Android.
const AUTO_MIRROR_ICONS: &[&str] = &["arrow-left", "forward", "message-square", "reply"];

fn write_if_changed(path: &Path, data: &[u8]) -> io::Result<()> {
    match fs::read(path) {
        Ok(existing) if existing == data => Ok(()),
        Ok(_) => fs::write(path, data),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, data)
        }
        Err(err) => Err(err),
    }
}

fn kebab_to_pascal(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for part in name.split('-') {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

pub(super) fn fmt_f32(v: f32) -> String {
    let rounded = (v * 10_000.0).round() / 10_000.0;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    let mut s = format!("{rounded:.4}");
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.push('0');
    }
    s
}

#[derive(Clone, Copy)]
pub(super) enum Seg {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

pub(super) struct ExtractedShape {
    pub(super) fill: bool,
    pub(super) stroke: bool,
    pub(super) stroke_width: f32,
    pub(super) segs: Vec<Seg>,
}

pub(super) struct IconDef {
    pub(super) name: String,
    pub(super) pascal: String,
    pub(super) auto_mirror: bool,
    pub(super) shapes: Vec<ExtractedShape>,
}

fn map_pt(t: usvg::Transform, p: usvg::tiny_skia_path::Point) -> (f32, f32) {
    let mut pt = p;
    t.map_point(&mut pt);
    (pt.x, pt.y)
}

fn collect_group_shapes(group: &usvg::Group, out: &mut Vec<ExtractedShape>) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => collect_group_shapes(g, out),
            usvg::Node::Path(path) => {
                if !path.is_visible() {
                    continue;
                }
                let fill = path.fill().is_some();
                let stroke = path.stroke().is_some();
                if !fill && !stroke {
                    continue;
                }
                let stroke_width = path
                    .stroke()
                    .map(|s| s.width().get())
                    .unwrap_or(DEFAULT_STROKE_WIDTH);
                let tf = path.abs_transform();
                let mut segs = Vec::new();
                for seg in path.data().segments() {
                    match seg {
                        usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                            let (x, y) = map_pt(tf, p);
                            segs.push(Seg::MoveTo(x, y));
                        }
                        usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                            let (x, y) = map_pt(tf, p);
                            segs.push(Seg::LineTo(x, y));
                        }
                        usvg::tiny_skia_path::PathSegment::QuadTo(c, p) => {
                            let (cx, cy) = map_pt(tf, c);
                            let (x, y) = map_pt(tf, p);
                            segs.push(Seg::QuadTo(cx, cy, x, y));
                        }
                        usvg::tiny_skia_path::PathSegment::CubicTo(c1, c2, p) => {
                            let (c1x, c1y) = map_pt(tf, c1);
                            let (c2x, c2y) = map_pt(tf, c2);
                            let (x, y) = map_pt(tf, p);
                            segs.push(Seg::CubicTo(c1x, c1y, c2x, c2y, x, y));
                        }
                        usvg::tiny_skia_path::PathSegment::Close => {
                            segs.push(Seg::Close);
                        }
                    }
                }
                if !segs.is_empty() {
                    out.push(ExtractedShape {
                        fill,
                        stroke,
                        stroke_width,
                        segs,
                    });
                }
            }
            usvg::Node::Image(_) | usvg::Node::Text(_) => {}
        }
    }
}

pub fn generate() -> Result<(), Box<dyn Error>> {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let svg_dir = repo_root.join("assets/icons/lucide");
    let atlas_path = repo_root.join("assets/icons/lucide-atlas.png");
    let rust_out = repo_root.join("crates/blink-app/src/icons.rs");
    let kotlin_out = repo_root
        .join("mobile/android/app/src/main/java/dev/blinkim/android/ui/icons/BlinkIcons.kt");

    let version = fs::read_to_string(svg_dir.join("VERSION"))?
        .trim()
        .to_string();

    let mut svg_names: Vec<String> = fs::read_dir(&svg_dir)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            if path.extension()?.to_str()? == "svg" {
                Some(path.file_stem()?.to_str()?.to_string())
            } else {
                None
            }
        })
        .collect();
    svg_names.sort();

    if svg_names.is_empty() {
        return Err(format!("no SVG files found in {}", svg_dir.display()).into());
    }

    let atlas_height = TILE_SIZE
        .checked_mul(svg_names.len() as u32)
        .ok_or("icon atlas height overflow")?;
    let mut atlas =
        tiny_skia::Pixmap::new(TILE_SIZE, atlas_height).ok_or("failed to allocate icon atlas")?;

    let mut icons = Vec::with_capacity(svg_names.len());
    for (idx, name) in svg_names.iter().enumerate() {
        let raw_svg = fs::read_to_string(svg_dir.join(format!("{name}.svg")))?;
        let white_svg = raw_svg.replace("currentColor", "#FFFFFF");
        let tree = usvg::Tree::from_str(&white_svg, &usvg::Options::default())
            .map_err(|e| format!("failed to parse {name}.svg: {e}"))?;

        let size = tree.size();
        if (size.width() - VIEWBOX_SIZE).abs() > 0.01 || (size.height() - VIEWBOX_SIZE).abs() > 0.01
        {
            return Err(format!(
                "{name}.svg has size {}x{}, expected 24x24",
                size.width(),
                size.height()
            )
            .into());
        }

        let scale = TILE_SIZE as f32 / VIEWBOX_SIZE;
        let transform = tiny_skia::Transform::from_scale(scale, scale)
            .post_translate(0.0, (idx as u32 * TILE_SIZE) as f32);
        resvg::render(&tree, transform, &mut atlas.as_mut());

        let mut shapes = Vec::new();
        collect_group_shapes(tree.root(), &mut shapes);
        if shapes.is_empty() {
            return Err(format!("{name}.svg produced zero vector shapes").into());
        }

        icons.push(IconDef {
            pascal: kebab_to_pascal(name),
            auto_mirror: AUTO_MIRROR_ICONS.contains(&name.as_str()),
            name: name.clone(),
            shapes,
        });
    }

    let atlas_png = atlas.encode_png()?;
    write_if_changed(&atlas_path, &atlas_png)?;

    let rust_src = render_rust::render_rust(&version, &icons);
    write_if_changed(&rust_out, rust_src.as_bytes())?;

    let kotlin_src = render_kotlin::render_kotlin(&version, &icons);
    write_if_changed(&kotlin_out, kotlin_src.as_bytes())?;

    println!(
        "Generated {} Lucide v{} icons -> atlas ({} bytes), Rust, and Kotlin",
        icons.len(),
        version,
        atlas_png.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_identifiers_and_numbers() {
        assert_eq!(kebab_to_pascal("trash-2"), "Trash2");
        assert_eq!(kebab_to_pascal("monitor-smartphone"), "MonitorSmartphone");
        assert_eq!(kebab_to_pascal("x"), "X");
        assert_eq!(fmt_f32(-0.0), "0.0");
        assert_eq!(fmt_f32(12.01), "12.01");
        assert_eq!(fmt_f32(2.0), "2.0");
    }
}
