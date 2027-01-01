[Sonara](../README.md) / Télécommande

# Sonara Remote

[Enregistrer un favori, automatiser le routage et découvrir les serveurs](profils.md)

Pilotez le PC Linux depuis un navigateur sur Android ou iPhone. Le Wi-Fi transporte les commandes et l’état des appareils. La musique passe toujours en Bluetooth de la source au PC. Un seul téléphone peut tenir les deux rôles.

<img src="assets/remote.png" width="300" alt="Télécommande en mode démo avec un téléphone relié à des enceintes USB">

## Première connexion

1. Sur le PC, suivez les [prérequis audio](installation.md). Associez la source Bluetooth au PC avec Sonara ou la [CLI](cli.md).
2. Connectez le téléphone et le PC au même réseau privé de confiance. Le PC peut être en Ethernet.
3. Depuis la racine du projet, installez et démarrez le serveur dans la session de l’utilisateur qui gère le son.

```sh
./install.sh --server
~/.local/bin/sonara-server --lan
```

4. Scannez le QR du terminal dans les cinq minutes. Le lien privé fonctionne aussi. Ce code donne accès aux commandes du PC. Gardez-le confidentiel, y compris dans les captures et journaux.
5. Choisissez la source et la sortie, touchez **Relier**, puis lancez la lecture sur la source. La ligne sous l’état indique la destination observée du flux. Le curseur et la sourdine agissent sur les flux de cette source. La courbe animée indique une lecture détectée. Elle ne mesure pas le niveau sonore.

**Arrêter le suivi** met fin au suivi manuel. Un profil automatique peut reprendre le routage. **Déconnecter la source** demande à BlueZ de couper son profil audio. Évitez de suivre le même appareil vers une autre sortie avec la fenêtre ou la CLI en parallèle.

**Quitter la session** révoque le jeton du navigateur. Le suivi continue sur le PC. Le serveur accepte une session à la fois, valable douze heures au maximum. Le jeton reste dans le stockage de session de l’onglet. Appuyez sur **Entrée** dans le terminal interactif pour révoquer l’accès et créer une nouvelle invitation. **Ctrl+C** arrête le serveur et le suivi.

## Choisir le mode de lancement

| Commande après installation | Usage |
| --- | --- |
| `sonara-server` | PC uniquement sur `127.0.0.1:8787` |
| `sonara-server --demo --lan` | Démonstration mobile avec appareils fictifs, sans accès à BlueZ ni à PipeWire |
| `sonara-server --lan` | Détection avec la commande `ip` d’iproute2, en privilégiant l’interface de la route par défaut |
| `sonara-server --bind 192.168.1.25 --port 8788` | Remplacez l’adresse par l’IPv4 privée du PC sur le réseau du téléphone |
| `sonara-server --origin https://sonara.example.org` | Proxy HTTPS configuré séparément, serveur sur la boucle locale |

Si la détection est ambiguë, utilisez `--bind`. Si la page reste inaccessible, vérifiez l’interface choisie, l’isolation des clients Wi-Fi et le pare-feu local. Limitez l’accès au port TCP au réseau de confiance.

## Confidentialité et installation mobile

En mode LAN direct, HTTP circule **en clair**. Une personne capable d’intercepter le trafic pourrait récupérer la session. Réservez ce mode à un réseau privé de confiance. N’exposez jamais le port à Internet. Le lien d’invitation apparaît sur la sortie standard au démarrage, même si elle est redirigée.

Pour une application web installable, utilisez un proxy HTTPS local avec un certificat reconnu par le téléphone. Configurez-le à la racine du domaine, conservez l’en-tête Host public et transmettez les mises à niveau WebSocket pour `/api/events`. Passez l’origine HTTPS exacte sans barre finale à `--origin`. Cette option définit l’origine attendue et le lien du QR. Elle ne fournit pas de certificat.

Dans le navigateur, utilisez **Installer l’application** ou **Ajouter à l’écran d’accueil** selon la plateforme. Consultez les [conditions d’installation des applications web sur MDN](https://developer.mozilla.org/en-US/docs/Web/Progressive_web_apps/Guides/Making_PWAs_installable). Si l’icône ouvre une session distincte, générez un nouveau lien sur le PC et collez-le dans la page d’association. Seule l’interface publique peut être mise en cache. Les commandes nécessitent une connexion au serveur.
