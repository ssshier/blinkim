//! Layer 5: Desktop app thumbnail pipeline benchmarks.

use blink_app::decode_thumbnail_for_bench;
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

use crate::harness::{print_row, run_sync, summarize, BenchResult, Cli, TempDir};

pub fn bench_app(cli: &Cli, out: &mut Vec<BenchResult>) {
    if !cli.matches("app/thumbnail_4k_png_cold") && !cli.matches("app/thumbnail_4k_png_warm_jpeg") {
        return;
    }
    let dir = TempDir::new("app");
    let src = dir.path().join("photo-4k.png");
    let thumb = dir.path().join("thumbs").join("photo-4k.jpg");

    let (w, h) = (3840u32, 2160u32);
    let mut img = image::RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let r = ((x * 255) / w) as u8;
        let g = ((y * 255) / h) as u8;
        let b = (((x ^ y) * 13) & 0xFF) as u8;
        *px = image::Rgba([r, g, b, 255]);
    }
    image::DynamicImage::ImageRgba8(img).save(&src).unwrap();
    let src_kib = std::fs::metadata(&src).unwrap().len() as f64 / 1024.0;

    if cli.matches("app/thumbnail_4k_png_cold") {
        let iters = cli.iters(3, 8);
        let mut samples = Vec::with_capacity(iters);
        for _ in 0..iters {
            let _ = std::fs::remove_file(&thumb);
            let t0 = Instant::now();
            let (tw, th, hit) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            assert!(!hit);
            assert_eq!((tw, th), (768, 432));
        }
        let thumb_kib = std::fs::metadata(&thumb).unwrap().len() as f64 / 1024.0;
        let extra = BTreeMap::from([
            ("src_kib".into(), format!("{src_kib:.1}")),
            ("thumb_kib".into(), format!("{thumb_kib:.1}")),
        ]);
        let res = summarize(
            "app/thumbnail_4k_png_cold",
            0,
            &samples,
            Some(1.0),
            None,
            extra,
        );
        print_row(&res);
        out.push(res);
    }

    if cli.matches("app/thumbnail_4k_png_warm_jpeg") {
        if !thumb.is_file() {
            decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
        }
        let thumb_kib = std::fs::metadata(&thumb).unwrap().len() as f64 / 1024.0;
        run_sync(
            cli,
            out,
            "app/thumbnail_4k_png_warm_jpeg",
            5,
            cli.iters(40, 150),
            Some(1.0),
            None,
            BTreeMap::from([("thumb_kib".into(), format!("{thumb_kib:.1}"))]),
            || {
                let (tw, th, hit) = decode_thumbnail_for_bench(&src, Some(&thumb)).unwrap();
                assert!(hit);
                black_box((tw, th));
            },
        );
    }
}
