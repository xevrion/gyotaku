#!/bin/sh
# Installs gyotaku from the latest release, or updates it.
#
#   curl -fsSL https://raw.githubusercontent.com/xevrion/gyotaku/main/install.sh | sh
#
# It downloads the build for this machine, checks it against the published
# checksum, and puts gyotaku and gyotaku-app in ~/.local/bin. No root, and
# nothing outside your home folder is touched.
#
#   sh install.sh --uninstall    removes it again (your screenshots are never touched)
#
# Environment:
#   GYOTAKU_INSTALL_DIR   where the programs go (default ~/.local/bin)
#   GYOTAKU_NO_LAUNCH=1   don't open gyotaku after a first install

set -eu

REPO="xevrion/gyotaku"
BIN_DIR="${GYOTAKU_INSTALL_DIR:-$HOME/.local/bin}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CACHE_HOME="${XDG_CACHE_HOME:-$HOME/.cache}"

if [ -t 1 ]; then
    bold=$(printf '\033[1m')
    dim=$(printf '\033[2m')
    red=$(printf '\033[31m')
    reset=$(printf '\033[0m')
else
    bold=""
    dim=""
    red=""
    reset=""
fi

say() { printf '%s\n' "$*"; }
step() { printf '%s\n' "${bold}$*${reset}"; }
fail() {
    printf '%s\n' "${red}gyotaku: $*${reset}" >&2
    exit 1
}

has() { command -v "$1" >/dev/null 2>&1; }

download() {
    if has curl; then
        curl -fsSL --proto '=https' --tlsv1.2 -o "$2" "$1"
    elif has wget; then
        wget -q --https-only -O "$2" "$1"
    else
        fail "needs curl or wget to download"
    fi
}

sha256() {
    if has sha256sum; then
        sha256sum "$1" | cut -d' ' -f1
    elif has shasum; then
        shasum -a 256 "$1" | cut -d' ' -f1
    else
        fail "needs sha256sum or shasum to check the download"
    fi
}

stop_background() {
    if [ "$(uname -s)" = Darwin ]; then
        # Booting out the agent also unloads it, so one call does both.
        launchctl bootout "gui/$(id -u)/io.github.xevrion.gyotaku.watch" >/dev/null 2>&1 || true
        rm -f "$HOME/Library/LaunchAgents/io.github.xevrion.gyotaku.watch.plist"
        if has pkill; then
            pkill -x gyotaku-app 2>/dev/null || true
            pkill -f "gyotaku watch" 2>/dev/null || true
        fi
        return
    fi
    if has systemctl && systemctl --user is-enabled gyotaku-watch.service >/dev/null 2>&1; then
        systemctl --user disable --now gyotaku-watch.service >/dev/null 2>&1 || true
    fi
    rm -f "$CONFIG_HOME/systemd/user/gyotaku-watch.service" "$CONFIG_HOME/autostart/gyotaku-watch.desktop"
    has systemctl && systemctl --user daemon-reload >/dev/null 2>&1 || true
    if has pkill; then
        pkill -x gyotaku-app 2>/dev/null || true
        pkill -f "gyotaku watch" 2>/dev/null || true
    fi
}

APP_ID="dev.xevrion.gyotaku"
ICON_SIZES="16x16 24x24 32x32 48x48 64x64 128x128 256x256 512x512"

refresh_menus() {
    has update-desktop-database && update-desktop-database -q "$DATA_HOME/applications" 2>/dev/null || true
    has gtk-update-icon-cache && gtk-update-icon-cache -q -t "$DATA_HOME/icons/hicolor" 2>/dev/null || true
}

remove_menu_entry() {
    rm -f "$DATA_HOME/applications/$APP_ID.desktop" "$DATA_HOME/icons/hicolor/scalable/apps/$APP_ID.svg"
    for size in $ICON_SIZES; do
        rm -f "$DATA_HOME/icons/hicolor/$size/apps/$APP_ID.png"
    done
    refresh_menus
}

MAC_APP="$HOME/Applications/gyotaku.app"

