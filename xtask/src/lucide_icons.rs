use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use resvg::{tiny_skia, usvg};

const TILE_SIZE: u32 = 64;
const VIEWBOX_SIZE: f32 = 24.0;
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

fn fmt_f32(v: f32) -> String {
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
enum Seg {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

struct ExtractedShape {
    fill: bool,
    stroke: bool,
    stroke_width: f32,
    segs: Vec<Seg>,
}

struct IconDef {
    name: String,
    pascal: String,
    auto_mirror: bool,
    shapes: Vec<ExtractedShape>,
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

    let rust_src = render_rust(&version, &icons);
    write_if_changed(&rust_out, rust_src.as_bytes())?;

    let kotlin_src = render_kotlin(&version, &icons);
    write_if_changed(&kotlin_out, kotlin_src.as_bytes())?;

    println!(
        "Generated {} Lucide v{} icons -> atlas ({} bytes), Rust, and Kotlin",
        icons.len(),
        version,
        atlas_png.len()
    );
    Ok(())
}

fn render_rust(version: &str, icons: &[IconDef]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "//! Unified Lucide v{version} UI icons (ISC license).");
    let _ = writeln!(s, "//!");
    let _ = writeln!(
        s,
        "//! Generated from `assets/icons/lucide/*.svg` via `cargo run -p xtask -- gen-icons`."
    );
    let _ = writeln!(s, "//! Do not edit by hand.");
    let _ = writeln!(s);
    let _ = writeln!(s, "#![allow(dead_code, clippy::excessive_precision)]");
    let _ = writeln!(s);
    let _ = writeln!(s, "use std::cell::RefCell;");
    let _ = writeln!(s, "use std::collections::HashMap;");
    let _ = writeln!(s, "use std::sync::OnceLock;");
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "use cpui::{{Bitmap, Color, FillRule, LineCap, LineJoin, Painter, Path, StrokeStyle, Ui}};"
    );
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "const ATLAS_PNG: &[u8] = include_bytes!(\"../../../assets/icons/lucide-atlas.png\");"
    );
    let _ = writeln!(s, "const TILE_SIZE: u32 = {TILE_SIZE};");
    let _ = writeln!(
        s,
        "const TILE_PIXELS: usize = (TILE_SIZE as usize) * (TILE_SIZE as usize);"
    );
    let _ = writeln!(s, "const VIEWBOX: f32 = {VIEWBOX_SIZE:.1};");
    let _ = writeln!(s);
    let _ = writeln!(s, "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]");
    let _ = writeln!(s, "#[repr(u16)]");
    let _ = writeln!(s, "pub(crate) enum BlinkIcon {{");
    for (idx, icon) in icons.iter().enumerate() {
        let _ = writeln!(s, "    /// Lucide `{}`", icon.name);
        let _ = writeln!(s, "    {} = {idx},", icon.pascal);
    }
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "#[derive(Clone, Copy)]");
    let _ = writeln!(s, "enum Op {{");
    let _ = writeln!(s, "    M(f32, f32),");
    let _ = writeln!(s, "    L(f32, f32),");
    let _ = writeln!(s, "    Q(f32, f32, f32, f32),");
    let _ = writeln!(s, "    C(f32, f32, f32, f32, f32, f32),");
    let _ = writeln!(s, "    Z,");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "struct Shape {{");
    let _ = writeln!(s, "    fill: bool,");
    let _ = writeln!(s, "    stroke: bool,");
    let _ = writeln!(s, "    stroke_width: f32,");
    let _ = writeln!(s, "    ops: &'static [Op],");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "impl BlinkIcon {{");
    let _ = writeln!(s, "    pub(crate) const ALL: &'static [BlinkIcon] = &[");
    for icon in icons {
        let _ = writeln!(s, "        BlinkIcon::{},", icon.pascal);
    }
    let _ = writeln!(s, "    ];");
    let _ = writeln!(s);
    let _ = writeln!(s, "    fn shapes(self) -> &'static [Shape] {{");
    let _ = writeln!(s, "        use Op::*;");
    let _ = writeln!(s, "        match self {{");
    for icon in icons {
        let _ = writeln!(s, "            BlinkIcon::{} => &[", icon.pascal);
        for shape in &icon.shapes {
            let _ = writeln!(
                s,
                "                Shape {{ fill: {}, stroke: {}, stroke_width: {}, ops: &[",
                shape.fill,
                shape.stroke,
                fmt_f32(shape.stroke_width)
            );
            for seg in &shape.segs {
                match *seg {
                    Seg::MoveTo(x, y) => {
                        let _ = writeln!(s, "                    M({}, {}),", fmt_f32(x), fmt_f32(y));
                    }
                    Seg::LineTo(x, y) => {
                        let _ = writeln!(s, "                    L({}, {}),", fmt_f32(x), fmt_f32(y));
                    }
                    Seg::QuadTo(cx, cy, x, y) => {
                        let _ = writeln!(
                            s,
                            "                    Q({}, {}, {}, {}),",
                            fmt_f32(cx),
                            fmt_f32(cy),
                            fmt_f32(x),
                            fmt_f32(y)
                        );
                    }
                    Seg::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        let _ = writeln!(
                            s,
                            "                    C({}, {}, {}, {}, {}, {}),",
                            fmt_f32(c1x),
                            fmt_f32(c1y),
                            fmt_f32(c2x),
                            fmt_f32(c2y),
                            fmt_f32(x),
                            fmt_f32(y)
                        );
                    }
                    Seg::Close => {
                        let _ = writeln!(s, "                    Z,");
                    }
                }
            }
            let _ = writeln!(s, "                ] }},");
        }
        let _ = writeln!(s, "            ],");
    }
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "    pub(crate) fn paint(self, p: &mut Painter<'_>, size: f32, color: Color) {{"
    );
    let _ = writeln!(s, "        let scale = size / VIEWBOX;");
    let _ = writeln!(s, "        for shape in self.shapes() {{");
    let _ = writeln!(s, "            let mut path = Path::new();");
    let _ = writeln!(s, "            for &op in shape.ops {{");
    let _ = writeln!(s, "                match op {{");
    let _ = writeln!(
        s,
        "                    Op::M(x, y) => {{ path.move_to(x * scale, y * scale); }}"
    );
    let _ = writeln!(
        s,
        "                    Op::L(x, y) => {{ path.line_to(x * scale, y * scale); }}"
    );
    let _ = writeln!(s, "                    Op::Q(cx, cy, x, y) => {{ path.quad_to(cx * scale, cy * scale, x * scale, y * scale); }}");
    let _ = writeln!(s, "                    Op::C(c1x, c1y, c2x, c2y, x, y) => {{ path.cubic_to(c1x * scale, c1y * scale, c2x * scale, c2y * scale, x * scale, y * scale); }}");
    let _ = writeln!(s, "                    Op::Z => {{ path.close(); }}");
    let _ = writeln!(s, "                }}");
    let _ = writeln!(s, "            }}");
    let _ = writeln!(s, "            if shape.fill {{");
    let _ = writeln!(
        s,
        "                p.fill_path(&path, FillRule::NonZero, color);"
    );
    let _ = writeln!(s, "            }}");
    let _ = writeln!(s, "            if shape.stroke {{");
    let _ = writeln!(
        s,
        "                let width = (shape.stroke_width * scale).max(1.15);"
    );
    let _ = writeln!(s, "                p.stroke_path(&path, StrokeStyle::new(width).cap(LineCap::Round).join(LineJoin::Round), color);");
    let _ = writeln!(s, "            }}");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "/// Draws a crisp standalone vector Lucide icon at the requested logical size."
    );
    let _ = writeln!(
        s,
        "pub(crate) fn draw(ui: &mut Ui<'_>, icon: BlinkIcon, size: f32, color: Color) {{"
    );
    let _ = writeln!(
        s,
        "    ui.canvas(size, size).pointer_events_none().paint(move |p| {{"
    );
    let _ = writeln!(s, "        icon.paint(p, size, color);");
    let _ = writeln!(s, "    }});");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "/// Draws a standalone vector Lucide icon at the theme's default icon size (`font_size + 2`).");
    let _ = writeln!(
        s,
        "pub(crate) fn show(ui: &mut Ui<'_>, icon: BlinkIcon, color: Color) {{"
    );
    let _ = writeln!(s, "    let size = ui.theme().font_size + 2.0;");
    let _ = writeln!(s, "    draw(ui, icon, size, color);");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "fn atlas_alpha() -> &'static [u8] {{");
    let _ = writeln!(s, "    static ALPHA: OnceLock<Vec<u8>> = OnceLock::new();");
    let _ = writeln!(s, "    ALPHA.get_or_init(|| {{");
    let _ = writeln!(s, "        let img = image::load_from_memory_with_format(ATLAS_PNG, image::ImageFormat::Png)");
    let _ = writeln!(
        s,
        "            .expect(\"bundled Lucide icon atlas is valid PNG\")"
    );
    let _ = writeln!(s, "            .to_rgba8();");
    let _ = writeln!(s, "        debug_assert_eq!(img.width(), TILE_SIZE);");
    let _ = writeln!(
        s,
        "        debug_assert_eq!(img.height(), TILE_SIZE * BlinkIcon::ALL.len() as u32);"
    );
    let _ = writeln!(s, "        img.pixels().map(|px| px.0[3]).collect()");
    let _ = writeln!(s, "    }})");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "fn to_u8(v: f32) -> u8 {{");
    let _ = writeln!(s, "    (v.clamp(0.0, 1.0) * 255.0).round() as u8");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "/// Returns a cached tinted 64×64 straight-RGBA bitmap for `cpui` widget `.icon(&bmp)` slots.");
    let _ = writeln!(
        s,
        "pub(crate) fn bmp(icon: BlinkIcon, color: Color) -> Bitmap {{"
    );
    let _ = writeln!(s, "    let r = to_u8(color.r);");
    let _ = writeln!(s, "    let g = to_u8(color.g);");
    let _ = writeln!(s, "    let b = to_u8(color.b);");
    let _ = writeln!(s, "    let a = to_u8(color.a);");
    let _ = writeln!(
        s,
        "    let key = (icon as u16, u32::from_be_bytes([r, g, b, a]));"
    );
    let _ = writeln!(s, "    thread_local! {{");
    let _ = writeln!(s, "        static CACHE: RefCell<HashMap<(u16, u32), Bitmap>> = RefCell::new(HashMap::new());");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "    CACHE.with(|cache| {{");
    let _ = writeln!(
        s,
        "        if let Some(existing) = cache.borrow().get(&key) {{"
    );
    let _ = writeln!(s, "            return existing.clone();");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        let start = (icon as usize) * TILE_PIXELS;");
    let _ = writeln!(
        s,
        "        let alphas = &atlas_alpha()[start..start + TILE_PIXELS];"
    );
    let _ = writeln!(
        s,
        "        let mut rgba = Vec::with_capacity(TILE_PIXELS * 4);"
    );
    let _ = writeln!(s, "        for &px_a in alphas {{");
    let _ = writeln!(
        s,
        "            let out_a = ((u16::from(px_a) * u16::from(a) + 127) / 255) as u8;"
    );
    let _ = writeln!(s, "            rgba.extend_from_slice(&[r, g, b, out_a]);");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(
        s,
        "        let bitmap = Bitmap::from_rgba(TILE_SIZE, TILE_SIZE, rgba)"
    );
    let _ = writeln!(
        s,
        "            .expect(\"icon tile size matches RGBA buffer\");"
    );
    let _ = writeln!(s, "        cache.borrow_mut().insert(key, bitmap.clone());");
    let _ = writeln!(s, "        bitmap");
    let _ = writeln!(s, "    }})");
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(s, "#[cfg(test)]");
    let _ = writeln!(s, "mod tests {{");
    let _ = writeln!(s, "    use super::*;");
    let _ = writeln!(s);
    let _ = writeln!(s, "    #[test]");
    let _ = writeln!(s, "    fn every_icon_has_geometry_and_atlas_tile() {{");
    let _ = writeln!(s, "        let all_alpha = atlas_alpha();");
    let _ = writeln!(
        s,
        "        assert_eq!(all_alpha.len(), TILE_PIXELS * BlinkIcon::ALL.len());"
    );
    let _ = writeln!(s, "        for &icon in BlinkIcon::ALL {{");
    let _ = writeln!(
        s,
        "            assert!(!icon.shapes().is_empty(), \"{{icon:?}} has no shapes\");"
    );
    let _ = writeln!(s, "            assert!(icon.shapes().iter().any(|sh| !sh.ops.is_empty()), \"{{icon:?}} has no ops\");");
    let _ = writeln!(s, "            let start = (icon as usize) * TILE_PIXELS;");
    let _ = writeln!(
        s,
        "            let tile = &all_alpha[start..start + TILE_PIXELS];"
    );
    let _ = writeln!(
        s,
        "            assert!(tile.iter().any(|&a| a > 0), \"{{icon:?}} atlas tile is blank\");"
    );
    let _ = writeln!(s, "            let b = bmp(icon, Color::hex(0x1E232E));");
    let _ = writeln!(s, "            assert_eq!(b.size(), (TILE_SIZE, TILE_SIZE));");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "}}");
    s
}

