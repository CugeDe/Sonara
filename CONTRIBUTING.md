[Sonara](README.md) / Contributions

# Contribuer à Sonara

Pour signaler un problème, reproduisez-le si possible avec une seule source et une seule sortie. Indiquez à quel moment le problème apparaît, le statut visible et ce que vous attendiez. Le [guide de dépannage](docs/depannage.md) explique comment obtenir un diagnostic sans publier les noms de vos appareils.

## Développer en local

Préparez les [dépendances Linux](docs/installation.md), puis ouvrez un terminal à la racine du dépôt. Le projet utilise Rust édition 2024. Les outils de vérification sont rustfmt, Clippy et `dbus-run-session`.

```sh
cargo run --locked
cargo run --locked -- --diagnostic
```

Le premier lancement ouvre la fenêtre. Fermez-la pour exécuter la commande suivante. Ne modifiez le fichier `Cargo.lock` que si les dépendances évoluent.

## Vérifier une modification

```sh
cargo fmt --check
cargo clippy --release --locked --all-targets --no-deps -- -D warnings
dbus-run-session -- cargo test --release --locked -- --include-ignored
cargo build --release --locked
```

Pour vérifier aussi la compilation sans bureau, utilisez les mêmes commandes avec `--no-default-features` avant le séparateur `--` de Cargo. Par exemple :

```sh
dbus-run-session -- cargo test --release --locked --no-default-features -- --include-ignored
cargo build --release --locked --no-default-features
env -u DISPLAY -u WAYLAND_DISPLAY ./target/release/sonara --help
```

La commande de test crée un bus de session privé. Elle inclut le test de confirmation numérique normalement ignoré par `cargo test`. Ce test utilise deux connexions simulant l’agent et son client. Il ne demande ni téléphone ni modification des associations du PC.

Pour une modification du routage, vérifiez également ces scénarios sur du matériel disponible. Indiquez dans la demande de fusion les scénarios que vous avez réellement testés.

| Scénario | Résultat attendu |
| --- | --- |
| Source appairée, lecture arrêtée | La fenêtre distingue une source appairée d’une lecture active. |
| Source active et navigateur ouvert | Changer la sortie dans Sonara déplace la source sélectionnée. Le navigateur conserve sa destination. |
| Changement de sortie pendant la lecture | La nouvelle destination est appliquée après **Relier**. |
| Suivi arrêté | Un changement manuel dans le mixeur n’est plus annulé. |
| Confirmation annulée | Le statut de confiance ou le réglage SBC reste inchangé. |

## Proposer une modification

- Décrivez le problème, la correction et les tests effectués. Ajoutez un test de régression lorsque c’est possible.
- Si l’interface change, joignez une capture avec des noms fictifs et mettez à jour les libellés dans les guides.
- Préservez les autres flux, les autorisations explicites et les configurations existantes. Documentez toute nouvelle écriture persistante.
- Écartez les binaires, les journaux bruts, les adresses Bluetooth et les informations personnelles des fichiers versionnés.

[Comprendre le trajet du son et les modules](docs/architecture.md)

## Tester la télécommande

Compilez avec `cargo build --locked --release --no-default-features --features server`. Avec Node.js 20+, Playwright et ses navigateurs Chromium et WebKit accessibles, exécutez `node scripts/test-remote.cjs`. Le script utilise la boucle locale sur les ports 18787 et 18788 en mode démo. Le serveur de production embarque les fichiers web à la compilation et ne requiert pas Node.js.

Les tests en mode démo couvrent les noms longs, quatre largeurs d’écran, la perte et le retour de la connexion au serveur, la reprise de l’onglet et la révocation de session. Ils simulent ces événements sur le PC. Les [essais sur téléphone](ROADMAP.md) restent à réaliser séparément.

Pour vérifier l’affichage avec les appareils du PC, lancez la commande suivante pendant une lecture Bluetooth stable dans la session audio locale.

```sh
node scripts/test-remote.cjs --live-read-only
```

Le script démarre une instance temporaire sur la boucle locale pour chaque navigateur. Il bloque les requêtes vers `/api/control` et compare les données affichées aux sorties de `pactl`. Il vérifie la destination, le volume disponible, la sourdine et l’état de lecture. En l’absence de flux Bluetooth, le compte rendu indique que la vérification du trajet audio a été omise. Les captures automatiques sont désactivées dans ce mode.
