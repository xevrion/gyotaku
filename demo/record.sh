#!/usr/bin/env bash
# Runs the released gyotaku on a virtual display and records it, for the
# launch video. Everything on screen is the real app doing the real thing;
# cuts and captions are added afterwards.
set -uo pipefail

BIN="$1"   # folder holding gyotaku and gyotaku-app
OUT="$2"
mkdir -p "$OUT"

export DISPLAY=:99
W=2560; H=1440
Xvfb :99 -screen 0 ${W}x${H}x24 -nolisten tcp >"$OUT/xvfb.log" 2>&1 &
sleep 2
# Twice the pixels per point, so the window is drawn sharp and large.
echo "Xft.dpi: 192" | xrdb -merge
xsetroot -solid '#d8d1c2'
openbox >"$OUT/openbox.log" 2>&1 &
sleep 1

shot() { import -window root "$OUT/$1.png" 2>/dev/null || true; }
focus() {
  local id
  id=$(xdotool search --onlyvisible --class gyotaku 2>/dev/null | head -1)
  [ -n "$id" ] && xdotool windowactivate --sync "$id" 2>/dev/null || true
}
retype() {
  xdotool key ctrl+a
  sleep 0.25
  xdotool type --delay "${2:-110}" "$1"
}

# A first open, so models and thumbnails are warm before anything is filmed.
"$BIN/gyotaku-app" >"$OUT/app.log" 2>&1 &
sleep 10
focus
shot 0-warm
xdotool search --onlyvisible --class gyotaku 2>/dev/null | head -3 >"$OUT/windows.txt" || true
xwininfo -root -tree 2>/dev/null | head -30 >>"$OUT/windows.txt" || true
xdotool type --delay 80 "cat"
sleep 3
shot 0-warm-cat
xdotool key Escape
sleep 0.5
xdotool key Escape
sleep 1.5
shot 0-hidden

ffmpeg -loglevel error -y -f x11grab -framerate 30 -video_size ${W}x${H} -i :99 \
  -c:v libx264 -preset ultrafast -crf 12 -pix_fmt yuv420p "$OUT/raw.mp4" &
REC=$!
sleep 1.5

# 1. The window comes up on the grid.
"$BIN/gyotaku-app" >>"$OUT/app.log" 2>&1 &
sleep 2.5
focus
shot 1-open

# 2. A word no screenshot says.
xdotool type --delay 170 "cat"
sleep 3.5
shot 2-cat

# 3. More like the first one.
xdotool key ctrl+l
sleep 3.5
shot 3-like

# 4. Filters from what was read.
retype "has:link"
sleep 3
shot 4-has-link
retype "is:textless"
sleep 3
shot 5-textless
retype "bar chart"
sleep 3
shot 6-bar-chart

sleep 1
kill -INT $REC
wait $REC 2>/dev/null
ls -la "$OUT"