fn render_kotlin(version: &str, icons: &[IconDef]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "// Unified Lucide v{version} UI icons (ISC license).");
    let _ = writeln!(
        s,
        "// Generated from `assets/icons/lucide/*.svg` via `cargo run -p xtask -- gen-icons`."
    );
    let _ = writeln!(s, "// Do not edit by hand.");
    let _ = writeln!(s);
    let _ = writeln!(s, "@file:Suppress(\"unused\", \"MagicNumber\")");
    let _ = writeln!(s);
    let _ = writeln!(s, "package dev.blinkim.android.ui.icons");
    let _ = writeln!(s);
    let _ = writeln!(s, "import androidx.compose.ui.graphics.Color");
    let _ = writeln!(s, "import androidx.compose.ui.graphics.SolidColor");
    let _ = writeln!(s, "import androidx.compose.ui.graphics.StrokeCap");
    let _ = writeln!(s, "import androidx.compose.ui.graphics.StrokeJoin");
    let _ = writeln!(s, "import androidx.compose.ui.graphics.vector.ImageVector");
    let _ = writeln!(s, "import androidx.compose.ui.graphics.vector.path");
    let _ = writeln!(s, "import androidx.compose.ui.unit.dp");
    let _ = writeln!(s);
    let _ = writeln!(s, "object BlinkIcons {{");
    let _ = writeln!(s, "    private val Ink = SolidColor(Color.Black)");
    let _ = writeln!(s);
    let _ = writeln!(s, "    private inline fun icon(");
    let _ = writeln!(s, "        name: String,");
    let _ = writeln!(s, "        autoMirror: Boolean = false,");
    let _ = writeln!(s, "        block: ImageVector.Builder.() -> Unit,");
    let _ = writeln!(s, "    ): ImageVector = ImageVector.Builder(");
    let _ = writeln!(s, "        name = name,");
    let _ = writeln!(s, "        defaultWidth = 24.dp,");
    let _ = writeln!(s, "        defaultHeight = 24.dp,");
    let _ = writeln!(s, "        viewportWidth = 24f,");
    let _ = writeln!(s, "        viewportHeight = 24f,");
    let _ = writeln!(s, "        autoMirror = autoMirror,");
    let _ = writeln!(s, "    ).apply(block).build()");
    let _ = writeln!(s);
    for icon in icons {
        let _ = writeln!(s, "    /** Lucide `{}` */", icon.name);
        let _ = writeln!(s, "    val {}: ImageVector by lazy {{", icon.pascal);
        if icon.auto_mirror {
            let _ = writeln!(
                s,
                "        icon(name = \"{}\", autoMirror = true) {{",
                icon.pascal
            );
        } else {
            let _ = writeln!(s, "        icon(name = \"{}\") {{", icon.pascal);
        }
        for shape in &icon.shapes {
            let mut params = Vec::new();
            if shape.fill {
                params.push("fill = Ink".to_string());
            }
            if shape.stroke {
                params.push("stroke = Ink".to_string());
                params.push(format!("strokeLineWidth = {}f", fmt_f32(shape.stroke_width)));
                params.push("strokeLineCap = StrokeCap.Round".to_string());
                params.push("strokeLineJoin = StrokeJoin.Round".to_string());
            }
            let _ = writeln!(s, "            path({}) {{", params.join(", "));
            for seg in &shape.segs {
                match *seg {
                    Seg::MoveTo(x, y) => {
                        let _ = writeln!(s, "                moveTo({}f, {}f)", fmt_f32(x), fmt_f32(y));
                    }
                    Seg::LineTo(x, y) => {
                        let _ = writeln!(s, "                lineTo({}f, {}f)", fmt_f32(x), fmt_f32(y));
                    }
                    Seg::QuadTo(cx, cy, x, y) => {
                        let _ = writeln!(
                            s,
                            "                quadTo({}f, {}f, {}f, {}f)",
                            fmt_f32(cx),
                            fmt_f32(cy),
                            fmt_f32(x),
                            fmt_f32(y)
                        );
                    }
                    Seg::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        let _ = writeln!(
                            s,
                            "                curveTo({}f, {}f, {}f, {}f, {}f, {}f)",
                            fmt_f32(c1x),
                            fmt_f32(c1y),
                            fmt_f32(c2x),
                            fmt_f32(c2y),
                            fmt_f32(x),
                            fmt_f32(y)
                        );
                    }
                    Seg::Close => {
                        let _ = writeln!(s, "                close()");
                    }
                }
            }
            let _ = writeln!(s, "            }}");
        }
        let _ = writeln!(s, "        }}");
        let _ = writeln!(s, "    }}");
        let _ = writeln!(s);
    }
    let _ = writeln!(s, "}}");
    s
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
