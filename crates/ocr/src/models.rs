use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

pub struct Model {
    pub file: &'static str,
    /// Tried in order until one gives the file with the right hash.
    urls: &'static [&'static str],
    sha256: &'static str,
}

/// How far along a download is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Download {
    pub file: &'static str,
    pub done: u64,
    /// None when the server doesn't say how much is coming.
    pub total: Option<u64>,
}

type Watcher = Box<dyn Fn(Download) + Send>;

static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);

/// Has `f` called as a model or the runtime downloads, a few times a second
/// at most, so a window can show how far along it is instead of nothing for
/// a minute. One watcher at a time; a new one replaces the last.
pub fn watch_downloads(f: impl Fn(Download) + Send + 'static) {
    *WATCHER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
}

fn tell(download: Download) {
    if let Some(f) = WATCHER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        f(download);
    }
}

// PP-OCRv6 exported to onnx by the RapidOCR folks, pinned by hash so a
// changed file fails loudly instead of quietly reading text differently.
// Fetched from this project's own GitHub release first (fast everywhere,
// rarely blocked), then from ModelScope, where RapidOCR publishes them (the
// same files their python package downloads).
macro_rules! urls {
    ($dir:literal, $file:literal) => {
        &[
            concat!(
                "https://github.com/xevrion/gyotaku/releases/download/models-v1/",
                $file
            ),
            concat!(
                "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.2/onnx/PP-OCRv6/",
                $dir,
                "/",
                $file
            ),
        ]
    };
}

// Tiny detector, small recognizer. On 25 of my own screenshots the tiny
// detector ran 4.6x faster than small and kept 99.6% of the words (its misses
// are mostly word gaps, which substring search doesn't care about). The tiny
// recognizer genuinely misreads things (mock -> meek), so rec stays small.
// Numbers are in notes.md.
pub const DET: Model = Model {
    file: "PP-OCRv6_det_tiny.onnx",
    urls: urls!("det", "PP-OCRv6_det_tiny.onnx"),
    sha256: "f42c0fbd294d95eac1a550e131b277dac97462c8025fa4b6c3cec1b7894bd3d5",
};

pub const REC: Model = Model {
    file: "PP-OCRv6_rec_small.onnx",
    urls: urls!("rec", "PP-OCRv6_rec_small.onnx"),
    sha256: "6f327246b50388f3c176ae304bd95767ea6dc0c9ae92153ef8cbe210b3c14884",
};

// PP-OCRv6 has no Devanagari recognizer yet, so this is PP-OCRv5's, the
// newest there is. Its alphabet is the Devanagari block plus digits, Latin
// letters and punctuation, so mixed Hindi and English lines read whole.
// Downloaded only once the script is turned on, from ModelScope alone until
// it's mirrored in this project's models release.
pub const DEVANAGARI: Model = Model {
    file: "devanagari_PP-OCRv5_rec_mobile.onnx",
    urls: &[
        "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.2/onnx/PP-OCRv5/rec/devanagari_PP-OCRv5_rec_mobile.onnx",
    ],
    sha256: "d6f0a906580e3fa6b324a318718f1f31f268b6ea8ef985f91c2012a37f52c91e",
};

// PP-OCRv5's again, for the same reason. Of its two Cyrillic recognizers this
// is the broad one: 242 Cyrillic letters, enough for Serbian, Kazakh and the
// rest, where the East Slavic one stops at Russian, Ukrainian and Belarusian.
// Latin letters, digits and punctuation are in it too.
pub const CYRILLIC: Model = Model {
    file: "cyrillic_PP-OCRv5_rec_mobile.onnx",
    urls: &[
        "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.2/onnx/PP-OCRv5/rec/cyrillic_PP-OCRv5_rec_mobile.onnx",
    ],
    sha256: "90f761b4bfcce0c8c561c0cb5c887b0971d3ec01c32164bdf7374a35b0982711",
};