# On a mac the programs are plain files, which Spotlight, Launchpad and
# Finder don't list, so once quit there was no way back in but a terminal.
# A small app bundle fixes that: it runs the installed gyotaku-app, which
# wakes the copy already running or becomes it. LSUIElement keeps it out of
# the Dock, the way Raycast and other launchers run; it lives in the menu
# bar instead.
install_mac_app() {
    version=$("$BIN_DIR/gyotaku" --version 2>/dev/null | cut -d' ' -f2)
    mkdir -p "$MAC_APP/Contents/MacOS" "$MAC_APP/Contents/Resources"
    cat >"$MAC_APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key><string>gyotaku</string>
	<key>CFBundleDisplayName</key><string>gyotaku</string>
	<key>CFBundleIdentifier</key><string>$APP_ID</string>
	<key>CFBundleExecutable</key><string>gyotaku</string>
	<key>CFBundleIconFile</key><string>gyotaku</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>${version:-0}</string>
	<key>LSMinimumSystemVersion</key><string>11.0</string>
	<key>LSUIElement</key><true/>
	<key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
    cat >"$MAC_APP/Contents/MacOS/gyotaku" <<EOF
#!/bin/sh
exec "$BIN_DIR/gyotaku-app" "\$@"
EOF
    chmod 755 "$MAC_APP/Contents/MacOS/gyotaku"
    # The icon, made from the PNG the Linux menu entry uses. sips ships
    # with every mac. Without it the app just shows a generic icon.
    png="$tmp/icon.png"
    if download "https://raw.githubusercontent.com/$REPO/main/packaging/linux/icons/hicolor/512x512/apps/$APP_ID.png" "$png" 2>/dev/null; then
        sips -s format icns "$png" --out "$MAC_APP/Contents/Resources/gyotaku.icns" >/dev/null 2>&1 || true
    fi
    # Listed in Spotlight right away instead of after the next index pass.
    lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
    [ -x "$lsregister" ] && "$lsregister" -f "$MAC_APP" >/dev/null 2>&1 || true
    touch "$MAC_APP"
}

uninstall() {
    step "Removing gyotaku"
    stop_background
    rm -f "$BIN_DIR/gyotaku" "$BIN_DIR/gyotaku-app" "$BIN_DIR"/libonnxruntime*
    [ "$(uname -s)" = Darwin ] && rm -rf "$MAC_APP"
    remove_menu_entry
    say "Removed the programs from $BIN_DIR."
    say ""
    say "Your screenshots were not touched. The index, settings and thumbnails are"
    say "still there in case you come back. To remove those too:"
    if [ "$(uname -s)" = Darwin ]; then
        say "  rm -rf \"$HOME/Library/Application Support/gyotaku\" \"$HOME/Library/Caches/gyotaku\""
        say ""
        say "The app registered its own shortcut, so there is no keyboard shortcut left to remove."
    else
        say "  rm -rf $CONFIG_HOME/gyotaku $DATA_HOME/gyotaku $CACHE_HOME/gyotaku"
        say ""
        say "Remember to remove the keyboard shortcut you set up for gyotaku-app."
    fi
}

if [ "${1:-}" = "--uninstall" ]; then
    uninstall
    exit 0
fi

# What this machine is.
case "$(uname -s)" in
    Linux) os=linux ;;
    Darwin)
        os=macos
        # Apple Silicon only: Microsoft publishes no ONNX Runtime for Intel
        # macs, so that build needs one provided by hand.
        [ "$(uname -m)" = arm64 ] ||
            fail "there's no prebuilt build for Intel macs yet. It needs a build from source with ORT_DYLIB_PATH pointing at an onnxruntime library, see https://github.com/$REPO#build-from-source"
        name=gyotaku-aarch64-macos
        ;;
    *) fail "this installer is for Linux and macOS. On Windows, see https://github.com/$REPO#windows" ;;
esac
if [ "$os" = linux ]; then
    case "$(uname -m)" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) fail "there's no build for $(uname -m) yet, see https://github.com/$REPO#build-from-source" ;;
    esac
    name="gyotaku-$arch-linux"
fi

