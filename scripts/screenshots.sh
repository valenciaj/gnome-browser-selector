#!/usr/bin/env bash
# Regenerates docs/screenshots/{en,es}/*.png with fictitious demo data
# (no real browser profiles or accounts are shown).
#
# The app runs on GTK's Broadway backend and a headless Chrome/Chromium
# takes the picture, so nothing appears on your desktop.
#
# Requirements: gtk4-broadwayd, google-chrome or chromium, ImageMagick.
# Browser icons come from the icon theme of the machine running it.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT="$ROOT/docs/screenshots"
DISPLAY_NUM=${BROADWAY_DISPLAY_NUM:-71}
PORT=$((8080 + DISPLAY_NUM))

CHROME=$(command -v google-chrome || command -v chromium || command -v chromium-browser || true)
[ -n "$CHROME" ] || { echo "google-chrome or chromium is required" >&2; exit 1; }
command -v gtk4-broadwayd >/dev/null || { echo "gtk4-broadwayd is required" >&2; exit 1; }
command -v magick >/dev/null || { echo "ImageMagick (magick) is required" >&2; exit 1; }

echo "Building with the screenshots feature…"
cargo build --quiet --features screenshots --target-dir "$ROOT/target/screenshots" --manifest-path "$ROOT/Cargo.toml"
BIN="$ROOT/target/screenshots/debug/gnome-browser-selector"

WORK=$(mktemp -d)
BROADWAY_PID=""
cleanup() {
    [ -n "$BROADWAY_PID" ] && kill "$BROADWAY_PID" 2>/dev/null || true
    rm -rf "$WORK"
}
trap cleanup EXIT

# --- Demo environment --------------------------------------------------------
H="$WORK/home"
APPS="$H/.local/share/applications"
CONF="$H/.config"
SYS="$WORK/sys" # XDG_DATA_DIRS: icons, themes, schemas… but no applications
mkdir -p "$APPS" "$CONF/gnome-browser-selector" "$CONF/google-chrome" "$H/.mozilla/firefox" "$SYS"
for d in icons themes glib-2.0 mime pixmaps; do
    [ -e "/usr/share/$d" ] && ln -s "/usr/share/$d" "$SYS/$d"
done

desktop() { # id name exec icon [mime]
    cat >"$APPS/$1.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$2
Exec=$3
Icon=$4
Categories=Network;WebBrowser;
${5:+MimeType=$5}
EOF
}
MIME="x-scheme-handler/http;x-scheme-handler/https;text/html;"
desktop google-chrome "Google Chrome" "/usr/bin/google-chrome-stable %U" google-chrome "$MIME"
desktop firefox "Firefox" "firefox %u" firefox "$MIME"
desktop brave-browser "Brave" "/usr/bin/brave-browser-stable %U" brave-browser "$MIME"
desktop brave-tor "Brave (Tor)" "/usr/bin/brave-browser-stable --tor %U" brave-browser
desktop chromium "Chromium" "/usr/bin/chromium %U" chromium "$MIME"

# The application's own icon, for the About page.
install -Dm644 "$ROOT/data/icons/es.valenciaj.BrowserSelector.svg" \
    "$H/.local/share/icons/hicolor/scalable/apps/es.valenciaj.BrowserSelector.svg"

# No animations: the capture must not depend on timing.
mkdir -p "$CONF/gtk-4.0"
printf '[Settings]\ngtk-enable-animations=0\n' >"$CONF/gtk-4.0/settings.ini"

# The top bar icon is on.
mkdir -p "$CONF/autostart"
sed 's|@BINDIR@|/usr/bin|' "$ROOT/data/es.valenciaj.BrowserSelector-tray.desktop.in" \
    >"$CONF/autostart/es.valenciaj.BrowserSelector-tray.desktop"

cat >"$CONF/mimeapps.list" <<'EOF'
[Default Applications]
x-scheme-handler/http=google-chrome.desktop
x-scheme-handler/https=google-chrome.desktop
text/html=google-chrome.desktop
EOF

# Profile names, rule names… in the language of the screenshot.
demo_data() { # en|es
    local work="Work" oss="Open source" testing="testing" sandbox="Chrome (sandbox)"
    local docs="Private docs" bank="Online banking"
    if [ "$1" = es ]; then
        work="Trabajo" oss="Código abierto" testing="pruebas" sandbox="Chrome (aislado)"
        docs="Documentos privados" bank="Banca online"
    fi
    cat >"$CONF/google-chrome/Local State" <<END
{"profile":{"info_cache":{
  "Default":{"name":"Personal"},
  "Profile 1":{"name":"$work"},
  "Profile 2":{"name":"$oss"}
}}}
END
    cat >"$H/.mozilla/firefox/profiles.ini" <<END
[Profile0]
Name=default-release
IsRelative=1
Path=demo.default-release

[Profile1]
Name=$testing
IsRelative=1
Path=demo.testing
END
    cat >"$CONF/gnome-browser-selector/config.toml" <<END
[general]
remember_by_default = true

[[instances]]
id = "chrome-sandbox"
label = "$sandbox"
browser = "google-chrome"
data_dir = "~/.local/share/gnome-browser-selector/instances/sandbox"

[[rules]]
kind = "prefix"
pattern = "github.com/valenciaj"
entry = "google-chrome/Profile 2"

[[rules]]
pattern = "*.example.com"
entry = "google-chrome/Profile 1"

[[rules]]
kind = "regex"
name = "$docs"
pattern = '^https://docs\\.example\\.org/private/'
entry = "firefox/$testing"
private = true

[[rules]]
name = "$bank"
pattern = "bank.example"
entry = "chrome-sandbox"
open_in = "window"
END
}

