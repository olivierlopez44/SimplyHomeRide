# Guide

## Première utilisation

1. Ferme MyWhoosh, My E-Training et toute autre appli reliée au home trainer ou à la ceinture.
2. Lance `simplyhomeride.exe`, donne un coup de pédale, mets la ceinture.
3. Dans « Capteurs », clique sur ton home trainer puis sur ta ceinture. Ils sont mémorisés. Un home trainer Wi-Fi « Direct Connect » est proposé deux fois, « (Bluetooth) » et « (Wi-Fi) » : prends l'un ou l'autre. « Changer » permet de revenir sur ce choix.
4. Dans « Réglages », indique ta FTP et, si tu veux, ton poids (pour les W/kg) et ta FC max (pour les zones cardiaques). Choisis une séance, « Démarrer », puis pédale : le chrono part tout seul.

« Mode démo » simule un home trainer, un cardio et un capteur de puissance.

## Choisir une séance

La liste montre d'abord les séances de ton dossier, dans l'ordre des noms de fichiers, puis la bibliothèque : 37 séances et 4 tests FTP, intégrés à SimplyHomeRide. Toutes celles de la bibliothèque se règlent sur ta FTP.

- **Catégorie** : « Mes séances » (ton dossier), Endurance, Seuil, PMA, Puissance, Cadence, Montagne, Triathlon ou Test FTP.
- **Durée** : jusqu'à 1 h, 1 h à 1 h 30, ou plus de 1 h 30.
- **Tri** : durée, charge (TSS) ou intensité, dans l'ordre croissant.

## Tester ta FTP

Catégorie « Test FTP ». Le bilan donne la FTP estimée, et « Utiliser … W » la met dans tes réglages.

| Test | Mode | Calcul |
|---|---|---|
| Rampe (45 min au plus) | ERG : la puissance monte jusqu'à ce que tu lâches | 75 % de la meilleure minute |
| 20 min (1 h 06) | sans ERG, après 5 min très fortes | 95 % de la moyenne |
| 2 × 8 min (55 min) | sans ERG | 90 % du meilleur des deux |
| 1 h (1 h 30) | sans ERG | la moyenne |

- **Rampe** : elle monte de 6 % de ta FTP par minute. Arrête de pédaler, ou laisse tomber la cadence sous 50 (ta cadence de déclenchement dans « Réglages ») : le retour au calme commence tout seul, même si la protection anti-blocage est coupée. Si tu lâches avant 90 % de ta FTP réglée, passe-y avec « Bloc suivant ».
- **Sans ERG** : le home trainer simule du plat, tu doses avec tes vitesses. La moyenne du bloc s'affiche sous la puissance.
- Une pause pendant l'effort mesuré annule le résultat des tests sans ERG.
- Ce sont des estimations, à quelques % près. Pour suivre tes progrès, refais toujours le même test.
- Le calcul utilise la puissance du home trainer, comme l'ERG.

## Raccourcis

| Touche | Effet |
|---|---|
| Espace | pause / reprise |
| M | mode mini, toujours au premier plan (la fenêtre se déplace à la souris) |
| F11 / Échap | plein écran / retour |
| ↑ ↓ | intensité ±2 % |
| ← → | bloc précédent / suivant |

## Comportement

- Arrêt du pédalage pendant 3 s : pause automatique. Tu repars en pédalant.
- Cadence sous 50 pendant 4 s : la résistance est divisée par deux jusqu'à ce que tu repasses 65. Ces valeurs se changent dans « Réglages », et cette protection anti-blocage peut y être coupée. Le changement vaut pour la prochaine séance.
- Cadence à 0 alors que le home trainer mesure des watts : elle s'affiche « – » et la résistance reste normale. Certains home trainers la laissent ainsi après un arrêt.
- Changement de bloc : dans les 5 dernières secondes, le temps restant et la suite passent en jaune. Un bip sonne à 3, 2 et 1 s, aussi en mode mini. Il se coupe dans « Réglages ».
- Capteur perdu : reconnexion en continu, sans toucher à l'autre capteur. En séance, l'état d'un capteur ne s'affiche en haut que s'il y a un problème.
- « Terminer » n'apparaît qu'à l'arrêt ou en pause, pour ne pas finir la séance par erreur.
- Activité enregistrée toutes les minutes en `.tcx` (Garmin Connect, Strava).