if [ "$os" = linux ]; then
    # The release builds need glibc 2.35 or newer (Ubuntu 22.04, Debian 12,
    # Fedora 36 and anything since). musl systems like Alpine need a build
    # from source.
    glibc=$(ldd --version 2>&1 | head -n1 | grep -oE '[0-9]+\.[0-9]+$' || true)
    if [ -z "$glibc" ]; then
        fail "this system doesn't use glibc, see https://github.com/$REPO#build-from-source"
    fi
    major=${glibc%%.*}
    minor=${glibc#*.}
    if [ "$major" -lt 2 ] || { [ "$major" -eq 2 ] && [ "$minor" -lt 35 ]; }; then
        fail "glibc $glibc is older than the 2.35 the release needs, see https://github.com/$REPO#build-from-source"
    fi
fi

if [ "$os" = macos ]; then
    config="$HOME/Library/Application Support/gyotaku/config.toml"
else
    config="$CONFIG_HOME/gyotaku/config.toml"
fi
first_install=true
[ -f "$config" ] && first_install=false

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

base="https://github.com/$REPO/releases/latest/download"
step "Downloading gyotaku ($name)"
download "$base/$name.tar.gz" "$tmp/$name.tar.gz" || fail "couldn't download $base/$name.tar.gz"
download "$base/$name.tar.gz.sha256" "$tmp/$name.tar.gz.sha256" || fail "couldn't download the checksum"

expected=$(cut -d' ' -f1 <"$tmp/$name.tar.gz.sha256")
actual=$(sha256 "$tmp/$name.tar.gz")
[ "$expected" = "$actual" ] || fail "the download doesn't match its checksum, nothing was installed"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"

step "Installing to $BIN_DIR"
mkdir -p "$BIN_DIR"
# Each file is written beside its target and renamed over it, so a running
# copy keeps working and a failed install never leaves half a program.
for bin in gyotaku gyotaku-app; do
    cp "$tmp/$name/$bin" "$BIN_DIR/.$bin.new"
    chmod 755 "$BIN_DIR/.$bin.new"
    mv -f "$BIN_DIR/.$bin.new" "$BIN_DIR/$bin"
done
# The macOS release carries ONNX Runtime, which gyotaku loads from beside
# itself. Without it every first run downloads one instead. An older
# version's library is removed once the new one is in place.
for lib in "$tmp/$name"/libonnxruntime*; do
    [ -f "$lib" ] || continue
    base=$(basename "$lib")
    cp "$lib" "$BIN_DIR/.$base.new"
    mv -f "$BIN_DIR/.$base.new" "$BIN_DIR/$base"
    for old in "$BIN_DIR"/libonnxruntime*; do
        [ "$old" = "$BIN_DIR/$base" ] || rm -f "$old"
    done
done

if [ "$os" = macos ]; then
    install_mac_app
    say "Added gyotaku to $HOME/Applications, so Spotlight and Launchpad can open it."
fi

# The menu entry and icon, so gyotaku shows up in the app launcher. Its Exec
# is the full path, since launchers don't all search ~/.local/bin. Releases
# before 0.1.3 didn't carry these.
share="$tmp/$name/share"
if [ -f "$share/applications/$APP_ID.desktop" ]; then
    mkdir -p "$DATA_HOME/applications"
    sed "s|^Exec=gyotaku-app|Exec=$BIN_DIR/gyotaku-app|" "$share/applications/$APP_ID.desktop" \
        >"$DATA_HOME/applications/$APP_ID.desktop"
    for icon in "$share"/icons/hicolor/*/apps/*; do
        dest="$DATA_HOME/${icon#"$share"/}"
        mkdir -p "$(dirname "$dest")"
        cp "$icon" "$dest"
    done
    refresh_menus
fi

# A background reader set up by an earlier install whose program is gone
# (a build from source that was uninstalled, say) would fail forever, so
# it's pointed at this one. One that still works is left alone.
if [ "$os" = macos ]; then
    plist="$HOME/Library/LaunchAgents/io.github.xevrion.gyotaku.watch.plist"
    if [ -f "$plist" ]; then
        runs=$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$plist" 2>/dev/null || true)
        if [ -n "$runs" ] && [ ! -x "$runs" ]; then
            # The agent starts the app hidden, which starts the reader, the
            # same as the app's own "start at login" switch writes it.
            plutil -replace ProgramArguments -json "[\"$BIN_DIR/gyotaku-app\", \"--background\"]" "$plist"
            launchctl kickstart -k "gui/$(id -u)/io.github.xevrion.gyotaku.watch" >/dev/null 2>&1 || true
            say "Pointed the background reader at the new install."
        fi
    fi
else
    unit="$CONFIG_HOME/systemd/user/gyotaku-watch.service"
    if [ -f "$unit" ]; then
        runs=$(sed -n 's/^ExecStart=\([^ ]*\).*/\1/p' "$unit" | sed "s|%h|$HOME|")
        if [ -n "$runs" ] && [ ! -x "$runs" ]; then
            sed -i "s|^ExecStart=.*|ExecStart=$BIN_DIR/gyotaku watch|" "$unit"
            if has systemctl && systemctl --user is-enabled gyotaku-watch.service >/dev/null 2>&1; then
                systemctl --user daemon-reload || true
                systemctl --user restart gyotaku-watch.service || true
            fi
            say "Pointed the background reader at the new install."
        fi
    fi
    autostart="$CONFIG_HOME/autostart/gyotaku-watch.desktop"
    if [ -f "$autostart" ]; then
        runs=$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$autostart")
        if [ -n "$runs" ] && [ ! -x "$runs" ]; then
            sed -i "s|^Exec=.*|Exec=$BIN_DIR/gyotaku watch|" "$autostart"
        fi
    fi
fi

# An update: the old window process and background reader are still the old
# version, so they're restarted onto the new one.
if [ "$first_install" = false ]; then
    has pkill && pkill -x gyotaku-app 2>/dev/null || true
    if [ "$os" = macos ]; then
        launchctl kickstart -k "gui/$(id -u)/io.github.xevrion.gyotaku.watch" >/dev/null 2>&1 || true
    elif has systemctl && systemctl --user is-active gyotaku-watch.service >/dev/null 2>&1; then
        systemctl --user restart gyotaku-watch.service || true
    fi
fi

version=$("$BIN_DIR/gyotaku" --version 2>/dev/null || echo gyotaku)
say "Installed $version."

if [ "$os" = linux ]; then
    # Libraries the window needs that every desktop has, unless this is a
    # server or a very bare install.
    missing=""
    ldconfig=$(command -v ldconfig || { [ -x /sbin/ldconfig ] && echo /sbin/ldconfig; } || true)
    if [ -n "$ldconfig" ]; then
        libs=$("$ldconfig" -p 2>/dev/null || true)
        for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb.so.1; do
            case "$libs" in
                *"$lib"*) ;;
                *) missing="$missing $lib" ;;
            esac
        done
    fi
    if [ -n "$missing" ]; then
        say ""
        say "${red}The search window needs these libraries, which aren't installed:${missing}${reset}"
        say "  Debian, Ubuntu:  sudo apt install libxkbcommon-x11-0 libxcb1"
        say "  Fedora:          sudo dnf install libxkbcommon-x11 libxcb"
        say "  Arch:            sudo pacman -S libxkbcommon-x11 libxcb"
    fi

    if [ -n "${WAYLAND_DISPLAY:-}" ] && ! has wl-copy; then
        say ""
        say "${dim}Optional: install wl-clipboard to copy images (text copies without it).${reset}"
    fi
