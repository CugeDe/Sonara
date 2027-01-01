[Sonara](../README.md) / Dépannage

# Le son ne sort pas. Où regarder ?

Lancez une lecture sur la source pendant les vérifications. Une source appairée peut rester silencieuse tant qu’aucune application n’émet de son.

## Lire le diagnostic

```sh
~/.local/bin/sonara --diagnostic
```

Avec la CLI seule, utilisez `~/.local/bin/sonara-cli status`. Pour une machine sans session graphique, vérifiez [les services utilisateur et logind](cli.md#machine-dédiée-et-ssh). Sans installation, utilisez `./target/release/sonara --diagnostic` depuis le dépôt. Le diagnostic interroge les services locaux sans ouvrir la fenêtre ni déplacer les flux.

Pendant une lecture, le diagnostic peut afficher le résultat suivant.

```text
A2DP disponible = true
Sources Bluetooth = 1
Sorties = 4
Flux Bluetooth = 1
Lecture en cours  ·  SBC
```

| Résultat | Interprétation et prochaine vérification |
| --- | --- |
| Erreur avant le résumé | Vérifiez BlueZ, la session audio et la présence de `pactl`. |
| `A2DP disponible = false` | L’adaptateur est éteint ou le PC n’annonce pas la réception A2DP. Vérifiez le Bluetooth du bureau et WirePlumber. |
| `Sources Bluetooth = 0` | Aucune source appairée compatible sur l’adaptateur retenu. Vérifiez le profil multimédia de l’appareil. |
| `Sorties = 0` | Le serveur audio ne présente aucune destination utilisable. Branchez une sortie et vérifiez le mixeur. |
| `Flux Bluetooth = 0` | Aucun flux de lecture Bluetooth reconnu à cet instant. Vérifiez la lecture, la destination sur la source et le profil A2DP. |

Les compteurs sont indépendants. Une source peut être comptée sans être connectée. Un flux peut aussi appartenir à un autre appareil. Les lignes de statut supplémentaires concernent uniquement les correspondances entre une source, un flux et une sortie.

## Interpréter la fenêtre

| Statut | Action |
| --- | --- |
| **Déconnecté** | Sélectionnez **Relier** ou **Reconnecter**. Vérifiez que la source est à portée et disponible. |
| **En attente de musique** | Le transport audio existe. Démarrez ou reprenez la lecture sur la source. |
| **Sortie à relier** | La source émet mais aucun flux correspondant n’est repéré sur la sortie choisie. Cliquez sur **Relier** et vérifiez le mixeur. |
| **Son coupé** | Réactivez le flux ou la sortie dans le mixeur du PC. |
| **En pause** | Vérifiez la lecture sur la source et l’activité de la sortie. |
| **Lecture en cours** | Le flux et la sortie sont actifs. Vérifiez encore les volumes, le câblage, l’alimentation et l’entrée sélectionnée sur les enceintes. Un volume à zéro peut rester invisible à cet indicateur. |

Si une autre application déplace le flux, cliquez sur **Arrêter le suivi** avant de régler le routage manuellement.

## Vérifier les services

Ces commandes sont en lecture seule et fonctionnent indépendamment du gestionnaire de services. Consultez aussi la [gestion des services](installation.md#gestion-des-services). Exécutez-les dans la même session que Sonara.

```sh
pactl list short sinks
pactl list short sink-inputs
wpctl status
```

- Si l’association se coupe avant la confirmation du code, ouvrez **Associer** et recommencez depuis la source. En cas de conflit avec l’agent du bureau, arrêtez l’association dans Sonara et utilisez les réglages système.
- Si le son arrive sur une mauvaise sortie, comparez le premier numéro de la sortie dans `sinks` au deuxième numéro du flux dans `sink-inputs`.
- Si le bureau expose uniquement une source de capture Bluetooth, Sonara ne trouve pas le flux de lecture à déplacer. Consultez les [limites du routage](architecture.md).
- Si la fenêtre ne démarre pas, exécutez `~/.local/bin/sonara` dans un terminal du bureau et vérifiez OpenGL. Le diagnostic peut fonctionner même quand l’affichage échoue.

## Tester le codec SBC et revenir en arrière

En terminal, `sonara-cli sbc on` et `sonara-cli sbc off` ajoutent et retirent la règle de configuration. Dans la fenêtre, utilisez **Forcer SBC…** après avoir vérifié la connexion et la sortie. La confirmation limite les codecs A2DP de **tous les appareils de cet utilisateur** à SBC après redémarrage de WirePlumber. Si Sonara demande une relance manuelle, utilisez le gestionnaire de votre session. Le son du bureau est brièvement interrompu. Reconnectez la source si nécessaire.

Sonara crée `wireplumber/wireplumber.conf.d/90-sonara.conf` sous `$XDG_CONFIG_HOME` ou, par défaut, `~/.config`. Pour revenir en arrière, choisissez **Retirer la règle SBC…** puis confirmez. Sonara laisse en place les autres règles et refuse de supprimer un fichier dont le contenu a été personnalisé. Une règle SBC préexistante peut donc rester active.

## Préparer un signalement

Joignez la version de Sonara, la distribution, le type de source, le type de sortie, les étapes et le diagnostic relu. Masquez les adresses Bluetooth, noms d’appareils, identifiants de session et chemins personnels avant de publier des captures ou journaux. Ne publiez jamais de code d’association.

[Signaler un problème ou contribuer](../CONTRIBUTING.md)
