//! OCR for screenshots: PP-OCRv6 detection and recognition models running on
//! ONNX Runtime, with the pre and post processing written for this project.

mod det;
mod lookalikes;
mod models;
mod picture;
mod qr;
mod rec;

use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use gyotaku_core::{Line, Rect, Script};
use image::RgbImage;
use ort::session::{Session, builder::GraphOptimizationLevel};

pub use models::{Download, models_dir, watch_downloads};
pub use picture::{DIM as PICTURE_DIM, Pictures, Words};
// On its own for a caller with a text reader of its own, like a phone's,
// which never calls `Ocr::read`: a QR code is noise to that reader too.
pub use qr::codes as qr_codes;

// Lines the recognizer isn't at least this sure about are mostly icons read as
// letters. Paddle's default.
const MIN_SCORE: f32 = 0.5;

pub struct Ocr {
    det: Session,
    rec: Session,
    alphabet: Vec<String>,
    /// Recognizers for the scripts turned on in settings, on top of the
    /// default one.
    extra: Vec<Recognizer>,
}

struct Recognizer {
    script: Script,
    session: Session,
    alphabet: Vec<String>,
    /// The narrowest batch it is given, see `rec::PADDLE_MIN_WIDTH`.
    min_width: u32,
}

impl Ocr {
    /// Loads the models, downloading them on first use. `threads` is how many
    /// cores one screenshot may use, `scripts` the extra writing systems to
    /// read.
    pub fn new(threads: usize, scripts: &[Script]) -> Result<Self> {
        load_runtime()?;
        let det = load(&models::DET, threads)?;
        let rec = load(&models::REC, threads)?;
        let alphabet = rec::alphabet(&rec)?;
        let extra = scripts
            .iter()
            .map(|&script| {
                let session = load(model_for(script), threads)?;
                let alphabet = rec::alphabet(&session)?;
                Ok(Recognizer {
                    script,
                    session,
                    alphabet,
                    min_width: min_width_for(script),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            det,
            rec,
            alphabet,
            extra,
        })
    }

    pub fn read(&mut self, img: &RgbImage) -> Result<Vec<Line>> {
        // Nothing readable fits in a sliver, and the models would choke on it.
        if img.width() < 8 || img.height() < 8 {
            return Ok(Vec::new());
        }
        let regions = det::detect(&mut self.det, img)?;
        let mut lines = self.recognize(img, &regions)?;
        // What a QR code says, which no text model can read off it.
        lines.extend(qr::codes(img));
        Ok(lines)
    }

    /// Reads only the text that `known` doesn't already account for: the
    /// boxes, in the same normalized coordinates as `Line::rect`, of lines
    /// something else has read well. For a caller with a faster reader of
    /// its own that knows fewer scripts, like a phone's built in one, so the
    /// slow recognizers here are spent only on what that one left.
    ///
    /// With nothing left over, no recognizer runs at all.
    pub fn read_rest(&mut self, img: &RgbImage, known: &[Rect]) -> Result<Vec<Line>> {
        if img.width() < 8 || img.height() < 8 {
            return Ok(Vec::new());
        }
        let (w, h) = (img.width() as f32, img.height() as f32);
        let rest: Vec<det::Region> = det::detect(&mut self.det, img)?
            .into_iter()
            .filter(|r| {
                let rect = Rect {
                    x: r.x0 as f32 / w,
                    y: r.y0 as f32 / h,
                    w: r.width() as f32 / w,
                    h: r.height() as f32 / h,
                };
                // A box about as long as it is thick holds a character or
                // two at most, an icon far more often, and a read of one
                // character is thrown away anyway (see `worth_keeping`).
                long_enough(r) && covered(&rect, known) < COVERED
            })
            .collect();
        if rest.is_empty() {
            return Ok(Vec::new());
        }
        self.recognize(img, &rest)
    }

    fn recognize(&mut self, img: &RgbImage, regions: &[det::Region]) -> Result<Vec<Line>> {
        let mut texts = rec::recognize(
            &mut self.rec,
            &self.alphabet,
            img,
            regions,
            rec::PADDLE_MIN_WIDTH,
        )?;

        // Only the lines the default reader stumbled on get a second read,
        // which keeps it to about a fifth more time on a typical screenshot
        // instead of nearly double. The extra readers take their turn in the
        // order they are listed, each asked about the lines as the ones
        // before it left them. Readers of scripts that are taken for each
        // other are the exception: they answer together, for the same lines,
        // and the screenshot decides between them, see `settle`.
        for turn in turns(&self.extra.iter().map(|e| e.script).collect::<Vec<_>>()) {
            let beside: Vec<Script> = turn.iter().map(|&n| self.extra[n].script).collect();
            let mut seconds = Vec::with_capacity(turn.len());
            for n in turn {
                let extra = &mut self.extra[n];
                let unsure: Vec<usize> = (0..regions.len())
                    .filter(|&i| second_read(extra.script, &texts[i]))
                    .collect();
                let mut reads: Vec<Option<rec::Read>> = vec![None; regions.len()];
                if !unsure.is_empty() {
                    let picked: Vec<det::Region> = unsure.iter().map(|&i| regions[i]).collect();
                    let again = rec::recognize(
                        &mut extra.session,
                        &extra.alphabet,
                        img,
                        &picked,
                        extra.min_width,
                    )?;
                    for (&i, read) in unsure.iter().zip(again) {
                        // Tidied first, so a line it only made Latin again
                        // doesn't count as having found the script.
                        reads[i] = Some(tidy(extra.script, read));
                    }
                }
                seconds.push(Second {
                    script: extra.script,
                    sure: sure_for(extra.script, &beside),
                    reads,
                });
            }
            settle(&mut texts, &seconds);
        }

        let (w, h) = (img.width() as f32, img.height() as f32);
        Ok(regions
            .iter()
            .zip(texts)
            .filter(|(_, read)| read.score >= MIN_SCORE && worth_keeping(&read.text))
            .map(|(r, read)| Line {
                text: read.text.trim().to_owned(),
                rect: Rect {
                    x: r.x0 as f32 / w,
                    y: r.y0 as f32 / h,
                    w: r.width() as f32 / w,
                    h: r.height() as f32 / h,
                },
                score: read.score,
            })
            .collect())
    }
}

// What `read_rest` won't bother with: on a phone each line handed to the
// extra recognizers costs about a second, and most boxes this short are
// icons the other reader rightly ignored.
const SHORTEST: f32 = 1.3;

fn long_enough(r: &det::Region) -> bool {
    let (w, h) = (r.width() as f32, r.height() as f32);
    w.max(h) >= SHORTEST * w.min(h)
}

// A detected line counts as already read when this much of its length lies
// under lines the caller vouched for. Never all of it: two readers don't end
// a line at the same pixel.
const COVERED: f32 = 0.7;

/// How much of the length of `rect` is under `known`, 0 to 1.
///
/// Measured along the line, not by area. The detector here pads its boxes
/// taller than a phone's reader draws them, so by area a line both had read
/// in full came out about half covered, and was read again for nothing. A
/// known box counts when it sits on the same line, which is when the two
/// overlap by half the height of the shorter. Lengths are added up, so a
/// line the other reader split into words still counts as whole.
fn covered(rect: &Rect, known: &[Rect]) -> f32 {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return 1.0;
    }
    let under: f32 = known
        .iter()
        .filter(|k| {
            let h = (rect.y + rect.h).min(k.y + k.h) - rect.y.max(k.y);
            h >= 0.5 * rect.h.min(k.h)
        })
        .map(|k| ((rect.x + rect.w).min(k.x + k.w) - rect.x.max(k.x)).max(0.0))
        .sum();
    (under / rect.w).min(1.0)
}

/// What one extra reader made of the lines it was asked about, by line.
struct Second {
    script: Script,
    /// How sure a read of its has to be to be taken, see `sure_for`.
    sure: f32,
    reads: Vec<Option<rec::Read>>,
}

/// Puts the reads of the extra readers that answered together in place of
/// what was there, where they are better. One reader on its own is simply
/// believed where it is.
///
/// Between readers of scripts that are taken for each other the score of a
/// line can't settle which to believe. A recognizer shown a script it
/// doesn't know answers anyway, and one of them does it with confidence:
/// the Bengali reader gave Hindi lines about 0.95, and beat the right
/// Devanagari read on a quarter of the lines of a Hindi page. So the
/// screenshot is put to a vote first. Each line goes to the reader surest
/// of it, the reader with the most lines is taken to be the script the
/// screenshot is in, and it has the first say on every line. The others get
/// the lines it could make nothing of, which is what keeps a line of Bangla
/// on a Hindi page.
fn settle(texts: &mut [rec::Read], seconds: &[Second]) {
    let mut lines_won = vec![0usize; seconds.len()];
    for (i, old) in texts.iter().enumerate() {
        let surest = (0..seconds.len())
            .filter_map(|n| take(&seconds[n], i, old).map(|read| (n, read.score)))
            .max_by(|a, b| {
                a.1.total_cmp(&b.1)
                    .then(place(seconds[b.0].script).cmp(&place(seconds[a.0].script)))
            });
        if let Some((n, _)) = surest {
            lines_won[n] += 1;
        }
    }
    // Most lines first; a tie goes by the script's place in `Script::ALL`,
    // never by the order in the config.
    let mut say: Vec<usize> = (0..seconds.len()).collect();
    say.sort_by_key(|&n| (std::cmp::Reverse(lines_won[n]), place(seconds[n].script)));

    let chosen: Vec<Option<rec::Read>> = texts
        .iter()
        .enumerate()
        .map(|(i, old)| say.iter().find_map(|&n| take(&seconds[n], i, old)).cloned())
        .collect();
    for (text, new) in texts.iter_mut().zip(chosen) {
        if let Some(new) = new {
            *text = new;
        }
    }
}

/// A reader's go at one line, if it is fit to replace `old`: better than
/// it, and as sure as this reader has to be.
fn take<'a>(second: &'a Second, line: usize, old: &rec::Read) -> Option<&'a rec::Read> {
    second.reads[line]
        .as_ref()
        .filter(|new| new.score >= second.sure && better(second.script, new, old))
}

