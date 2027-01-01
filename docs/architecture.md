[Sonara](../README.md) / Architecture

# Architecture de Sonara

Sonara pilote le routage. BlueZ et PipeWire prennent en charge le transport et la lecture. Le programme Rust ne copie pas les échantillons audio.

```mermaid
flowchart LR
    A["Source A2DP"] --> B["Réception Bluetooth"]
    B --> P["PipeWire"]
    P --> D["Sortie sélectionnée"]
    C["CLI"] -.-> Z
    C -.-> P
    U["Interface egui"] -->|Action| W["Thread de contrôle"]
    W -->|Event| U
    W -. "zbus / D-Bus" .-> Z["BlueZ"]
    Z -.-> B
    W -. "pactl" .-> P
    M["WirePlumber"] -.-> P
```

Les traits pleins représentent le trajet du son ou les messages internes à Sonara. Les pointillés indiquent les commandes et la gestion des services.

## Responsabilités

| Module | Rôle |
| --- | --- |
| [main.rs](../src/main.rs) | Aiguillage vers la CLI ou l’interface graphique |
| [profiles.rs](../src/profiles.rs) | Profils persistants, arbitrage des suivis et reconnexion après perte de liaison |
| [discovery.rs](../src/discovery.rs) | Annonce DNS-SD sur Avahi et lecture des serveurs IPv4 privés |
| [cli.rs](../src/cli.rs) | Commandes, sélection par identifiant, comparaison numérique et suivi au premier plan |
| [desktop.rs](../src/desktop.rs) | Thread de contrôle et échange des états avec la fenêtre |
| [status.rs](../src/status.rs) | Calcul du statut de lecture partagé |
| [bluetooth.rs](../src/bluetooth.rs) | Lecture des objets BlueZ, connexion au profil, agent de confirmation et confiance |
| [audio.rs](../src/audio.rs) | Lecture du JSON de `pactl`, sélection du flux, déplacement et règle SBC |
| [ui.rs](../src/ui.rs) | Fenêtre eframe, sélections egui, confirmations et affichage du statut |

## Deux modes d’exécution

La fonctionnalité Cargo `gui` active eframe par défaut. Sans elle, les modules graphiques ne sont pas compilés. Avec ou sans cette fonctionnalité, les sous-commandes passent directement par la CLI et ne créent aucune fenêtre.

La commande `route` vérifie la présence d’un flux, demande son déplacement puis relit la destination. Avec `--follow`, elle demande la connexion initiale si nécessaire et surveille le nom technique de la sortie. En cas de disparition, elle attend le même nom. Les deux interfaces partagent les modules audio et Bluetooth.

## De la sélection à la lecture dans la fenêtre

1. Le thread de contrôle interroge le gestionnaire d’objets BlueZ. Il privilégie un adaptateur allumé puis trie par chemin D-Bus. Il ne regroupe pas les sources de plusieurs adaptateurs.
2. Sonara vérifie que le PC annonce le rôle A2DP Sink. La liste des sources retient les appareils appairés qui annoncent A2DP Source. Le transport multimédia est associé à son appareil par le chemin D-Bus.
3. `Audio::read` charge les sorties et les flux de lecture via `pactl`. La sortie par défaut vient en premier. La sortie de secours `auto_null` est masquée.
4. **Relier** envoie une action contenant l’adresse de la source et le nom technique de la sortie. Le thread vérifie ces deux choix sur un nouvel instantané. En l’absence de transport, il demande `ConnectProfile` dans un thread séparé.
5. Pour une adresse d’exemple `02:01`, le préfixe recherché est `bluez_input.02_01.`. Le point terminal empêche de confondre deux préfixes similaires. Seuls les flux correspondants situés sur une autre sortie font l’objet d’un `pactl move-sink-input`.
6. Environ une fois par seconde, le thread retrouve les index courants à partir de ces identifiants et réapplique la liaison si nécessaire. L’interface reçoit les instantanés par canal. Le statut peut refléter l’instant précédant un déplacement jusqu’au cycle suivant.

## État et durée de vie

| Donnée | Où et combien de temps |
| --- | --- |
| Sélection affichée | Mémoire de la fenêtre |
| [Profils](profils.md) | Fichier JSON utilisateur partagé, mis à jour sous verrou par remplacement atomique |
| Liaison suivie | Une paire source et sortie en mémoire, remplacée par **Relier**, effacée par **Arrêter le suivi** ou à la fermeture |
| Appairage et confiance | Gérés par BlueZ au-delà de la session |
| Compatibilité SBC | Fichier utilisateur WirePlumber jusqu’au retrait explicite |

La fenêtre d’association dure 120 secondes. L’agent vérifie l’émetteur D-Bus de la demande, le chemin de l’adaptateur et la durée de la session. La réponse de comparaison numérique expire après 22 secondes. Le mécanisme de confiance est distinct de la validation du code. La fermeture normale de la session d’association déclenche une tentative de restauration de la visibilité et de la capacité d’appairage modifiées. L’adaptateur peut rester allumé.

## Télécommande optionnelle

La fonctionnalité Cargo `server` embarque les fichiers de `web/` dans le binaire. Seule la commande `serve` ou le lancement sous le nom `sonara-server` démarre Axum. Un thread dédié sérialise les opérations bloquantes BlueZ et pactl. Il actualise les appareils chaque seconde et après chaque commande. Un canal Tokio watch diffuse le dernier état.

Le navigateur échange le fragment privé du lien via `POST /api/pair`. La session autorise `GET /api/state`, `POST /api/control`, `POST /api/discover` et `POST /api/logout` avec un jeton Bearer. Le WebSocket `/api/events` reçoit le jeton en premier message et envoie les changements ou un rappel toutes les trois secondes. Les identifiants de périphériques sont vérifiés sur le PC. La sélection suivie vit dans le processus serveur.

## Limites à garder en tête

- La détection repose sur les propriétés des flux de lecture PipeWire visibles via pipewire-pulse. Une entrée de capture seule ou un autre format de nommage échappe à cette détection.
- Le suivi corrige la destination d’un flux existant ou recréé. Il ne relance pas en boucle une connexion Bluetooth perdue.
- Le statut combine transport A2DP, correspondance de sortie, indicateurs de sourdine, pause et activité. Il ne mesure ni le niveau des échantillons ni le son dans la pièce.
- Le trajet Bluetooth vers Bluetooth exige une sortie déjà exposée par le système et la prise en charge simultanée des deux rôles par le matériel.

[Tester une modification](../CONTRIBUTING.md)
