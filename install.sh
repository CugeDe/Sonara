#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --locked --release
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"
apps="$data/applications"
icon="$data/icons/hicolor/scalable/apps"
mkdir -p "$apps" "$bin" "$icon"
install -m 755 target/release/sonara "$bin/sonara"
install -m 644 sonara.svg "$icon/io.sonara.Sonara.svg"
cat > "$apps/io.sonara.Sonara.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Sonara
Comment=Relier une source Bluetooth à une sortie audio
Exec="$bin/sonara"
Icon=io.sonara.Sonara
Terminal=false
Categories=AudioVideo;Audio;
Keywords=Bluetooth;A2DP;PipeWire;
EOF
echo "Installation terminée. Lancez Sonara depuis le menu des applications."
