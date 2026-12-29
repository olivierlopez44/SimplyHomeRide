<div align="center">

<img src="assets/icon.png" width="96" alt="">

# SimplyHomeRide

**L'essentiel du home trainer : des séances en ERG, sans décor.**

[![CI](https://github.com/olivierlopez44/SimplyHomeRide/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/olivierlopez44/SimplyHomeRide/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-informational)

[Télécharger](https://github.com/olivierlopez44/SimplyHomeRide/releases) · [Guide complet](docs/guide.md) · [Développement](docs/developpement.md)

<img src="docs/captures/seance.png" alt="Séance en cours : puissance, temps restant, cardio, cadence et profil de la séance">

</div>

## Fonctions

- **Pilotage ERG** des home trainers FTMS, en Bluetooth ou en Wi-Fi (Direct Connect), avec départ et pause automatiques.
- **Protection anti-blocage** : la résistance s'allège quand la cadence s'effondre.
- **Deuxième source de puissance** : un capteur (pédales, manivelle…) s'affiche à côté du home trainer, avec l'écart et les deux courbes sur le même graphique. L'ERG reste toujours réglé sur le home trainer.
- **Charge et calories** : TSS et kcal en direct et dans le bilan, W/kg si tu indiques ton poids.
- **Zones cardiaques** : la couleur du cardio suit ton effort si tu indiques ta FC max, avec des repères bas et haut sur les courbes de cardio et de cadence.
- **Diagnostic des capteurs** : les appareils de sport à portée en Bluetooth, Wi-Fi et ANT+, avec leurs valeurs en direct.
- **Tests FTP** : rampe en ERG, 20 min, 2 × 8 min ou 1 h sans ERG, avec la FTP calculée dans le bilan.
- **Bibliothèque de 37 séances**, de 40 min à 2 h : endurance, seuil, PMA, puissance, cadence, montagne, triathlon. Filtres par catégorie et durée, tri par durée, charge ou intensité.
- **Tes propres séances** au format Zwift (`.zwo`) ou JSON.
- **Enregistrement `.tcx`** toutes les minutes, pour Garmin Connect et Strava.
- **Mode mini** toujours au premier plan, et plein écran lisible de loin.

## En images

| Accueil | Diagnostic |
|:---:|:---:|
| ![Liste des séances et capteurs](docs/captures/accueil.png) | ![Appareils détectés en Bluetooth, Wi-Fi et ANT+](docs/captures/diagnostic.png) |
| **Bilan** | **Mode mini** |
| ![Bilan de fin de séance](docs/captures/bilan.png) | ![Petite fenêtre toujours visible](docs/captures/mini.png) |

<sub>Captures avec des données simulées.</sub>

## Lancer

Windows, avec [Rust](https://rustup.rs) stable :

```sh
git clone https://github.com/olivierlopez44/SimplyHomeRide.git
cd SimplyHomeRide
cargo run --release
```

« Mode démo » simule un home trainer, un cardio et un capteur de puissance.

## Crédits

Écrit en Rust avec [iced](https://github.com/iced-rs/iced), [btleplug](https://github.com/deviceplug/btleplug) et [nusb](https://github.com/kevinmehall/nusb). Police IBM Plex Sans Condensed, licence OFL ([assets/fonts](assets/fonts)).