Tout est dans `Documents\SimplyHomeRide` : `seances`, `activites`, `reglages.json`. Dans « Réglages », « Changer de dossier » lit les séances dans un autre dossier, sans les copier ; « Importer » copie alors dans celui-ci. Le dossier `Documents\Moulinette` des premières versions est repris au premier lancement.

## Thèmes

Dans « Réglages », choisis **Sombre**, **Clair** ou **Noir**. Le changement est immédiat. Noir est le plus contrasté : pratique quand l'écran est loin du vélo.

## Mises à jour

Au démarrage, SimplyHomeRide demande à GitHub s'il existe une version plus récente. Si oui, un bandeau l'indique en haut de l'accueil.

- **Application installée** : « Installer et relancer » télécharge la nouvelle version, l'installe et rouvre SimplyHomeRide. Tes réglages, séances et activités sont conservés.
- **Version portable** : « Télécharger » ouvre la page de la version ; remplace l'ancien fichier par le nouveau.
- Rien ne s'installe sans ton clic. Si tu démarres une séance pendant le téléchargement, l'installation est abandonnée : clique de nouveau après la séance.
- La page « Quoi de neuf » s'ouvre au premier lancement d'une nouvelle version. Tu la retrouves dans « Réglages », où la recherche au démarrage peut aussi être coupée.

## Charge, calories et W/kg

- **Charge (TSS)** et **calories** s'affichent pendant la séance et dans le bilan. La charge dépend de ta FTP : garde-la à jour.
- Les calories sont estimées à partir du travail fourni sur les pédales : 1 kJ ≈ 1 kcal, pour un rendement du corps d'environ 24 %. Le poids n'entre pas dans le calcul.
- **W/kg** : affichés à côté de la FTP en haut de l'accueil, sous la puissance en séance et dans le bilan, si tu as indiqué ton poids. Vide la case pour les masquer.

## Moyennes

Au-dessus des courbes de puissance, de cardio et de cadence : la moyenne des 5 dernières minutes, puis celle de toute la séance (en violet, celles du capteur de puissance). Celle de la séance suit les règles du bilan : les secondes sans pédaler ne comptent pas dans la cadence.

## Cardio et cadence

Les courbes des 5 dernières minutes ont un repère bas et un repère haut.

- **Cadence** : la cible du bloc à ± 5 tr/min, ou 80 et 100 tr/min quand le bloc n'en donne pas.
- **Cardio** : 60 % et 100 % de ta FC max. Le chiffre et la courbe changent de couleur à l'approche du maximum : gris sous 60 %, bleu dès 60 %, vert dès 70 %, jaune dès 80 %, rouge dès 90 %. Sans FC max, le cardio reste rouge et l'échelle suit les mesures.

Pour trouver ta **FC max**, le plus fiable est la valeur la plus haute vue sur un effort à fond, par exemple la rampe des tests FTP. À défaut, pars de 208 − 0,7 × ton âge : c'est une moyenne, l'écart peut dépasser 10 bpm. Le bilan propose de mettre à jour le réglage après un test, si tu n'en as pas, ou quand une séance le dépasse. Refuse si le pic vient d'un parasite de la ceinture.

## Deuxième source de puissance

Dans « Capteurs », choisis ton capteur de puissance Bluetooth (pédales, manivelle, moyeu). Il est facultatif.

- Sous la grande puissance du home trainer : celle du capteur, en violet, avec l'écart en %.
- Les deux courbes sont superposées sur le profil de la séance et sur les cinq dernières minutes : home trainer en blanc sur le profil (noir avec le thème clair) et en jaune en bas, capteur en violet.
- Le bilan montre aussi les deux courbes, et donne les deux moyennes, sur les secondes où les deux ont mesuré.
- **Le home trainer reste la seule référence** pour l'ERG, la pause automatique, la charge (TSS) et le fichier `.tcx`. Perdre le capteur ne change rien à la séance.

Un capteur uniquement ANT+ apparaît dans le diagnostic, mais ne peut pas servir de source principale.

### Comparer les capteurs

