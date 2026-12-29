# Erste Schritte

## Desktop-Anwendung herunterladen

Die [Download-Seite](/de/download) listet die Dateien der neuesten Version, Ihr eigenes System zuerst.

Die macOS-Version ist noch nicht signiert oder notarisiert, daher blockiert macOS den ersten Start: Klicken Sie in „Programme“ mit der rechten Maustaste auf Pairdraw und wählen Sie **Öffnen**, oder erlauben Sie es unter **Systemeinstellungen → Datenschutz & Sicherheit**. Jede Version enthält eine Datei `SHA256SUMS`, mit der Sie Downloads prüfen können.

Der Eintrag **About**, unter macOS im Anwendungsmenü, zeigt die installierte Version. Eine neuere Version installieren Sie über die Download-Seite.

## Systemvoraussetzungen {#system-requirements}

| Plattform | Voraussetzung                |
| --------- | ---------------------------- |
| macOS     | macOS 13 Ventura oder neuer  |

## Aus dem Quellcode erstellen {#building-from-source}

### Voraussetzungen

- [Bun](https://bun.sh/) (Package Manager und Runtime)
- [Rust](https://rustup.rs/) (nur für die Desktop-Anwendung)

## Installation

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Entwicklungsserver

```sh
bun run dev
```

Der webbasierte Editor, auf dessen Code das Vue SDK aufbaut, ist anschließend unter `http://localhost:1420` erreichbar.

## Verfügbare Befehle

| Befehl                          | Zweck                                                                                   |
| ------------------------------- | --------------------------------------------------------------------------------------- |
| `bun run dev`                   | Entwicklungsserver mit HMR starten                                                      |
| `bun run build`                 | Produktionsversion erstellen                                                            |
| `bun run check`                 | Lint (oxlint) und Typprüfung (TypeScript 7) ausführen                                   |
| `bun run test`                  | Visuelle E2E-Regressionstests (Playwright) ausführen                                    |
| `bun run test:update`           | Referenz-Screenshots neu erzeugen                                                       |
| `bun run test:unit`             | Unit-Tests (bun:test) ausführen                                                         |
| `bun run docs:dev`              | Entwicklungsserver der Dokumentation starten                                            |
| `bun run docs:build`            | Dokumentation lokal erstellen (schneller Prüflauf)                                      |
| `bun run docs:build:production` | Vollständige veröffentlichungsfähige Dokumentation einschließlich LLM-Dateien erstellen |

## Desktop-Anwendung

Die Desktop-Anwendung ist in Rust geschrieben, mit einer Slint-Oberfläche und nativem Skia-Rendering; ihr Quellcode liegt in `rust/`. Sie wird gegen einen rust-skia-Checkout in `rust/target/skia-src` gebaut, den ein frischer Klon nicht enthält.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # App-Symbole, einmalig nötig
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

Der letzte Befehl legt ein gebautes Programm mit Ad-hoc-Signatur als **Pairdraw Native.app** in `<folder>` ab.
