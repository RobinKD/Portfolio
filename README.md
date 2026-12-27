# Portfolio

Un suivi de portefeuille personnel pour **Linux** et **Android**, sans serveur ni compte à créer. Vos données restent sur vos appareils.

Le projet s'inspire des fonctions de [Ghostfolio](https://github.com/ghostfolio/ghostfolio), sans reprendre son code et sans lien avec ses auteurs.

> [!WARNING]
> **Les pre-releases sont utilisées à vos risques et périls.**
> Elles sont créées automatiquement à chaque envoi sur la branche de développement, sans vérification manuelle. Elles peuvent contenir des erreurs de calcul, ne pas démarrer ou rendre vos données illisibles. Sauvegardez vos données avant chaque mise à jour et ne vous fiez pas à une pre-release pour une décision financière.

## État du projet

Le projet est en développement. **Il n'y a pas encore d'application à installer**, ni de pre-release publiée.

| Étape | Contenu | État |
|---|---|---|
| M1.1 | Calcul de performance et stockage | Terminé |
| M1.2 | Application Linux, en français et en anglais, thème clair ou sombre | En cours |
| M1.3 | Installation : `flake.nix`, AppImage, premier APK, pre-releases automatiques | Prévu |
| M2 | Cours automatiques, graphiques, dividendes, espèces, actifs manuels et dettes, import et export | Prévu |
| M3 | Application Android complète, synchronisation chiffrée par wifi | Prévu |
| M4 | Alertes et liste de suivi | Prévu |
| M5 | Répartition, comparaison avec un indice, analyse des risques, simulateur FIRE | Prévu |

## Ce que fait déjà le moteur

- Plusieurs comptes et plusieurs actifs : actions, ETF, cryptomonnaies et autres
- Achats et ventes avec leur date, leur prix et leurs frais, en euros ou en dollars
- Fractionnements d'actions (splits)
- Performance par position, actif, compte ou portefeuille, sur la période choisie

Le rendement est le gain net divisé par le capital investi en moyenne pendant les jours où une position était ouverte. Le prix de revient est le coût moyen pondéré.

## Données et vie privée

- Les données sont dans un fichier SQLite local, **non chiffré** : protégez l'accès à votre appareil.
- L'application n'envoie rien aujourd'hui. À partir de M2, elle interrogera Yahoo Finance et CoinGecko pour les cours : ces services verront quels actifs sont demandés, mais ni les quantités ni les montants.

## Développement

Il faut [rustup](https://rustup.rs) ; la version de Rust est fixée par `rust-toolchain.toml`.

```bash
cargo test --workspace --locked
```

Les décisions, les règles et toutes les commandes sont dans [`AGENTS.md`](AGENTS.md).

## Avertissement

Ce logiciel est fourni sans garantie. Il ne donne aucun conseil en investissement et ne remplace pas les relevés de votre courtier, notamment pour les impôts.
