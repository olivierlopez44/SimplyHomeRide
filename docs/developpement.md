# Développement

Pour l'utilisation, voir le [guide](guide.md).

## Code

| Fichier | Rôle |
|---|---|
| `src/main.rs` | lancement de la fenêtre |
| `src/app.rs` | état de l'application et réaction aux messages |
| `src/view/` | un module par écran : accueil, réglages, quoi de neuf, séance, bilan, diagnostic |
| `src/style.rs` | couleurs, polices, boutons |
| `src/charts.rs` | profil de séance et courbes |
| `src/session.rs` | déroulé, pauses, consigne, bilan, export TCX |
| `src/library.rs` | liste des séances : dossier, bibliothèque, filtres et tri |
| `src/workout.rs` | lecture des séances JSON et `.zwo` |
| `src/ble.rs` | connexion et reconnexion des capteurs, simulateur |
| `src/libusb0.rs` | clé ANT+ restée sur son pilote d'origine (Windows) |
| `src/wifi.rs` | home trainer en Wi-Fi : recherche, connexion et reconnexion |
| `src/proto.rs` | trames Bluetooth, sans E/S |
| `src/diag.rs` | diagnostic Bluetooth, Wi-Fi (mDNS) et ANT+ (clé USB) |
| `src/store.rs` | dossiers et réglages |
| `src/update.rs` | recherche d'une nouvelle version, téléchargement et installation |
| `seances/` | bibliothèque intégrée au programme (`bibliotheque.json`, un tableau de séances), et la séance de comparaison des capteurs |

La consigne ERG part de `Session::target`, qui ignore le capteur de puissance (`Live::meter`) : un test le vérifie.

## Tests

```sh
cargo test
cargo test -- --ignored --nocapture ecoute    # écoute réelle de 20 s, liste les appareils à portée
```

`SIMPLYHOMERIDE_VITESSE=40 cargo run -- --demo` déroule une séance simulée 40 fois plus vite.

## Installeur

```sh
cargo install cargo-packager --locked
cargo packager --release --formats nsis    # target/packager/*-setup.exe
```

L'installeur est pour l'utilisateur courant, sans droits admin. L'icône vient de `assets/icon.ico`, intégrée par `build.rs`.

Le logo est dessiné dans `assets/icon.svg`, et sans rayons dans `assets/icon-small.svg` pour 32 px et moins. Après une retouche, réexporter `icon.png` (256 px), `icon.ico` (16 à 256 px) et `icon-32.rgba` (icône de la fenêtre, pixels RGBA bruts).

## Intégration continue

`.github/workflows/ci.yml` teste et construit l'installeur à chaque push sur `main`. Pousser un tag `v…` crée en plus une Release GitHub.

## Publier une version

1. Mettre à jour `version` dans `Cargo.toml`, puis lancer `cargo build` pour `Cargo.lock`.
2. Ajouter la version en tête de `CHANGELOG.md`, une ligne `- …` par nouveauté. Ce texte devient la page « Quoi de neuf » et la description de la Release. Un test échoue si la version manque.
3. Pousser sur `main`, attendre la CI, puis pousser le tag `v` suivi de la version. La Release est refusée si le tag ne correspond pas à `Cargo.toml`.

L'appli lit la dernière Release (hors préversions) et télécharge le fichier qui finit par `-setup.exe` : ne pas changer cette fin de nom. Le dépôt doit être public. L'installeur est lancé avec `/P /R /NS` : sans question, avec relance, sans recréer les raccourcis.
