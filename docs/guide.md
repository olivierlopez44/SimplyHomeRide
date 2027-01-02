# Manuel

SimplyHomeRide fait une chose : tu choisis une séance, et ton home trainer règle la résistance tout seul pendant que tu pédales. Compte une dizaine de minutes pour la première installation ; ensuite, il suffit de cliquer sur « Démarrer ».

Pour apprendre par l'image, clique sur « Aide » dans SimplyHomeRide : le manuel animé montre chaque geste sur la vraie interface, sans Internet. Cette page-ci donne le détail.

**Pour commencer** : [Ce qu'il te faut](#ce-quil-te-faut) · [Installer](#installer) · [Ta première séance](#ta-première-séance) · [Trouver ta FTP](#trouver-ta-ftp) · [Pédaler en ERG](#pédaler-en-erg)

**À chaque séance** : [Choisir une séance](#choisir-une-séance) · [Créer une séance](#créer-ou-modifier-une-séance) · [L'écran de séance](#lécran-de-séance) · [Strava et Garmin Connect](#envoyer-la-séance-sur-strava-ou-garmin-connect)

**En club** : [Partager des séances](#partager-des-séances) · [Rouler à plusieurs](#rouler-à-plusieurs)

**En cas de souci** : [Ça ne marche pas](#ça-ne-marche-pas) · [Diagnostic](#diagnostic) · [Les mots à connaître](#les-mots-à-connaître)

**Pour aller plus loin** : [Mesures](#comprendre-les-mesures) · [Capteur de puissance](#ajouter-un-capteur-de-puissance) · [Liaisons de secours](#liaisons-de-secours) · [Mises à jour](#mises-à-jour) · [Tes données](#tes-données) · [Format des séances](#format-des-séances)

## Ce qu'il te faut

- **Un PC sous Windows 10 ou 11.** Il n'y a pas de version pour Mac, tablette ou téléphone.
- **Du Bluetooth sur ce PC.** La plupart des portables en ont. Sinon, une petite clé USB Bluetooth 4.0 ou plus récente convient.
- **Un home trainer connecté compatible FTMS**, le protocole standard. Cherche « FTMS » dans sa notice ou sur le site du fabricant. Sur un modèle un peu ancien, une mise à jour avec l'appli du fabricant peut l'ajouter.
- **Une ceinture cardio Bluetooth**, facultative.

Un home trainer sans FTMS, ou qui ne règle pas sa résistance tout seul, ne fonctionnera pas.

Pas sûr de ton matériel ? Installe SimplyHomeRide et regarde l'écran [Diagnostic](#diagnostic) : un home trainer compatible y apparaît avec la mention « Home trainer (FTMS) ».

## Installer

1. Ouvre la [page de téléchargement](https://github.com/olivierlopez44/SimplyHomeRide/releases/latest).
2. Sous « Assets », clique sur le fichier qui finit par **`-setup.exe`**. Ignore les autres.
3. Ouvre le fichier téléchargé et suis les étapes. Aucun mot de passe administrateur n'est demandé.

### Windows affiche un avertissement

C'est attendu : SimplyHomeRide est un logiciel gratuit sans signature payante, donc Windows ne le connaît pas. Ne passe outre que si tu as bien téléchargé le fichier depuis la page ci-dessus.

| Ce que tu vois | Quoi faire |
|---|---|
| Le navigateur dit que le fichier « n'est pas couramment téléchargé » | Dans la liste des téléchargements, choisis de le conserver |
| « Windows a protégé votre ordinateur » | « Informations complémentaires », puis « Exécuter quand même » |
| Le **Contrôle intelligent des applications** bloque le fichier, sans bouton pour continuer | Windows 11 ne permet pas d'exception pour une seule appli. Il faudrait couper cette protection pour tout le PC : ne le fais que si tu en mesures les conséquences |

Sur un PC professionnel, l'installation peut être interdite par l'entreprise : utilise plutôt un PC personnel.

## Ta première séance

**Pour visiter sans vélo**, clique sur « Mode démo » en haut à droite : un home trainer, un cardio et un capteur de puissance sont simulés, et rien n'est enregistré. « Quitter la démo » revient au matériel réel.

### 1. Prépare le matériel

- Branche le home trainer et donne quelques coups de pédale pour le réveiller.
- **Ferme toutes les autres applis qui s'y connectent** : Zwift, MyWhoosh, appli du fabricant… sur le PC **et sur le téléphone**. En Bluetooth, un home trainer déjà relié ailleurs est souvent invisible. C'est la première cause de problème.
- Mets ta ceinture cardio, électrodes humides.

Ne passe pas par les réglages Bluetooth de Windows : SimplyHomeRide trouve les capteurs lui-même.

### 2. Choisis tes capteurs

![Accueil : les séances à gauche, l'aperçu au centre, les capteurs à droite](captures/accueil.png)

À droite, sous « Capteurs », clique sur le nom de ton home trainer, puis sur ta ceinture. « Connecté » ou une valeur en watts s'affiche. Ils sont mémorisés : la prochaine fois, ils se connecteront tout seuls.

- Certains home trainers sont proposés deux fois, « (Bluetooth) » et « (Wi-Fi) » : prends l'un ou l'autre.
- Tu t'es trompé ? « Changer » revient sur le choix.

### 3. Indique ta FTP

Ouvre « Réglages » et remplis **FTP**. Toutes les puissances en dépendent.

Tu ne la connais pas ? Mets **2 fois ton poids en kg** (150 W pour 75 kg). C'est volontairement prudent ; tu feras un [test](#trouver-ta-ftp) ensuite.

Le **poids** et la **FC max** sont facultatifs : ils servent à afficher les W/kg et les couleurs du cardio.

![Écran des réglages](captures/reglages.png)

### 4. Pédale

Choisis une séance facile, par exemple « Récupération active », clique sur « Démarrer », puis pédale : le chrono part tout seul. La résistance arrive progressivement.

« Démarrer » reste inactif tant que le home trainer n'est pas connecté ou que ta FTP n'est pas réglée.

## Trouver ta FTP

La FTP est la puissance la plus haute que tu peux tenir environ une heure, à fond. Le test le plus connu dure 20 minutes, mais ce n'est pas la FTP elle-même : on tient plus fort sur 20 minutes que sur une heure, donc on retient 95 % de la moyenne. Dans le premier menu de la liste des séances, choisis « Test FTP ». À la fin, le bilan donne la FTP estimée, et « Utiliser … W » la met dans tes réglages.

**Si c'est ton premier test, prends la rampe** : il n'y a rien à doser. Viens reposé, avec de l'eau et un ventilateur.

> Ces tests demandent un effort maximal. En cas de doute sur ta santé, ou après un long arrêt, demande d'abord l'avis d'un médecin.

| Test | Mode | Calcul |
|---|---|---|
| Rampe (45 min au plus) | ERG : la puissance monte jusqu'à ce que tu lâches | 75 % de la meilleure minute |
| 20 min (1 h 06) | sans ERG, après 5 min très fortes | 95 % de la moyenne |
| 2 × 8 min (55 min) | sans ERG | 90 % du meilleur des deux |
| 1 h (1 h 30) | sans ERG | la moyenne |

- **Rampe** : elle monte de 6 % de ta FTP réglée par minute. Arrête de pédaler, ou laisse tomber la cadence sous 50 : le retour au calme commence tout seul, même si la protection anti-blocage est coupée. Si tu lâches avant 90 % de ta FTP réglée, passe-y avec « Bloc suivant ». Si tu arrives au bout de la rampe sans lâcher, ta FTP réglée était trop basse : applique le résultat et refais le test un autre jour.
- **Sans ERG** : le home trainer simule du plat, tu doses avec tes vitesses. La moyenne du bloc s'affiche sous la puissance. Une pause pendant l'effort mesuré annule le résultat.
- Ce sont des estimations, à quelques % près. Pour suivre tes progrès, refais toujours le même test.
- Le calcul utilise la puissance du home trainer, comme l'ERG.

## Pédaler en ERG

En mode ERG, le home trainer vise une puissance, quelle que soit ta vitesse. C'est déroutant au début :

- **Changer de vitesse ne rend pas l'effort plus facile.** Choisis un développement confortable et n'y touche plus.
- **Garde une cadence régulière**, vers 85 à 95 tr/min. Si tu ralentis, la résistance augmente pour tenir les watts.
- **Trop dur, ou trop facile ?** Règle l'**intensité** avec − et +, ou les flèches ↑ ↓ du clavier. Pas besoin d'arrêter.
- **Tu cales ?** Quand la cadence reste sous 50 pendant 4 s, SimplyHomeRide réduit la résistance de moitié. Relance au-dessus de 65 et elle remonte en douceur.

Dans un bloc de force, à 60 tr/min par exemple, elle remonte dès que tu approches de la cadence demandée.

## Choisir une séance

La liste montre d'abord les séances de ton dossier, puis la bibliothèque : 37 séances et 4 tests FTP, qui se règlent tous sur ta FTP.

| Catégorie | Pour quoi faire |
|---|---|
| Endurance | Rouler facile, récupérer, construire le fond |
| Seuil | Tenir une allure soutenue plus longtemps |
| PMA | Efforts courts et durs, très haut cardio |
| Puissance | Sprints, attaques, relances |
| Cadence | Tourner les jambes plus vite, ou en force |
| Montagne | Simuler des cols, à cadence plus basse |
| Triathlon | Allures de course, du sprint au longue distance |
| Test FTP | Mesurer ton niveau |
| Mes séances | Les fichiers de ton dossier |

- **Durée** : jusqu'à 1 h, 1 h à 1 h 30, ou plus de 1 h 30.
- **Tri** : durée, charge (TSS) ou intensité, dans l'ordre croissant.

Pour reprendre en douceur, trie par charge et commence par le haut de la liste.

## Créer ou modifier une séance

Sur l'accueil, « Créer » part d'un modèle : échauffement, intervalles, retour au calme. « Modifier », à côté du nom d'une séance, l'ouvre de la même façon. Une séance fournie ou un fichier `.zwo` ne change jamais : tu modifies une copie.

- **Type** : « Constant » garde la même puissance, « Progressif » va d'une puissance à une autre, « Libre » n'a pas de cible, comme sur du plat.
- **Durée** : `5:00` ou `5` pour cinq minutes, `0:30` pour trente secondes.
- **Puissance** : en % de ta FTP, ou en watts en cliquant sur « % FTP ». Pour une séance à partager, reste en % : chacun la fera à son niveau. « Pour toi » donne le résultat avec ta FTP.
- **Cadence** et **message** : facultatifs, ils s'affichent pendant le bloc.
- **Répéter** : « + Intervalles » ajoute un groupe effort et récupération. La flèche en boucle d'un bloc le transforme en groupe, et « + Bloc » dans le groupe l'agrandit.
- **Icônes** à droite : monter, descendre, dupliquer, supprimer.

« Enregistrer » la range dans « Mes séances ». Si ce dossier est partagé avec le club, la modification l'est aussi.

## L'écran de séance

![Séance en cours](captures/seance.png)

- **Puissance** : en vert quand tu es sur la cible, en jaune quand tu t'en écartes.
- **Reste du bloc**, et ce qui vient après. Dans les 5 dernières secondes, le temps passe en jaune ; un bip sonne à 3, 2 et 1 s.
- **Cardio** et **cadence**, avec la cadence conseillée quand la séance en donne une.
- **Le profil** : où tu en es, et la puissance déjà réalisée.
- **Les courbes** des 5 dernières minutes, avec les moyennes au-dessus.

L'état d'un capteur ne s'affiche en haut que s'il y a un problème.

### Pause, reprise et fin

- **Arrête de pédaler** : la séance se met en pause au bout de 3 s. Repars en pédalant.
- **Terminer avant la fin** : arrête de pédaler ou mets en pause, et « Terminer » apparaît en bas à droite. Le bouton est caché pendant l'effort pour éviter un clic de travers.
- **Fermer la fenêtre** enregistre ce qui est fait, mais la séance ne pourra pas être reprise où elle en était.

### Raccourcis

| Touche | Effet |
|---|---|
| Espace | pause / reprise |
| M | mode mini, toujours au premier plan, pour regarder une vidéo (la fenêtre se déplace à la souris) |
| F11 / Échap | plein écran / retour |
| ↑ ↓ | intensité ±2 % |
| ← → | bloc précédent / suivant |

![Mode mini](captures/mini.png)

## Envoyer la séance sur Strava ou Garmin Connect

![Bilan de fin de séance](captures/bilan.png)

Chaque séance est enregistrée dans un fichier `.tcx`, dont l'emplacement est indiqué en bas du bilan. Rien n'est envoyé tout seul : c'est à toi de l'importer, depuis un ordinateur.

1. Dans le bilan, clique sur « Ouvrir le dossier », puis ouvre `activites`. Le nom du fichier est la date et l'heure de la séance.
2. Importe-le :
   - **Strava** : ouvre [strava.com/upload/select](https://www.strava.com/upload/select) et choisis le fichier.
   - **Garmin Connect** : sur [connect.garmin.com](https://connect.garmin.com), clique sur l'icône de nuage en haut à droite, puis « Importer des données ».

Si ta montre ou ton compteur a enregistré la même séance, n'en garde qu'une pour ne pas la compter deux fois.

## Partager des séances

SimplyHomeRide lit les fichiers `.zwo` (le format de Zwift) et `.json`. Les puissances en % de FTP s'adaptent à chacun : un entraîneur écrit la séance une fois, et chaque membre la fait à son niveau.

- **Recevoir une séance** : enregistre le fichier sur ton PC, clique sur « Importer » et choisis-le. Elle apparaît dans « Mes séances ».
- **Un dossier commun au club** : si le club a un dossier partagé (OneDrive, Google Drive, Dropbox…) synchronisé sur ton PC, choisis-le dans « Réglages », « Changer de dossier ». Les nouvelles séances apparaissent au démarrage, ou avec « Relire ». Les sous-dossiers ne sont pas lus. Attention : « Importer » copie alors dans ce dossier, donc chez tout le monde.
- **Envoyer la tienne** : c'est un fichier `.json` à son nom, dans `Documents\SimplyHomeRide\seances`.

D'un fichier `.zwo`, seul le premier message de chaque bloc est affiché. Les formats `.erg`, `.mrc` et `.fit` ne sont pas lus.

## Rouler à plusieurs

**Dans la même pièce**, chacun avec son PC : deux home trainers du même modèle peuvent porter le même nom. La première fois, allumez-les un par un, pour que chacun choisisse le sien avant que le suivant soit allumé. En Bluetooth, il est ensuite reconnu à son adresse. Avant de démarrer, vérifie quand même que les watts bougent quand **toi** tu pédales.

**Sur le même PC**, à tour de rôle : il n'y a qu'un profil (FTP, poids, FC max, capteurs). Le plus sûr est d'avoir chacun sa session Windows. Sinon, change la FTP avant de démarrer.

## Ça ne marche pas

| Problème | Quoi faire |
|---|---|
| **Le home trainer n'apparaît pas** | Donne un coup de pédale. Ferme les autres applis, y compris sur le téléphone ; au besoin, coupe le Bluetooth du téléphone. Débranche le home trainer 10 s puis rebranche-le. Rapproche le PC |
| **« Aucun adaptateur Bluetooth »** | Active le Bluetooth dans Windows. Si l'option n'existe pas, le PC n'en a pas : il faut une clé USB |
| **Il apparaît dans « Diagnostic », mais sans « (FTMS) »** | Mets-le à jour avec l'appli du fabricant. S'il ne gère pas le FTMS, il ne pourra pas être piloté |
| **« attend le contrôle »** | Une autre appli pilote le home trainer : ferme-la |
| **« Démarrer » ne répond pas** | La raison est écrite à côté du bouton : home trainer non connecté, ou FTP à régler |
| **La ceinture n'apparaît pas** | Humidifie les électrodes et porte-la. Une montre ou un compteur peut déjà l'occuper |
| **La résistance ne change pas** | Regarde si l'ERG est coupé (« Remettre l'ERG »). Dans un bloc « libre », c'est normal : il n'y a pas de cible |
| **Tout est trop dur, ou trop facile** | Vérifie ta FTP dans « Réglages », et que l'intensité est à 100 % |
| **La résistance reste faible** | La protection anti-blocage agit : remonte la cadence au-dessus de 65, ou jusqu'à celle que demande le bloc |
| **La cadence affiche « – »** | Certains home trainers ne l'envoient plus après un arrêt. La séance continue normalement |
| **Le capteur se coupe pendant la séance** | La reconnexion est automatique. Si c'est le home trainer, la séance se met en pause et attend. Si cela se répète, rapproche le PC ou branche la clé Bluetooth sur une rallonge USB, près du vélo |
| **Les watts diffèrent de ceux de mes pédales** | Quelques % d'écart sont normaux. Voir [Comparer les capteurs](#comparer-les-capteurs) |
| **Aucun fichier enregistré** | Il faut au moins 10 s de pédalage, et ne pas être en mode démo |
| **« Séance illisible »** | Le fichier est abîmé ou dans un autre format : redemande-le |

### Demander de l'aide

1. Allume le home trainer et mets la ceinture, puis ouvre « Diagnostic ». Attends une dizaine de secondes.
2. Clique sur « Créer un fichier à envoyer ». Le dossier s'ouvre, avec le fichier `diagnostic_….txt` sélectionné.
3. Envoie-le à la personne qui s'occupe de SimplyHomeRide dans ton club, avec la marque et le modèle du home trainer, ce que tu faisais, ce qui s'est passé et vers quelle heure.

Le souci a eu lieu pendant une séance, ou hier ? Le fichier contient aussi les derniers événements : connexions, coupures, pauses, erreurs.

C'est un simple texte, que tu peux lire avant de l'envoyer : ce que montre l'écran « Diagnostic », ta FTP, tes dernières séances avec les mesures au moment des pauses, et le nom des appareils Bluetooth proches. Rien ne part sans toi.

Avec un compte GitHub, tu peux aussi [ouvrir une issue](https://github.com/olivierlopez44/SimplyHomeRide/issues). Attention, tout ce que tu y joins est public.

## Diagnostic

![Écran de diagnostic](captures/diagnostic.png)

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

Un appareil grisé n'a pas été reçu depuis plus de 10 secondes. Une colonne ANT+ ou Wi-Fi vide n'est pas un problème si tu n'utilises que le Bluetooth.

## Les mots à connaître

| Mot | Sens |
|---|---|
| **FTP** | La puissance la plus haute, en watts, que tu peux tenir environ une heure, à fond. Elle sert de base à toutes les séances |
| **ERG** | Mode où le home trainer règle sa résistance pour te faire produire la puissance prévue |
| **Bloc** | Une étape de la séance : une durée et une puissance |
| **Sweet spot** | Juste sous le seuil, vers 90 % de la FTP |
| **PMA** | Puissance maximale aérobie : ce que tu tiens quelques minutes, au-dessus de la FTP |
| **Charge (TSS)** | Ce que la séance « coûte ». 100 = une heure à ta FTP |
| **Intensité** | Dureté moyenne d'une séance, en % de ta FTP. Pendant la séance, le réglage « Intensité » monte ou baisse toutes les cibles |
| **Puissance normalisée** | Moyenne qui donne plus de poids aux efforts violents |
| **W/kg** | Puissance divisée par le poids |
| **FC max** | Fréquence cardiaque la plus haute que tu puisses atteindre |
| **FTMS** | Langage Bluetooth standard pour piloter un home trainer |
| **ANT+** | Autre liaison sans fil des capteurs de sport. Il faut une clé USB spéciale |

## Comprendre les mesures

### Charge, calories et W/kg

- **Charge (TSS)** et **calories** s'affichent pendant la séance et dans le bilan. La charge dépend de ta FTP : garde-la à jour.
- Les calories sont estimées à partir du travail fourni sur les pédales : 1 kJ ≈ 1 kcal, pour un rendement du corps d'environ 24 %. Le poids n'entre pas dans le calcul.
- **W/kg** : affichés à côté de la FTP en haut de l'accueil, sous la puissance en séance et dans le bilan, si tu as indiqué ton poids. Vide la case pour les masquer.

### Moyennes

Au-dessus des courbes de puissance, de cardio et de cadence : la moyenne des 5 dernières minutes, puis celle de toute la séance (en violet, celles du capteur de puissance). Celle de la séance suit les règles du bilan : les secondes sans pédaler ne comptent pas dans la cadence.

### Cardio et cadence

Les courbes des 5 dernières minutes ont un repère bas et un repère haut.

- **Cadence** : la cible du bloc à ± 5 tr/min, ou 80 et 100 tr/min quand le bloc n'en donne pas.
- **Cardio** : 60 % et 100 % de ta FC max. Le chiffre et la courbe changent de couleur à l'approche du maximum : gris sous 60 %, bleu dès 60 %, vert dès 70 %, jaune dès 80 %, rouge dès 90 %. Sans FC max, le cardio reste rouge et l'échelle suit les mesures.

Pour trouver ta **FC max**, le plus fiable est la valeur la plus haute vue sur un effort à fond, par exemple la rampe des tests FTP. À défaut, pars de 208 − 0,7 × ton âge : c'est une moyenne, l'écart peut dépasser 10 bpm. Le bilan propose de mettre à jour le réglage après un test, si tu n'en as pas, ou quand une séance le dépasse. Refuse si le pic vient d'un parasite de la ceinture.

## Réglages utiles

- **Thème** : Sombre, Clair ou Noir. Noir est le plus contrasté, pratique quand l'écran est loin du vélo.
- **Bip avant un changement de bloc** : il sonne aussi en mode mini, et se coupe ici.
- **Protection anti-blocage** : cadence de déclenchement (50), délai (4 s), résistance gardée (50 %) et cadence de reprise (65). Elle peut être coupée. Le changement vaut pour la prochaine séance.

## Ajouter un capteur de puissance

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

## Mises à jour

Au démarrage, SimplyHomeRide demande à GitHub s'il existe une version plus récente. Si oui, un bandeau l'indique en haut de l'accueil.

- **Application installée** : « Installer et relancer » télécharge la nouvelle version, l'installe et rouvre SimplyHomeRide. Tes réglages, séances et activités sont conservés.
- **Version portable** : « Télécharger » ouvre la page de la version ; remplace l'ancien fichier par le nouveau.
- Rien ne s'installe sans ton clic. Si tu démarres une séance pendant le téléchargement, l'installation est abandonnée : clique de nouveau après la séance.
- La page « Quoi de neuf » s'ouvre au premier lancement d'une nouvelle version. Tu la retrouves dans « Réglages », où la recherche au démarrage peut aussi être coupée.

## Tes données

Tout est sur ton PC, dans `Documents\SimplyHomeRide` : `seances`, `activites` (une par séance, enregistrée toutes les minutes), `reglages.json`, et `journal.txt`, qui note les connexions et les erreurs. Il n'y a pas de compte, et rien de tout cela n'est envoyé : Internet ne sert qu'aux mises à jour. « Réglages », « Ouvrir » y mène directement.

- **Changer de PC** : copie ce dossier au même endroit sur le nouveau.
- **Désinstaller** : par les paramètres de Windows, « Applications ». Supprime ensuite ce dossier si tu ne veux plus tes données.

Le dossier `Documents\Moulinette` des premières versions est repris au premier lancement.

## Format des séances

Le plus simple est de [créer la séance dans l'appli](#créer-ou-modifier-une-séance). Sinon, fichiers `.zwo` (Zwift) ou `.json` :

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
- `puissance`, `de`, `a` : % de FTP, ou watts avec `"unite": "watts"`. Pour une séance à partager, reste en % : des watts seraient les mêmes pour tout le monde.
- `libre` : pas de cible, le home trainer passe en pente 0 %.
