#!/usr/bin/env bash
# Asks the released gyotaku what it finds in the website's demo screenshots,
# so the site's demo shows only what the app really returns: which words find
# which screenshot by its text and which by what it shows, and the lines it
# reads in the new ones.
set -euo pipefail
BIN="$1"; OUT="$2"
mkdir -p "$OUT" shots
cp site/src/assets/demo/*.webp shots/
cp demo/site/*.jpg shots/

mkdir -p ~/.config/gyotaku
printf "folders = ['%s']\nthreads = 4\npictures = true\n" "$PWD/shots" > ~/.config/gyotaku/config.toml
"$BIN/gyotaku" index 2>&1 | tail -1

for f in demo/site/*.jpg; do
  "$BIN/gyotaku" ocr --boxes "$f" > "$OUT/$(basename "$f" .jpg).boxes.txt" || echo "ocr failed on $f"
done

: > "$OUT/words.tsv"
while IFS= read -r word; do
  [ -n "$word" ] || continue
  # One line per screenshot found: word, file, and how (text, near, picture).
  # shellcheck disable=SC2086
  { "$BIN/gyotaku" search $word -n 20 2>/dev/null || true; } | { grep -v '^    ' || true; } | while IFS= read -r line; do
    how=text
    case "$line" in
      *"(looks like it)") how=picture; line="${line% (looks like it)}" ;;
      *"(near match)") how=near; line="${line% (near match)}" ;;
    esac
    printf '%s\t%s\t%s\n' "$word" "$(basename "$line")" "$how" >> "$OUT/words.tsv"
  done
done < demo/site/words.txt
wc -l "$OUT/words.tsv"
grep -c picture "$OUT/words.tsv" || true
cat "$OUT/words.tsv"