/// The extra readers in turns, by their place in `scripts`: one at a time in
/// the order they are listed, except that readers of scripts that are taken
/// for each other share the turn of the first of them.
fn turns(scripts: &[Script]) -> Vec<Vec<usize>> {
    let mut turns: Vec<Vec<usize>> = Vec::new();
    for (n, &script) in scripts.iter().enumerate() {
        let with = turns
            .iter_mut()
            .find(|turn| turn.iter().any(|&m| rivals(scripts[m], script)));
        match with {
            Some(turn) => turn.push(n),
            None => turns.push(vec![n]),
        }
    }
    turns
}

/// Whether the readers of two scripts take each other's text for their own.
/// The Bengali one gave lines of Hindi 0.86 to 0.96, and the Devanagari one
/// read a Bangla shopping list as "खाजक वाजांत्रत जालिका" at 0.79.
fn rivals(a: Script, b: Script) -> bool {
    use Script::{Bengali, Devanagari};
    matches!((a, b), (Devanagari, Bengali) | (Bengali, Devanagari))
}

fn place(script: Script) -> usize {
    Script::ALL
        .iter()
        .position(|&s| s == script)
        .unwrap_or(usize::MAX)
}

fn model_for(script: Script) -> &'static models::Model {
    match script {
        Script::Devanagari => &models::DEVANAGARI,
        Script::Cyrillic => &models::CYRILLIC,
        Script::Bengali => &models::BENGALI,
    }
}

