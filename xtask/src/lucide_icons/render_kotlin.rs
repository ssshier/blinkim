use std::fmt::Write as _;

use super::{fmt_f32, IconDef, Seg};

pub(super) fn render_kotlin(version: &str, icons: &[IconDef]) -> String {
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