Le bouton « Comparer les capteurs » apparaît sous les capteurs quand le home trainer est connecté et qu'un capteur de puissance est choisi. Il lance une séance de 28 min : échauffement, quatre paliers de 4 min à 50, 60, 70 et 80 % de FTP, retour au calme. Garde le même développement et une cadence régulière.

Le bilan donne l'écart à chaque palier, sans ses 30 premières secondes, et **la correction en %** qui aligne le capteur sur le home trainer. SimplyHomeRide ne modifie pas le capteur : c'est à toi de la saisir dans l'appli du fabricant (« Power scale factor » chez Favero). Si un facteur y est déjà réglé, ajoute la correction à celui-ci. Refais ensuite la comparaison : l'écart doit être proche de 0.

- La comparaison ne dit pas lequel des deux appareils a raison.
- Un capteur d'un seul côté double la puissance d'une jambe : si l'équilibre entre tes jambes change, la correction change aussi.
- La correction s'applique aussi dehors. Si tes watts y sont déjà cohérents avec ta FTP, ne la saisis pas.

## Liaisons de secours

L'accueil indique « En secours : … » sous chaque capteur.

- **Ceinture et capteur de puissance** : avec une clé ANT+, SimplyHomeRide les écoute aussi en ANT+, qui prend le relais après 3 s de silence en Bluetooth. Ils sont reconnus au numéro inscrit dans leur nom (`HRMPro+:728517`).
- **Home trainer** : s'il existe en Wi-Fi et en Bluetooth, la liaison que tu n'as pas choisie sert de secours. Elle est essayée après 12 s sans Wi-Fi, ou 30 s sans Bluetooth. En attendant, l'ANT+ fournit la puissance et la cadence, mais ne change pas la résistance.

## Diagnostic

Bouton « Diagnostic » de l'accueil. L'écran n'affiche que les appareils de sport.

Pour lire les valeurs en direct (puissance, cardio, cadence, vitesse) :

- **capteurs déjà choisis dans SimplyHomeRide** et **ANT+** : elles s'affichent toutes seules ;
- **autres appareils Bluetooth ou Wi-Fi** : clique sur « Voir les valeurs ». SimplyHomeRide s'y connecte, puis les libère avec « Arrêter » ou en quittant l'écran.

La vitesse d'un capteur de roue suppose un pneu de 700 × 25.

| Colonne | Ce qui est détecté | Si la liste reste vide |
|---|---|---|
| Bluetooth | home trainer, cardio, puissance, vitesse / cadence, course à pied, avec la force du signal | L'appareil dort, ou il est déjà relié à une autre appli, une montre ou un compteur : il devient alors invisible |
| Wi-Fi | home trainers « Direct Connect » (Wahoo et compatibles), avec leur adresse IP | Le home trainer n'est pas sur le même réseau que le PC |
| ANT+ | tous les capteurs ANT+, avec leur numéro | Il faut une clé USB ANT+ (Garmin / Dynastream ANTUSB2 ou ANTUSB-m), libre : ferme Zwift, MyWhoosh et Garmin Express |

Un appareil grisé n'a pas été reçu depuis plus de 10 secondes. En séance, SimplyHomeRide utilise le Bluetooth, et le Wi-Fi pour le home trainer si tu l'as choisi ainsi. L'ANT+ sert de secours.

## Format des séances

Fichiers `.zwo` (Zwift) ou `.json` :

```json
{
  "nom": "Seuil 2 × 15",
  "description": "Facultatif",
  "categorie": "Seuil",
  "blocs": [
    { "type": "rampe", "duree": "10:00", "de": 45, "a": 75 },
    { "type": "repeter", "fois": 2, "blocs": [
      { "type": "bloc", "duree": "15:00", "puissance": 98, "cadence": 90, "texte": "Reste souple" },
      { "type": "bloc", "duree": "5:00", "puissance": 55 }
    ] },
    { "type": "bloc", "duree": 60, "puissance": 280, "unite": "watts" },
    { "type": "libre", "duree": "5:00" }
  ]
}
```

- `categorie` : facultative. Une nouvelle catégorie s'ajoute au filtre.
- `duree` : secondes, `"mm:ss"` ou `"h:mm:ss"`.
- `puissance`, `de`, `a` : % de FTP, ou watts avec `"unite": "watts"`.
- `libre` : pas de cible, le home trainer passe en pente 0 %.
