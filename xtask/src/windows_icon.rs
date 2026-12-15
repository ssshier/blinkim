use std::error::Error;
use std::fs;
use std::io::{self, Cursor};
use std::path::Path;

use resvg::{tiny_skia, usvg};

fn write_if_changed(path: &Path, data: &[u8]) -> io::Result<()> {
    match fs::read(path) {
        Ok(existing) if existing == data => Ok(()),
        Ok(_) => fs::write(path, data),
        Err(err) if err.kind() == io::ErrorKind::NotFound => fs::write(path, data),
        Err(err) => Err(err),
    }
}

pub fn generate() -> Result<(), Box<dyn Error>> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    let svg = fs::read_to_string(assets.join("blinkim-icon.svg"))?;
    // Match the centered, padded canvas used by scripts/build-macos.sh.
    let padded_svg = svg.replace("viewBox=\"0 0 512 512\"", "viewBox=\"-62 -62 636 636\"");
    if padded_svg == svg {
        return Err("the SVG viewBox no longer matches the macOS icon source".into());
    }
    let tree = usvg::Tree::from_str(&padded_svg, &usvg::Options::default())?;
    let mut icons = ico::IconDir::new(ico::ResourceType::Icon);

    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("invalid icon size")?;
        let scale = tiny_skia::Transform::from_scale(
            size as f32 / tree.size().width(),
            size as f32 / tree.size().height(),
        );
        resvg::render(&tree, scale, &mut pixmap.as_mut());
        let png = pixmap.encode_png()?;
        if size == 256 {
            write_if_changed(&assets.join("blinkim-windows.png"), &png)?;
        }
        let image = ico::IconImage::read_png(Cursor::new(png))?;
        let entry = if size < 256 {
            ico::IconDirEntry::encode_as_bmp(&image)?
        } else {
            ico::IconDirEntry::encode_as_png(&image)?
        };
        icons.add_entry(entry);
    }

    let mut ico = Vec::new();
    icons.write(&mut ico)?;
    write_if_changed(&assets.join("blinkim-windows.ico"), &ico)?;
    println!("Generated Windows icons from assets/blinkim-icon.svg");
    Ok(())
}
