<p align="center"><img src="sonara.svg" width="72" alt=""></p>
<h1 align="center">Sonara</h1>
<p align="center"><strong>Bluetooth Audio Router</strong> · Linux · Rust · CLI + egui · <a href="LICENSE">MIT</a> · <a href="ROADMAP.md">Roadmap (FR)</a> · <a href="README.md">Français</a></p>

**Play audio from a Bluetooth device through a Linux audio output.** Route music from a tablet to USB speakers while keeping desktop calls on your headset. Sonara moves the selected source’s playback streams and leaves your system’s default output unchanged.

<p align="center"><img src="docs/assets/sonara.png" width="500" alt="French interface showing a tablet playing through USB speakers over SBC"><br><em>French UI with sample devices</em></p>

## Quick start

Sonara requires Linux, BlueZ, an A2DP receiver, PipeWire, WirePlumber 0.5+, pipewire-pulse and a JSON-capable `pactl`. Building requires stable Rust with edition 2024 support, Cargo and native development tools. The same source tree builds across Linux distributions. Routing does not require systemd when the services are already running. See [requirements, tested configurations and the static x86-64 CLI](docs/installation.md).

### Profiles and local discovery

Save one output per Bluetooth source with `sonara-cli profile save SOURCE OUTPUT auto`. Keep the GUI, server or `sonara-cli watch` running. Use `favorite` for manual recall or `reconnect` for up to three retries after a BlueZ link timeout. Manual following takes priority. To advertise on a trusted private network, use `sonara-server --lan --mdns`. Find advertised servers with `sonara-cli discover`. See the [Avahi requirements and profile guide](docs/profils.md).

### Android and iPhone remote

Run `./install.sh --server` and then `~/.local/bin/sonara-server --lan`. Scan the single-use QR code on the same trusted private network. Direct LAN mode uses unencrypted HTTP. Use a local HTTPS reverse proxy for PWA installation. The French web interface controls routing, connection, stream volume and mute. Audio travels over Bluetooth. See the [mobile guide](docs/remote.md).

### Headless CLI

Run `./install.sh --cli` to install only `~/.local/bin/sonara-cli`. No desktop, display server, egui or OpenGL is required. To build without installing, run `cargo build --release --locked --no-default-features`. The output is `target/release/sonara`.

Use `sonara-cli pair` in an interactive terminal and type `oui` only if both codes match. List devices with `sonara-cli sources` and `sonara-cli outputs`. Run `sonara-cli route SOURCE OUTPUT --follow` with the source address and output name. Ctrl+C stops following the stream. Omit `--follow` for a one-time move during playback. Use `sonara-cli status` for diagnostics. See the [CLI and SSH guide](docs/cli.md) for user session requirements.

### Desktop application

The GUI requires Wayland or X11 with OpenGL. From the project directory, run `cargo run --locked --release`. To install the user menu entry, run `./install.sh` without sudo.

1. Choose a paired audio source under **Source Bluetooth**. For a new device, click **Associer**, select the PC on the device and confirm matching codes.
2. Select a destination under **Sortie audio**. Connect Bluetooth speakers or headphones through your desktop settings first.
3. Click **Relier** and start playback on the source. **Lecture en cours** means the stream is active on the selected output.
4. To switch outputs, choose another destination and click **Relier** again. **Arrêter le suivi** stops enforcing the route without stopping playback.

Sonara follows one route while the app is open. Bluetooth-to-Bluetooth routing depends on simultaneous adapter support and may add latency. **Autoriser** grants device-wide BlueZ trust. **Forcer SBC** changes A2DP codec selection for all devices in your user session and requires a WirePlumber restart. If the user service is not managed by systemd, restart it manually.

## Diagnostics

Run `~/.local/bin/sonara --diagnostic` after installation. If the Bluetooth stream count is zero, start playback and check that media audio is enabled on the source. If output is silent, check the selected device and mixer levels before changing codecs.

[User guide](docs/utilisation.md) · [Troubleshooting](docs/depannage.md) · [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) — detailed guides are in French.
