#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "${1:-}" in
    --server)
        cargo build --locked --release --no-default-features --features server
        mkdir -p "$HOME/.local/bin"
        install -m 755 "${CARGO_TARGET_DIR:-target}/release/sonara" "$HOME/.local/bin/sonara-server"
        echo "Sonara Server installé. Lancez ~/.local/bin/sonara-server --help"
        exit 0
        ;;
    --cli)
        cargo build --locked --release --no-default-features
        mkdir -p "$HOME/.local/bin"
        install -m 755 "${CARGO_TARGET_DIR:-target}/release/sonara" "$HOME/.local/bin/sonara-cli"
        echo "Sonara CLI installé. Essayez ~/.local/bin/sonara-cli --help"
        exit 0
        ;;
    "") ;;
    *) echo "Usage: ./install.sh [--cli|--server]" >&2; exit 2 ;;
esac
cargo build --locked --release
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin"
apps="$data/applications"
icon="$data/icons/hicolor/scalable/apps"
mkdir -p "$apps" "$bin" "$icon"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/sonara" "$bin/sonara"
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
