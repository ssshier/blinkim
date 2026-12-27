//! Fluent UI Emoji 2D sticker atlas & mobile PNG rasterizer (`cargo xtask gen-stickers`).

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use resvg::{tiny_skia, usvg};

const TILE_SIZE: u32 = 128;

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

pub fn generate() -> Result<(), Box<dyn Error>> {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let stickers_dir = repo_root.join("assets/stickers");
    let svg_dir = stickers_dir.join("fluent2d_svg");
    let manifest_raw = fs::read_to_string(stickers_dir.join("fluent2d.json"))?;
    let manifest: serde_json::Value = serde_json::from_str(&manifest_raw)?;
    let entries = manifest["stickers"]
        .as_array()
        .ok_or("fluent2d.json missing stickers array")?;

    let count = entries.len() as u32;
    let atlas_height = TILE_SIZE
        .checked_mul(count)
        .ok_or("sticker atlas height overflow")?;
    let mut atlas =
        tiny_skia::Pixmap::new(TILE_SIZE, atlas_height).ok_or("failed to allocate sticker atlas")?;

    let android_dir =
        repo_root.join("mobile/android/app/src/main/assets/stickers/fluent2d");
    let ios_dir =
        repo_root.join("mobile/ios/Sources/BlinkIM/Resources/Stickers/fluent2d");

    for (idx, item) in entries.iter().enumerate() {
        let id = item["id"].as_str().ok_or("sticker missing id")?;
        let svg_path = svg_dir.join(format!("{id}.svg"));
        let raw_svg = fs::read_to_string(&svg_path)
            .map_err(|e| format!("failed to read {}: {e}", svg_path.display()))?;
        let tree = usvg::Tree::from_str(&raw_svg, &usvg::Options::default())
            .map_err(|e| format!("failed to parse {id}.svg: {e}"))?;

        let size = tree.size();
        let sx = TILE_SIZE as f32 / size.width().max(1.0);
        let sy = TILE_SIZE as f32 / size.height().max(1.0);
        let scale = sx.min(sy);
        let dx = (TILE_SIZE as f32 - size.width() * scale) * 0.5;
        let dy = (TILE_SIZE as f32 - size.height() * scale) * 0.5;

        let mut tile =
            tiny_skia::Pixmap::new(TILE_SIZE, TILE_SIZE).ok_or("failed to allocate tile")?;
        let tile_tf = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
        resvg::render(&tree, tile_tf, &mut tile.as_mut());

        let tile_png = tile.encode_png()?;
        write_if_changed(&android_dir.join(format!("{id}.png")), &tile_png)?;
        write_if_changed(&ios_dir.join(format!("{id}.png")), &tile_png)?;

        let atlas_tf = tile_tf.post_translate(0.0, (idx as u32 * TILE_SIZE) as f32);
        resvg::render(&tree, atlas_tf, &mut atlas.as_mut());
    }

    let atlas_png = atlas.encode_png()?;
    write_if_changed(&stickers_dir.join("fluent2d-atlas.png"), &atlas_png)?;

    println!(
        "Generated {count} Fluent 2D stickers -> atlas ({} bytes), Android & iOS PNGs",
        atlas_png.len()
    );
    Ok(())
}
