//! QR codes. The text models see a QR code as noise, so what it says (nearly
//! always a link) never made it into the index. Each one found becomes a
//! line of its own, with the code's box, so it's searched, highlighted and
//! opened like any other text in the shot.

use fast_image_resize::{FilterType, ResizeAlg, ResizeOptions, Resizer};
use gyotaku_core::{Line, Rect};
use image::RgbImage;

// A code on a screen is big: looking for it at up to this many pixels on the
// longer side finds the same codes as full size on a 2x screenshot, for a
// quarter of the work.
const MAX_SIDE: u32 = 1600;

// A code can hold a few kilobytes. More than this of it in the index would
// only be noise to search through.
const MAX_CHARS: usize = 600;

/// Every QR code in the picture that can be read, as lines. Empty for the
/// vast majority of screenshots, which have none.
pub fn codes(img: &RgbImage) -> Vec<Line> {
    let (w, h) = (img.width(), img.height());
    if w < 21 || h < 21 {
        return Vec::new();
    }
    let scale = (MAX_SIDE as f32 / w.max(h) as f32).min(1.0);
    let shrunk;
    let seen = if scale < 1.0 {
        let mut small = RgbImage::new(
            (w as f32 * scale).round().max(1.0) as u32,
            (h as f32 * scale).round().max(1.0) as u32,
        );
        if Resizer::new()
            .resize(
                img,
                &mut small,
                &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear)),
            )
            .is_err()
        {
            return Vec::new();
        }
        shrunk = small;
        &shrunk
    } else {
        img
    };
    let (sw, sh) = (seen.width() as usize, seen.height() as usize);
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(sw, sh, |x, y| {
        let p = seen.get_pixel(x as u32, y as u32);
        ((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8
    });
    prepared
        .detect_grids()
        .into_iter()
        .filter_map(|grid| {
            let (_, said) = grid.decode().ok()?;
            // One line, whatever the code holds (a contact card has many).
            let text: String = said
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(MAX_CHARS)
                .collect();
            if text.is_empty() {
                return None;
            }
            let xs = grid.bounds.iter().map(|p| p.x as f32 / sw as f32);
            let ys = grid.bounds.iter().map(|p| p.y as f32 / sh as f32);
            let (x0, x1) = (
                xs.clone().fold(1f32, f32::min).max(0.0),
                xs.fold(0f32, f32::max).min(1.0),
            );
            let (y0, y1) = (
                ys.clone().fold(1f32, f32::min).max(0.0),
                ys.fold(0f32, f32::max).min(1.0),
            );
            Some(Line {
                text,
                rect: Rect {
                    x: x0,
                    y: y0,
                    w: (x1 - x0).max(0.0),
                    h: (y1 - y0).max(0.0),
                },
                // Read with its error correction intact, so as sure as text gets.
                score: 1.0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> RgbImage {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
        image::open(format!("{path}{name}")).unwrap().to_rgb8()
    }

    #[test]
    fn a_code_in_a_screenshot_is_read_with_its_box() {
        let found = codes(&fixture("qr.png"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "https://gyotaku.app/qr-test");
        // The code sits in the middle of the card, below its heading.
        let r = found[0].rect;
        assert!(r.x > 0.2 && r.x + r.w < 0.8, "{r:?}");
        assert!(r.y > 0.15 && r.y + r.h < 0.85, "{r:?}");
        assert!(r.w > 0.2 && r.h > 0.2, "{r:?}");
    }

    // What looking costs on a 2x screenshot with no code in it, which is
    // nearly all of them: cargo test -p gyotaku-ocr --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_long_looking_takes() {
        let small = fixture("settings.png");
        let mut big = RgbImage::new(3024, 1964);
        Resizer::new()
            .resize(&small, &mut big, &ResizeOptions::new())
            .unwrap();
        let t = std::time::Instant::now();
        for _ in 0..20 {
            assert!(codes(&big).is_empty());
        }
        eprintln!("3024x1964, no code: {:?} each", t.elapsed() / 20);
        let with = fixture("qr.png");
        let t = std::time::Instant::now();
        for _ in 0..20 {
            assert_eq!(codes(&with).len(), 1);
        }
        eprintln!("640x480, one code: {:?} each", t.elapsed() / 20);
    }

    #[test]
    fn a_code_is_still_read_at_four_times_the_size() {
        let small = fixture("qr.png");
        let mut big = RgbImage::new(small.width() * 4, small.height() * 4);
        Resizer::new()
            .resize(&small, &mut big, &ResizeOptions::new())
            .unwrap();
        let found = codes(&big);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "https://gyotaku.app/qr-test");
    }

    #[test]
    fn screenshots_without_one_have_none() {
        assert!(codes(&fixture("settings.png")).is_empty());
        assert!(codes(&fixture("bars.png")).is_empty());
        assert!(codes(&RgbImage::new(8, 8)).is_empty());
    }
}
