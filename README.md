<div align="center">

<img src="assets/icon.png" width="96" alt="">

# SimplyHomeRide

**L'essentiel du home trainer : des séances en ERG, sans décor.**

[![CI](https://github.com/olivierlopez44/SimplyHomeRide/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/olivierlopez44/SimplyHomeRide/actions/workflows/ci.yml)
[![Dernière version](https://img.shields.io/github/v/release/olivierlopez44/SimplyHomeRide?label=version)](https://github.com/olivierlopez44/SimplyHomeRide/releases/latest)
![Windows](https://img.shields.io/badge/Windows-informational)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-informational)](LICENSE)

**[Télécharger](https://github.com/olivierlopez44/SimplyHomeRide/releases/latest)** · [Manuel](docs/guide.md) · [Développement](docs/developpement.md)

<img src="docs/captures/seance.png" alt="Séance en cours : puissance, temps restant, cardio, cadence, moyennes et profil de la séance">

</div>

SimplyHomeRide pilote ton home trainer pendant une séance structurée et affiche ce qui compte : ta puissance, ta cible, le temps restant, ton cardio et ta cadence. Pas de monde virtuel, pas de compte à créer, pas d'abonnement.

## Installer

Télécharge un des deux fichiers de la [dernière version](https://github.com/olivierlopez44/SimplyHomeRide/releases/latest) :

- **`…-setup.exe`** : l'installeur, sans droits administrateur ;
- **`…-windows-portable.exe`** : l'application seule, à lancer directement.

Les fichiers ne sont pas signés : Windows peut afficher « Windows a protégé votre ordinateur ». Clique alors sur « Informations complémentaires », puis « Exécuter quand même ».

Ensuite, l'accueil te prévient quand une nouvelle version sort. L'application installée se met à jour en un clic ; avec la version portable, le bouton ouvre la page de téléchargement. Les nouveautés sont dans « Quoi de neuf » et dans le [journal des versions](CHANGELOG.md).

## Démarrer

1. Ferme les autres applis reliées au home trainer, puis donne un coup de pédale pour le réveiller.
2. Choisis-le dans « Capteurs », avec ta ceinture cardio si tu en as une.
3. Indique ta FTP dans « Réglages ».
4. Choisis une séance, clique sur « Démarrer » et pédale : le chrono part tout seul.

Pas de vélo sous la main ? Le « Mode démo » simule un home trainer, un cardio et un capteur de puissance.

## Matériel

| | Bluetooth | Wi-Fi | ANT+ |
|---|:---:|:---:|:---:|
| **Home trainer** (obligatoire) | ✅ FTMS | ✅ Direct Connect | secours, sans pilotage |
| **Ceinture cardio** | ✅ | – | secours |
| **Capteur de puissance** | ✅ | – | secours |

Le home trainer doit être compatible **FTMS**, le protocole standard des modèles connectés.

**Côté PC, il te faut :**

- **du Bluetooth 4.0 ou plus récent (Bluetooth Low Energy)**, intégré au PC ou ajouté avec une clé USB. Seul un home trainer en Wi-Fi peut s'en passer, sur le même réseau que le PC ; la ceinture et le capteur de puissance en ont toujours besoin ;
- **une clé USB ANT+**, facultative (Garmin / Dynastream ANTUSB2 ou ANTUSB-m). Elle prend le relais si une liaison tombe, mais ne remplace pas le Bluetooth : l'ANT+ lit les mesures sans pouvoir régler la résistance.

## Fonctions

**Pendant la séance**

- **Mode ERG** : le home trainer suit la cible, avec départ et pause automatiques. L'intensité s'ajuste à tout moment.
- **Moyennes en direct** : sur 5 minutes et sur toute la séance, pour la puissance, le cardio et la cadence.
- **Changement de bloc annoncé** : compte à rebours à l'écran et bips.
- **Protection anti-blocage** : la résistance s'allège quand la cadence s'effondre. Les seuils se règlent.
- **Mode mini** toujours au premier plan, et plein écran lisible de loin.
- **Trois thèmes** : sombre, clair et noir.
- **Manuel animé** : « Aide » montre chaque geste sur la vraie interface, même sans Internet.

**Les séances**

- **37 séances intégrées**, de 40 min à 2 h : endurance, seuil, PMA, puissance, cadence, montagne et triathlon.
- **4 tests FTP** : rampe, 20 min, 2 × 8 min ou 1 h, avec la FTP estimée à la fin.
- **Tes propres séances**, [créées dans l'appli](docs/guide.md#créer-ou-modifier-une-séance), ou importées au format Zwift (`.zwo`) ou [JSON](docs/guide.md#format-des-séances).

**Les mesures**

- **Bilan** : puissance normalisée, charge (TSS), calories, W/kg, cardio et cadence.
- **Zones cardiaques** : la couleur du cardio suit ton effort, si tu indiques ta FC max.
- **Deux sources de puissance côte à côte** : compare tes pédales ou ta manivelle au home trainer et obtiens la correction à appliquer.
- **Diagnostic** : tous les capteurs à portée, avec leurs valeurs en direct.
- **Export `.tcx`** pour Garmin Connect et Strava, enregistré toutes les minutes.

## En images

| Accueil | Bilan |
|:---:|:---:|
| ![Liste des séances, aperçu de la séance choisie et capteurs](docs/captures/accueil.png) | ![Bilan de fin de séance avec les courbes de puissance](docs/captures/bilan.png) |
| **Réglages** | **Diagnostic** |
| ![Réglages du profil, du thème, des bips et de la protection anti-blocage](docs/captures/reglages.png) | ![Appareils détectés en Bluetooth, Wi-Fi et ANT+](docs/captures/diagnostic.png) |
| **Thème clair** | **Thème noir** |
| ![Séance en cours avec le thème clair](docs/captures/clair.png) | ![Séance en cours avec le thème noir](docs/captures/noir.png) |

<div align="center">

**Mode mini**, par-dessus tes autres fenêtres

<img src="docs/captures/mini.png" alt="Petite fenêtre avec la puissance, le temps restant, le cardio et la cadence">

<sub>Captures avec des données simulées.</sub>

</div>

## Tes données

Tout reste sur ton PC, dans `Documents\SimplyHomeRide` : séances, activités et réglages. Rien n'est envoyé sur Internet : au démarrage, l'appli demande seulement à GitHub s'il existe une nouvelle version, et cela se coupe dans « Réglages ». C'est toi qui importes le fichier `.tcx` dans Garmin Connect ou Strava.

## Compiler

Sous Windows, avec [Rust](https://rustup.rs) stable :

```sh
git clone https://github.com/olivierlopez44/SimplyHomeRide.git
cd SimplyHomeRide
cargo run --release
```

L'organisation du code, les tests et la création de l'installeur sont décrits dans [Développement](docs/developpement.md).

Un bug ou une idée ? [Ouvre une issue](https://github.com/olivierlopez44/SimplyHomeRide/issues). Pour un problème de connexion, précise le modèle du home trainer et décris ce que montre l'écran « Diagnostic ». Il peut aussi créer un fichier à envoyer ; relis-le avant de le joindre, car une issue est publique.

## Licence et crédits

SimplyHomeRide est sous [licence MIT](LICENSE) : tu peux l'utiliser, le modifier et le redistribuer, en gardant la mention de copyright.

Écrit en Rust avec [iced](https://github.com/iced-rs/iced), [btleplug](https://github.com/deviceplug/btleplug) et [nusb](https://github.com/kevinmehall/nusb). Police IBM Plex Sans Condensed, licence OFL ([assets/fonts](assets/fonts)).

SimplyHomeRide est un projet indépendant, sans lien avec Zwift, Garmin, Strava ou les fabricants de home trainers.
