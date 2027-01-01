# Journal des changements

## Non publié

### Profils et découverte

- Favori par source, routage automatique et reconnexion après expiration du lien Bluetooth.
- Commandes `profile`, `watch` et `discover`, réglages partagés avec egui et Sonara Remote.
- Annonce mDNS facultative avec Avahi via `sonara-server --lan --mdns`.

### Sonara Remote

- Serveur Rust optionnel sans bureau et télécommande web mobile intégrée.
- Invitation par QR à usage unique, suivi en direct, routage et volume par source.
- Mode démo et [guide de connexion](docs/remote.md).

### Portabilité Linux

- Activation de BlueZ par D-Bus et prise en charge du réglage SBC sans systemd.
- Compilation statique de la CLI pour Linux x86-64 et contrôles sur des systèmes glibc et musl.

### Ligne de commande

- Installation minimale `./install.sh --cli` sans dépendances graphiques.
- Appairage, confiance, connexion A2DP, diagnostic et réglage SBC en terminal.
- Déplacement ponctuel d’un flux et suivi continu avec `route --follow`.

### Première version de Sonara

- Sélection d’une source Bluetooth A2DP et d’une destination audio sous Linux.
- Suivi d’une liaison dans PipeWire sans changement de la sortie système par défaut.
- Association par comparaison numérique et gestion de la confiance BlueZ.
- Affichage de l’état du flux et du codec dans une interface française en Rust et egui.
- Réglage SBC réversible pour WirePlumber et diagnostic en ligne de commande.
- Installation dans le menu utilisateur avec une icône dédiée.
