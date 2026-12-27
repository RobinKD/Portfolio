# Portfolio

Un suivi de portefeuille personnel pour **Linux** et **Android**, sans serveur ni compte à créer. Vos données restent sur vos appareils.

Le projet s'inspire des fonctions de [Ghostfolio](https://github.com/ghostfolio/ghostfolio), sans reprendre son code et sans lien avec ses auteurs.

> [!WARNING]
> **Les pre-releases sont utilisées à vos risques et périls.**
> Elles sont créées automatiquement à chaque envoi sur la branche de développement, sans vérification manuelle. Elles peuvent contenir des erreurs de calcul, ne pas démarrer ou rendre vos données illisibles. Sauvegardez vos données avant chaque mise à jour et ne vous fiez pas à une pre-release pour une décision financière.

## État du projet

Le projet est en développement. **Il n'y a pas encore d'application à installer**, ni de pre-release publiée. L'application Linux peut être lancée depuis les sources (voir [Développement](#développement)).

| Étape | Contenu | État |
|---|---|---|
| M1.1 | Calcul de performance et stockage | Terminé |
| M1.2 | Application Linux, en français et en anglais, thème clair ou sombre | Terminé |
| M1.3 | Installation : `flake.nix`, AppImage, premier APK, pre-releases automatiques | Prévu |
| M2 | Cours automatiques, graphiques, dividendes, espèces, actifs manuels et dettes, import et export | Prévu |
| M3 | Application Android complète, synchronisation chiffrée par wifi | Prévu |
| M4 | Alertes et liste de suivi | Prévu |
| M5 | Répartition, comparaison avec un indice, analyse des risques, simulateur FIRE | Prévu |

## Installation

### Linux avec Nix

Le fichier `flake.nix` construit l'application depuis les sources, pour x86_64 et aarch64. La première construction prend plusieurs minutes. Pour essayer l'application avec des données fictives, puis l'installer :

```bash
nix run "github:RobinKD/portfolio?ref=agent/dev" -- --demo
nix profile add "github:RobinKD/portfolio?ref=agent/dev"
```

Si les flakes ne sont pas activés, ajoutez `--extra-experimental-features "nix-command flakes"` après `nix`.

> [!WARNING]
> La branche `agent/dev` est la version en développement : le même avertissement que pour les pre-releases s'applique.

## Ce que fait déjà l'application

- Saisie des comptes, des actifs, des transactions, des fractionnements, des cours et des taux de change
- Vue d'ensemble du portefeuille, des comptes et des positions, en euros ou en dollars, sur la période choisie
- Signalement des cours et des taux manquants, avec leur date
- Mode démo sur des données fictives
- Français et anglais, thème clair ou sombre, au choix ou selon le système

## Ce que fait déjà le moteur

- Plusieurs comptes et plusieurs actifs : actions, ETF, cryptomonnaies et autres
- Achats et ventes avec leur date, leur prix et leurs frais, en euros ou en dollars
- Fractionnements d'actions (splits)
- Performance par position, actif, compte ou portefeuille, sur la période choisie

### Comment lire les résultats

- **Capital investi** : coût d'achat des unités encore détenues, au coût moyen pondéré et sans les frais, quelle que soit la période choisie.
- **Gain latent** : valeur de marché moins capital investi, donc le gain depuis l'achat.
- **Gain réalisé** : ventes de la période moins le coût d'achat des unités vendues.
- **Gain net** : gain de la période seulement, frais déduits. Les unités déjà détenues comptent à partir de leur valeur au début de la période.
- **Rendement** : gain net divisé par le capital moyen des jours où une position était ouverte. Ce capital part lui aussi de la valeur au début de la période.

Les gains réalisé et latent, moins les frais, ne donnent donc le gain net que si la période commence avant le premier achat. Convertir un ancien achat demande le taux de change de sa date : s'il manque, l'application propose de le saisir.

## Données et vie privée

- Les données sont dans un fichier SQLite local, **non chiffré**, que seul votre utilisateur peut lire : protégez l'accès à votre appareil.
- L'application n'envoie rien aujourd'hui. À partir de M2, elle interrogera Yahoo Finance et CoinGecko pour les cours : ces services verront quels actifs sont demandés, mais ni les quantités ni les montants.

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

## Avertissement

Ce logiciel est fourni sans garantie. Il ne donne aucun conseil en investissement et ne remplace pas les relevés de votre courtier, notamment pour les impôts.
