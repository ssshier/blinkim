use std::fmt::Write as _;

use super::{fmt_f32, IconDef, Seg, TILE_SIZE, VIEWBOX_SIZE};

pub(super) fn render_rust(version: &str, icons: &[IconDef]) -> String {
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