fn min_width_for(script: Script) -> u32 {
    match script {
        Script::Devanagari | Script::Cyrillic => rec::PADDLE_MIN_WIDTH,
        // Not a paddle model, and several times the cost of one per pixel.
        Script::Bengali => 96,
    }
}

fn in_script(script: Script, c: char) -> bool {
    match script {
        Script::Devanagari => ('\u{0900}'..='\u{097F}').contains(&c),
        Script::Cyrillic => lookalikes::is_cyrillic(c),
        Script::Bengali => ('\u{0980}'..='\u{09FF}').contains(&c),
    }
}

// Hindi read by the default reader comes back as a few confident-looking Latin
// letters (पुणे महानगरपालिका as "yut HETATRUTOT", 0.66) or as nothing. On
// screenshots with no Hindi at all, about a fifth of lines fall under this,
// mostly icons.
const RECHECK_BELOW: f32 = 0.9;

// A line that's half English and half Hindi reads the English confidently and
// leaves the Hindi out, "Order #4021 का स्टेटस" as "Order #4021" at 0.95. What
// gives it away is the gap: 24 steps of nothing where the Hindi was. Lines
// that read in full have gaps of 2 to 5, and on 441 confident lines from real
// screenshots only 25 had one of 8 or more.
const GAP_STEPS: usize = 8;

