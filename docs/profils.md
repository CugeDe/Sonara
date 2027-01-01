[Sonara](../README.md) / Profils et découverte

# Retrouver ses enceintes à chaque connexion

Choisissez une source et une sortie dans la fenêtre Sonara ou dans [Sonara Remote](remote.md). Ouvrez **Favoris et automatisation**. Dans la fenêtre, cliquez sur le mode souhaité. Dans la télécommande, choisissez le mode et touchez **Enregistrer la sélection**.

Chaque source possède au plus un profil. Enregistrer un nouveau choix remplace le précédent. Sans profil, le routage reste manuel.

| Mode | CLI | Comportement |
| --- | --- | --- |
| Favori simple | `favorite` | Mémorise la sortie. **Rappeler** lance le suivi manuel. |
| Routage automatique | `auto` | Envoie les flux de cette source à la sortie favorite dès qu’ils apparaissent. |
| Routage et reconnexion | `reconnect` | Ajoute des tentatives limitées après une perte de liaison Bluetooth. |

Si la source joue déjà, un profil automatique peut déplacer le son immédiatement. Un suivi manuel garde la priorité jusqu’à son arrêt. **Arrêter le suivi** rend alors la main au profil automatique. Pour interrompre aussi l’automatisation, enregistrez un favori simple ou supprimez le profil.

Laissez au moins une fenêtre Sonara, une instance du serveur hors démo ou la commande `watch` en cours d’exécution dans la session audio. Un seul processus applique les profils à la fois. Plusieurs sources peuvent avoir des sorties différentes. Sonara conserve la sortie par défaut du PC.

## Exemple sans bureau

Listez les appareils avec `sonara-cli sources` et `sonara-cli outputs`. Remplacez l’adresse et l’index fictifs ci-dessous. Sonara conserve le nom technique de la sortie pour éviter de dépendre d’un index réattribué après redémarrage.

```sh
sonara-cli profile save 02:00:00:00:00:01 42 auto
sonara-cli profile list
sonara-cli watch
```

**Ctrl+C** arrête cette surveillance. Les autres instances ouvertes peuvent prendre le relais. Pour rappeler manuellement un profil, utilisez `sonara-cli profile use 02:00:00:00:00:01`. Pour le supprimer même si la source est absente, utilisez `sonara-cli profile remove 02:00:00:00:00:01`.

Le fichier privé `$XDG_CONFIG_HOME/sonara/profiles.json` contient les adresses Bluetooth, les identifiants de sortie et les modes. Le chemin par défaut est `~/.config/sonara/profiles.json`. Évitez de publier ce fichier. Le serveur partage ces réglages avec la fenêtre et la CLI du même compte. La démo conserve ses favoris en mémoire et ne contrôle aucun appareil.

## Quand Sonara tente une reconnexion

Le mode `reconnect` doit avoir observé une connexion audio. Sonara attend ensuite le [signal Disconnected de BlueZ](https://raw.githubusercontent.com/bluez/bluez/master/doc/org.bluez.Device.rst) avec le motif `org.bluez.Reason.Timeout`. Les trois tentatives sont espacées de délais successifs de 5, 15 et 45 secondes. Une récupération du lien, une déconnexion explicite ou la disparition du profil annule les prochaines tentatives. Une requête déjà transmise à BlueZ peut encore se terminer.

Une déconnexion locale, distante ou de cause inconnue ne déclenche pas la reconnexion. Si BlueZ ne communique aucun motif, utilisez **Relier** ou `sonara-cli connect SOURCE`. Si la sortie favorite est absente, Sonara attend son retour. PipeWire peut entre-temps envoyer le son vers une autre sortie.

## Découvrir les serveurs du réseau

L’annonce mDNS est facultative. Sur le PC à piloter, activez Avahi et vérifiez que la commande `ip` est disponible. Démarrez ensuite le serveur sur un réseau privé de confiance.

```sh
sonara-server --lan --mdns
```

Pour choisir une interface, remplacez `--lan` par `--bind` suivi de l’IPv4 privée du PC. Sonara annonce le service `_sonara._tcp` sur cette interface. L’annonce contient l’adresse et le port. Le QR et le jeton restent privés.

Sur le PC qui lance la recherche, installez `avahi-browse` et démarrez Avahi. Utilisez `sonara-cli discover`, **Serveurs Sonara sur le réseau** dans la fenêtre ou **Serveurs du réseau** dans une télécommande déjà associée. La recherche de la télécommande s’exécute depuis le serveur auquel elle est connectée. En mode démo, la liste est vide.

Vérifiez l’adresse trouvée avec celle du terminal avant de saisir un code. Chaque serveur exige sa propre invitation. La découverte peut échouer si le réseau filtre le multicast. Le QR ou le lien direct reste disponible sans Avahi. Le mode LAN utilise HTTP en clair. Consultez le [guide HTTPS](remote.md) pour les installations derrière un proxy.
