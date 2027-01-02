# Développement

Pour l'utilisation, voir le [manuel](guide.md).

## Code

| Fichier | Rôle |
|---|---|
| `src/main.rs` | lancement de la fenêtre |
| `src/app.rs` | état de l'application et réaction aux messages |
| `src/view/` | un module par écran : accueil, éditeur, réglages, quoi de neuf, séance, bilan, diagnostic |
| `src/style.rs` | couleurs, polices, boutons |
| `src/charts.rs` | profil de séance et courbes |
| `src/session.rs` | déroulé, pauses, consigne, bilan, export TCX |
| `src/library.rs` | liste des séances : dossier, bibliothèque, filtres et tri |
| `src/workout.rs` | lecture des séances JSON et `.zwo`, écriture en JSON |
| `src/editor.rs` | création et modification d'une séance : saisie et conversion en blocs |
| `src/ble.rs` | connexion et reconnexion des capteurs, simulateur |
| `src/libusb0.rs` | clé ANT+ restée sur son pilote d'origine (Windows) |
| `src/wifi.rs` | home trainer en Wi-Fi : recherche, connexion et reconnexion |
| `src/proto.rs` | trames Bluetooth, sans E/S |
| `src/diag.rs` | diagnostic Bluetooth, Wi-Fi (mDNS) et ANT+ (clé USB) |
| `src/store.rs` | dossiers et réglages |
| `src/journal.rs` | journal des événements et fichier de diagnostic à transmettre |
| `src/manuel.rs` | images du manuel, produites par des tests |
| `src/update.rs` | recherche d'une nouvelle version, téléchargement et installation |
| `seances/` | bibliothèque intégrée au programme (`bibliotheque.json`, un tableau de séances), et la séance de comparaison des capteurs |

La consigne ERG part de `Session::target`, qui ignore le capteur de puissance (`Live::meter`) : un test le vérifie.

## Tests

```sh
cargo test
cargo test -- --ignored --nocapture ecoute    # écoute réelle de 20 s, liste les appareils à portée
```

`SIMPLYHOMERIDE_VITESSE=40 cargo run -- --demo` déroule une séance simulée 40 fois plus vite.

`SIMPLYHOMERIDE_DOSSIER=D:/Temp/essai cargo run` utilise un autre dossier que `Documents\SimplyHomeRide` : pratique pour voir un premier lancement sans toucher à ses réglages.

## Installeur

```sh
cargo install cargo-packager --locked
cargo packager --release --formats nsis    # target/packager/*-setup.exe
```

L'installeur est pour l'utilisateur courant, sans droits admin. L'icône vient de `assets/icon.ico`, intégrée par `build.rs`.

Le logo est dessiné dans `assets/icon.svg`, et sans rayons dans `assets/icon-small.svg` pour 32 px et moins. Après une retouche, réexporter `icon.png` (256 px), `icon.ico` (16 à 256 px) et `icon-32.rgba` (icône de la fenêtre, pixels RGBA bruts).

## Intégration continue

`.github/workflows/ci.yml` teste et construit l'installeur à chaque push sur `main`. Pousser un tag `v…` crée en plus une Release GitHub.

## Manuel

`docs/manuel/index.html` est le manuel ouvert par le bouton « Aide ». `build.rs` l'embarque avec ses images dans l'exécutable (environ 2,5 Mo). Au clic, l'appli l'écrit dans `%LOCALAPPDATA%\SimplyHomeRide\manuel` et l'ouvre dans le navigateur.

Ses films montrent la vraie interface, dessinée sans fenêtre avec des données inventées (`src/manuel.rs`). À refaire quand l'interface change :

```sh
cargo test manuel:: -- --ignored              # tous, et les captures accueil et diagnostic du README
cargo test manuel::erg -- --ignored           # un seul
```

Pour en ajouter un : un bloc `film!` dans `manuel.rs`, puis `<figure data-film="nom">` dans la page. Un test vérifie que la page et les images vont ensemble. Une information qui change est à corriger dans la page et dans `guide.md`.

## Étudier un souci

Un utilisateur envoie le fichier créé par « Diagnostic », « Créer un fichier à envoyer ». Il contient la version, les capteurs choisis, tout ce qui est à portée (y compris les appareils non reconnus, où peut se cacher un home trainer) et la fin de `journal.txt`.

## Publier une version

1. Mettre à jour `version` dans `Cargo.toml`, puis lancer `cargo build` pour `Cargo.lock`.
2. Ajouter la version en tête de `CHANGELOG.md`, une ligne `- …` par nouveauté. Ce texte devient la page « Quoi de neuf » et la description de la Release. Un test échoue si la version manque.
3. Pousser sur `main`, attendre la CI, puis pousser le tag `v` suivi de la version. La Release est refusée si le tag ne correspond pas à `Cargo.toml`.

L'appli lit la dernière Release (hors préversions) et télécharge le fichier qui finit par `-setup.exe` : ne pas changer cette fin de nom. Le dépôt doit être public. L'installeur est lancé avec `/P /R /NS` : sans question, avec relance, sans recréer les raccourcis.
