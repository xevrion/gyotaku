#!/usr/bin/env bash
# Runs the released gyotaku on a virtual display and records its window, for
# the launch video. Everything recorded is the real app doing the real
# thing; the background, captions and cuts are added afterwards.
set -uo pipefail

BIN="$1"   # folder holding gyotaku and gyotaku-app
OUT="$2"
mkdir -p "$OUT"

export DISPLAY=:99
Xvfb :99 -screen 0 3200x1800x24 -nolisten tcp >"$OUT/xvfb.log" 2>&1 &
sleep 2
# Twice the pixels per point, so the window is drawn sharp and large.
export GPUI_X11_SCALE_FACTOR=2
# No title bar: the app draws its own window.
mkdir -p ~/.config/openbox
cat >~/.config/openbox/rc.xml <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<openbox_config xmlns="http://openbox.org/3.4/rc">
  <applications>
    <application class="*"><decor>no</decor></application>
  </applications>
</openbox_config>
EOF
openbox >"$OUT/openbox.log" 2>&1 &
sleep 1
xsetroot -solid '#1b1b1f'

window() { xdotool search --onlyvisible --class gyotaku 2>/dev/null | head -1; }
focus() {
  local id
  id=$(window)
  [ -n "$id" ] && xdotool windowactivate --sync "$id" 2>/dev/null || true
}
shot() { import -window root "$OUT/$1.png" 2>/dev/null || true; }
retype() {
  xdotool key ctrl+a
  sleep 0.3
  xdotool type --delay "${2:-120}" "$1"
}

# A first open, so models and thumbnails are warm before anything is filmed,
# and to learn where the window sits.
"$BIN/gyotaku-app" >"$OUT/app.log" 2>&1 &
sleep 10
focus
eval "$(xdotool getwindowgeometry --shell "$(window)")"
echo "X=$X Y=$Y WIDTH=$WIDTH HEIGHT=$HEIGHT" | tee "$OUT/geometry.txt"
shot 0-warm
xdotool type --delay 80 "cat"
sleep 3
xdotool key ctrl+l
sleep 2
xdotool key Escape
sleep 0.5
xdotool key Escape
sleep 0.5
xdotool key Escape
sleep 1.5
shot 0-hidden

# Only the window, on even sizes as the encoder needs.
GW=$((WIDTH / 2 * 2)); GH=$((HEIGHT / 2 * 2))
mark() { echo "$1 $(date +%s.%N)" >>"$OUT/marks.txt"; }
mark rec
ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -framerate 60 -video_size ${GW}x${GH} -i ":99+${X},${Y}" \
  -c:v libx264 -preset ultrafast -crf 10 -pix_fmt yuv420p "$OUT/raw.mp4" &
REC=$!
sleep 1.5
mark start

# 1. The window comes up on the grid.
"$BIN/gyotaku-app" >>"$OUT/app.log" 2>&1 &
sleep 2.2
focus
mark open
shot 1-open

# 2. A word no screenshot says.
xdotool type --delay 190 "cat"
mark cat
sleep 2.4
shot 2-cat

# 3. Over to the photo, and more like that one.
xdotool key Right
sleep 0.35
xdotool key Right
mark moved
sleep 0.7
xdotool key ctrl+l
mark like
sleep 2.8
shot 3-like

# 4. Filters from what was read.
retype "has:link" 130
mark link
sleep 2.3
shot 4-has-link
retype "is:textless" 120
mark textless
sleep 2.5
shot 5-textless

sleep 1
kill -INT $REC
wait $REC 2>/dev/null
ls -la "$OUT"
