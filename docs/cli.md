[Sonara](../README.md) / Ligne de commande

# Sonara sans bureau

La version **sonara-cli** s’utilise en console ou par SSH. Elle se compile sans egui, eframe, X11, Wayland ni OpenGL. Elle pilote les services Bluetooth et audio de la machine où elle s’exécute. Si vous vous connectez par SSH, l’adaptateur et les enceintes sont donc ceux du serveur.

## Installation minimale

Prévoyez un adaptateur avec réception Bluetooth A2DP, BlueZ, D-Bus système, PipeWire avec ses modules audio et Bluetooth, WirePlumber, pipewire-pulse et une version de `pactl` qui accepte le JSON. Les commandes de gestion des services utilisent systemd. La compilation nécessite Rust stable avec l’édition 2024, Cargo et un éditeur de liens.

Exemple pour Arch Linux avec PipeWire comme serveur audio. Si rustup gère déjà Rust, omettez le paquet `rust`.

```sh
sudo pacman -S --needed base-devel rust bluez pipewire pipewire-audio pipewire-pulse wireplumber libpulse
```

Depuis la racine du dépôt, avec l’utilisateur qui possède la session audio :

```sh
./install.sh --cli
export PATH="$HOME/.local/bin:$PATH"
sonara-cli --help
sonara-cli status
```

L’installateur copie uniquement `~/.local/bin/sonara-cli`. Il ne crée ni icône ni lanceur et préserve toute installation graphique. Pour désinstaller la CLI, retirez au préalable sa règle SBC si nécessaire, puis supprimez uniquement ce binaire.

Pour compiler sans installer, utilisez les commandes suivantes.

```sh
cargo build --locked --release --no-default-features
./target/release/sonara --help
```

Cargo produit un fichier nommé `sonara` pour les deux variantes. Une nouvelle compilation peut remplacer le binaire précédent dans `target/release`. Les programmes installés ont des noms distincts. La version graphique accepte les mêmes sous-commandes, par exemple `sonara outputs`. Sans argument, elle ouvre la fenêtre, tandis que la compilation minimale affiche l’aide.

## Première écoute

1. Lancez `sonara-cli sources`. Si l’émetteur est absent, lancez `sonara-cli pair` dans un terminal interactif. Sélectionnez le PC depuis l’émetteur dans les deux minutes. Comparez les six chiffres et saisissez **oui** sous 22 secondes uniquement si les codes coïncident. Confirmez également sur l’émetteur. Pour cette étape par SSH, utilisez un terminal alloué avec `ssh -t`.
2. Relancez `sonara-cli sources` et exécutez `sonara-cli outputs`. Notez l’adresse de la source et le nom technique de la sortie.
3. Lancez le suivi puis démarrez la musique sur la source. Remplacez les deux identifiants fictifs de l’exemple par les vôtres.

```sh
sonara-cli route '02:00:00:00:00:01' 'alsa_output.usb-example.analog-stereo' --follow
```

La commande demande la connexion A2DP si nécessaire et attend le flux. Elle vérifie la destination environ une fois par seconde. **Ctrl+C** arrête le suivi et laisse la lecture en place. Pour changer de destination, relancez la commande avec la nouvelle sortie. Évitez de suivre la même source vers deux destinations en parallèle.

Si la lecture est déjà active et que vous souhaitez seulement déplacer le flux une fois, omettez `--follow`. Exemple avec un nom d’appareil et un index de sortie fictifs :

```sh
sonara-cli route 'Tablette du salon' 42
```

La commande ponctuelle vérifie que tous les flux reconnus de cette source ont rejoint la sortie. Elle échoue si aucun flux correspondant n’existe. Elle ne modifie pas la sortie par défaut du PC.

## Référence

