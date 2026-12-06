//! What a screenshot shows, as opposed to what it says: OpenAI's CLIP ViT-B/32
//! turns a picture and a few typed words into vectors that point the same way
//! when they're about the same thing, so "cat" finds the shot with a cat in it
//! even though no text says so.
//!
//! The int8 export is used for both halves. On an M-series CPU the vision half
//! takes about 47 ms a screenshot on one thread, the same as fp32, at a
//! quarter of the download and half the memory, and it found the same shots
//! on 55 test screenshots (notes.md). Smaller "mobile" models were slower on a
//! CPU, and the better ones cost two to four times as much per screenshot.

use std::collections::HashMap;

use anyhow::{Context, Result};
use fast_image_resize::{FilterType, ResizeAlg, ResizeOptions, Resizer};
use image::RgbImage;
use ort::{session::Session, value::Tensor};

use crate::{load, load_runtime, models};

/// How many numbers describe one picture or one query.
pub const DIM: usize = 512;

const SIDE: u32 = 224;
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const STD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];

/// Turns screenshots into vectors. Kept by the reader while it reads.
pub struct Pictures {
    session: Session,
}

impl Pictures {
    /// Downloads the text half too, so the window finds it there and never
    /// waits on a download while someone types.
    pub fn new(threads: usize) -> Result<Self> {
        load_runtime()?;
        models::ensure(&models::CLIP_TEXT)?;
        models::ensure(&models::CLIP_MERGES)?;
        Ok(Self {
            session: load(&models::CLIP_VISION, threads)?,
        })
    }

    /// A unit vector for the picture. The middle square is what's looked at,
    /// as CLIP was trained to, which for a screen is everything but the edges.
    pub fn embed(&mut self, img: &RgbImage) -> Result<Vec<f32>> {
        let (w, h) = (img.width(), img.height());
        let side = w.min(h);
        let mut square = RgbImage::new(SIDE, SIDE);
        Resizer::new().resize(
            img,
            &mut square,
            &ResizeOptions::new()
                .crop(
                    ((w - side) / 2) as f64,
                    ((h - side) / 2) as f64,
                    side as f64,
                    side as f64,
                )
                .resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom)),
        )?;
        let plane = (SIDE * SIDE) as usize;
        let mut pixels = vec![0f32; plane * 3];
        for (i, px) in square.pixels().enumerate() {
            for c in 0..3 {
                pixels[c * plane + i] = (px[c] as f32 / 255.0 - MEAN[c]) / STD[c];
            }
        }
        let input = Tensor::from_array(([1usize, 3, SIDE as usize, SIDE as usize], pixels))?;
        let outputs = self.session.run(ort::inputs!["pixel_values" => input])?;
        let (_, v) = outputs["image_embeds"].try_extract_tensor::<f32>()?;
        Ok(unit(v))
    }
}

/// Turns what's typed into a vector to hold up against the pictures. Kept by
/// the window, and only while picture search is on.
pub struct Words {
    session: Session,
    bpe: Bpe,
}

impl Words {
    /// Whether the reader has downloaded what this needs yet.
    pub fn ready() -> bool {
        models::present(&models::CLIP_TEXT) && models::present(&models::CLIP_MERGES)
    }

    pub fn new() -> Result<Self> {
        load_runtime()?;
        let merges = std::fs::read_to_string(models::ensure(&models::CLIP_MERGES)?)
            .context("reading the CLIP vocabulary")?;
        Ok(Self {
            session: load(&models::CLIP_TEXT, 1)?,
            bpe: Bpe::new(&merges),
        })
    }

    pub fn embed(&mut self, query: &str) -> Result<Vec<f32>> {
        let ids = self.bpe.encode(query);
        let input = Tensor::from_array(([1usize, ids.len()], ids))?;
        let outputs = self.session.run(ort::inputs!["input_ids" => input])?;
        let (_, v) = outputs["text_embeds"].try_extract_tensor::<f32>()?;
        Ok(unit(v))
    }
}

fn unit(v: &[f32]) -> Vec<f32> {
    let norm = v
        .iter()
        .map(|x| x * x)
        .sum::<f32>()
        .sqrt()
        .max(f32::EPSILON);
    v.iter().map(|x| x / norm).collect()
}

const START: i64 = 49406;
const END: i64 = 49407;
const CONTEXT: usize = 77;

/// CLIP's byte-level BPE, in the few lines it takes. The vocabulary isn't
/// shipped: it's the 256 byte symbols, the same with `</w>`, one entry per
/// merge in order and the two markers, which rebuilds the published
/// vocab.json exactly.
struct Bpe {
    ranks: HashMap<(String, String), usize>,
    ids: HashMap<String, i64>,
    bytes: [char; 256],
}

