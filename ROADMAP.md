[Sonara](README.md) / Feuille de route

# Feuille de route de Sonara

**Prochaine priorité — valider Sonara Remote sur un téléphone Android et un iPhone.** Le test principal consiste à écouter la musique du téléphone sur le PC, puis à changer d’enceintes depuis ce même téléphone sans déplacer les autres sons du PC.

Les cases cochées indiquent ce qui est disponible dans la branche `main`. Les étapes suivantes proposent un ordre de travail sans engagement de date.

## Disponible aujourd’hui

- [x] Choisir une source Bluetooth et une sortie PipeWire dans la [fenêtre Rust et egui](docs/utilisation.md).
- [x] Piloter le routage et suivre les flux recréés depuis la [CLI sans bureau](docs/cli.md).
- [x] Compiler la CLI statique Linux x86-64 et vérifier son démarrage sur Debian, Ubuntu et Alpine. Les [essais par distribution](docs/installation.md#compatibilité-vérifiée) précisent la couverture matérielle.
- [x] Exécuter le serveur Rust optionnel avec une API HTTP et des mises à jour par WebSocket.
- [x] Utiliser [Sonara Remote](docs/remote.md) dans un navigateur mobile, avec une invitation à usage unique, le choix des appareils, le volume et la sourdine par source.
- [x] Tester les commandes et la reconnexion au serveur en mode démo sous Chromium et WebKit avec des écrans simulés de 320 à 812 pixels.
- [x] Comparer en lecture seule la destination, le volume, la sourdine et l’état de lecture affichés par les deux navigateurs aux mesures de PipeWire sur un PC Linux avec un flux Bluetooth actif.

## 1. Valider le parcours sur mobile

Commencer avec le [guide de connexion](docs/remote.md). Répéter chaque essai sur les deux plateformes et consigner le modèle, les versions du système et du navigateur, la distribution Linux et le résultat.

| Essai | Résultat attendu | Android | iPhone |
| --- | --- | --- | --- |
| Scanner le QR puis réutiliser le lien | La première session fonctionne et le second essai est refusé | À tester | À tester |
| Lancer la musique et changer de sortie | Le flux Bluetooth rejoint la sortie choisie et les autres sons du PC restent en place | À tester | À tester |
| Régler le volume et couper le son | Seule la source sélectionnée est affectée | À tester | À tester |
| Couper puis rétablir le Wi-Fi | La musique Bluetooth continue et la télécommande retrouve l’état réel | À tester | À tester |
| Verrouiller puis réveiller le téléphone | La télécommande affiche la sortie et le volume actuels | À tester | À tester |
| Installer la PWA via HTTPS | L’icône ouvre Sonara et permet l’association au PC | À tester | À tester |

Pour [partager un résultat](CONTRIBUTING.md), masquez les adresses Bluetooth, les liens privés, les QR codes et les jetons de session.

## 2. Simplifier l’usage quotidien

- [x] **Reconnexion Bluetooth facultative.** Limiter les tentatives aux pertes signalées par BlueZ avec le motif Timeout. [Modes et limites](docs/profils.md).
- [x] **Favoris et profils.** Mémoriser une sortie par source et la rappeler manuellement ou automatiquement.
- [x] **Découverte locale.** Annoncer et chercher les serveurs avec Avahi, conserver le lien direct et demander une association par serveur.
- [ ] Valider la découverte entre deux PC sur un réseau physique et la reconnexion après une vraie perte de portée.
- [ ] **Plusieurs PC.** Mémoriser les serveurs favoris et afficher clairement lequel recevra la prochaine commande.

## 3. Faciliter l’installation sous Linux

- [ ] Proposer un service utilisateur facultatif au démarrage de la session audio. Prévoir le renouvellement des invitations sans terminal interactif et garder le lancement manuel sans systemd.
- [ ] Confirmer le passage des tests Chromium et WebKit dans GitHub Actions et étendre les vérifications sur matériel réel à plusieurs distributions.
- [ ] Publier des binaires sur GitHub Releases avec sommes de contrôle, architectures prises en charge et prérequis. Vérifier chaque téléchargement sur une machine sans Rust.

## 4. Explorer les applications natives

Les essais de la PWA guideront le choix des fonctions à développer en natif. Le PC Linux conservera la réception et le routage audio.

- [ ] Prototyper un client Android qui réutilise l’API du serveur.
- [ ] Prototyper un client iOS avec le même parcours d’association et de contrôle.
- [ ] Vérifier sur chaque plateforme les commandes possibles depuis l’écran verrouillé et leur interaction avec le lecteur audio du téléphone.
- [ ] Évaluer la distribution sur Google Play et l’App Store après les essais sur appareils physiques.