| Commande après `sonara-cli` | Effet |
| --- | --- |
| `--help`, `--version` | Affiche l’aide ou la version sans accéder aux services. |
| `status`, `--diagnostic` | Résume les capacités, les compteurs et les flux identifiés sans lister les noms et adresses. |
| `sources` | Affiche l’adresse, le nom, l’état A2DP et la confiance de chaque source appairée compatible. |
| `outputs` | Affiche l’index, le nom technique et la description de chaque sortie utilisable. |
| `pair` | Active temporairement la comparaison numérique. L’association n’accorde pas automatiquement la confiance. |
| `trust SOURCE`, `untrust SOURCE` | Accorde ou révoque immédiatement la confiance BlueZ pour **tous les services** de l’appareil. Vérifiez son adresse avant de l’autoriser. |
| `connect SOURCE` | Demande la connexion A2DP. La lecture se lance sur la source. |
| `route SOURCE SORTIE` | Déplace le flux en cours et vérifie le résultat. |
| `route SOURCE SORTIE --follow` | Attend et suit le flux au premier plan. Si la sortie disparaît, attend son retour sous le même identifiant. |
| `sbc on`, `sbc off` | Ajoute ou retire la règle de Sonara. Un changement redémarre WirePlumber et interrompt brièvement le son de **tous les appareils** de l’utilisateur. |

Les listes utilisent des colonnes séparées par des tabulations. Une liste vide signifie qu’aucun appareil correspondant n’a été trouvé. Utilisez l’adresse Bluetooth ou le nom exact unique pour la source. La sortie accepte un index numérique, un nom technique ou une description exacte unique. Préférez le nom technique dans les scripts, car les index peuvent changer. Le suivi mémorise le nom technique une fois l’index résolu.

Les commandes terminées renvoient zéro en cas de réussite et un code non nul en cas d’erreur. Un diagnostic réussi avec zéro flux signifie que les services ont répondu. Les listes et messages de suivi peuvent contenir des identifiants personnels. Pour un signalement, privilégiez `status`.

## Machine dédiée et SSH

Exécutez Sonara sous le compte qui contrôle les périphériques audio, sans sudo. Si le gestionnaire de services utilisateur n’est pas accessible, vérifiez d’abord que la session de ce compte est ouverte et possède un répertoire d’exécution valide.

```sh
systemctl is-active bluetooth.service
systemctl --user is-active pipewire.service pipewire-pulse.service wireplumber.service
pactl get-default-sink
sonara-cli status
```

Si le PC n’est pas visible, vérifiez que Bluetooth est démarré. L’activation du service peut exiger une intervention administrateur. Les commandes suivantes démarrent les services pour la session en cours si les unités correspondantes sont installées.

```sh
sudo systemctl start bluetooth.service
systemctl --user start pipewire.service pipewire-pulse.service wireplumber.service
```

### Bluetooth indisponible hors session locale

Avec logind, WirePlumber peut réserver les périphériques Bluetooth à la session locale active. Sur une **machine dédiée à un seul compte audio**, si la réception fonctionne en local mais pas en SSH, consultez la [documentation WirePlumber sur logind](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/bluetooth.html#logind-integration).

Pour WirePlumber 0.5 avec le profil principal, une option consiste à créer le fichier utilisateur `~/.config/wireplumber/wireplumber.conf.d/91-sonara-headless.conf` avec le fragment suivant. Si `XDG_CONFIG_HOME` est défini, utilisez-le à la place de `~/.config`. N’écrasez pas un fichier existant.

```text
wireplumber.profiles = {
  main = {
    monitor.bluez.seat-monitoring = disabled
  }
}
```

Cette option permet au compte audio d’utiliser les périphériques Bluetooth même si sa session est inactive. Elle peut entrer en conflit avec d’autres sessions sur une machine partagée. Sonara ne l’active pas. Redémarrez WirePlumber avec `systemctl --user restart wireplumber.service` pour appliquer le changement. Pour revenir en arrière, retirez le fragment ajouté puis redémarrez le service. Le son sera brièvement interrompu.

Le suivi fonctionne tant que le processus reste lancé. Une session SSH fermée peut l’interrompre. Sonara n’installe aucun service permanent. Si le lien Bluetooth lui-même est perdu, utilisez `sonara-cli connect SOURCE` depuis une autre session du même utilisateur.

[Diagnostic et dépannage](depannage.md) · [Architecture](architecture.md)