// Paddle has no Bengali recognizer in any version, so this is EasyOCR's
// (JaidedAI, Apache-2.0): a ResNet and two LSTMs rather than paddle's SVTR,
// which is why it is 54 MB even with its weights quantized to 8 bits (215 MB
// before), and several times slower per line. contrib/export-bengali-model.py
// builds it: the greyscale conversion is folded into the graph and its
// alphabet is in the metadata, so it takes the same input as the paddle ones
// and rec.rs reads it without knowing the difference. Its alphabet is the
// Bengali block plus digits, Latin letters and punctuation.
//
// v2 takes lines at the 48 px they come in. v1 scaled them up to the 64 px
// the model was trained on first, which took a third longer and read no
// better. A new name, so a copy of v1 already downloaded isn't taken for it.
// Fetched from this project's models release first, then from the fork's
// release it was first published in.
pub const BENGALI: Model = Model {
    file: "bengali_easyocr_rec_v2.onnx",
    urls: &[
        "https://github.com/xevrion/gyotaku/releases/download/models-v1/bengali_easyocr_rec_v2.onnx",
        "https://github.com/zamansheikh/gyotaku/releases/download/models-bengali-v2/bengali_easyocr_rec_v2.onnx",
    ],
    sha256: "b5e0eab6226c0b55e53266108e6a9a9df945efce4a378efdab63130cf101ab42",
};

// OpenAI's CLIP ViT-B/32 (MIT), quantized to int8 and exported to onnx by
// Xenova, pinned to one commit. Downloaded only once picture search is on.
macro_rules! clip {
    ($mirror:literal, $hf:literal) => {
        &[
            concat!(
                "https://github.com/xevrion/gyotaku/releases/download/models-v1/",
                $mirror
            ),
            concat!(
                "https://huggingface.co/Xenova/clip-vit-base-patch32/resolve/6b7c523703ae26e39be4b03774966f8571c7f523/",
                $hf
            ),
        ]
    };
}

pub const CLIP_VISION: Model = Model {
    file: "clip-vit-b32-vision-int8.onnx",
    urls: clip!(
        "clip-vit-b32-vision-int8.onnx",
        "onnx/vision_model_int8.onnx"
    ),
    sha256: "0ab0c1b3ace708e539633af1744d5a95247fe4e14d3e08ff197ef82a6cb9bd93",
};

pub const CLIP_TEXT: Model = Model {
    file: "clip-vit-b32-text-int8.onnx",
    urls: clip!("clip-vit-b32-text-int8.onnx", "onnx/text_model_int8.onnx"),
    sha256: "18845f2ccc35223bb7fec403383a131154b11ac0918df25cf51986df5efd3a21",
};

pub const CLIP_MERGES: Model = Model {
    file: "clip-vit-b32-merges.txt",
    urls: clip!("clip-vit-b32-merges.txt", "merges.txt"),
    sha256: "9fd691f7c8039210e0fced15865466c65820d09b63988b0174bfe25de299051a",
};

/// ONNX Runtime itself: Microsoft's official build, fetched on first use like
/// the models. The Linux one is built against glibc 2.27 and GCC 5's
/// libstdc++, so it loads on anything from Ubuntu 18.04 and Debian 10 on. The
/// prebuilt that the ort crate links statically needs glibc 2.38, which CI
/// showed doesn't even link on Ubuntu 22.04 or Debian 12.
///
/// Microsoft's GitHub repository disappeared in November 2026 and took its
/// release archives with it, so the library now comes from this project's
/// models release, which holds each one zipped at the same path it has in
/// Microsoft's NuGet package, and from that package (every system in one
/// 139 MB file) when the release can't be reached. The hash is the library's
/// own, so both sources are checked the same way.
struct Runtime {
    sha256: &'static str,
    /// Where the library sits inside either zip.
    inner: &'static str,
    /// Which of this project's zips holds it.
    mirror: &'static str,
}

const RUNTIME_VERSION: &str = "1.28.0";
const RUNTIME_NUGET: &str = "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.28.0/microsoft.ml.onnxruntime.1.28.0.nupkg";

