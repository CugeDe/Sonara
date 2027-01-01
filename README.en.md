<p align="center"><img src="sonara.svg" width="72" alt=""></p>
<h1 align="center">Sonara</h1>
<p align="center"><strong>Bluetooth Audio Router</strong> · Linux · Rust · egui · <a href="LICENSE">MIT</a> · <a href="README.md">Français</a></p>

**Play audio from a Bluetooth device through a Linux audio output.** Route music from a tablet to USB speakers while keeping desktop calls on your headset. Sonara moves the selected source’s playback streams and leaves your system’s default output unchanged.

<p align="center"><img src="docs/assets/sonara.png" width="500" alt="French interface showing a tablet playing through USB speakers over SBC"><br><em>French UI with sample devices</em></p>

## Quick start

Use a Linux desktop with OpenGL, BlueZ, an A2DP receiver, PipeWire, WirePlumber 0.5+, pipewire-pulse and a JSON-capable `pactl`. Building requires stable Rust with edition 2024 support, Cargo and native development tools. See the [installation guide in French](docs/installation.md) for the Arch Linux package list.

From the project directory, run `cargo run --locked --release`. To install the user menu entry, run `./install.sh` without sudo.

1. Choose a paired audio source under **Source Bluetooth**. For a new device, click **Associer**, select the PC on the device and confirm matching codes.
2. Select a destination under **Sortie audio**. Connect Bluetooth speakers or headphones through your desktop settings first.
3. Click **Relier** and start playback on the source. **Lecture en cours** means the stream is active on the selected output.
4. To switch outputs, choose another destination and click **Relier** again. **Arrêter le suivi** stops enforcing the route without stopping playback.

Sonara follows one route while the app is open. Bluetooth-to-Bluetooth routing depends on simultaneous adapter support and may add latency. **Autoriser** grants device-wide BlueZ trust. **Forcer SBC** changes A2DP codec selection for all devices in your user session and restarts WirePlumber.

## Diagnostics

Run `~/.local/bin/sonara --diagnostic` after installation. If the Bluetooth stream count is zero, start playback and check that media audio is enabled on the source. If output is silent, check the selected device and mixer levels before changing codecs.

[User guide](docs/utilisation.md) · [Troubleshooting](docs/depannage.md) · [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md) — detailed guides are in French.
