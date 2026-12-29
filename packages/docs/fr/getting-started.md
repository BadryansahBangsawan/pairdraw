# Premiers pas

## Application de bureau {#download-desktop-app}

La [page de téléchargement](/fr/download) liste les fichiers de la dernière version, avec votre propre système en tête.

| Système | Processeur | Fichiers |
| --- | --- | --- |
| macOS | Apple silicon, Intel | `.dmg`, `.zip` |
| Windows | x64, ARM64 | `-setup.exe`, `.msi` |
| Linux | x64, ARM64 | `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |

Chaque version fournit un fichier `SHA256SUMS` pour vérifier les téléchargements.

La version macOS n’est pas encore signée ni notarisée, donc macOS bloque son premier lancement. Ouvrez Pairdraw une fois, puis choisissez **Ouvrir quand même** dans **Réglages Système → Confidentialité et sécurité** ; sur macOS 13 et 14, un clic droit sur Pairdraw dans Applications puis **Ouvrir** fait de même. Les programmes d’installation Windows ne sont pas signés non plus : quand SmartScreen avertit, choisissez **Informations complémentaires**, puis **Exécuter quand même**.

L’élément **À propos de Pairdraw**, dans le menu de l’application sous macOS, affiche la version installée. **Rechercher les mises à jour…**, dans le même menu et dans **Aide** sous Windows et Linux, installe une version plus récente. Une copie extraite du `.tar.gz` ne peut pas se remplacer elle-même et ouvre à la place la page de la version.

Après une mise à jour depuis la 0.22.5, le premier démarrage reprend vos réglages, fichiers récents, brouillons, copies de récupération et bibliothèques de composants. Les conversations avec l’IA, les skills et les onglets ouverts restent en arrière, tout comme les clés conservées hors du trousseau du système. Les anciennes données sont seulement lues, jamais modifiées.

## Configuration requise {#system-requirements}

| Plateforme | Configuration requise |
| --- | --- |
| macOS | macOS 13 Ventura ou version ultérieure |
| Windows | Windows 10 ou version ultérieure |
| Linux | Ubuntu 22.04 ou une distribution aussi récente (glibc 2.35), WebKitGTK 2.38 ou ultérieur (API 4.1) |

- Les paquets `.deb` et `.rpm` installent WebKitGTK et GTK avec eux. WebKitGTK affiche les pages du navigateur intégré, et sans lui l’application ne démarre pas.
- Sous Linux, le canevas a besoin d’un pilote Vulkan ou OpenGL. Les boîtes d’ouverture et d’enregistrement viennent du portail XDG de votre bureau ou, sans portail, de `zenity`. Les clés saisies dans les réglages sont conservées par GNOME Keyring ou KWallet.
- Sous Windows, le navigateur intégré et l’import de pages web utilisent WebView2, que Windows 11 possède et que les programmes d’installation ajoutent là où il manque.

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