fi

case ":$PATH:" in
    *":$BIN_DIR:"*)
        found=$(command -v gyotaku-app || true)
        if [ -n "$found" ] && [ "$found" != "$BIN_DIR/gyotaku-app" ]; then
            say ""
            say "${red}Another gyotaku-app at $found comes first on your PATH.${reset}"
            say "Remove it (cargo uninstall gyotaku gyotaku-app, if you built it) to use this one."
        fi
        ;;
    *)
        say ""
        say "$BIN_DIR isn't on your PATH, so add this to your shell's startup file:"
        say "  export PATH=\"$BIN_DIR:\$PATH\""
        ;;
esac

# On Linux the desktop keeps shortcuts in its own settings, so one has to
# be set by hand. On mac the app registers its own.
say ""
step "One last step: a keyboard shortcut"
if [ "$os" = macos ]; then
    say "None needed: the app registers alt shift s itself, which opens the"
    say "search window. Change the key in the settings."
    say "Pressing it again closes the window. While it waits it sits in the menu"
    say "bar, not the Dock; quit it from there."
else
    say "Bind any key you like to run:  $BIN_DIR/gyotaku-app"
    desktop=$(printf '%s' "${XDG_CURRENT_DESKTOP:-}" | tr '[:upper:]' '[:lower:]')
    case "$desktop" in
        *gnome* | *ubuntu* | *unity* | *pop* | *cosmic*)
            say "  Settings > Keyboard > View and Customize Shortcuts > Custom Shortcuts > +" ;;
        *kde*)
            say "  System Settings > Keyboard > Shortcuts > Add New > Command or Script" ;;
        *xfce*)
            say "  Settings > Keyboard > Application Shortcuts > Add" ;;
        *cinnamon*)
            say "  System Settings > Keyboard > Shortcuts > Custom Shortcuts > Add custom shortcut" ;;
        *hyprland*)
            say "  in hyprland.conf:  bind = SUPER, S, exec, $BIN_DIR/gyotaku-app" ;;
        *sway* | *i3*)
            say "  in your config:  bindsym \$mod+s exec $BIN_DIR/gyotaku-app" ;;
        *niri*)
            say "  in config.kdl, inside binds:  Mod+S { spawn \"$BIN_DIR/gyotaku-app\"; }" ;;
        *)
            say "  in your desktop's keyboard settings, as a custom shortcut that runs a command" ;;
    esac
    say "Pressing it again closes the window."
fi

if [ "$first_install" = true ] && [ "${GYOTAKU_NO_LAUNCH:-}" != "1" ] &&
    { [ "$os" = macos ] || [ -n "${WAYLAND_DISPLAY:-}" ] || [ -n "${DISPLAY:-}" ]; }; then
    say ""
    step "Opening gyotaku to pick your screenshot folders"
    nohup "$BIN_DIR/gyotaku-app" >/dev/null 2>&1 &
fi
