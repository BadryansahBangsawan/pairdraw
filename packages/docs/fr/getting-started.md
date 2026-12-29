# Premiers pas

## Application de bureau {#download-desktop-app}

La [page de téléchargement](/fr/download) liste les fichiers de la dernière version, avec votre propre système en tête.

La version macOS n’est pas encore signée ni notarisée, donc macOS bloque son premier lancement : faites un clic droit sur Pairdraw dans Applications et choisissez **Ouvrir**, ou autorisez-le dans **Réglages Système → Confidentialité et sécurité**. Chaque version fournit un fichier `SHA256SUMS` pour vérifier les téléchargements.

L’élément **À propos de Pairdraw**, dans le menu de l’application sous macOS, affiche la version installée. Installez une version plus récente depuis la page de téléchargement.

## Configuration requise {#system-requirements}

| Plateforme | Configuration requise               |
| ---------- | ----------------------------------- |
| macOS      | macOS 13 Ventura ou version ultérieure |

## Compiler le code source {#building-from-source}

### Prérequis

- [Bun](https://bun.sh/) (gestionnaire de paquets et runtime)
- [Rust](https://rustup.rs/) (uniquement pour l’application de bureau)

## Installation

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Serveur de développement

```sh
bun run dev
```

Ouvre l’éditeur web, dont le code sert au SDK Vue, à l’adresse `http://localhost:1420`.

## Commandes disponibles

| Commande                        | Rôle                                                                                        |
| ------------------------------- | ------------------------------------------------------------------------------------------- |
| `bun run dev`                   | Serveur de développement avec HMR                                                           |
| `bun run build`                 | Version de production                                                                       |
| `bun run check`                 | Lint (oxlint) et vérification des types (TypeScript 7)                                      |
| `bun run test`                  | Tests E2E de régression visuelle (Playwright)                                               |
| `bun run test:update`           | Régénérer les captures de référence                                                         |
| `bun run test:unit`             | Tests unitaires (bun:test)                                                                  |
| `bun run docs:dev`              | Serveur de développement de la documentation                                                |
| `bun run docs:build`            | Générer la documentation en local (génération rapide pour validation)                       |
| `bun run docs:build:production` | Générer la documentation à publier, y compris les fichiers destinés aux LLM                  |

## L’application de bureau

L’application de bureau est écrite en Rust, avec une interface Slint et un dessin natif avec Skia ; ses sources sont dans `rust/`. Elle se compile à partir d’une copie de rust-skia placée dans `rust/target/skia-src`, qu’un clone tout neuf ne contient pas.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # Icônes de l’app, à faire une fois
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

La dernière commande place un programme compilé dans **Pairdraw Native.app**, dans `<folder>`, avec une signature ad hoc.