/// Whether a line read by the default reader is worth reading again as
/// `script`.
fn second_read(script: Script, read: &rec::Read) -> bool {
    read.score < RECHECK_BELOW
        || read.gap >= GAP_STEPS
        || read.text.chars().any(|c| in_script(script, c))
}

/// Whether the second read should replace the first: only when it's surer
/// and found the script it's for. Its alphabet has Latin letters too, but the
/// default reader stays in charge of everything else, so turning a script on
/// never changes how an English or Chinese line reads. Without this, a price
/// "₹1,250.00" came back as "ऱ 1,250.00", and Chinese as stray letters.
fn better(script: Script, new: &rec::Read, old: &rec::Read) -> bool {
    new.score > old.score && found(script, &new.text)
}

/// Whether a reader found the script it's for in what it read.
fn found(script: Script, text: &str) -> bool {
    match script {
        // One letter of it is enough.
        Script::Devanagari | Script::Cyrillic => text.chars().any(|c| in_script(script, c)),
        // Not for this reader, which puts a letter or two of its own into
        // text it can't read: Russian came back as Latin letters that look
        // like it with one of them in, "Язык" as "স3bIK" at 0.96, surer than
        // the Cyrillic reader was of the word. So it takes a word written
        // in it: two of its characters or more, and more of them than Latin
        // letters, which a danda read as a capital I still passes.
        Script::Bengali => text.split_whitespace().any(|word| {
            let own = word.chars().filter(|&c| in_script(script, c)).count();
            own >= 2 && own > word.chars().filter(char::is_ascii_alphabetic).count()
        }),
    }
}

/// How sure a script's reader has to be before its read is taken, beyond
/// being `better`. `beside` is the readers answering together, itself
/// included. A recognizer shown a script it doesn't know still answers, in
/// its own letters, and this is what keeps those answers out.
fn sure_for(script: Script, beside: &[Script]) -> f32 {
    match script {
        // Only beside the Bengali reader, to tell its script from theirs:
        // most real Hindi and Marathi lines read at 0.91 to 0.99, the Bangla
        // it can't read at 0.58 to 0.89 over 40 lines. The short rows of an
        // app's Hindi that read under the bar ("संदेश भेजें" and "लॉग आउट" at
        // 0.89) are the price.
        Script::Devanagari if beside.contains(&Script::Bengali) => 0.9,
        // Otherwise it is believed wherever it is better, as it always was.
        // No bar would keep those rows and turn the Bangla away.
        Script::Devanagari => 0.0,
        Script::Cyrillic => 0.0,
        // Real Bangla lines read from 0.89 up, so there is less room. This
        // one is not told apart from Hindi by its score: it gave Hindi
        // lines 0.86 to 0.96. With both scripts on the surer read wins,
        // which is the Devanagari one's on Hindi.
        Script::Bengali => 0.85,
    }
}

/// Cleans up what an extra recognizer read before it's weighed against the
/// first read.
fn tidy(script: Script, mut read: rec::Read) -> rec::Read {
    match script {
        // Share no letters with Latin, so there's nothing to sort out.
        Script::Devanagari | Script::Bengali => {}
        Script::Cyrillic => read.text = lookalikes::one_script_per_word(&read.text),
    }
    read
}

/// UI icons get detected as text and come back as one confident character: a
/// bell reads as 白, a grid as 品, a hamburger menu as 三. A lone character is
/// never something anyone searches for, so those go.
fn worth_keeping(text: &str) -> bool {
    text.trim().chars().count() > 1
}

/// ONNX Runtime is loaded at run time rather than linked in, see
/// `models::runtime` for why. Once per process.
fn load_runtime() -> Result<()> {
    static LOADED: OnceLock<()> = OnceLock::new();
    if LOADED.get().is_some() {
        return Ok(());
    }
    let lib = models::runtime()?;
    ort::init_from(&lib)
        .map_err(|e| anyhow::anyhow!("loading {}: {e}", lib.display()))?
        .commit();
    let _ = LOADED.set(());
    Ok(())
}

/// A model file that won't load is damaged (a disk filling up mid-write, a
/// file someone edited): it's deleted, so the next start downloads it again
/// instead of failing the same way forever.
fn load(model: &models::Model, threads: usize) -> Result<Session> {
    let path = models::ensure(model)?;
    session(&path, threads).inspect_err(|_| {
        let _ = std::fs::remove_file(&path);
    })
}

