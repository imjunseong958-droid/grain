#!/bin/sh
# Adds GRAIN to the desktop's applications and makes it the program that opens
# gauge:// and grain:// project links, for this user alone and with no administrator:
# it writes $XDG_DATA_HOME/applications/grain.desktop, which runs this folder's bin/grain,
# names it the default for x-scheme-handler/gauge and x-scheme-handler/grain in
# $XDG_CONFIG_HOME/mimeapps.list, and copies this folder's icons/ to
# $XDG_DATA_HOME/icons/hicolor/<size>x<size>/apps/grain.png, where the entry's
# Icon=grain finds them. Run it again after moving the folder; --remove takes all
# three away.
#
#   ./install-desktop-entry.sh [--remove]
set -eu

here="$(cd "$(dirname "$0")" && pwd)"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
config="${XDG_CONFIG_HOME:-$HOME/.config}"
applications="$data/applications"
entry="$applications/grain.desktop"
mimeapps="$config/mimeapps.list"
schemes="x-scheme-handler/gauge x-scheme-handler/grain"
# The user's part of the hicolor theme, which every icon theme falls back to.
hicolor="$data/icons/hicolor"
icon_sizes="16 24 32 48 64 128 256 512"

# mimeapps.list with the default for scheme $1 set to $2, or taken out when $2 is empty; the
# rest of the file as it was. Only a default that is GRAIN's is taken out.
set_default() {
    scheme="$1"
    desktop="$2"
    mkdir -p "$config"
    [ -f "$mimeapps" ] || : > "$mimeapps"
    awk -v key="$scheme" -v value="$desktop" '
        function put() { if (value != "" && !done) { print key "=" value; done = 1 } }
        /^\[/ {
            if (section == "[Default Applications]") put()
            section = $0
            print
            next
        }
        section == "[Default Applications]" && index($0, key "=") == 1 {
            if (value != "") put()
            else if ($0 != key "=grain.desktop") print
            next
        }
        { print }
        END {
            if (section == "[Default Applications]") put()
            if (value != "" && !done) {
                if (NR > 0) print ""
                print "[Default Applications]"
                print key "=" value
            }
        }
    ' "$mimeapps" > "$mimeapps.grain-new"
    mv "$mimeapps.grain-new" "$mimeapps"
}

refresh() {
    if command -v update-desktop-database > /dev/null 2>&1; then
        update-desktop-database "$applications" 2> /dev/null || true
    fi
    # A desktop that keeps a cache of the theme reads it again when the folder is newer.
    if [ -d "$hicolor" ]; then
        touch "$hicolor"
        if command -v gtk-update-icon-cache > /dev/null 2>&1; then
            gtk-update-icon-cache -q -t -f "$hicolor" 2> /dev/null || true
        fi
    fi
}

# GRAIN's icons out of the theme, and the folders that held nothing else.
remove_icons() {
    for size in $icon_sizes; do
        rm -f "$hicolor/${size}x${size}/apps/grain.png"
        rmdir "$hicolor/${size}x${size}/apps" "$hicolor/${size}x${size}" 2> /dev/null || true
    done
    # The cache this script wrote names nothing once the icons are gone.
    if [ -d "$hicolor" ] && [ -z "$(find "$hicolor" -mindepth 1 ! -name icon-theme.cache | head -n 1)" ]; then
        rm -f "$hicolor/icon-theme.cache"
    fi
    rmdir "$hicolor" "$data/icons" 2> /dev/null || true
}

if [ "${1:-}" = "--remove" ]; then
    rm -f "$entry"
    if [ -f "$mimeapps" ]; then
        for scheme in $schemes; do
            set_default "$scheme" ""
        done
    fi
    remove_icons
    refresh
    echo "GRAIN is no longer among this user's applications, nor opens gauge:// or grain:// links."
    exit 0
fi
if [ -n "${1:-}" ]; then
    echo "usage: $0 [--remove]" >&2
    exit 2
fi

editor="$here/bin/grain"
[ -x "$editor" ] || { echo "No editor at $editor: run this from the unpacked folder" >&2; exit 1; }
# The desktop entry quotes the path; these would need escapes desktops do not all read alike.
case "$editor" in
    *[\"\`\$\\%]* | *"
"*)
        echo "Move the folder to a path without \" \` \$ \\ % or a line break in it, then run this again" >&2
        exit 1
        ;;
esac

for size in $icon_sizes; do
    [ -f "$here/icons/grain-$size.png" ] ||
        { echo "No icons/grain-$size.png in $here: run this from the unpacked folder" >&2; exit 1; }
done
for size in $icon_sizes; do
    mkdir -p "$hicolor/${size}x${size}/apps"
    cp "$here/icons/grain-$size.png" "$hicolor/${size}x${size}/apps/grain.png.grain-new"
    mv "$hicolor/${size}x${size}/apps/grain.png.grain-new" "$hicolor/${size}x${size}/apps/grain.png"
done

mkdir -p "$applications"
cat > "$entry.grain-new" <<EOF
[Desktop Entry]
Type=Application
Version=1.5
Name=GRAIN
GenericName=4D Studio & Coding App
Comment=4D Studio and Agentic Coding App powered by GAUGE
Exec="$editor" %u
TryExec=$editor
Icon=grain
Terminal=false
Categories=Development;Graphics;AudioVideo;Video;
MimeType=x-scheme-handler/gauge;x-scheme-handler/grain;
StartupWMClass=grain
EOF
mv "$entry.grain-new" "$entry"
for scheme in $schemes; do
    set_default "$scheme" "grain.desktop"
done
refresh
echo "GRAIN is among this user's applications, and opens gauge:// and grain:// links ($entry)."
