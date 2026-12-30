# Portfolio

Un suivi de portefeuille personnel pour **Linux** et **Android**, sans serveur ni compte à créer. Vos données restent sur vos appareils.

Le projet s'inspire des fonctions de [Ghostfolio](https://github.com/ghostfolio/ghostfolio), sans reprendre son code et sans lien avec ses auteurs.

> [!WARNING]
> **Les pre-releases sont utilisées à vos risques et périls.**
> Elles sont créées automatiquement à chaque envoi sur la branche de développement, sans vérification manuelle. Elles peuvent contenir des erreurs de calcul, ne pas démarrer ou rendre vos données illisibles. [Sauvegardez vos données](#sauvegarde-et-échange) avant chaque mise à jour et ne vous fiez pas à une pre-release pour une décision financière.

## État du projet

Le projet est en développement. **Aucune version stable n'est publiée.** Les pre-releases, avec une AppImage et un APK signé, sont sur la page [Releases](https://github.com/RobinKD/portfolio/releases). L'APK de la première, `0.1.0-dev.1`, a été essayé avec succès sur un téléphone.

| Étape | Contenu | État |
|---|---|---|
| M1.1 | Calcul de performance et stockage | Terminé |
| M1.2 | Application Linux, en français et en anglais, thème clair ou sombre | Terminé |
| M1.3 | Installation : `flake.nix`, AppImage, premier APK, pre-releases automatiques | Terminé |
| M1.4 | Sauvegarde, export et import complets entre version stable et pre-release | Terminé |
| M2.1 | Cours et taux de change automatiques, recherche d'actifs | Terminé |
| M2.2 | Graphiques d'évolution | Terminé |
| M2.3 | Prix proposé selon la date et l'heure d'achat, saisie en euros ou en dollars | Terminé |
| M2.4 | Graphiques plus pratiques : période en boutons, zoom, correction d'un cours | Terminé |
| M2.5 | Dividendes, intérêts, espèces et patrimoine net | Terminé |
| M2.6 | Biens et dettes, comme un logement ou un prêt | Terminé |
| M2.7 | Import et export CSV et JSON | Terminé |
| M3.1 | Navigation adaptée au téléphone, confirmation avant d'abandonner une saisie | Terminé |
| M3.2 | Fusion de deux portefeuilles | Terminé |
| M3.3 | Synchronisation chiffrée par wifi, avec un QR code ou un code écrit | Terminé |
| M3.4 | Échange entre version stable et pre-release sur un même appareil, par la fusion | Terminé |
| M2.8 | Rendement depuis l'achat, effet du change, graphiques sans cours récent | Terminé |
| M2.9 | Calendrier des transactions ; modifier un achat avec les ventes qui en dépendent | Terminé |
| M2.10 | Vente à découvert | Terminé |
| M2.11 | Choix du compte affiché, ou de tous les comptes | Terminé |
| M4.1 | Alertes, application ouverte | Terminé |
| M4.2 | Liste de suivi | Terminé |
| M4.3 | Alertes en arrière-plan sur Android | Terminé, à essayer sur un téléphone |
| M4.4 | Alertes sans fenêtre sur Linux | Terminé |
| M4.5 | Alertes vérifiées chaque heure quand la fenêtre reste ouverte sur Linux | Terminé |
| M5.1 | Répartition par actif, type, compte et devise, avec une carte | Terminé |
| M5.2 | Meilleurs et moins bons actifs, mois de suite avec un achat | Terminé |
| M5.3 | Comparaison avec un indice | Terminé |
| M5.5 | Analyse des risques, avec des limites modifiables | Terminé |
| M5.6 | Simulateur d'indépendance financière (FIRE) | Terminé |
| M5.7 | Humeur du marché, désactivée par défaut | Terminé |
| M5.4 | Étiquettes, notes et filtres des transactions | Terminé |
| M6.1 | Accueil : la valeur d'abord, une ligne par actif, montants masquables | Terminé |
| M6.2 | Moins de rubriques, un seul bouton pour ajouter, opérations plus compactes | Terminé |
| M6.3 | Une page pour chaque actif | Terminé |

## Installation

Les pre-releases s'appellent **Portfolio Dev**. Elles s'installent à côté d'une future version stable et gardent leurs données à part. [Exportez une sauvegarde](#sauvegarde-et-échange) avant chaque mise à jour.

### Linux avec l'AppImage

Il faut un système x86_64 avec glibc 2.35 ou plus récent : Ubuntu 22.04, Debian 12, Fedora 36 ou plus récent. Téléchargez le fichier `.AppImage` de la dernière [pre-release](https://github.com/RobinKD/portfolio/releases), puis :

```bash
chmod +x Portfolio-Dev-*.AppImage
./Portfolio-Dev-*.AppImage
```

Si le système ne peut pas monter l'AppImage (erreur « FUSE »), ajoutez `--appimage-extract-and-run`.

### Android

Il faut Android 7 ou plus récent, un processeur arm64 et une version à jour d'Android System WebView. Ouvrez le fichier `.apk` de la dernière [pre-release](https://github.com/RobinKD/portfolio/releases) sur le téléphone et autorisez l'installation depuis cette source.

### Linux avec Nix

Le fichier `flake.nix` construit l'application depuis les sources, pour x86_64 et aarch64. La première construction prend plusieurs minutes. Pour essayer l'application avec des données fictives, puis l'installer :

```bash
nix run "github:RobinKD/portfolio?ref=agent/dev#portfolio-dev" -- --demo
nix profile add "github:RobinKD/portfolio?ref=agent/dev#portfolio-dev"
```

Si les flakes ne sont pas activés, ajoutez `--extra-experimental-features "nix-command flakes"` après `nix`.

Installée ainsi, l'application est la même que celle des pre-releases : **Portfolio Dev**, avec ses propres données. Sans `#portfolio-dev`, Nix installe **Portfolio**, dont une future version stable utilisera aussi les données. Si vous aviez installé cette version-là depuis `agent/dev`, Portfolio Dev propose de copier ses données.

> [!WARNING]
> La branche `agent/dev` est la version en développement : le même avertissement que pour les pre-releases s'applique.

## Sauvegarde et échange

Tout se trouve dans *Réglages > Sauvegarde*.

**Une sauvegarde contient tout le portefeuille** : comptes, actifs, transactions, dividendes et intérêts, espèces, biens et dettes, fractionnements, cours, taux de change, alertes et actifs suivis, ainsi que les éléments supprimés et les dates de modification, utiles à la synchronisation. Elle ne contient pas la langue ni le thème.

| Pour | Faire |
|---|---|
| Sauvegarder | *Exporter une sauvegarde*, puis choisir où écrire le fichier `.portfolio-backup`. Gardez-le sur un autre appareil. |
| Restaurer | *Importer une sauvegarde*. L'application compare le fichier au portefeuille actuel et demande une confirmation. |
| Réunir deux appareils | [Synchroniser](#synchroniser-deux-appareils) par wifi, ou *Fusionner une sauvegarde*. |
| Réunir Portfolio et Portfolio Dev | *Fusionner une sauvegarde*, expliqué [plus bas](#fusionner). |
| Passer de Portfolio à Portfolio Dev | Sous Linux, dans Portfolio Dev : *Copier les données de Portfolio*, qui ne modifie pas Portfolio. Sous Android : exporter depuis l'une, importer dans l'autre. |
| Revenir à Portfolio | Exporter depuis Portfolio Dev, importer dans Portfolio. Une version plus ancienne refuse une sauvegarde dont le format est plus récent : le format a changé avec M2.1, M2.3, M2.5, M2.6 et M2.10. |
| Changer de téléphone | Exporter sur l'ancien, copier le fichier sur le nouveau, puis l'y importer. Android ne transfère pas les données de l'application. |

- **Importer remplace tout** : ce que contenait le portefeuille ne se trouve plus que dans les sauvegardes automatiques. **Fusionner garde les deux.**
- **Mot de passe** : il est facultatif. Sans lui, toute personne qui a le fichier peut le lire. **Un mot de passe perdu ne peut pas être récupéré.** Le fichier est alors au format [age](https://age-encryption.org) : `age --decrypt -o copie.portfolio-backup fichier.age` l'ouvre aussi.
- **Sauvegardes automatiques** : l'application en crée une avant de restaurer une sauvegarde, avant une fusion, avant un import de données et avant une mise à jour qui change le format des données. Elle en garde 10, non chiffrées : les plus récentes, avec toujours les 2 dernières de chaque raison. Elles sont dans le dossier `backups` de ses données. Elles ne protègent pas d'une panne ni d'une désinstallation sous Android.
- **Données illisibles** : l'écran d'erreur permet aussi d'importer ou de restaurer. Le fichier illisible est d'abord copié dans `backups`, et cette copie n'est jamais supprimée.

Sous Linux, les données sont dans `~/.local/share/io.github.robinkd.portfolio`, avec `.dev` à la fin pour Portfolio Dev.

### Fusionner

*Fusionner une sauvegarde* ajoute au portefeuille ouvert ce qu'un fichier contient. L'application montre d'abord ce qui change, puis demande une confirmation. Tout reste sur l'appareil : rien n'est envoyé.

Le fichier ne change pas. **Pour avoir la même chose des deux côtés, il faut donc fusionner dans les deux sens**, par exemple entre Portfolio et Portfolio Dev sur un téléphone :

1. Dans Portfolio, *Exporter une sauvegarde*, puis choisir un dossier du téléphone.
2. Dans Portfolio Dev, *Fusionner une sauvegarde*, choisir ce fichier, vérifier, puis *Fusionner*.
3. Dans Portfolio Dev, *Exporter une sauvegarde*. Dans Portfolio, *Fusionner une sauvegarde* avec ce fichier. Une version plus ancienne le refuse si le format a changé.
4. Supprimer les deux fichiers : sans mot de passe, ils sont lisibles.

Sous Linux, *Fusionner les données de Portfolio* remplace les étapes 1 et 2.

| Si | Alors |
|---|---|
| Le même élément a été modifié des deux côtés | La modification la plus récente gagne. |
| Il a été supprimé d'un côté | La suppression gagne si elle est plus récente que la dernière modification de l'autre côté. |
| Un compte, un actif ou un bien supprimé d'un côté est encore utilisé de l'autre | Il revient, avec ses fractionnements, ses cours, ses valeurs, ses alertes et son suivi. Une alerte ou le suivi suffit pour cela. L'application le signale. |
| Un cours ou un taux a été saisi ou supprimé à la main | Un cours automatique ne le remplace jamais, sauf si vous êtes revenu au cours automatique. |
| Un fractionnement ou un dividende a reçu une réponse | Elle reste. Un dividende confirmé des deux côtés ne compte qu'une fois. |
| Les ventes réunies dépassent la quantité détenue, ou un jour a deux soldes d'espèces différents | Rien n'est perdu. Les résultats concernés affichent une erreur qui dit quoi corriger ; les autres restent affichés. Pour des ventes, la page de l'actif, puis *Corriger les ventes* propose des quantités possibles. |
| Un compte se retrouve avec des unités à la fois détenues et vendues à découvert du même actif | L'erreur donne la date : corrigez ou supprimez une de ces transactions. Pour des rachats en trop, la page de l'actif, puis *Corriger les rachats*. |
| Une étiquette ou une note a changé | Voir [Étiquettes et notes](#étiquettes-et-notes). |
| L'horloge de l'autre appareil était en avance | L'application vous prévient. |

- **Commencez un nouvel appareil par un import**, pas par une fusion. Deux portefeuilles commencés séparément gardent leurs comptes et leurs actifs en double, même s'ils ont le même nom. L'application vous prévient alors avant de fusionner.
- **Saisissez ou importez chaque opération sur un seul appareil**, puis fusionnez. La même opération saisie, ou le même fichier CSV importé, des deux côtés compte deux fois : l'application signale celles qui sont exactement pareilles, sans les supprimer.
- **Après une fusion**, la mise à jour suivante peut télécharger à nouveau tout l'historique des cours. Jusque-là, d'anciens cours automatiques des deux côtés peuvent se mélanger si l'actif a changé de source ou de fractionnement.
- **Pour annuler**, restaurez la sauvegarde automatique *Avant une fusion*.

## Synchroniser deux appareils

*Réglages > Synchronisation* garde le même portefeuille sur un téléphone et un ordinateur. Les données vont directement de l'un à l'autre par votre réseau local, chiffrées, sans serveur ni compte.

**Une seule fois, associer les appareils** :

1. Si un des deux n'a encore rien, vous n'avez rien à préparer. Si les deux ont déjà un portefeuille commencé séparément, [importez](#sauvegarde-et-échange) d'abord la sauvegarde de l'un sur l'autre, sinon les comptes et les actifs seront en double.
2. Connecter les deux au même wifi, puis ouvrir *Associer un appareil* sur les deux.
3. Sur le téléphone, *Scanner le code de l'autre appareil* et viser le code QR affiché par l'ordinateur ou l'autre téléphone. Ou saisir sur l'un le code écrit affiché par l'autre, dans le sens de votre choix : sur un ordinateur, c'est la seule façon d'entrer un code. Un code est valable 10 minutes et une seule fois. Ne le montrez à personne.
4. Vérifier le nom de l'appareil associé. Si ce n'est pas le vôtre, *Oublier*.

**Ensuite, un seul bouton** : *Synchroniser*, dans l'*Accueil* ou dans les réglages, sur l'un ou l'autre appareil. L'application doit être ouverte sur les deux, et au premier plan sur le téléphone. Un message dit alors sur chacun ce qui a changé, avec le détail de ce qui a été remplacé ou supprimé.

| Question | Réponse |
|---|---|
| Que se passe-t-il si les deux ont changé ? | Comme pour une [fusion](#fusionner) : pour chaque élément, la modification la plus récente gagne, suppressions comprises. Rien n'est demandé avant. |
| Et si la connexion coupe ? | Chaque appareil a tout reçu ou n'a rien changé. Recommencez : cela complète l'autre. |
| Comment annuler ? | Un appareil qui reçoit des changements fait d'abord une sauvegarde automatique *Avant une fusion* : restaurez-la. **La synchronisation suivante ramène les mêmes changements** : corrigez d'abord, sur l'autre appareil, ce dont vous ne voulez pas. |
| Qu'est-ce qui est envoyé ? | Tout le portefeuille, comme dans une sauvegarde, et seulement à l'appareil associé. La langue, le thème et les clés n'en font pas partie. |
| Les horloges diffèrent | Au-delà de 5 minutes, rien n'est fusionné : réglez la date et l'heure automatiques sur les deux. |
| Les versions diffèrent | L'application dit laquelle mettre à jour. |
| L'autre appareil ne répond pas | Même wifi, pas un réseau invité, et application ouverte sur les deux. Un VPN peut aussi gêner. Sinon, essayez depuis l'autre appareil : un pare-feu bloque souvent un seul sens. |
| L'appareil photo est-il nécessaire ? | Non. Android demande l'autorisation la première fois que vous scannez, et le code écrit suffit si vous refusez. Les images sont lues sur le téléphone, une à une, et ne sont ni gardées ni envoyées. L'appareil photo s'arrête dès que le code est lu, que vous fermez la fenêtre ou que vous quittez l'application. |
| Un téléphone est perdu | *Oublier* sur l'autre appareil lui ferme l'accès aussitôt. Ce qu'il contient déjà y reste. |

**Pare-feu de l'ordinateur** : commencer depuis l'ordinateur suffit, sans rien ouvrir ; pour associer, saisissez alors le code écrit du téléphone sur l'ordinateur, car scanner celui de l'ordinateur ne marcherait pas. Pour commencer aussi depuis le téléphone, ouvrez les ports 27483 à 27485 en TCP et en UDP. Sous NixOS :

```nix
networking.firewall.allowedTCPPortRanges = [ { from = 27483; to = 27485; } ];
networking.firewall.allowedUDPPortRanges = [ { from = 27483; to = 27485; } ];
```

L'application n'écoute sur le réseau que pendant l'association ou quand un appareil est associé, et jamais en mode démo. Sous Android, la synchronisation s'arrête dès que l'application n'est plus au premier plan et ne demande aucune autorisation, sauf celle de l'appareil photo si vous scannez un code. Un réseau en IPv6 seulement ne convient pas. Le protocole et ses limites sont décrits dans [`docs/sync.md`](docs/sync.md), en anglais.

## Échange avec d'autres applications

Dans *Réglages > Autres applications*, un fichier s'exporte ou s'importe. Tout se passe sur l'appareil : aucun service n'est contacté.

### Importer des transactions

1. Chez votre courtier ou votre banque, cherchez l'export de l'historique des opérations, au format CSV. Une feuille de calcul s'enregistre aussi en CSV depuis le tableur.
2. *Importer des données*, puis choisir le fichier. L'encodage, le séparateur et la ligne des noms de colonnes sont détectés.
3. Vérifier ce que contient chaque colonne. Les noms courants, en français et en anglais, sont reconnus.
4. Répondre à ce que le fichier ne dit pas : le compte, la devise, le type des nouveaux actifs, ou le sens d'un type d'opération inconnu. Le mot « rachat » seul est toujours demandé : il peut désigner la vente d'un fonds. Une date comme `03/04/2024` ou un nombre comme `1,234` est demandé si le fichier ne permet pas de trancher, jamais deviné.
5. Vérifier les lignes, en exclure si besoin, puis confirmer. Rien n'est écrit avant. Une sauvegarde automatique est faite d'abord, et l'import est complet ou n'a pas lieu.

Le fichier [`docs/exemples/courtier.csv`](docs/exemples/courtier.csv), fictif, permet d'essayer, y compris avec `--demo`.

| Question | Réponse |
|---|---|
| Quelles opérations ? | Achats, ventes, ventes et rachats à découvert, leurs coûts, dividendes, intérêts, dépôts, retraits, soldes connus, fractionnements et valeurs d'un bien |
| Le fichier n'a pas de prix unitaire | Il est calculé : total divisé par quantité, exact si le résultat est fini, sinon arrondi à 15 chiffres significatifs. L'application demande si le total compte les frais. |
| Les ventes ont une quantité négative | C'est accepté. Si le fichier n'a pas de colonne de type, choisir « Achat, ou vente si la quantité est négative ». |
| Comment les actifs sont-ils reconnus ? | Par identifiant, ISIN, symbole, puis nom, si un seul actif correspond. Sinon, un actif est créé. La liste *Actifs dans le fichier* permet d'en décider autrement, et la source des cours se choisit ensuite dans *Actifs*. |
| Importer deux fois le même fichier | N'ajoute rien : les lignes identiques à une opération déjà là (compte, actif, type, date, quantité, prix) sont laissées de côté. Elles peuvent être ajoutées une par une. |
| Des lignes sont « à vérifier » | Elles ne sont ajoutées que si vous le demandez, une par une ou toutes : le montant ne correspond pas à la quantité multipliée par le prix (à 2 % près, plus les frais), la date est dans le futur, un impôt ou des frais ne peuvent pas être enregistrés pour ce type, ou une opération très proche est déjà là (à 3 jours près ; jusqu'à 60 jours après pour un dividende). |
| Dans quelle devise ? | Celle qui est à côté du nombre, dans le nom de sa colonne, comme « Frais (EUR) », ou dans la colonne *Devise*. Des frais sans devise sont dans celle du prix. |
| Une ligne est refusée | Son numéro et la raison sont affichés, par exemple une vente de plus d'unités que le compte n'en détient. Les autres lignes restent possibles. |
| Limites | 20 Mo, 50 000 lignes, 200 colonnes, 2 millions de cellules |

- Les choix sont gardés sur l'appareil pour le prochain fichier qui a les mêmes colonnes. Ils contiennent les noms des comptes et des actifs du fichier, hors des données du portefeuille : une sauvegarde ne les contient pas.
- Les intérêts ne sont liés à un actif que si le fichier donne son symbole ou son ISIN : les banques y mettent souvent un simple libellé.
- Un fichier exporté par l'application s'importe sans question. Ce qui est déjà là n'est pas ajouté ni modifié ; **un élément supprimé depuis l'export revient**.

### Exporter

*Exporter les données* écrit ce que vous avez saisi dans un fichier CSV ou JSON, pour un tableur ou une autre application. **Ce n'est pas une sauvegarde** : le fichier ne contient ni les cours, ni les taux de change, ni les associations aux sources, ni les éléments supprimés, ni les dividendes proposés ou ignorés, ni les alertes, ni la liste des actifs suivis. Il n'est pas chiffré.

| Format | Contenu |
|---|---|
| CSV, point décimal | Une ligne par événement, colonnes séparées par des virgules |
| CSV, virgule décimale | Le même tableau avec des points-virgules, pour un tableur français |
| JSON | Les mêmes événements, et les comptes, actifs et biens qui n'en ont aucun |

Pour une version de l'application qui ne connaît pas encore la vente à découvert, préférez le JSON : elle refuse alors le fichier entier. D'un CSV, elle n'écarte que ces lignes et propose d'ajouter les autres, donc l'import serait incomplet.

Les deux tableaux sont en UTF-8. Leurs colonnes ont toujours ces noms, dans les deux langues :

| Colonne | Contenu |
|---|---|
| `date`, `time` | `AAAA-MM-JJ` et, pour une transaction, `HH:MM` |
| `type` | `buy` et `sell` (achat, vente), `short_sell` et `buy_back` (vente et rachat à découvert), `borrow_fee` et `owed_dividend` (frais d'emprunt, dividende dû au prêteur), `split` (fractionnement), `dividend`, `interest`, `deposit`, `withdrawal`, `balance` (dépôt, retrait et solde connu d'un compte), `value` (valeur d'un bien ou reste dû d'une dette) |
| `account`, `asset`, `symbol` | Noms du compte et de l'actif ou du bien, symbole de l'actif |
| `quantity`, `price` | Unités et prix d'une unité, sans les frais |
| `amount` | Montant brut d'un revenu, montant d'un coût, d'un dépôt, d'un retrait ou d'un solde, valeur d'un bien |
| `currency` | `EUR` ou `USD`, pour le prix ou le montant |
| `fee`, `fee_currency`, `tax`, `note` | Frais et leur devise, impôt retenu, note |
| `split_from`, `split_to` | Unités avant et après un fractionnement |
| `account_currency`, `asset_kind`, `asset_currency` | Devise du compte ; type (`stock`, `etf`, `crypto`, `other`, ou celui du bien) et devise de l'actif |
| `id`, `account_id`, `asset_id` | Identifiants dans l'application |
| `tags`, `asset_tags` | [Étiquettes](#étiquettes-et-notes) de la transaction ou du revenu, et de son actif, séparées par des points-virgules. Seulement si un élément du fichier en porte |

Une apostrophe précède un texte que le tableur prendrait pour une formule, comme un nom qui commence par `=`, `+`, `-` ou `@`.

Le fichier JSON contient `format` (`portfolio-exchange`), `version` (`1`, `2` s'il contient des ventes à découvert ou leurs coûts, ou `3` s'il contient des étiquettes), et les listes `accounts`, `assets` et `events`. Leurs éléments ont les noms de ces colonnes ; un événement désigne son compte et son actif par `account_id` et `asset_id`. Toutes les valeurs sont des textes, pour rester exactes.

## Ce que fait déjà l'application

- Saisie des comptes, des actifs, des transactions, des fractionnements, des cours et des taux de change
- Recherche d'un actif par nom, symbole ou ISIN, puis cours et taux de change automatiques, à l'ouverture et à la demande ; une valeur saisie à la main n'est jamais remplacée
- Correction d'un cours depuis le graphique de l'actif, et retour au cours automatique
- Prix unitaire proposé pour la date et l'heure d'un achat ou d'une vente ; prix et frais saisis chacun en euros ou en dollars, quelle que soit la devise de l'actif
- Transactions dans un [calendrier](#calendrier-des-transactions) ou en liste
- Achat modifié ou supprimé avec les [ventes qui en dépendent](#changement-bloqué-par-des-ventes)
- [Vente à découvert](#vente-à-découvert) d'unités empruntées à un courtier, avec ses coûts
- Dividendes et intérêts, avec l'impôt retenu ; ceux que la source du cours signale sont proposés, à confirmer
- Espèces des comptes, facultatives, à partir d'un solde connu, et patrimoine net : positions, espèces et biens, moins les dettes, à part du gain net et du rendement
- Biens sans cours de marché (logement, livret, véhicule) et dettes, facultatifs, avec les valeurs que vous saisissez
- [Alertes](#alertes) sur un cours, sa variation du jour, le gain depuis l'achat ou la valeur du portefeuille, vérifiées quand l'application est ouverte et, si vous le voulez, [environ toutes les heures](#alertes-en-arrière-plan) quand elle est fermée
- [Comparaison avec un indice](#comparaison-avec-un-indice) de votre choix, sur la même période
- [Actifs suivis](#actifs-suivis) sans les détenir, avec leur dernier cours et sa variation du jour
- [Choix du compte affiché](#choisir-le-compte-affiché), ou de tous les comptes, dans l'*Accueil*, les transactions et l'analyse
- [Répartition](#répartition) des positions ou du patrimoine net par actif, type, compte ou devise, en liste et en carte
- [Accueil](#accueil) : portefeuille, comptes et positions, en euros ou en dollars, sur la période choisie avec les boutons du graphique : un mois, année en cours, un an, cinq ans, tout, ou des dates au choix
- Signalement des cours et des taux manquants ou anciens, et des fractionnements à confirmer
- Sauvegarde, restauration et échange du portefeuille complet
- [Synchronisation chiffrée](#synchroniser-deux-appareils) entre un téléphone et un ordinateur par wifi
- [Import de fichiers CSV, export en CSV ou en JSON](#échange-avec-dautres-applications)
- Question avant de quitter un formulaire dont la saisie n'est pas enregistrée, y compris avec le bouton retour d'Android ; fermer la fenêtre sous Linux ne la pose pas encore
- Peu de [rubriques](#rubriques-et-bouton-ajouter), et un seul bouton pour ajouter depuis n'importe où
- Mode démo sur des données fictives
- Français et anglais, thème clair ou sombre, au choix ou selon le système

### Rubriques et bouton Ajouter

*Accueil* est la vue d'ensemble du portefeuille, et *Opérations* contient les transactions, les dividendes et les intérêts.

| | Où sont les rubriques |
|---|---|
| Téléphone | En bas : *Accueil*, *Opérations*, *Analyse* et *Plus*, qui contient *Actifs*, *Comptes*, *Biens et dettes*, *Alertes* et *Réglages* |
| Ordinateur | Toutes dans le menu de gauche |

*Taux de change* s'ouvre depuis *Réglages*, partie *Cours et taux de change*.

**Ajouter**, le « + » au milieu de la barre du téléphone ou le bouton en haut à droite sur ordinateur, demande ce que vous ajoutez et ouvre le bon formulaire : achat, vente, dividende ou intérêts, espèces, bien ou dette, et plus bas ce qui est moins courant. S'il manque un compte ou un actif, son formulaire s'ouvre d'abord. Si le compte affiché cache ce que vous venez d'ajouter, l'application le dit.

### Accueil

- **Valeur** : la valeur de marché des positions, puis le gain et le rendement depuis l'achat, puis ceux de la période. Touchez la valeur pour passer des euros aux dollars, et retour ; ce choix est aussi dans *Réglages*.
- **À traiter** : les dividendes à confirmer et les fractionnements signalés prennent chacun une ligne, qui ouvre la liste et ses réponses.
- **Options du graphique** : la mesure affichée (valeur, gain, rendement, patrimoine net), le tableau et les boutons de zoom.
- **En haut** : les petits boutons mettent à jour les cours et synchronisent avec un appareil associé, qui est nommé.
- **Voir tous les chiffres** : capital investi, gain réalisé, frais, dividendes et le reste, avec les dates de la période. Le coût d'une unité a au plus quatre décimales à partir de 1.
- **Positions** : une ligne par actif, la plus grande valeur d'abord. Un actif détenu dans plusieurs comptes a une seule ligne, avec son total et le nombre des comptes qui le détiennent encore ; sa page montre chaque compte. S'il manque un cours ou un taux, la ligne nomme le compte concerné.
- **Gains en % ou en argent** : sur un écran étroit, touchez les montants d'une ligne pour changer toutes les lignes. Le reste de la ligne ouvre [la page de l'actif](#page-dun-actif). Un écran large montre les deux.

**Masquer les montants** : l'œil en haut de l'accueil, ou la case dans *Réglages*, remplace par des points les montants et les quantités de toute l'application, y compris sur les graphiques et pour un lecteur d'écran. Les pourcentages, les cours du marché, les taux de change et les notes que vous écrivez restent. Les formulaires, les confirmations, les exports et les notifications montrent toujours vos montants.

La devise, la forme des gains et les montants masqués ou non sont des choix gardés sur cet appareil, sans être sauvegardés ni synchronisés.

### Page d'un actif

Elle s'ouvre depuis les positions et les actifs suivis de l'*Accueil*, depuis *Actifs* et depuis la répartition de l'*Analyse*. *Retour*, ou le bouton retour d'Android, ramène là où vous étiez. Elle suit le [compte affiché](#choisir-le-compte-affiché) et le dit.

| Partie | Contenu |
|---|---|
| En haut | Dernier cours avec son jour, et variation du jour si l'actif est suivi |
| Évolution | Cours, avec vos achats et vos ventes |
| Ce que vous avez | Valeur, gain, quantité et prix de revient. Touchez la valeur pour changer de devise, le gain pour le voir en % ou en argent. *Voir tous les chiffres* ajoute le reste, l'effet du taux de change et les graphiques, compte par compte |
| Opérations, dividendes | Les plus récents d'abord. Touchez une ligne pour la modifier ou la supprimer |
| *Vendre*, *Acheter* | En bas sur un téléphone, à la place des rubriques, sinon en haut. *Racheter* pour une vente à découvert ; *Tout vendre* est à côté de ce que vous avez |
| *Réglages de l'actif* | Modifier, supprimer, suivre, associer à une source, créer une alerte, cours saisis à la main, fractionnements |

### Zoomer sur un graphique

Le zoom choisit les jours affichés, jusqu'à une semaine environ. **Il ne change aucun chiffre** : le gain net et le rendement comptent toujours depuis le début de la période choisie. De plus près, le graphique montre plus de jours, et le tableau suit.

| Pour | Au doigt | À la souris | Au clavier, sur le graphique |
|---|---|---|---|
| Lire un jour | Un doigt, de côté | Survoler, ou cliquer pour garder le jour | Flèches |
| Zoomer, dézoomer | Écarter ou rapprocher deux doigts | Ctrl + molette | `+` et `-` |
| Se déplacer | Deux doigts de côté | Maj + molette, ou molette horizontale | Flèches, au bord |

Les boutons *+*, *−* et *Tout voir*, dans *Options du graphique* sur l'*Accueil* et sur la page d'un actif, font de même. Le zoom repart de la période entière si vous changez de période, de compte ou d'actif ; il reste après une mise à jour, une correction ou un changement de mesure ou de devise.

### Corriger un cours

Ouvrez [la page de l'actif](#page-dun-actif). Touchez un jour du graphique, puis *Corriger un cours* : les outils du jour s'ouvrent dans *Options du graphique*. La date et les flèches *‹* et *›* y choisissent un autre jour. Ensuite :

- **Modifier ce cours** : le cours saisi remplace celui du jour. Un losange le signale sur le graphique, et aucune mise à jour ne le remplace.
- **Ajouter un cours ce jour-là** : un week-end par exemple, le jour n'a pas de cours et le dernier connu est utilisé. L'application dit de quel jour il vient et propose aussi de modifier celui-là.
- **Revenir au cours automatique** : pour un actif associé à une source. Le cours saisi est supprimé et celui de la source est demandé aussitôt, comme après une suppression à la main. Sans réseau, la mise à jour suivante le redemande. En attendant, ou si la source n'a pas de cours pour ce jour, le dernier cours précédent est utilisé.

Seuls les cours saisis ou supprimés à la main sont en liste, dans *Réglages de l'actif* ; tous les autres sont dans le tableau du graphique, où ils se modifient aussi.

### Cours automatiques

| Source | Contenu | Limites |
|---|---|---|
| Yahoo Finance | Actions, ETF, fonds et leurs dividendes, principales cryptomonnaies, taux EUR/USD | Service non officiel, qui peut changer ou s'arrêter |
| CoinGecko : [Data provided by CoinGecko](https://www.coingecko.com/en/api) | Cryptomonnaies | Un an d'historique, peu de demandes par minute |

**Certaines cotations n'ont que leur cours actuel**, par exemple à Stuttgart : la source ne donne aucun historique, donc les graphiques n'ont pas de passé. La recherche le dit avant l'association. Si un actif est déjà associé à une telle cotation, sa page et le résultat des mises à jour le disent, et *Choisir une autre cotation* cherche les autres sur Yahoo Finance avec le nom que la source donne à l'actif. *Garder cette cotation* retire l'avertissement des mises à jour ; il reste sur la page de l'actif. La page dit aussi si l'historique commence après votre première transaction.

Seules les cotations en euros ou en dollars sont utilisables. Les cours sont les clôtures ajustées des fractionnements, pas des dividendes. Si la source signale un fractionnement que vous n'avez pas saisi, l'application montre son effet et vous demande de l'appliquer ou de l'ignorer.

### Actifs suivis

L'*Accueil* montre les **suivis** : des actifs dont vous voulez voir le cours, que vous les déteniez ou non. Chacun montre son dernier cours, dans sa devise et avec sa date, et sa variation du jour, la même que celle des [alertes](#alertes). Si elle ne peut pas être calculée, par exemple parce que le dernier cours a plus d'une semaine, la ligne dit pourquoi.

| Pour | Où |
|---|---|
| Suivre un nouvel actif | *Actifs > Ajouter*, puis *Suivre* à côté d'un résultat : l'actif est créé et associé à cette cotation, sans transaction. S'il existe déjà avec cette cotation, c'est lui qui est suivi. |
| Suivre un actif déjà saisi | *Suivre*, dans les réglages de sa page |
| Voir son graphique, créer une alerte ou ajouter une transaction | *Détails*, ou un appui sur sa ligne si l'écran est étroit |
| Arrêter | *Ne plus suivre*, dans les réglages de sa page ou, si l'écran est large, dans la liste : l'actif, ses cours, son association et ses alertes restent. Supprimer l'actif retire aussi le suivi. |

- **Aucun chiffre du portefeuille n'en tient compte**, et le choix du compte ne s'y applique pas. Pour saisir une transaction ou un revenu, les actifs seulement suivis sont proposés en dernier.
- **Ce qui est demandé** : les cours sont mis à jour avec les autres, aux mêmes sources. La première fois, un an d'historique est demandé, puis seulement les derniers jours. Les vérifications en arrière-plan ne demandent rien pour un actif suivi sans alerte active.
- La liste est sauvegardée, fusionnée et synchronisée. Les exports CSV et JSON ne la contiennent pas.

### Comparaison avec un indice

*Analyse* répond à la question : et si le même argent avait été placé dans un indice ? Choisissez-en un parmi vos [actifs suivis](#actifs-suivis), par exemple un ETF qui réplique le MSCI World et réinvestit ses dividendes (« capitalisant » ou « Acc »). Tant qu'aucun n'est choisi, rien n'est calculé ni demandé en plus. Le choix est gardé sur cet appareil.

- **Le calcul** : chaque achat et chaque vente sont refaits le même jour avec l'indice, pour le même montant hors frais ; une vente partielle vend la même part des deux côtés. La valeur, le gain net et le rendement suivent ensuite les [mêmes règles](#comment-lire-les-résultats), sur la période et pour le compte choisis. La période est la même que dans l'*Accueil* ; la répartition et le simulateur n'en dépendent pas.
- **Ce qui diffère entre les deux côtés** : vos positions comptent leurs frais, leurs dividendes et l'impôt retenu ; l'indice n'en a aucun. Un indice qui distribue ses dividendes est donc désavantagé.
- **Ce qui n'est comparé d'aucun côté** : espèces, biens et dettes, ventes à découvert et intérêts d'un compte. L'écran dit lesquels vous avez ; les chiffres peuvent alors différer de ceux de l'*Accueil*.
- **Un indice trop récent** : la comparaison commence le lendemain de son premier cours connu, et le dit.
- **Les cours demandés** : la première mise à jour après le choix demande ses cours depuis votre première transaction. Si les mises à jour automatiques sont désactivées, un bouton le propose.

La comparaison ne regarde que le passé et n'est pas un conseil en investissement.

### Dividendes et intérêts

Ils se saisissent avec [*Ajouter*](#rubriques-et-bouton-ajouter), *Un dividende ou des intérêts* : le montant brut et l'impôt retenu, en euros ou en dollars. Des intérêts peuvent être ceux d'un compte, sans actif.

Pour un actif associé à Yahoo Finance, l'application propose dans l'*Accueil* les dividendes des unités que vous déteniez la veille du détachement, y compris les anciens. **Aucun ne compte avant votre réponse.**

| Réponse | Effet |
|---|---|
| *Confirmer…* | Vous corrigez la date, le montant brut et l'impôt d'après le relevé de votre courtier. La date proposée est celle du détachement : la source ne donne pas celle du paiement. L'impôt est proposé au taux du dernier dividende du même actif dans le même compte, s'il y en a un. |
| *Tout confirmer* | Les montants bruts sont enregistrés **sans impôt**, à corriger ensuite un par un. Les dividendes sans doute déjà saisis à la main sont laissés de côté. |
| *Ignorer* | Le dividende n'est plus proposé. |

Si les unités étaient [vendues à découvert](#vente-à-découvert) ce jour-là, le dividende est proposé comme dû au prêteur, donc comme un coût.

Un dividende confirmé ne change plus tout seul et n'est plus proposé, même si vous le supprimez : saisissez-le alors à la main. Si un fractionnement de l'actif attend votre réponse, ses dividendes sont proposés après celle-ci.

### Espèces et patrimoine net

Dans *Comptes*, *Ajouter des espèces* est **facultatif** : sans solde connu, rien ne change.

| Entrée | Effet |
|---|---|
| Solde connu | Ce que le compte contient à la fin d'un jour, dans une devise. Le suivi commence là, et un nouveau solde connu remplace le solde calculé ; le formulaire montre la différence. L'argent des [ventes à découvert](#vente-à-découvert) en cours n'en fait pas partie. |
| Dépôt, retrait | S'ajoute au solde ou s'en retire. **Un dépôt seul ne démarre pas le suivi.** |
| Virement ou change | Crée un retrait et un dépôt d'un coup. Ils se modifient ensuite séparément. |

Après un solde connu, les ventes, revenus nets, achats et frais du compte modifient ce solde tout seuls, dès le lendemain. Un montant va au solde de sa devise. Si seule l'autre devise est suivie, il est converti au taux de son jour : l'application indique alors que c'est une estimation.

Le **patrimoine net** est la valeur des positions, plus les espèces et les [biens](#biens-et-dettes), moins les dettes, au dernier jour de la période. Il n'apparaît qu'avec un solde connu, un bien ou une dette, et ne change ni le gain net, ni le rendement, ni le capital investi. Son graphique est la mesure *Patrimoine net* : il monte d'un coup le jour du premier solde connu, car les espèces ne comptent pas avant. Celui d'un compte ne compte ni les biens ni les dettes. S'il manque un cours ou un taux, l'application dit lequel au lieu d'afficher un total incomplet.

### Biens et dettes

*Biens et dettes*, dans *Plus* sur téléphone, sert à ce qui n'a pas de cours de marché : logement, livret, véhicule, crédit. C'est **facultatif**, et seul le patrimoine net du portefeuille en tient compte.

| Pour | Faire |
|---|---|
| Ajouter | *Nouveau bien ou nouvelle dette*, puis le nom, le type et une première valeur, en euros ou en dollars. Pour une dette, saisissez le reste dû, en positif. |
| Mettre à jour | *Mettre à jour*, puis la nouvelle valeur. Elle compte à la fin de son jour et jusqu'à la suivante ; rien n'est estimé entre les deux. |
| Corriger une ancienne valeur | *Détails*, qui montre aussi le graphique de l'élément. |
| Indiquer une vente ou un remboursement | *Détails*, puis *Vendu ou clos…* ou *Remboursé…* : l'élément vaut zéro à partir de ce jour et reste dans les graphiques passés. |
| Supprimer | *Détails*, puis *Supprimer* : toutes ses valeurs sont supprimées, y compris des graphiques passés. |

Avant sa première valeur, un élément ne compte pas : le graphique du patrimoine net monte ou descend d'un coup ce jour-là. Une valeur de plus d'un an est signalée avec sa date. L'application ne calcule pas l'échéancier d'un crédit. Un livret déjà suivi dans les espèces d'un compte ne doit pas être ajouté ici : il compterait deux fois.

### Analyse des risques

*Analyse* compare sept mesures simples de votre portefeuille d'aujourd'hui à une limite. **Les limites de départ ont été choisies par un agent IA : ce n'est pas une norme.** *Limites et dépenses* les change, masque une mesure ou rétablit les valeurs de départ.

| Mesure | Ce qui est comparé | Limite de départ |
|---|---|---|
| Plus gros actif | Sa part des positions détenues. Un ETF compte pour un seul actif ; *Actifs écartés* permet de ne pas le retenir ici, mais il reste dans le total. | 25 % au plus |
| Plus gros compte | Sa part des positions et des espèces de tous les comptes, quel que soit le [compte affiché](#choisir-le-compte-affiché) | 60 % au plus |
| Autre devise | La part des positions dont le cours n'est pas dans la devise affichée | 60 % au plus |
| Cryptomonnaies | Leur part des positions | 10 % au plus |
| Frais sur 12 mois | Les frais des transactions, divisés par le capital investi moyen ; ni les frais courants d'un fonds, ni les frais d'emprunt | 1 % au plus |
| Réserve de sécurité | Les espèces des comptes dont un solde est connu, divisées par vos dépenses mensuelles. L'épargne saisie dans [Biens et dettes](#biens-et-dettes) ne compte pas. | 3 mois au moins |
| Ventes à découvert | Le coût de leur rachat, comparé à la valeur des positions détenues | 20 % au plus |

- **Exactement à la limite** : elle est respectée.
- **Non calculable** : s'il manque un cours, un solde ou vos dépenses, l'application dit pourquoi, et jamais que tout va bien.
- **Dépenses mensuelles** : le [simulateur FIRE](#indépendance-financière-fire) les multiplie par douze tant que ses propres dépenses par an sont vides.
- **Données** : ces réglages restent sur cet appareil, les dépenses séparément en euros et en dollars. Ils ne sont ni sauvegardés ni synchronisés, et rien n'est envoyé.

Ces mesures décrivent le portefeuille. Ce n'est **pas un conseil en investissement**.

### Indépendance financière (FIRE)

*Analyse* contient un simulateur : quand votre patrimoine pourrait-il payer vos dépenses, et combien pourriez-vous en retirer par mois aujourd'hui ? Le résultat change pendant la saisie.

| Entrée | Au départ |
|---|---|
| Patrimoine de départ | Le [patrimoine net](#espèces-et-patrimoine-net) entier : biens et épargne compris, moins toutes les dettes. Une case retire les biens, mais pas leurs dettes, et un montant saisi le remplace. Tout est supposé rapporter le rendement saisi, même le logement où vous vivez : le résultat peut alors être trop optimiste. S'il manque un cours ou un taux, l'application le dit et ne devine rien. |
| Épargne par mois, dépenses par an | Vides : rien n'est deviné. Une épargne négative est un retrait. Des dépenses vides deviennent douze fois les dépenses mensuelles de l'[analyse des risques](#analyse-des-risques), si vous les y avez saisies. |
| Taux de retrait, rendement et inflation par an | 4 %, 5 % et 2 % |

- **Calcul** : l'objectif est la dépense annuelle divisée par le taux de retrait. Chaque mois, le patrimoine grandit du rendement moins l'inflation, puis l'épargne s'ajoute, pendant cent ans au plus. Tout est en monnaie d'aujourd'hui. Un patrimoine négatif ne rapporte rien, et les intérêts des dettes ne sont pas comptés.
- **Trois courbes** : le rendement saisi, puis 2 points de moins et de plus. Un tableau donne les mêmes valeurs.
- **Tous les comptes** : le simulateur ne suit pas le [compte affiché](#choisir-le-compte-affiché), car les biens et les dettes n'appartiennent à aucun compte.
- **Données** : ce que vous saisissez reste dans les réglages de cet appareil, séparément en euros et en dollars. Ces entrées ne sont ni sauvegardées ni synchronisées, et rien n'est envoyé.

Un rendement constant n'existe pas, les impôts et les prélèvements sociaux ne sont pas comptés, et la règle des 4 % vient de données passées des États-Unis. C'est une estimation, **pas un conseil en investissement**.

### Alertes

*Alertes*, dans *Plus* sur téléphone, liste vos alertes avec leur valeur actuelle et leur état. *Créer une alerte*, sur la page d'un actif, en ajoute une pour lui.

| Alerte | Ce qui est comparé au seuil |
|---|---|
| Cours d'un actif, au moins ou au plus | Le dernier cours, dans la devise de l'actif |
| Variation du jour, hausse ou baisse d'au moins x % | Le dernier cours et celui du jour précédent qui en a un : le lundi, celui du vendredi |
| Gain depuis l'achat, gain ou perte d'au moins x % | Le dernier cours et le prix de revient moyen des unités détenues, tous comptes réunis, sans les frais. Pour une [vente à découvert](#vente-à-découvert), le prix de vente moyen ; la perte peut alors dépasser 100 % |
| Valeur du portefeuille, au moins ou au plus | La valeur de marché de toutes les positions, en comptant le gain latent des ventes à découvert, en euros ou en dollars, sans les espèces, les biens ni les dettes |

- **Quand elles sont vérifiées** : à l'ouverture de l'application, après chaque mise à jour des cours et après chaque modification ; sous Linux, aussi [environ toutes les heures](#fenêtre-ouverte-sous-linux) tant que la fenêtre reste ouverte. Elles peuvent aussi l'être [en arrière-plan](#alertes-en-arrière-plan) ; sous Linux, rien n'est vérifié quand l'application est fermée tant que vous ne l'avez pas activé. Une alerte atteinte s'affiche en haut de l'*Accueil* jusqu'à ce que vous la marquiez comme vue.
- **Une seule fois** : une alerte prévient quand sa condition devient vraie, puis se réarme dès qu'une vérification la trouve fausse. Elle prévient au plus une fois par jour, et une variation du jour au plus une fois par jour de cours.
- **Déjà vraie** : une alerte nouvelle, modifiée ou reprise après une pause ne prévient qu'après avoir été fausse une fois. Le formulaire le dit avant d'enregistrer.
- **Données insuffisantes** : s'il manque un cours ou un taux de change, si le dernier cours d'un actif concerné a plus d'une semaine, ou si un fractionnement attend votre réponse, l'alerte ne prévient pas et la liste dit pourquoi. Pour la valeur du portefeuille, un seul cours manquant ou ancien suffit.
- **Fractionnements** : le seuil d'un cours s'ajuste tout seul aux fractionnements qui suivent le dernier cours connu quand vous l'avez saisi.
- **Plusieurs appareils** : les alertes sont fusionnées et synchronisées comme le reste. Chaque appareil prévient de son côté, selon ses propres cours.

Les cours peuvent avoir du retard ou contenir des erreurs. Une alerte peut donc arriver tard ou jamais, et **n'est pas un conseil en investissement**.

### Alertes en arrière-plan

L'application peut vérifier les alertes environ toutes les heures quand elle est fermée, et vous prévenir par une notification.

- **Activer** : sous Android, l'application le propose à la création de la première alerte, puis Android demande d'autoriser les notifications. Si vous refusez, les alertes restent vérifiées quand l'application est ouverte. Le choix se change dans *Alertes* ou dans *Réglages > Alertes*. Sous Linux, c'est désactivé par défaut et s'active aux mêmes endroits.
- **Ce qui est contacté** : Yahoo Finance et CoinGecko, environ toutes les heures, pour les actifs surveillés par une alerte active. Une alerte sur la valeur du portefeuille demande les cours de tous les actifs détenus et, s'il le faut, le taux de change. Sans alerte active, il n'y a ni vérification ni demande.
- **Quand, sous Android** : le système choisit le moment. Il peut retarder une vérification, surtout avec l'économiseur de batterie ou si vous ouvrez rarement l'application, et il attend un réseau. Si l'utilisation de la batterie est *Restreinte* dans les réglages d'Android pour l'application, ou après un arrêt forcé, rien n'est vérifié. Depuis Android 12, le système met aussi en pause une application restée plusieurs mois sans être ouverte : ouvrez-la de temps en temps, ou désactivez cette pause dans ses réglages. Les vérifications reprennent après un redémarrage du téléphone.
- **Écran verrouillé** : si vous masquez le contenu sensible dans Android, la notification dit seulement qu'une alerte est atteinte. Sous Linux, c'est le bureau qui décide de ce qu'il affiche sur un écran verrouillé.
- **Désactiver** : *Réglages > Alertes > Vérifier les alertes en arrière-plan*. Désactiver la mise à jour des cours à l'ouverture les arrête aussi, sauf si vous les avez activées vous-même dans ce réglage.

**Sous Linux**, il faut une session gérée par systemd, comme sur la plupart des distributions ; sinon, les réglages disent que ce n'est pas possible. Un minuteur de votre session lance l'application sans fenêtre, puis elle s'arrête : rien ne reste en mémoire entre deux vérifications.

- **Quand** : seulement si votre session est ouverte, que l'ordinateur n'est pas en veille et que la fenêtre est fermée. [Une fenêtre ouverte](#fenêtre-ouverte-sous-linux) vérifie elle-même. Une vérification manquée pendant une veille se fait au réveil ; sans réseau à ce moment, les cours attendent la suivante.
- **Notification** : une par alerte, 20 au plus à la fois. Cliquer dessus n'ouvre pas l'application. Si le bureau n'affiche pas de notifications, l'alerte vous attend dans l'*Accueil*.
- **Ce qui est créé**, dans `~/.config/systemd/user/` : `io.github.robinkd.portfolio.alerts.service`, `io.github.robinkd.portfolio.alerts.timer` et un lien vers ce dernier dans `timers.target.wants/`. Pour Portfolio Dev, les noms commencent par `io.github.robinkd.portfolio.dev`. Le choix est noté dans `background.json`, à côté des données. Désactiver supprime ces fichiers.
- **Application déplacée, mise à jour ou supprimée** : ouvrez l'application une fois après avoir déplacé ou remplacé l'AppImage, et le minuteur suit. S'il ne trouve plus l'application, il se supprime lui-même à la vérification suivante. Sur un disque externe débranché à ce moment, les vérifications s'arrêtent donc aussi, sans message, jusqu'à la prochaine ouverture de l'application. Installée dans un profil Nix ou avec NixOS, elle est retrouvée après une mise à jour ; lancée avec `nix run`, elle ne l'est que jusqu'au prochain nettoyage de Nix.

Pour tout retirer à la main si l'application n'est plus là, ici pour Portfolio Dev (sans `.dev` pour la version stable) ; tant que le réglage est activé, elle recrée ces fichiers à son ouverture :

```bash
nom=io.github.robinkd.portfolio.dev.alerts
systemctl --user disable --now "$nom.timer"
rm ~/.config/systemd/user/"$nom".{service,timer}
systemctl --user daemon-reload
```

`systemctl --user list-timers` montre la prochaine vérification, et `journalctl --user -u "$nom"` les précédentes.

#### Fenêtre ouverte sous Linux

Tant que la fenêtre est ouverte, même réduite, l'application vérifie elle-même les alertes, environ une heure après la dernière mise à jour complète ou la dernière vérification.

- **Condition** : la mise à jour automatique des cours (*Réglages > Cours et taux de change*) ou les vérifications en arrière-plan sont activées. Si les deux sont désactivées, ou sans alerte active, rien n'est demandé.
- **Ce qui est contacté** : la même chose qu'en arrière-plan, seulement pour ce que vos alertes surveillent. *Dernière mise à jour* garde donc l'heure de la dernière mise à jour complète, et l'heure des *cours pour les alertes* s'affiche dessous.
- **Où l'alerte apparaît** : tout de suite dans l'*Accueil*, ou dès que la souris et le clavier sont au repos depuis 2 secondes si la page est tout en haut, sans toucher à un formulaire en cours. Si les vérifications en arrière-plan sont activées, une notification la signale aussi quand vous utilisez une autre fenêtre. Le système ne dit pas si la fenêtre est cachée ou si l'écran est verrouillé : une fenêtre visible à côté de celle que vous utilisez donne donc une notification, et une fenêtre restée active derrière un écran verrouillé peut ne pas en donner.
- **Après une veille** : une seule vérification, dans la minute qui suit le réveil. Sans réseau à ce moment, les cours attendent la suivante.
- **Plus tard** : pendant une mise à jour, une synchronisation, ou tant qu'un fichier à importer, à restaurer ou à fusionner est ouvert, la vérification attend la fin.

### Humeur du marché

Désactivée par défaut, elle s'affiche en haut d'*Analyse* si vous la choisissez dans *Réglages*.

| | |
|---|---|
| Actions : le VIX | Les mouvements que les prix des options prévoient pour les 30 prochains jours sur le S&P 500, les grandes entreprises américaines. La dernière clôture avec sa date, et sa place : par exemple « plus élevé que 80 % des 250 autres jours de bourse de l'année écoulée », arrondi vers le bas. Élevé veut dire nerveux, pas « vendre » ; bas veut dire calme, pas « acheter ». |
| Cryptomonnaies : Fear & Greed de CoinGecko | Une valeur de 0 à 100, avec sa date et sa classe, de « peur extrême » à « avidité extrême ». Ce sont les mots de la source, pas un conseil. L'historique est réservé à ses abonnés. |
| Lien vers le Fear & Greed de CNN | Ouvre la page dans votre navigateur, **hors de l'application**, qui n'affiche aucun de ses chiffres et ne contacte jamais ce site. |
| Demandes | En ouvrant *Analyse*, au plus toutes les 6 heures, et après la mise à jour des cours si elle est en cours ; seulement avec un bouton si les mises à jour automatiques sont désactivées. Jamais en arrière-plan. |
| Sans réseau | Les dernières valeurs obtenues depuis l'ouverture de l'application, s'il y en a. Si une source ne répond pas, l'autre reste affichée. |

Elle n'est ni enregistrée, ni sauvegardée, ni synchronisée, et ne change aucun chiffre du portefeuille. La démo en montre des exemples inventés.

### Répartition

*Analyse* montre de quoi le portefeuille est fait aujourd'hui, regroupé par actif, type, compte ou devise. Une liste donne la part et le montant de chaque groupe, du plus grand au plus petit ; au-delà de dix, les plus petits sont réunis dans *Autres*, et un bouton les affiche tous. Une ligne ouvre la page de l'actif, ou les transactions du compte, qui devient alors le [compte affiché](#choisir-le-compte-affiché) partout.

| | |
|---|---|
| Positions (par défaut) | La valeur de marché des unités détenues. |
| Patrimoine net | Aussi les espèces et les biens. |
| Sans part | Ventes à découvert, dettes et espèces négatives : elles sont indiquées à côté, et l'addition donne le total de l'*Accueil* au même jour. |
| Devise | Celle du cours, pas de ce qu'un fonds contient : un ETF monde coté en euros compte en euros. |
| Cours ou taux manquant | L'actif est nommé et laissé de côté ; le total et les parts sont alors incomplets. |
| Carte | La surface d'un rectangle est sa valeur, sa couleur le rendement depuis l'achat, avec son signe. Un toucher, la souris ou les flèches du clavier donnent le détail. Un groupe qui contient des espèces ou des biens n'a pas de rendement. |

Tout est calculé sur l'appareil : rien n'est demandé ni envoyé. Ceci n'est pas un conseil en investissement.

### Meilleurs et moins bons actifs

*Analyse* montre les cinq actifs qui ont le plus aidé et les cinq qui ont le plus pesé, par gain net ou par rendement. La période est commune avec l'*Accueil* et la comparaison avec un indice : la changer à un endroit la change partout.

| | |
|---|---|
| Une ligne par actif | Ses positions dans plusieurs comptes sont additionnées. Avec un [compte choisi](#choisir-le-compte-affiché), seules les siennes comptent. |
| Actifs comptés | Ceux détenus, vendus à découvert, achetés, vendus ou qui ont versé un revenu pendant la période, même s'ils sont vendus depuis. Un actif seulement suivi n'y est pas. |
| Moins de dix actifs | Les listes sont séparées à zéro : seuls des gains d'un côté, seules des pertes de l'autre. Un actif n'est jamais dans les deux. |
| Vente à découvert | Elle compte pour son gain ou sa perte, et l'actif porte une marque. |
| Sans rendement | Sans capital investi pendant la période, par exemple un dividende reçu après la vente, l'actif est nommé à part. |
| Cours ou taux manquant | L'actif est nommé à part avec la raison, et le gain net est dit incomplet. |
| Total | La somme des actifs et les intérêts des comptes donnent le gain net de l'*Accueil*. |

Tout est calculé sur l'appareil : rien n'est demandé ni envoyé. Ceci n'est pas un conseil en investissement.

### Mois de suite avec un achat

*Analyse* montre la série de mois en cours, la plus longue avec ses dates, et les douze derniers mois. Toucher un mois, ou utiliser les flèches du clavier, donne son montant. Ces chiffres vont jusqu'à aujourd'hui, quelle que soit la période choisie, et suivent le [compte affiché](#choisir-le-compte-affiché).

Un mois compte dès son premier achat, ou, avec un objectif, quand ses achats l'atteignent. Ils sont comptés sans les frais, au taux de change de leur jour ; ni les ventes à découvert ni leurs rachats ne comptent. Le mois en cours n'arrête jamais une série avant sa fin. L'objectif est propre à chaque devise affichée ; il reste sur l'appareil, et n'est ni sauvegardé ni synchronisé.

### Étiquettes et notes

Un actif, une transaction, un dividende ou un intérêt peut porter des étiquettes, et un compte ou un actif une note. Elles se saisissent dans leur formulaire et ne changent aucun chiffre.

Tapez le début d'un nom pour choisir une étiquette existante, sans vous soucier des accents ni des majuscules, ou un nom nouveau pour en créer une. Elle n'est créée qu'à l'enregistrement : annuler ne laisse rien. L'élément est enregistré d'abord ; si ses étiquettes ou sa note échouent ensuite, le formulaire reste ouvert et le dit, et réessayer ne crée pas de doublon.

La [répartition](#répartition) peut se faire par étiquette, dès qu'il en existe une. Un actif avec plusieurs étiquettes compte en entier dans chacune : le total des parts peut donc dépasser 100 %, et la carte n'est pas dessinée.

*Réglages*, *Étiquettes* renomme, réunit et supprime : chaque étiquette y dit combien d'actifs, de transactions et de revenus la portent. Réunir et supprimer demandent une confirmation.

| | |
|---|---|
| Nom | 60 caractères au plus, sans point-virgule. *Risque* et *risque* sont le même nom. |
| Limites | 1 000 étiquettes, 100 par élément ; 2 000 caractères par note. À la lecture d'un fichier, seul ce qui dépasse est laissé de côté. |
| Fusion et synchronisation | La modification la plus récente gagne. Une étiquette supprimée disparaît partout ; si un autre appareil venait d'y réunir une autre étiquette, celle-ci revient. Une note écrite sur un compte ou un actif supprimé de l'autre côté le fait revenir. |
| Même nom créé sur deux appareils | Les deux étiquettes restent. L'application le signale, et un bouton de *Réglages* les réunit après confirmation ; elle ne le fait jamais seule. |
| Export CSV et JSON | Avec les étiquettes qui servent : une étiquette que rien ne porte n'y est pas. **Sans les notes des comptes et des actifs** : seule une sauvegarde les contient. |
| Import | Seul un point-virgule sépare deux étiquettes : *Risque, long terme* en est une seule. Les colonnes d'étiquettes d'un fichier peuvent être laissées de côté. Un nouvel élément reçoit ses étiquettes ; un élément déjà présent garde les siennes. |

Une version de l'application qui ne connaît pas les étiquettes refuse la base de données, une sauvegarde, une synchronisation et un JSON qui en contient, sans rien changer. Elle lit un CSV en ignorant les étiquettes. Mettez donc à jour les deux appareils, après une sauvegarde, puis **ouvrez l'application une fois sur chacun** : d'ici là, les alertes en arrière-plan ne vérifient rien et ne préviennent pas.

### Choisir le compte affiché

Avec au moins deux comptes, l'*Accueil*, les transactions et l'analyse montrent **tous les comptes**, ou un seul. Le choix se fait dans *Comptes*, ou depuis les autres rubriques avec la bulle en haut à droite, qui porte le nom du compte affiché. Il est gardé sur cet appareil et n'est ni sauvegardé ni synchronisé. Si le compte choisi est supprimé, tous les comptes sont affichés.

| Avec un seul compte | |
|---|---|
| Accueil | Total, espèces, patrimoine net, graphique, positions, cours manquants et dividendes à confirmer de ce compte. Les chiffres sont ceux de sa ligne dans le tableau *Par compte*, qui n'apparaît qu'avec tous les comptes. |
| Analyse | Répartition de ce compte seul, sans le regroupement par compte, et comparaison de ses positions avec l'indice. Le simulateur FIRE part toujours de tous les comptes. |
| Biens et dettes | Ils n'appartiennent à aucun compte : ils ne comptent qu'avec tous les comptes. |
| Fractionnements à confirmer | Ceux des actifs du compte. Les unités et la réponse valent pour tous les comptes. |
| Alertes atteintes | Toujours affichées, quel que soit le compte. |
| Opérations | Calendrier et liste de ce compte. Une nouvelle opération le propose, sans l'imposer : si elle est enregistrée dans un autre compte, l'application dit lequel et propose de l'afficher. |

### Calendrier des transactions

*Opérations* s'ouvre sur un calendrier : le mois en cours, ou le dernier qui a des opérations. Un achat, une vente, un dividende et des intérêts y ont chacun leur marque. Les ventes à découvert, les rachats et leurs coûts ont les mêmes marques, creuses. Les opérations du jour choisi sont dessous, suivies d'*Ajouter ce jour-là*, qui en saisit une à cette date ; le bouton [*Ajouter*](#rubriques-et-bouton-ajouter) propose toujours aujourd'hui.

De chaque côté du mois et de l'année, une flèche simple change de mois, et celle qui a un point va au mois le plus proche qui a des opérations. *Liste*, à côté du titre, montre toutes les opérations à la suite ; ce choix est gardé sur l'appareil. La recherche et les autres filtres, derrière *Filtrer*, valent pour les deux.

Dans une fenêtre large, les opérations forment un tableau. Ailleurs, chacune tient en deux lignes : l'actif et le montant, puis le type, la date, le compte et la quantité × le prix ; les frais, la note et les étiquettes suivent s'il y en a. Le montant est sans les frais, et celui d'un dividende ou d'intérêts est brut. Touchez une opération pour la modifier ; *Supprimer* est en bas de son formulaire.

| Filtre | Ce qu'il garde |
|---|---|
| *Rechercher* | Les opérations dont l'actif, le symbole ou la note contient tous les mots, sans tenir compte des accents ni des majuscules |
| *Afficher* | Achats et ventes, dividendes et intérêts, ou un seul type |
| *Actif* | Celles de cet actif |
| *Étiquette* | Celles qui la portent, ou dont l'actif la porte ; avec plusieurs étiquettes, celles qui les ont toutes. Les espèces n'en ont pas et restent dans *Comptes* |

Ils s'ajoutent au compte affiché et ne changent aucun chiffre. Ceux qui sont actifs restent visibles avec le nombre d'opérations montrées, et *Enlever tous les filtres* les retire. Ils sont oubliés à la fermeture de l'application, et retirés quand une nouvelle opération est saisie, pour qu'elle se voie. Si une opération modifiée n'y correspond plus, la page le dit.

| Au clavier, dans le calendrier | Effet |
|---|---|
| Flèches | Jour ou semaine d'avant, d'après |
| Début, Fin | Premier, dernier jour de la semaine, dans ce mois |
| Page précédente, Page suivante | Même jour du mois d'avant, d'après ; avec Maj, de l'année |

### Changement bloqué par des ventes

Une vente ne peut pas dépasser la quantité détenue. Quand un achat est réduit, déplacé ou supprimé, ou un fractionnement corrigé, des ventes suivantes peuvent donc bloquer le changement. L'application les montre alors, chacune avec la quantité qu'il lui reste à vendre ce jour-là. Par exemple, pour 200 parts achetées puis vendues, un achat ramené à 20 propose une vente de 20.

| Cas | Ce qui se passe |
|---|---|
| Plusieurs ventes | Les premières restent entières tant que c'est possible. Une vente qui ne bloque pas n'est pas touchée. |
| Il ne reste rien à vendre | La vente est proposée à 0, et le texte dit qu'elle sera supprimée. |
| Une autre répartition est préférée | Chaque quantité peut être changée ; l'application vérifie à nouveau et dit ce qui dépasse encore. |
| *Tout enregistrer* | Le changement et les ventes sont enregistrés ensemble, ou rien ne l'est. |
| Le portefeuille a changé entre-temps, par exemple par une synchronisation | Rien n'est enregistré, et la nouvelle proposition s'affiche. |
| Une vente est saisie au-delà de la quantité détenue | Elle est refusée ; un bouton reprend la quantité détenue. |

Les dates, prix et frais ne changent pas : les frais sont à ajuster soi-même si besoin. Des rachats qui dépassent la quantité [vendue à découvert](#vente-à-découvert) sont proposés à corriger de la même façon.

### Vente à découvert

Vendre à découvert, c'est vendre des unités **empruntées à un courtier**, pour les racheter plus tard. On gagne si le cours baisse, on perd s'il monte. **Un cours peut monter sans limite : la perte peut dépasser le montant vendu.** L'application enregistre ces opérations, elle ne les conseille pas. Les CFD, les contrats à terme et l'effet de levier ne sont pas pris en charge.

| Pour | Faire |
|---|---|
| Vendre des unités empruntées | *Ajouter*, *Une vente à découvert* : quantité, prix et frais comme pour une vente |
| Les racheter | Type *Rachat à découvert*, ou *Détails* de la position, puis *Tout racheter* |
| Saisir ce que le courtier prélève | *Ajouter*, *Des frais d'emprunt ou un dividende dû*. Ce choix est possible après une première vente à découvert. |

- **Un compte détient un actif ou l'a vendu à découvert, jamais les deux.** Une vente au-delà de ce qui est détenu reste refusée, comme un rachat au-delà de ce qui est dû. Le message nomme l'opération qui convient. Deux comptes peuvent avoir chacun leur sens.
- **La position** porte la mention « à découvert » et indique les unités à racheter.
- **Dans une même journée**, les heures saisies ne changent pas l'ordre : l'application cherche un ordre possible, avec les achats et les ventes d'abord.

Les chiffres d'une vente à découvert, sur un exemple : 10 unités vendues 100 €, avec 5 € de frais, dans un compte qui avait 5 000 €.

| Chiffre | Définition | Si le cours est à 80 € | À 130 € |
|---|---|---|---|
| Vendu à découvert | Ce qu'ont rapporté les unités encore dues, au prix de vente moyen et sans les frais | 1 000 € | 1 000 € |
| Coût du rachat | Unités dues, au dernier cours | 800 € | 1 300 € |
| Gain latent | Vendu à découvert moins coût du rachat | +200 € | −300 € |
| Valeur de la position | Ce même gain latent, **jamais le coût entier du rachat en négatif** | 200 € | −300 € |
| Rendement depuis la vente | Gain latent divisé par le montant vendu à découvert | +20 % | −30 % |
| Gain net depuis le début | Gain latent et réalisé, moins les frais, les frais d'emprunt et les dividendes dus | +195 € | −305 € |
| Espèces du compte | Sans l'argent de la vente, que le courtier garde jusqu'au rachat ; seuls les frais se retirent | 4 995 € | 4 995 € |
| Patrimoine net | Espèces, plus la valeur de la position | 5 195 € | 4 695 € |

- **Capital investi** : une vente à découvert n'y compte pas. Le montant vendu à découvert est affiché à part.
- **Plusieurs positions** : le rendement depuis l'achat ou la vente est le gain latent total, divisé par le capital investi plus le montant vendu à découvert.
- **Gain réalisé d'un rachat** : prix de vente moyen des unités rachetées, moins leur prix de rachat. Par exemple, 4 unités vendues 100 € et rachetées 80 € rapportent 80 €.
- **Rendement d'une période** : même calcul que pour un achat. Le capital est le montant vendu à découvert, ou le coût du rachat au début de la période pour une vente plus ancienne. Dans l'exemple, avec le cours à 80 €, il est de 19,5 % depuis le début.
- **Frais d'emprunt et dividendes dus** : ils baissent le gain net et le rendement de la période, pas le gain latent ni le rendement depuis la vente. Ils sont saisis à la main, sauf un dividende signalé par la source, proposé à confirmer.
- **Solde d'espèces** : saisissez celui que montre votre courtier, **sans l'argent reçu des ventes à découvert en cours**. Le formulaire le rappelle s'il y en a une ce jour-là. Si votre courtier compte cet argent dans le solde, retirez-le. Un solde importé d'un fichier suit la même règle, sans rappel.
- **Au rachat**, l'argent gardé pour les unités rachetées s'ajoute aux espèces, au prix de vente moyen, et le coût et les frais se retirent. Tout racheter à 80 € sans frais donne 5 195 € d'espèces. Chaque montant va au solde de sa devise.
- **Effet du change sur les ventes à découvert** : la valeur de la position compte l'argent reçu au taux du jour de chaque vente, alors qu'il vaut aujourd'hui ce que donne le taux du jour. S'il y a une différence, le patrimoine net la montre sur cette ligne.
- **Sans solde d'espèces connu**, seul le gain latent compte dans le patrimoine net. Saisir un premier solde peut donc changer le total de plus que ce solde, du montant de cet effet du change.
- **Fractionnements et devises** : une vente à découvert suit les mêmes règles qu'un achat, avec le taux de change du jour de chaque vente.

### Prix proposé pour une transaction

Quand un actif est associé à une source, l'application propose le dernier cours connu au moment choisi, à l'heure de votre appareil. C'est une estimation à vérifier : le prix du relevé de votre courtier est le bon. Rien n'est enregistré avant votre validation, et un prix que vous avez saisi n'est remplacé que par le bouton *Proposer un prix*.

| Moment | Yahoo Finance | CoinGecko |
|---|---|---|
| Moins de 30 jours | À la minute | À l'heure (5 minutes pour les dernières 24 heures) |
| Moins de 60 jours | À 5 minutes | À l'heure |
| Moins d'un an | À l'heure | À l'heure |
| Moins de 2 ans | À l'heure | Aucun prix |
| Plus ancien | Clôture du jour, ou de la veille si la séance n'était pas finie | Aucun prix |

Sans heure, c'est la clôture du jour, ou le dernier cours si c'est aujourd'hui. Le prix est celui des unités de ce jour-là, même si un fractionnement a suivi. Dans l'autre devise, il est converti au taux du jour.

## Ce que fait déjà le moteur

- Plusieurs comptes et plusieurs actifs : actions, ETF, cryptomonnaies et autres
- Achats et ventes avec leur date, leur prix et leurs frais, chacun en euros ou en dollars ; un montant déjà dans la devise des résultats est repris tel quel, un autre est converti au taux de son jour
- Dividendes et intérêts, nets d'impôt, convertis au taux de leur jour
- Espèces par compte et par devise, biens et dettes, et patrimoine net de chaque jour
- Ventes à découvert et rachats, avec leurs frais d'emprunt et les dividendes dus au prêteur
- Fractionnements d'actions (splits)
- Performance par position, actif, compte ou portefeuille, sur la période choisie
- Graphiques d'évolution sur la même période : valeur et capital investi, gain net ou rendement, pour le portefeuille, un compte ou une position ; cours d'un actif avec ses achats et ses ventes. Chaque graphique existe aussi en tableau

### Comment lire les résultats

- **Capital investi** : coût d'achat des unités encore détenues, au coût moyen pondéré et sans les frais, quelle que soit la période choisie.
- **Gain latent** : valeur de marché moins capital investi, donc le gain depuis l'achat.
- **Rendement depuis l'achat** : gain latent divisé par le capital investi, quelle que soit la période choisie. Comme le gain latent, il ne compte ni les frais, ni les ventes, ni les dividendes et intérêts.
- **Gain réalisé** : ventes de la période moins le coût d'achat des unités vendues.
- **Gain net** : gain de la période seulement, frais déduits, avec les dividendes et intérêts nets d'impôt reçus pendant la période. Les unités déjà détenues comptent à partir de leur valeur au début de la période.
- **Rendement sur 1 an, depuis le 1er janvier…** : gain net divisé par le capital moyen des jours où une position était ouverte. Ce capital part lui aussi de la valeur au début de la période. **Il porte le nom de la période et n'est pas le rendement depuis l'achat**, même sur tout l'historique : il compte aussi les frais, les ventes et les revenus, et le capital y est une moyenne.
- **En euros ou en dollars** : tout est converti dans la devise affichée, chaque achat au taux de son jour et la valeur au taux du dernier jour. Un même placement a donc deux rendements différents en euros et en dollars. Dans tous les chiffres d'un actif de l'autre devise, le gain latent est séparé en deux montants : la variation de l'actif dans sa devise, convertie au taux du dernier jour, et l'effet du taux de change, qui est le reste.
- **Taux de change ancien** : si le taux utilisé pour un achat, un revenu ou la fin de la période date de plus d'une semaine avant ce jour, comme pour un cours, le résultat le signale.
- **Graphiques** : chaque point donne les chiffres de la période allant de son premier jour à ce jour-là, donc le dernier point est égal à l'*Accueil*. Une longue période montre au plus 400 jours, à intervalles réguliers ; le zoom en montre davantage. Un jour sans cours ou sans taux de change reprend le dernier connu, comme l'*Accueil* ; s'il n'en existe aucun avant, le graphique laisse un trou, jamais une estimation.
- **Jours sans cours récent** : quand le dernier cours connu date de plus d'une semaine, le graphique d'un seul actif laisse un trou, et seul le capital investi reste tracé. Celui du portefeuille, d'un compte ou du patrimoine continue en pointillés et nomme les actifs concernés. Les week-ends et les jours fériés ne sont pas concernés. Les chiffres de l'*Accueil* utilisent toujours le dernier cours connu, et le signalent s'il est ancien à la fin ou au début de la période.

Les gains réalisé et latent, moins les frais, plus les dividendes et intérêts nets, ne donnent donc le gain net que si la période commence avant le premier achat. Convertir un ancien achat demande le taux de change de sa date : s'il manque, l'application propose de le saisir.

## Données et vie privée

- Les données sont dans un fichier SQLite local, **non chiffré**, que seul votre utilisateur peut lire : protégez l'accès à votre appareil.
- Avec un appareil associé, la clé qui l'authentifie est dans le fichier `devices.json`, à côté des données, avec la même protection.
- Sur Internet, l'application ne contacte que Yahoo Finance et CoinGecko. Ils reçoivent le texte de vos recherches, les symboles des actifs associés, les dates et heures demandées et votre adresse IP, jamais les quantités, les montants, les comptes ni les notes. Une [vérification des alertes en arrière-plan](#alertes-en-arrière-plan) les contacte environ toutes les heures, seulement si vous l'avez activée. Sous Linux, [une fenêtre qui reste ouverte](#fenêtre-ouverte-sous-linux) le fait aussi, pour vos alertes actives, sauf si vous désactivez à la fois la mise à jour automatique et ces vérifications. Les mises à jour à l'ouverture et ces vérifications se désactivent dans *Réglages* : seuls la recherche, l'association d'un actif, le suivi d'une cotation trouvée et les boutons de mise à jour, de proposition d'un prix et de retour au cours automatique contactent alors ces services. Sinon, une nouvelle transaction demande aussi le prix de l'actif au moment choisi, et un changement de la devise affichée demande les taux de change et le choix d'un [indice à comparer](#comparaison-avec-un-indice) ses cours, dont la date de début révèle à peu près celle de votre première transaction. Si vous affichez l'[humeur du marché](#humeur-du-marché), *Analyse* demande aussi l'indice VIX à Yahoo Finance et l'indice Fear & Greed à CoinGecko, avec des demandes identiques pour tout le monde ; son lien vers CNN ouvre votre navigateur, et ce site reçoit alors ce que reçoit tout site que vous visitez. Le mode démo n'en contacte aucun.

## Développement

Il faut [rustup](https://rustup.rs) et [Node.js](https://nodejs.org) ; leurs versions sont fixées par `rust-toolchain.toml` et `.nvmrc`. Tauri a aussi besoin de paquets système, par exemple sur Ubuntu :

```bash
sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev
```

Lancer l'application, puis les tests :

```bash
npm --prefix ui ci
npm --prefix ui run tauri dev
cargo test --workspace --locked
npm --prefix ui test
```

Avec Nix, `nix develop` fournit tous ces outils, et `nix flake check` construit l'application, lance les tests du moteur et vérifie qu'elle affiche son interface.

Pour essayer l'application avec des données fictives, sans toucher aux vôtres :

```bash
npm --prefix ui run tauri build
./target/release/portfolio --demo
```

Pour construire l'AppImage, dans `target/release/bundle/appimage/` :

```bash
npm --prefix ui run tauri build -- --bundles appimage
```

Une AppImage demande une version de glibc au moins aussi récente que celle du système qui l'a construite.

Les décisions, les règles et toutes les commandes sont dans [`AGENTS.md`](AGENTS.md).

### Application Android

Il faut un JDK 21 et le SDK Android avec `platforms;android-37.0`, `build-tools;37.0.0` et `ndk;29.0.14206865` ; `ANDROID_HOME` désigne le SDK et `NDK_HOME` ce NDK. L'APK obtenu n'est pas signé, donc pas installable tel quel :

```bash
rustup target add aarch64-linux-android
npm --prefix ui run tauri android build -- --apk --target aarch64 --config crates/app/tauri.dev-android.conf.json
```

### Clé de signature Android

Android n'accepte une mise à jour que si elle est signée avec la même clé que la version installée. Le propriétaire du dépôt a créé la sienne, une seule fois, sur son ordinateur ; sans elle, les pre-releases n'auraient pas d'APK :

```bash
keytool -genkeypair -keystore portfolio.jks -storetype PKCS12 -alias portfolio \
  -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Portfolio"
```

`keytool` fait partie de Java (avec Nix : `nix shell nixpkgs#jdk21_headless`) et demande un mot de passe à choisir. Ajoutez ensuite les quatre secrets avec [`gh`](https://cli.github.com), qui demande chaque valeur sans l'afficher :

```bash
base64 -w0 portfolio.jks | gh secret set ANDROID_KEYSTORE_BASE64 --repo RobinKD/portfolio
gh secret set ANDROID_KEYSTORE_PASSWORD --repo RobinKD/portfolio
gh secret set ANDROID_KEY_ALIAS --repo RobinKD/portfolio
gh secret set ANDROID_KEY_PASSWORD --repo RobinKD/portfolio
```

L'alias est `portfolio`, et les deux mots de passe sont le même. Sans `gh`, les secrets s'ajoutent sur GitHub dans *Settings > Secrets and variables > Actions*.

> [!CAUTION]
> Gardez une copie de `portfolio.jks` et de son mot de passe en lieu sûr, hors du dépôt. Sans eux, il faudrait désinstaller l'application, et perdre ses données, pour installer une version suivante. Ne les partagez jamais : ils permettent de publier une fausse mise à jour.

## Avertissement

Ce logiciel est fourni sans garantie. Il ne donne aucun conseil en investissement et ne remplace pas les relevés de votre courtier, notamment pour les impôts.