#[cfg(windows)]
const RUNTIME_FILE: &str = "onnxruntime.dll";
// Saved under a versioned name, so a newer runtime never gets mistaken for
// an older one left behind.
#[cfg(target_os = "macos")]
const RUNTIME_FILE: &str = "libonnxruntime.1.28.0.dylib";
#[cfg(not(any(windows, target_os = "macos")))]
const RUNTIME_FILE: &str = "libonnxruntime.so.1.28.0";

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const RUNTIME: Option<Runtime> = Some(Runtime {
    sha256: "1461ef7cc3d9e49982591721683cc3e3a55580aeca9a5254e7aac47b75ee4bab",
    inner: "runtimes/linux-x64/native/libonnxruntime.so",
    mirror: "onnxruntime-1.28.0-linux-x64.zip",
});

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const RUNTIME: Option<Runtime> = Some(Runtime {
    sha256: "f1ec1a08eb99bd6e5401340f0a2b101381bf4694415480291dc13bcaa30f9ec7",
    inner: "runtimes/linux-arm64/native/libonnxruntime.so",
    mirror: "onnxruntime-1.28.0-linux-arm64.zip",
});

// Windows releases ship onnxruntime.dll next to the exe, so this download is
// only for builds from source.
#[cfg(all(windows, target_arch = "x86_64"))]
const RUNTIME: Option<Runtime> = Some(Runtime {
    sha256: "18370c375f07357fa5874344a9d9ac17e6b6fe1eb18b1dd209d79483b4470257",
    inner: "runtimes/win-x64/native/onnxruntime.dll",
    mirror: "onnxruntime-1.28.0-win-x64.zip",
});

#[cfg(all(windows, target_arch = "aarch64"))]
const RUNTIME: Option<Runtime> = Some(Runtime {
    sha256: "102342326311ad62879b808840b4e3fd1372c41d8c871b59536d89a3c64d53f2",
    inner: "runtimes/win-arm64/native/onnxruntime.dll",
    mirror: "onnxruntime-1.28.0-win-arm64.zip",
});

// Microsoft's signed Apple Silicon build. Microsoft publishes no x86_64
// macOS build, so on those Macs RUNTIME stays None and ORT_DYLIB_PATH covers
// them.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const RUNTIME: Option<Runtime> = Some(Runtime {
    sha256: "244e53902258550e4b3afc3231c3cf8ba860173fc47a1fb572082ed822e6973f",
    inner: "runtimes/osx-arm64/native/libonnxruntime.dylib",
    mirror: "onnxruntime-1.28.0-osx-arm64.zip",
});

#[cfg(not(any(
    all(any(target_os = "linux", windows), target_arch = "x86_64"),
    all(any(target_os = "linux", windows), target_arch = "aarch64"),
    all(target_os = "macos", target_arch = "aarch64"),
)))]
const RUNTIME: Option<Runtime> = None;

pub fn models_dir() -> Result<PathBuf> {
    Ok(gyotaku_core::data_dir()?.join("models"))
}

/// Whether the model is already downloaded, without fetching it.
pub fn present(model: &Model) -> bool {
    models_dir().is_ok_and(|dir| dir.join(model.file).is_file())
}

/// Returns the path to the model, downloading it first if it isn't there yet.
pub fn ensure(model: &Model) -> Result<PathBuf> {
    let dir = models_dir()?;
    let path = dir.join(model.file);
    if path.exists() {
        return Ok(path);
    }
    eprintln!("downloading {} (first run only)", model.file);
    let mut failures = Vec::new();
    for url in model.urls {
        match fetch(model.file, url, Some(model.sha256)) {
            Ok(bytes) => {
                write_atomically(&path, &bytes)?;
                return Ok(path);
            }
            Err(e) => {
                eprintln!("{e:#}");
                failures.push(format!("{e:#}"));
            }
        }
    }
    bail!("couldn't download {}: {}", model.file, failures.join("; "))
}