impl Bpe {
    fn new(merges: &str) -> Self {
        let (listed, bytes) = byte_chars();
        let mut ids = HashMap::new();
        for c in listed {
            ids.insert(c.to_string(), ids.len() as i64);
        }
        for c in listed {
            ids.insert(format!("{c}</w>"), ids.len() as i64);
        }
        let mut ranks = HashMap::new();
        for line in merges.lines().skip(1).take(49152 - 256 - 2) {
            let Some((a, b)) = line.split_once(' ') else {
                continue;
            };
            ranks.insert((a.to_owned(), b.to_owned()), ranks.len());
            ids.insert(format!("{a}{b}"), ids.len() as i64);
        }
        Self { ranks, ids, bytes }
    }

    /// Always CONTEXT ids long: start, the words, end, then end again as
    /// padding (the model reads its answer off the first end).
    fn encode(&self, text: &str) -> Vec<i64> {
        let mut out = vec![START];
        for word in words(&text.to_lowercase()) {
            for piece in self.word(&word) {
                if let Some(&id) = self.ids.get(&piece) {
                    out.push(id);
                }
            }
        }
        out.truncate(CONTEXT - 1);
        out.resize(CONTEXT, END);
        out
    }

    fn word(&self, word: &str) -> Vec<String> {
        let mut parts: Vec<String> = word
            .bytes()
            .map(|b| self.bytes[b as usize].to_string())
            .collect();
        if let Some(last) = parts.last_mut() {
            last.push_str("</w>");
        }
        loop {
            let best = parts
                .windows(2)
                .enumerate()
                .filter_map(|(i, p)| {
                    self.ranks
                        .get(&(p[0].clone(), p[1].clone()))
                        .map(|&r| (r, i))
                })
                .min();
            let Some((_, i)) = best else { break };
            let joined = format!("{}{}", parts[i], parts[i + 1]);
            parts.splice(i..i + 2, [joined]);
        }
        parts
    }
}

/// The pieces CLIP splits text into before BPE: runs of letters, single
/// digits, runs of anything else that isn't space, and the English
/// contractions on their own.
fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '\'' {
            let rest: String = chars[i + 1..chars.len().min(i + 3)].iter().collect();
            if let Some(t) = ["re", "ve", "ll", "s", "t", "m", "d"]
                .iter()
                .find(|t| rest.starts_with(**t))
            {
                out.push(format!("'{t}"));
                i += 1 + t.len();
                continue;
            }
        }
        let start = i;
        if c.is_alphabetic() {
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
        } else if c.is_numeric() {
            i += 1;
        } else {
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !chars[i].is_alphabetic()
                && !chars[i].is_numeric()
            {
                i += 1;
            }
        }
        out.push(chars[start..i].iter().collect());
    }
    out
}

/// GPT-2's mapping of bytes to printable characters: printable bytes stand
/// for themselves and the rest are moved past 255. Returned twice, in the
/// order the vocabulary lists them and indexed by byte value.
fn byte_chars() -> ([char; 256], [char; 256]) {
    let mut order: Vec<u32> = (b'!' as u32..=b'~' as u32)
        .chain(0xA1..=0xAC)
        .chain(0xAE..=0xFF)
        .collect();
    let mut chars = order.clone();
    for b in 0..256u32 {
        if !order.contains(&b) {
            order.push(b);
            chars.push(256 + chars.len() as u32 - 188);
        }
    }
    let mut listed = ['\0'; 256];
    let mut by_byte = ['\0'; 256];
    for (i, (&b, &c)) in order.iter().zip(&chars).enumerate() {
        let c = char::from_u32(c).unwrap_or('\0');
        listed[i] = c;
        by_byte[b as usize] = c;
    }
    (listed, by_byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_clip() {
        assert_eq!(
            words("it's 3pm, café!! #10432"),
            [
                "it", "'s", "3", "pm", ",", "café", "!!", "#", "1", "0", "4", "3", "2"
            ]
        );
    }

    #[test]
    fn byte_table_is_gpt2s() {
        let (listed, by_byte) = byte_chars();
        assert_eq!(listed[0], '!');
        assert_eq!(by_byte[b'a' as usize], 'a');
        // Space is the 33rd byte moved past 255.
        assert_eq!(by_byte[b' ' as usize], '\u{120}');
    }

    // Needs the vocabulary, which is a download:
    // GYOTAKU_CLIP_MERGES=path/to/clip-vit-b32-merges.txt cargo test -p gyotaku-ocr -- --ignored
    #[test]
    #[ignore]
    fn encodes_like_clip() {
        let path = std::env::var("GYOTAKU_CLIP_MERGES").expect("GYOTAKU_CLIP_MERGES");
        let bpe = Bpe::new(&std::fs::read_to_string(path).unwrap());
        let ids = bpe.encode("A photo of a cat");
        assert_eq!(ids[..7], [49406, 320, 1125, 539, 320, 2368, 49407]);
        assert_eq!(ids.len(), CONTEXT);
        assert!(ids[7..].iter().all(|&i| i == END));
    }
}
