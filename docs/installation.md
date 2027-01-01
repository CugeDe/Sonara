[Sonara](../README.md) / Installation

# Installer Sonara sur Linux

Sonara se compile depuis les sources. Ouvrez un terminal à la racine du dépôt ou du dossier extrait, au même niveau que `Cargo.toml` et `install.sh`.

## Choisir une installation

| Usage | Installation | Lancement |
| --- | --- | --- |
| Console, SSH, machine sans écran | `./install.sh --cli` | `~/.local/bin/sonara-cli --help` |
| Fenêtre et commandes terminal | `./install.sh` | `~/.local/bin/sonara` |

Les deux programmes peuvent cohabiter. Pour une installation minimale, suivez le [guide sans bureau](cli.md). Les instructions suivantes détaillent la version graphique.

## Vérifier la machine

| Élément | Rôle |
| --- | --- |
| Adaptateur Bluetooth et BlueZ | Recevoir le son d’une source A2DP |
| PipeWire, WirePlumber 0.5+ et pipewire-pulse | Exposer les sorties et les flux de lecture |
| `pactl` avec sortie JSON | Lire les flux et les déplacer |
| D-Bus et systemd | Communiquer avec BlueZ, démarrer Bluetooth et redémarrer WirePlumber si demandé |
| Wayland ou X11 avec OpenGL | Afficher la fenêtre egui |
| Rust stable, Cargo et outils de compilation natifs | Construire le binaire avec l’édition Rust 2024 |

La compilation et l’interface ont été testées sur Arch Linux x86-64 avec Rust 1.100 et eframe 0.33.3. Les commandes de gestion des paquets ci-dessous concernent Arch Linux.

## Préparer Arch Linux

Sur un bureau qui utilise déjà PipeWire, installez les paquets manquants. Si rustup gère déjà Rust, omettez le paquet `rust`. Conservez le pilote OpenGL adapté à votre carte graphique.

```sh
sudo pacman -S --needed base-devel rust fontconfig libxkbcommon libxkbcommon-x11 libxcb wayland libglvnd bluez pipewire pipewire-audio pipewire-pulse wireplumber libpulse
```

Vérifiez que les services répondent depuis votre session habituelle.

```sh
rustc --version
cargo --version
systemctl is-active bluetooth.service
systemctl --user is-active pipewire.service pipewire-pulse.service wireplumber.service
pactl get-default-sink
```

Si Bluetooth est arrêté, le bouton **Associer** peut demander son démarrage. Selon la configuration du bureau, une authentification système peut être nécessaire. Si `pactl` ne renvoie aucune sortie, consultez le [guide de dépannage](depannage.md).

## Essayer ou installer la version graphique

La première compilation télécharge les dépendances. `--locked` conserve les versions du fichier `Cargo.lock`.

| Objectif | Commande depuis la racine |
| --- | --- |
| Essayer sans installation | `cargo run --release --locked` |
| Compiler uniquement | `cargo build --release --locked` |
| Tester le binaire sans interface | `./target/release/sonara --diagnostic` |
| Ajouter Sonara au menu utilisateur | `./install.sh` |

Exécutez l’installateur avec votre compte habituel. Il compile le programme et copie trois fichiers. Si votre extraction ZIP a perdu les droits d’exécution, utilisez `sh install.sh`.

| Fichier | Destination |
| --- | --- |
| Exécutable | `~/.local/bin/sonara` |
| Entrée de menu | `$XDG_DATA_HOME/applications/io.sonara.Sonara.desktop` |
| Icône | `$XDG_DATA_HOME/icons/hicolor/scalable/apps/io.sonara.Sonara.svg` |

Si `XDG_DATA_HOME` est vide ou absent, le script utilise `~/.local/share`. Vous pouvez lancer le binaire avec `~/.local/bin/sonara` même si ce dossier ne figure pas dans votre `PATH`.

## Mettre à jour ou désinstaller

Pour mettre à jour, fermez la fenêtre, ouvrez le dossier des nouvelles sources et relancez `./install.sh`.

Pour désinstaller, cliquez d’abord sur **Retirer la règle SBC…** si vous l’aviez activée. Fermez Sonara puis supprimez uniquement les fichiers installés.

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -- "$HOME/.local/bin/sonara" \
  "$data/applications/io.sonara.Sonara.desktop" \
  "$data/icons/hicolor/scalable/apps/io.sonara.Sonara.svg"
```

BlueZ conserve les associations et autorisations. Gérez-les dans les paramètres Bluetooth du bureau.

[Passer à la première écoute →](utilisation.md)
