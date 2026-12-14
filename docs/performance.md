# Performance

All figures on this page are measurements. None are estimates or extrapolations.

- [Test environment](#test-environment)
- [Search window](#search-window)
- [Indexing](#indexing)
- [Other scripts](#other-scripts)
- [Search](#search)
- [macOS on Apple Silicon](#macos-on-apple-silicon)
- [Disk usage](#disk-usage)
- [Measuring on your system](#measuring-on-your-system)

## Test environment

| Component | Specification |
|---|---|
| CPU | Intel Core i7-14700HX, 28 threads |
| GPU | NVIDIA GeForce RTX 4060 Laptop GPU |
| OS | Fedora 43 |

"No GPU" configurations hide all GPU drivers so that rendering uses Mesa's software renderer, as on a machine without a GPU. "4 cores" and "2 cores" configurations pin the process to that many cores with `taskset`.

## Search window

Each configuration ran one scripted session: open the window, type a word, open and close a screenshot, then press Page Down 15 times.

| Metric | GPU | No GPU, 28 threads | No GPU, 4 cores | No GPU, 2 cores |
|---|---|---|---|---|
| First launch to visible window | 0.5 to 0.7 s | 0.4 s | 0.4 s | 0.4 s |
| Subsequent launches | ~120 ms | | | |
| Frame time while scrolling, median | 7 ms (144 fps) | 41 to 45 ms | 78 ms | |
| Frame time while scrolling, 95th percentile | 31 to 39 ms | 74 to 80 ms | 98 ms | 98 ms |
| Frame build time (application code only) | 0.04 ms | 0.05 ms | 0.04 ms | 0.03 ms |
| CPU time for the session | 3.1 s | 28 to 31 s | 17 to 20 s | 12 to 14 s |
| Private memory after the session | 123 MB | 145 MB | 142 to 160 MB | 140 to 164 MB |
| Memory including shared libraries | 245 MB | 405 MB | 410 MB | 400 MB |
| Memory while hidden | 37 MB | | | |
| Escape to window closed | | | 124 ms | 122 ms |

Empty cells were not measured.

The window renders only in response to changes, so an idle open window consumes no CPU in any configuration. After the first launch, the process remains resident while hidden. Most of a cold start is GPU driver initialization, which subsequent launches avoid.

## Indexing

Indexing 25 real screenshots with the process pinned to a given number of cores:

| Cores | 1 | 2 | 4 |
|---|---|---|---|
| Time per screenshot | 1.32 s | 1.21 s | 0.67 s |
| Peak memory | 278 MB | 311 MB | 289 MB |

| Metric | Result |
|---|---|
| Screenshot saved to searchable | 0.77 s |
| Indexer memory between screenshots | ~60 MB |
| Full index of 5,159 screenshots, 6 threads | 43 min, 0 failures |
| Recall against PaddleOCR's default configuration | 99.5% of words |

Recall is measured on 25 randomly selected screenshots against the larger detection model at PaddleOCR's default settings. The tuned configuration uses a detector 4.6x faster. See [Architecture](architecture.md#text-recognition) for details.

## Other scripts

Reading Devanagari as well (**Read Devanagari** in settings), on the same 25 screenshots, none of which contain Devanagari, 4 cores:

| | Default | With Devanagari |
|---|---|---|
| Median time per screenshot, idle machine | 600 ms | 743 ms |
| Total for the 25, idle machine | 14.4 s | 17.5 s (+21%) |
| Total for the 25, machine under load, runs interleaved | 17.6 s | 17.4 s |
| Lines read a second time | | 148 of 564 (26%) |
| Lines kept | 456 | 456 |

Under load the difference disappears into the noise. The extra recognizer is a third the size of the default one, and only reads lines the default one was unsure of or left gaps in. On these screenshots it changed no line and added none.

Accuracy on rendered Hindi and Marathi screenshots (chat, payment receipt, settings page, municipal notice, an order page mixing Hindi and English), Noto Sans and Noto Serif Devanagari at 15 to 18 pt: every line was read, at scores of 0.91 to 0.99, where the default reader returned nothing or stray Latin letters. Misreads were in conjuncts and nasal marks, for example "पुणे" read as "पुण" and "रास्ते" as "रासत".

Reading Cyrillic as well (**Read Cyrillic** in settings), on 30 real desktop screenshots: 13 with no Cyrillic in them and 17 with Russian. Measured on a different machine from the rest of this page, an Intel Xeon E5-2670 v2 (10 cores, 20 threads) on EndeavourOS, optimized build, 4 cores, machine under load, three runs interleaved:

| | Default | With Cyrillic |
|---|---|---|
| No Cyrillic: median time per screenshot | 279 ms | 346 ms |
| No Cyrillic: total for the 13 | 9.0 to 9.9 s | 9.7 to 10.3 s (about +8%) |
| No Cyrillic: lines kept, lines changed | 218 | 218, none changed |
| Russian: median time per screenshot | 1.3 s | 2.0 s |
| Russian: total for the 17 | 24.8 to 24.9 s | 36.4 to 37.5 s (about +48%) |
| Russian: lines kept | 396 | 517, 219 of them read again and now in Cyrillic |

Every line that changed has Cyrillic in it. On rendered English, Greek, Chinese, Japanese, French and German text, only one line changed: a line of Greek capitals, which the default reader already read poorly (0.85), came back as Cyrillic letters (0.96).

Accuracy on rendered screenshots (chat, order page, settings page, a how-to mixing Russian with English commands, a page of Ukrainian, Belarusian, Serbian, Bulgarian, Kazakh and Russian), Noto Sans, Noto Serif and Open Sans at 14 to 17 pt: all but one of 57 lines with Cyrillic in them were read, at scores of 0.94 to 1.00, where the default reader returned digits, punctuation and stray Latin letters. The one missed was "1 шт.", which the default reader took for "1 ωT." at 0.92, too sure to be read again. Misreads were rare, for example a straight quote read as a double prime. The cases still missed are in [Usage](usage.md#other-scripts).

Reading Bengali as well (**Read Bengali** in settings) costs far more, because its recognizer is a larger and older design than the others. On an Apple M5 with 4 cores, a development build, three runs each:

| Screenshot (1080 x 2400) | Default | With Bengali |
|---|---|---|
| Bengali Wikipedia article, 32 lines kept | 0.73 to 0.75 s | 3.1 to 3.3 s |
| Android home screen with a Bangla widget, 38 lines kept | | 2.3 s |
| Android settings page in English, 28 lines kept | 0.57 to 0.61 s | 0.90 to 0.93 s |

On the Wikipedia screenshot the default reader returned stray Latin letters for every Bangla line ("GERNAGTGGARANA" at 0.51); the Bengali reader returned the whole lines as text at scores of 0.90 to 1.00, with misreads mostly in punctuation ("।" as "|"). On the English screenshot it changed no line and added none. These are three screenshots, not a test set.

Shown a script it does not know, a recognizer still answers in its own letters, so a reader may have to be sure before it is believed. The Bengali reader always does: 0.85 or more. The Devanagari reader does not unless the Bengali reader is on too: otherwise it is believed whenever it beats the read before it. No bar suits it: short rows of an app's Hindi read as low as 0.85 ("संदेश भेजें" at 0.89, "मसूर दाल" at 0.87), no higher than Bangla it cannot read, which came back at 0.58 to 0.89 over 40 lines ("खाजक वाजांत्रत जालिका" for a Bangla shopping list, at 0.79). So without Bengali on, a screenshot of Bangla is still read as Hindi-looking text.

With Bengali on as well, the Devanagari reader has to reach 0.9, which is what tells the two scripts apart, and the short rows under that are the price. On 22 rendered pages of Hindi and mixed Hindi and English (settings rows, receipts, articles and chats in four fonts), 521 of 550 Hindi words were found with Devanagari alone and 512 with both on, where 5 lines came back in Bengali letters.

That is not enough for the Bengali reader, which is confident about Hindi it cannot read (0.86 to 0.96). So with both scripts on, each screenshot is put to a vote: every line goes to the reader surest of it, the reader with the most lines has the first say on all of them, and the other keeps only what the first could not read. On screenshots of Hindi, Bengali and English Wikipedia (1080 x 4800, Apple M5, development build):

| Page | Scripts on | Lines in Devanagari | Lines in Bengali | Time |
|---|---|---|---|---|
| Hindi | devanagari | 36 | 0 | 1.5 s |
| Hindi | devanagari and bengali, either order | 36 | 0 | 4.2 to 4.6 s |
| Hindi | bengali | 0 | 30 | |
| Bengali | bengali | 0 | 39 | 4.3 to 4.5 s |
| Bengali | devanagari and bengali, either order | 0 | 39 | 5.1 to 5.3 s |
| English | none | | | 1.2 s |
| English | devanagari and bengali, either order | 0 | 2 | 1.6 s |

With both on, the text was identical in both orders and identical to the right reader alone, on all three pages. Before the vote, listing bengali first turned 12 of the 36 Hindi lines into Bengali-looking text. The third row is what is left: with only Bengali on, Hindi is read as Bangla, since there is no second reader to outvote it. Both readers go over every unsure line, which is why a Hindi page takes three times as long with Bengali on as well.

The Bengali reader answers for Russian too, in Latin letters that look like the Cyrillic ones with a letter or two of its own among them: "Язык" came back as "স3bIK" at 0.96, where the Cyrillic reader gave the word 0.86. Neither its bar nor the vote stops that, so a read of its is taken only when it has a word written in Bengali: two characters of the script or more, and more of them than Latin letters. On 11 rendered pages of Russian (settings, articles and a chat in three fonts, one mixing Russian with English), with Cyrillic and Bengali both on, 4 pages had such lines when cyrillic was listed first and 10 when bengali was. With the rule all 11 read the same as with Cyrillic alone, in either order, and 30 pages of Bangla the same as with Bengali alone. With only Bengali on, those 11 pages and two that mix Russian with Hindi and with Bangla had 49 lines with a Bengali letter in them before and 6 after: the 4 lines of Bangla, and 2 of Hindi read as Bangla. On 68 pages of Hindi and Bangla (one of them in English) one line changed, in all three settings with Bengali on: a status bar that had read "5৫ III 84%" and now reads "5G 84%".

On x86 the Bengali reader costs more than on the M5. Intel i7-14700HX, 4 threads, optimized build (measured by the maintainer):

| Screenshot | Default | With Bengali |
|---|---|---|
| Bangla news page | 0.6 s | 3.9 s |
| Dense Bengali Wikipedia page | 3.9 s | 40 s |
| English page | 3.7 s | 4.7 s |

The first version of this model took 5.3 to 5.8 s on the Wikipedia screenshot. It scaled each line up to the 64 px the model was trained on; the current one gives it lines at 48 px as they come, and short lines at their own width instead of padded to 320 px. Of 163 words on that screenshot 158 read the same either way, and the rest were no worse.

Vertical text costs nothing extra unless a screenshot has some: only boxes at least 1.5 times taller than wide are turned, and on 100 real screenshots the text read was identical with and without it.

## Search

1 to 10 ms per keystroke across more than 5,000 screenshots, including fetching the matched lines for the visible results.

Stacking [similar screenshots](usage.md#similar-screenshots) into one tile adds 0.02 ms per keystroke (median; 0.3 ms at most), and 0.7 ms when browsing all 6,863 screenshots of the test library. Grouping a library indexed before groups existed is a one-time background job of about 2.4 ms per screenshot, 17 s for that library, at idle priority.

## macOS on Apple Silicon

Measured on a MacBook Air M2 (8 cores, 16 GB RAM, macOS 27.0.1) while the machine was in everyday use, load average about 7.5, with the reader running at idle priority. `footprint` counts the pages the process keeps resident; `ps` RSS also counts every mapped shared page, such as AppKit, Metal and the ONNX Runtime library, which is why it reads higher than the private-memory figures in the tables above.

| Metric | Result |
|---|---|
| Search window, fresh launch, footprint | 44 MB, of which 24 MB is the window's Metal surface |
| Search window, resident and hidden, `ps` RSS | 106 to 113 MB |
| Search window CPU while hidden, 60 s sample | 0%, cputime unchanged |
| Reader `ps` RSS between screenshots | 150 MB, 177 MB right after one, falling back on its own |
| Reader CPU between screenshots, 60 s sample | 0% |
| Model load, warm | 59 to 110 ms |
| `gyotaku ocr`, one screenshot with 21 lines | 560 to 711 ms, peak 163 to 170 MB |
| Screenshot saved to searchable | 6.17 s |

## Disk usage

| Item | Size |
|---|---|
| Text index | ~6.8 MB per 1,000 screenshots (measured on 6,887) |
| Thumbnails | ~23 MB per 1,000 screenshots (24 KB each; regenerated on demand) |
| OCR models | 22 MB, downloaded once |
| ONNX Runtime | 24 MB, downloaded once |
| Binaries | 8 MB (`gyotaku`) and 34 MB (`gyotaku-app`) |

## Measuring on your system

- `GYOTAKU_FRAME_STATS=1 gyotaku-app --once` prints frame timing statistics when the window closes.
- `gyotaku ocr <image>` prints model load, decode and OCR times for a single image.

Results from other hardware, particularly integrated GPUs and low-power laptops, are welcome as a [compatibility report](https://github.com/xevrion/gyotaku/issues/new?template=compatibility_report.yml).