fn session(model: &Path, threads: usize) -> Result<Session> {
    let build = || -> ort::Result<Session> {
        // No arena and no memory pattern: every screenshot is a different size,
        // so both just hold on to the peak of the biggest one forever.
        Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_intra_threads(threads)?
            .with_execution_providers([ort::ep::CPU::default()
                .with_arena_allocator(false)
                .build()])?
            .with_memory_pattern(false)?
            .commit_from_file(model)
    };
    build().with_context(|| format!("loading {}", model.display()))
}

pub fn load_image(path: &Path) -> Result<RgbImage> {
    let img = open_image(path).with_context(|| format!("decoding {}", path.display()))?;
    Ok(img.into_rgb8())
}

/// Anything that would need more than this to decode is refused rather than
/// loaded. 256 MB is a 64 megapixel image, far past any screen, and a stray
/// panorama or giant scan shouldn't be able to push a small laptop into swap.
const MAX_DECODE_BYTES: u64 = 256 * 1024 * 1024;

/// Opens an image by what's in the file, not its extension (a `.png` that's
/// really a jpeg still works), with a cap on how much memory decoding it may
/// take.
pub fn open_image(path: &Path) -> Result<image::DynamicImage> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    Ok(reader.decode()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rec::Read;

    fn read(text: &str, score: f32, gap: usize) -> Read {
        Read {
            text: text.into(),
            score,
            gap,
        }
    }

    const HINDI: Script = Script::Devanagari;
    const BANGLA: Script = Script::Bengali;

    /// Whether `script`'s reader, answering together with `beside`, gets
    /// its read of a line taken in place of `old`.
    fn taken(script: Script, beside: &[Script], new: &Read, old: &Read) -> bool {
        let second = Second {
            script,
            sure: sure_for(script, beside),
            reads: vec![Some(new.clone())],
        };
        take(&second, 0, old).is_some()
    }

    // The readings below are what the two models gave on real test images.
    #[test]
    fn confident_whole_lines_are_left_alone() {
        assert!(!second_read(
            HINDI,
            &read("Your invoice from Fern & Co", 0.981, 2)
        ));
        assert!(!second_read(HINDI, &read("请输入验证码 482913", 0.99, 4)));
    }

    #[test]
    fn unsure_lines_and_lines_with_holes_get_a_second_read() {
        assert!(second_read(HINDI, &read("yut HETATRUTOT", 0.655, 4)));
        assert!(second_read(HINDI, &read("Order #4021 ", 0.945, 24)));
        assert!(second_read(HINDI, &read("", 0.0, 48)));
    }

    #[test]
    fn hindi_replaces_what_the_default_reader_made_of_it() {
        let old = read("Order #4021 ", 0.945, 24);
        let new = read("Order #4021 का स्टेटस", 0.975, 2);
        assert!(better(HINDI, &new, &old));
    }

    #[test]
    fn the_default_reader_keeps_everything_else() {
        // Surer, but no Devanagari in it: an English line stays as read.
        let old = read("Gate 14· Seat 22A·PNR K7Q2ZD", 0.960, 3);
        assert!(!better(
            HINDI,
            &read("Gate 14 · Seat 22A · PNR K7Q2ZD", 0.983, 3),
            &old
        ));
        // A stray Devanagari letter, but less sure: the rupee sign stays.
        let old = read("₹1,250.00", 0.943, 5);
        assert!(!better(HINDI, &read("ऱ 1,250.00", 0.888, 5), &old));
    }

    const RUSSIAN: Script = Script::Cyrillic;

    #[test]
    fn russian_replaces_what_the_default_reader_made_of_it() {
        // The default reader keeps the digits and drops every letter.
        let old = read("3  58-301", 0.97, 12);
        assert!(second_read(RUSSIAN, &old));
        let new = read("Заказ № 58-301 оформлен", 0.996, 2);
        assert!(better(RUSSIAN, &new, &old));
    }

    #[test]
    fn russian_keeps_latin_words_latin() {
        let new = tidy(RUSSIAN, read("Error: соnnеction refused означает", 0.98, 2));
        assert_eq!(new.text, "Error: connection refused означает");
    }

    #[test]
    fn an_english_line_stays_the_default_readers() {
        // Made up: surer, with Cyrillic twins in it, but all Latin once
        // tidied, so it found no Russian.
        let old = read("conection refused", 0.85, 3);
        let new = tidy(RUSSIAN, read("соnnеction refused", 0.95, 2));
        assert!(!better(RUSSIAN, &new, &old));
    }

    #[test]
    fn hindi_is_kept_as_read() {
        let new = tidy(HINDI, read("Order #4021 का स्टेटस", 0.975, 2));
        assert_eq!(new.text, "Order #4021 का स्टेटस");
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn a_line_someone_else_read_is_covered() {
        let line = rect(0.10, 0.20, 0.50, 0.03);
        // The same line, boxed a little differently by another reader.
        assert!(covered(&line, &[rect(0.09, 0.198, 0.52, 0.034)]) >= COVERED);
        // Boxed tight around the letters, half the height of ours.
        assert!(covered(&line, &[rect(0.10, 0.207, 0.50, 0.016)]) >= COVERED);
        // Split in two by the other reader.
        let halves = [rect(0.10, 0.20, 0.24, 0.03), rect(0.36, 0.20, 0.24, 0.03)];
        assert!(covered(&line, &halves) >= COVERED);
    }

    #[test]
    fn a_line_nobody_read_is_not() {
        let line = rect(0.10, 0.20, 0.50, 0.03);
        assert_eq!(covered(&line, &[]), 0.0);
        // The line above it, and a word that only clips its start.
        assert!(covered(&line, &[rect(0.10, 0.16, 0.50, 0.03)]) < COVERED);
        assert!(covered(&line, &[rect(0.05, 0.20, 0.12, 0.03)]) < COVERED);
    }

    // What the two readers gave for one line of a screenshot of Bengali
    // Wikipedia. The scores are theirs; the gaps weren't noted and don't
    // matter here, the first read is unsure enough on its own.
    #[test]
    fn bangla_replaces_what_the_default_reader_made_of_it() {
        let old = read("GERNAGTGGARANA", 0.51, 0);
        assert!(second_read(BANGLA, &old));
        let new = read("অংশগ্রহণ করুন ও জিতে নিন আকর্ষণীয় পুরস্কার|", 0.98, 0);
        assert!(taken(BANGLA, &[BANGLA], &new, &old));
        // Each script only answers for its own letters.
        assert!(!better(HINDI, &new, &old));
    }

    // What the Bengali reader made of three lines of Russian, and how sure
    // it was. The Cyrillic reader gave the first 0.86.
    #[test]
    fn a_stray_bengali_letter_is_not_bangla() {
        let old = read("R3bIK", 0.55, 0);
        for (junk, score) in [
            ("স3bIK", 0.96),
            ("yBenoMযeHMস", 0.94),
            ("npoCসT ObITb OCTOpOXHbIMM. Lllkonbl M", 0.96),
        ] {
            assert!(!taken(BANGLA, &[BANGLA], &read(junk, score, 0), &old));
        }
        // Bangla beside English, or in its own digits, is still Bangla, and
        // so is a word whose danda was read as a capital I.
        for line in [
            "Wi-Fi নেটওয়ার্কে যুক্ত হোন",
            "১০:২০ pm ১১/১০/২৬",
            "৫ কেজি",
            "যাবেI",
        ] {
            assert!(taken(BANGLA, &[BANGLA], &read(line, 0.96, 0), &old));
        }
    }

    // What the Devanagari reader made of two screenshots with no Hindi in
    // them, and of one with. Beside the Bengali reader it has to be sure.
    #[test]
    fn beside_the_bengali_reader_a_script_it_cannot_read_is_left_alone() {
        let old = read("GAIGAAG3", 0.59, 0);
        assert!(second_read(HINDI, &old));
        let both = [HINDI, BANGLA];
        assert!(!taken(
            HINDI,
            &both,
            &read("खाजक वाजांत्रत जालिका", 0.79, 0),
            &old
        ));
        assert!(!taken(HINDI, &both, &read("रेलिर्य मार", 0.84, 0), &old));
        assert!(taken(HINDI, &both, &read("कल सुबह 9 बजे बैठक", 0.99, 0), &old));
        // The Bengali reader still takes the same line.
        let bangla = read("আজকের বাজারের তালিকা", 0.97, 0);
        assert!(taken(BANGLA, &both, &bangla, &old));
    }

    // Two rows of a settings screen in Hindi, with the scores the
    // Devanagari reader gave them. The default reader's own weren't noted;
    // it made "313" of the second.
    #[test]
    fn without_the_bengali_reader_devanagari_is_believed_as_it_always_was() {
        let old = read("313", 0.62, 0);
        for row in ["संदेश भेजें", "लॉग आउट"] {
            let new = read(row, 0.89, 0);
            assert!(taken(HINDI, &[HINDI], &new, &old));
            // The price of telling the two scripts apart.
            assert!(!taken(HINDI, &[HINDI, BANGLA], &new, &old));
        }
        // The Bengali reader's bar is its own, with or without company.
        assert_eq!(
            sure_for(BANGLA, &[BANGLA]),
            sure_for(BANGLA, &[HINDI, BANGLA])
        );
        // And Cyrillic, which nothing here is taken for, has none.
        assert_eq!(sure_for(RUSSIAN, &[RUSSIAN]), 0.0);
    }

    // Devanagari and Bengali answer together wherever they are listed;
    // Cyrillic takes its own turn, in its place.
    #[test]
    fn readers_of_scripts_taken_for_each_other_share_a_turn() {
        assert_eq!(turns(&[HINDI, RUSSIAN]), [vec![0], vec![1]]);
        assert_eq!(turns(&[RUSSIAN, HINDI]), [vec![0], vec![1]]);
        assert_eq!(turns(&[HINDI, RUSSIAN, BANGLA]), [vec![0, 2], vec![1]]);
        assert_eq!(turns(&[RUSSIAN, BANGLA, HINDI]), [vec![0], vec![1, 2]]);
        assert_eq!(turns(&[BANGLA]), [vec![0]]);
        assert!(turns(&[]).is_empty());
    }

    fn second(script: Script, reads: &[(&str, f32)]) -> Second {
        Second {
            script,
            // Only ever the two of them in these tests.
            sure: sure_for(script, &[HINDI, BANGLA]),
            reads: reads.iter().map(|&(t, s)| Some(read(t, s, 0))).collect(),
        }
    }

    // A Hindi page with both extra readers on. The Bengali reader is surer
    // of the second line than the Devanagari one, and wrong; the page as a
    // whole is still Hindi, and both orders in the config say so.
    #[test]
    fn the_script_of_the_page_decides_a_line_the_scores_get_wrong() {
        let first = vec![
            read("yut HETA", 0.6, 0),
            read("TRUTOT", 0.6, 0),
            read("RAT", 0.6, 0),
        ];
        let hindi = [
            ("भारत गणराज्य", 0.98),
            ("दक्षिण एशिया", 0.93),
            ("नई दिल्ली", 0.97),
        ];
        let junk = [
            ("ভাবত গণবাজ্য", 0.90),
            ("দক্সিণ এশিযা", 0.96),
            ("নঈ দিল্লী", 0.88),
        ];
        for order in [[HINDI, BANGLA], [BANGLA, HINDI]] {
            let seconds: Vec<Second> = order
                .iter()
                .map(|&s| second(s, if s == HINDI { &hindi } else { &junk }))
                .collect();
            let mut texts = first.clone();
            settle(&mut texts, &seconds);
            let got: Vec<&str> = texts.iter().map(|r| r.text.as_str()).collect();
            assert_eq!(got, ["भारत गणराज्य", "दक्षिण एशिया", "नई दिल्ली"]);
        }
    }

    // The reader that lost the vote still gets a line the winner couldn't
    // read: one line of Bangla on a Hindi page.
    #[test]
    fn the_other_reader_keeps_what_the_winner_could_not_read() {
        let mut texts = vec![read("a", 0.6, 0), read("b", 0.6, 0), read("c", 0.6, 0)];
        let seconds = [
            second(
                HINDI,
                &[("भारत गणराज्य", 0.98), ("नई दिल्ली", 0.97), ("वाशलाफम", 0.73)],
            ),
            second(
                BANGLA,
                &[("ভাবত গণবাজ্য", 0.90), ("নঈ দিল্লী", 0.88), ("বাংলাদেশ", 0.99)],
            ),
        ];
        settle(&mut texts, &seconds);
        let got: Vec<&str> = texts.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(got, ["भारत गणराज्य", "नई दिल्ली", "বাংলাদেশ"]);
    }
}
