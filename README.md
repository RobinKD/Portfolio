# Portfolio

Suivi de portefeuille personnel pour Linux et Android : plusieurs comptes et actifs, calcul de performance, synchronisation par wifi et alertes. Les données restent sur tes appareils.

**État :** en développement. Seul le moteur de calcul et de stockage est en cours d'écriture ; il n'y a pas encore d'application à installer. Les étapes prévues sont dans `AGENTS.md`.

## Développement

Il faut [rustup](https://rustup.rs) ; la version de Rust est fixée par `rust-toolchain.toml`.

```bash
cargo test --workspace --locked
```