/// The ONNX Runtime library to load. ORT_DYLIB_PATH wins if it's set, which
/// is how a distro package can use its own onnxruntime instead.
pub fn runtime() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("ORT_DYLIB_PATH") {
        return Ok(path.into());
    }
    // A release that ships the library next to the program (the Windows zip
    // does) needs no download at all.
    if let Some(beside) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(RUNTIME_FILE)))
        .filter(|p| p.is_file())
    {
        return Ok(beside);
    }
    let path = gyotaku_core::data_dir()?.join("runtime").join(RUNTIME_FILE);
    if path.exists() {
        return Ok(path);
    }
    let Some(runtime) = RUNTIME else {
        bail!(
            "there's no official ONNX Runtime build for this system, install onnxruntime \
             and point ORT_DYLIB_PATH at the library"
        );
    };
    eprintln!("downloading ONNX Runtime {RUNTIME_VERSION} (first run only)");
    let mirror = format!(
        "https://github.com/xevrion/gyotaku/releases/download/models-v1/{}",
        runtime.mirror
    );
    let mut failures = Vec::new();
    for url in [mirror.as_str(), RUNTIME_NUGET] {
        let lib = fetch(RUNTIME_FILE, url, None).and_then(|archive| {
            let lib = extract(&archive, runtime.inner)?
                .with_context(|| format!("{} wasn't in {url}", runtime.inner))?;
            check(url, &lib, runtime.sha256)?;
            Ok(lib)
        });
        match lib {
            Ok(lib) => {
                write_atomically(&path, &lib)?;
                return Ok(path);
            }
            Err(e) => {
                eprintln!("{e:#}");
                failures.push(format!("{e:#}"));
            }
        }
    }
    bail!("couldn't download ONNX Runtime: {}", failures.join("; "))
}

fn extract(archive: &[u8], inner: &str) -> Result<Option<Vec<u8>>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))?;
    let Ok(mut file) = zip.by_name(inner) else {
        return Ok(None);
    };
    let mut lib = Vec::new();
    file.read_to_end(&mut lib)?;
    Ok(Some(lib))
}

// How many bytes between two reports to the watcher.
const REPORT_EVERY: usize = 256 << 10;

/// Downloads into memory and checks the hash before anything touches disk, so
/// a changed or truncated file upstream fails loudly instead of quietly
/// reading text differently.
fn fetch(file: &'static str, url: &str, sha256: Option<&str>) -> Result<Vec<u8>> {
    // With no limits a stalled connection waits forever, and never gets to
    // try the next source. Generous ones: the 139 MB NuGet package on a slow
    // line.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(600)))
        .build()
        .into();
    let response = agent
        .get(url)
        .call()
        .with_context(|| format!("downloading {url}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let mut body = response.into_body().into_reader();

    // Read in pieces rather than in one go, only so there's something to
    // report along the way.
    let mut bytes = Vec::with_capacity(total.unwrap_or(0).min(256 << 20) as usize);
    let mut piece = vec![0u8; 64 << 10];
    let mut told = 0;
    tell(Download {
        file,
        done: 0,
        total,
    });
    loop {
        let n = body
            .read(&mut piece)
            .with_context(|| format!("downloading {url}"))?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&piece[..n]);
        if bytes.len() - told >= REPORT_EVERY {
            told = bytes.len();
            tell(Download {
                file,
                done: told as u64,
                total,
            });
        }
    }
    tell(Download {
        file,
        done: bytes.len() as u64,
        total,
    });
    if let Some(sha256) = sha256 {
        check(url, &bytes, sha256)?;
    }
    Ok(bytes)
}

fn check(url: &str, bytes: &[u8], sha256: &str) -> Result<()> {
    let got: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != sha256 {
        bail!("{url} doesn't match its checksum, expected {sha256} got {got}");
    }
    Ok(())
}

/// Written next to it and renamed over, so a half written file never looks
/// like a real one.
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().context("no parent folder")?)?;
    // Named per process, so two first runs at once (the app and the watcher,
    // say) can't write into the same half-finished file.
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);
    fs::write(&part, bytes)?;
    fs::rename(&part, path)?;
    Ok(())
}