# --- Capture -------------------------------------------------------------------
XDG_RUNTIME_DIR="$WORK" gtk4-broadwayd --port "$PORT" ":$DISPLAY_NUM" >/dev/null 2>&1 &
BROADWAY_PID=$!
sleep 1

# shot <lang> <name> <width> <height> [VAR=value…] -- <app args…>
shot() {
    local lang=$1 name=$2 width=$3 height=$4
    shift 4
    local vars=()
    while [ "$1" != "--" ]; do vars+=("$1"); shift; done
    shift
    local locale=(LANG=C.UTF-8 LANGUAGE=en)
    [ "$lang" = es ] && locale=(LANG=es_ES.UTF-8 LANGUAGE=es)

    # Broadway sometimes isn't ready yet: retry when the capture is blank.
    local attempt
    for attempt in 1 2 3; do
        capture "$lang" "$name" "$width" "$height" "${vars[@]}" -- "$@"
        [ "$(stat -c %s "$OUT/$lang/$name.png")" -gt 5000 ] && break
        echo "  $lang/$name.png blank, retrying ($attempt)…"
    done
    echo "  $lang/$name.png"
}

capture() {
    local lang=$1 name=$2 width=$3 height=$4
    shift 4
    local vars=()
    while [ "$1" != "--" ]; do vars+=("$1"); shift; done
    shift
    local locale=(LANG=C.UTF-8 LANGUAGE=en)
    [ "$lang" = es ] && locale=(LANG=es_ES.UTF-8 LANGUAGE=es)

    env -i PATH="$PATH" HOME="$H" XDG_CONFIG_HOME="$CONF" XDG_DATA_HOME="$H/.local/share" \
        XDG_DATA_DIRS="$SYS" XDG_RUNTIME_DIR="$WORK" GDK_BACKEND=broadway \
        BROADWAY_DISPLAY=":$DISPLAY_NUM" GTK_A11Y=none GBS_SHOT_TRAY_HOST=1 "${locale[@]}" "${vars[@]}" \
        timeout 15 "$BIN" "$@" >"$WORK/app.log" 2>&1 &
    local app=$!
    sleep "${SHOT_WAIT:-4}"
    "$CHROME" --headless=new --user-data-dir="$WORK/chrome" --hide-scrollbars \
        --window-size="$width,$height" --virtual-time-budget=6000 \
        --screenshot="$WORK/raw.png" "http://127.0.0.1:$PORT/" >/dev/null 2>&1
    kill "$app" 2>/dev/null || true
    wait "$app" 2>/dev/null || true
    mkdir -p "$OUT/$lang"
    if [ -n "${DEBUG_SHOTS:-}" ]; then cat "$WORK/app.log" >&2; fi
    magick "$WORK/raw.png" -fuzz 1% -trim +repage "$OUT/$lang/$name.png" 2>/dev/null
}

URL="https://github.com/valenciaj/gnome-browser-selector/pulls?utm_source=newsletter"
for lang in ${SHOT_LANGS:-en es}; do
    echo "Screenshots ($lang):"
    demo_data "$lang"
    shot "$lang" selector 700 1100 -- --ask "$URL"
    # Opened from the top bar icon, with a link copied from some text.
    shot "$lang" selector-clipboard 700 1100 \
        "GBS_SHOT_CLIPBOARD=Notes: https://github.com/valenciaj/dotfiles/issues." -- --ask
    shot "$lang" prefs-general 900 1100 GBS_SHOT_PAGE=general -- --preferences
    shot "$lang" prefs-browsers 900 1300 GBS_SHOT_PAGE=browsers -- --preferences
    shot "$lang" prefs-rules 900 1100 GBS_SHOT_PAGE=rules \
        GBS_SHOT_TEST_URL=https://github.com/valenciaj/dotfiles -- --preferences
    shot "$lang" prefs-about 900 1300 GBS_SHOT_PAGE=about -- --preferences
    shot "$lang" rule-dialog 800 1100 GBS_SHOT_DIALOG=rule:0 -- --preferences
    shot "$lang" instance-dialog 800 1100 GBS_SHOT_DIALOG=instance:0 -- --preferences
done
echo "Done: $OUT"
