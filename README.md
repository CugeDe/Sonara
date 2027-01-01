<p align="center">
  <img src="sonara.svg" width="72" alt="">
</p>
<h1 align="center">Sonara</h1>
<p align="center"><strong>Bluetooth Audio Router</strong> · Linux · Rust · CLI + egui · <a href="LICENSE">MIT</a></p>
<p align="center">
  <a href="docs/installation.md">Installer</a> ·
  <a href="docs/profils.md">Profils et découverte</a> ·
  <a href="docs/remote.md">Télécommande mobile</a> ·
  <a href="docs/cli.md">CLI sans bureau</a> ·
  <a href="docs/utilisation.md">Utiliser</a> ·
  <a href="docs/depannage.md">Dépanner</a> ·
  <a href="ROADMAP.md">Feuille de route</a> ·
  <a href="CONTRIBUTING.md">Contribuer</a> ·
  <a href="README.en.md">English</a>
</p>

**Écoutez le son d’un appareil Bluetooth sur la sortie de votre choix.** Sonara transforme votre PC Linux en récepteur audio. Vous pouvez envoyer la musique de votre tablette vers des enceintes USB tout en gardant les appels du PC dans votre casque.

<p align="center">
  <img src="docs/assets/sonara.png" width="500" alt="Sonara relie une tablette à des enceintes USB. La lecture est active en SBC.">
  <br><em>Interface en français · appareils de démonstration</em>
</p>

## Première écoute

Sonara cible **Linux**, quelle que soit la distribution. Il faut un adaptateur capable de recevoir de l’audio A2DP, BlueZ, D-Bus et une session PipeWire avec WirePlumber, pipewire-pulse et `pactl`. Seule la fenêtre egui requiert Wayland ou X11 avec OpenGL. Le routage fonctionne sans systemd lorsque les services sont déjà actifs.

Consultez les [prérequis et les tests de compatibilité](docs/installation.md). Pour transporter la CLI entre plusieurs systèmes Linux x86-64, utilisez la [compilation statique](docs/installation.md#cli-statique-linux-x86-64).

### Retrouver automatiquement ses enceintes

Dans **Favoris et automatisation**, mémorisez une sortie par source. Le mode automatique reprend le routage dès que le flux apparaît. Le mode avec reconnexion ajoute trois tentatives au maximum après une perte de liaison signalée par BlueZ. Consultez le [guide des profils, de la surveillance en CLI et de la découverte mDNS](docs/profils.md).

### Depuis Android ou iPhone

[Sonara Remote](docs/remote.md) permet de choisir la source et la sortie, de régler le volume et de suivre la lecture depuis le navigateur du téléphone. Le son reste en Bluetooth. Le serveur fonctionne sans bureau.

```sh
./install.sh --server
~/.local/bin/sonara-server --lan
```

Scannez le QR du terminal depuis le même réseau privé de confiance. Le mode LAN utilise HTTP en clair. Consultez le [guide mobile](docs/remote.md) pour HTTPS et l’installation sur l’écran d’accueil.

### En terminal, sans interface graphique

```sh
./install.sh --cli
~/.local/bin/sonara-cli sources
~/.local/bin/sonara-cli outputs
```

Utilisez ensuite `sonara-cli route SOURCE SORTIE --follow` avec les identifiants affichés. L’installation minimale exclut les bibliothèques graphiques. Consultez le [guide CLI et SSH](docs/cli.md) pour l’appairage et la configuration d’une machine dédiée.

### Avec la fenêtre egui

Depuis la racine du projet, lancez Sonara directement avec Rust et Cargo.

```sh
cargo run --locked --release
```

1. Dans **Source Bluetooth**, sélectionnez un appareil déjà appairé ou cliquez sur **Associer**.
2. Dans **Sortie audio**, choisissez les haut-parleurs du PC, un casque, un écran HDMI ou une autre sortie proposée par PipeWire.
3. Cliquez sur **Relier**, puis lancez la lecture sur la source.

Pour ajouter Sonara au menu des applications, exécutez `./install.sh` sans sudo.

## Ce que Sonara contrôle

- **Un flux à la fois.** Sonara suit la source choisie et conserve la sortie par défaut du PC. Les autres applications gardent leur routage.
- **Un changement de sortie à la demande.** Choisissez une autre destination et cliquez à nouveau sur **Relier**. **Arrêter le suivi** redonne la main au profil automatique éventuel ou au mixeur du bureau.
- **Un état de lecture vérifiable.** Sonara distingue une connexion en attente, un flux sur la mauvaise sortie, une mise en sourdine et une lecture active.
- **Un réglage SBC facultatif.** En cas de problème de codec, [vérifiez d’abord le routage](docs/depannage.md). Forcer SBC concerne tous les appareils A2DP de votre session utilisateur.

La réception et la retransmission Bluetooth simultanées dépendent de l’adaptateur et peuvent ajouter de la latence. Sonara fonctionne localement et ne requiert aucun compte.

## Documentation

| Besoin | Ressource |
| --- | --- |
| Compiler, installer, mettre à jour ou désinstaller | [Installation](docs/installation.md) |
| Piloter Sonara par SSH ou sans écran | [Ligne de commande](docs/cli.md) |
| Appairer, autoriser et changer de sortie | [Guide utilisateur](docs/utilisation.md) |
| Comprendre un silence ou une déconnexion | [Diagnostic et dépannage](docs/depannage.md) |
| Comprendre les échanges entre Sonara, BlueZ et PipeWire | [Architecture](docs/architecture.md) |
| Signaler un problème, tester ou proposer une modification | [Contributions](CONTRIBUTING.md) |
| Consulter les changements en préparation | [Journal des changements](CHANGELOG.md) |
