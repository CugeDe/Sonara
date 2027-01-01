[Sonara](../README.md) / Installation

# Installer Sonara sur Linux

Sonara se compile depuis les sources. Ouvrez un terminal à la racine du dépôt ou du dossier extrait, au même niveau que `Cargo.toml` et `install.sh`.

## Choisir une installation

| Usage | Installation | Lancement |
| --- | --- | --- |
| [Télécommande mobile](remote.md) | `./install.sh --server` | `~/.local/bin/sonara-server --help` |
| Console, SSH, machine sans écran | `./install.sh --cli` | `~/.local/bin/sonara-cli --help` |
| Fenêtre et commandes terminal | `./install.sh` | `~/.local/bin/sonara` |

Les trois programmes peuvent cohabiter. Exécutez les commandes depuis la racine du dépôt avec votre compte utilisateur. Pour piloter Sonara par SSH, consultez le [guide CLI](cli.md).

## Prérequis communs aux distributions

Installez les composants manquants avec le gestionnaire de paquets de votre distribution. Les noms des paquets et leur découpage varient. Sur une machine déjà équipée de PipeWire, vérifiez d’abord les composants présents.

| Composant | Rôle |
| --- | --- |
| BlueZ, bus D-Bus système, adaptateur Bluetooth avec réception A2DP | Détection, appairage et réception |
| PipeWire et son module Bluetooth, WirePlumber 0.5+, pipewire-pulse | Gestion de la session audio et des flux |
| `pactl` avec sortie JSON | Lecture des sorties et déplacement du flux |
| Rust stable récent avec Cargo, édition 2024, compilateur C et éditeur de liens | Compilation depuis les sources |
| Wayland ou X11, OpenGL et pilote adapté au GPU | Fenêtre graphique uniquement |

Le paquet qui fournit `pactl` peut mentionner PulseAudio. Conservez le serveur de compatibilité pipewire-pulse. Installer un second serveur audio peut entraîner un conflit. Sonara attend des flux PipeWire de lecture exposés par cette interface.

## Vérifier l’environnement

Exécutez ces commandes dans la session du compte qui utilisera Sonara. Les deux premières ne sont nécessaires que pour compiler.

```sh
rustc --version
cargo --version
pactl get-default-sink
pactl -f json list sinks
wpctl status
```

Si le JSON est refusé, vérifiez la version du client `pactl`. Si le serveur ne répond pas, vérifiez que PipeWire et son interface PulseAudio tournent pour cet utilisateur. Après installation, `sonara-cli status` ou `sonara --diagnostic` vérifie la réception A2DP et résume les flux.

### Gestion des services

Le routage ne dépend pas du gestionnaire de services. Si BlueZ est arrêté, **Associer** et `pair` tentent une activation par D-Bus, puis un démarrage via systemd si celui-ci est présent. Sur une machine utilisant OpenRC, runit ou un autre superviseur, démarrez `bluetoothd` et la session audio avec les outils de la distribution si nécessaire.

Pour le changement de codec SBC, Sonara demande le redémarrage automatique de WirePlumber uniquement lorsque son unité systemd utilisateur est active. Dans les autres cas, Sonara enregistre la configuration et vous invite à relancer WirePlumber manuellement.

## CLI statique Linux x86-64

Pour copier le même exécutable entre des machines Linux x86-64 avec glibc ou musl, utilisez Rust avec rustup sur la machine de compilation.

```sh
rustup target add x86_64-unknown-linux-musl
./scripts/build-static-cli.sh
./target/sonara-cli-linux-x86_64 --version
```

Le script affiche le chemin du binaire produit. Si vous avez défini `CARGO_TARGET_DIR`, utilisez ce chemin. Sur la machine cible, copiez le binaire dans `~/.local/bin/sonara-cli` et rendez-le exécutable. Les commandes `--help` et `--version` fonctionnent seules. Pour router le son, les services audio et Bluetooth locaux ainsi que `pactl` restent indispensables.

Pour une autre architecture ou pour la fenêtre graphique, privilégiez la compilation native avec `./install.sh`. Utilisez `./install.sh --cli` pour la CLI native. Un binaire dynamique compilé sur un système récent peut exiger une version de glibc plus récente que celle de la machine cible.

## Compatibilité vérifiée

| Environnement x86-64 | Vérifications réalisées |
| --- | --- |
| Machine Linux avec Bluetooth et PipeWire | Fenêtre egui, détection et suivi d’un flux SBC, diagnostic avec la CLI statique |
| Debian 12 | Compilation des deux variantes avec Rust 1.98, démarrage des exécutables en terminal et réglage SBC sans systemd |
| Ubuntu 24.04 | Démarrage en terminal des deux exécutables compilés sur Debian et réglage SBC sans systemd |
| Debian 12, Ubuntu 24.04 et Alpine 3.20 | Même CLI statique, aide, version et ajout puis retrait de la règle SBC |

Les essais en conteneurs vérifient le démarrage et le comportement sans gestionnaire de services. Ils ne couvrent pas l’ouverture d’une fenêtre ni le matériel Bluetooth de chaque distribution.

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

Pour mettre à jour, arrêtez la variante concernée et relancez sa commande d’installation depuis les nouvelles sources. Pour retirer la CLI ou le serveur, supprimez le binaire correspondant dans `~/.local/bin` (`sonara-cli` ou `sonara-server`).

Pour désinstaller, cliquez d’abord sur **Retirer la règle SBC…** si vous l’aviez activée. Fermez Sonara puis supprimez uniquement les fichiers installés.

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -- "$HOME/.local/bin/sonara" \
  "$data/applications/io.sonara.Sonara.desktop" \
  "$data/icons/hicolor/scalable/apps/io.sonara.Sonara.svg"
```

Les [profils utilisateur](profils.md) restent disponibles après désinstallation. Le dossier de configuration de Sonara contient aussi les verrous de suivi. Pour effacer ces données, vérifiez le contenu de `$XDG_CONFIG_HOME/sonara` (par défaut `~/.config/sonara`) après avoir arrêté toutes les instances.

BlueZ conserve les associations et autorisations. Gérez-les dans les paramètres Bluetooth du bureau.

[Passer à la première écoute →](utilisation.md)
