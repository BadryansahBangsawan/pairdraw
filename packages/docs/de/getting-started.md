# Erste Schritte

## Desktop-Anwendung herunterladen

Die [Download-Seite](/de/download) listet die Dateien der neuesten Version, Ihr eigenes System zuerst.

| System | Prozessor | Dateien |
| --- | --- | --- |
| macOS | Apple silicon, Intel | `.dmg`, `.zip` |
| Windows | x64, ARM64 | `-setup.exe`, `.msi` |
| Linux | x64, ARM64 | `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |

Jede Version enthält eine Datei `SHA256SUMS`, mit der Sie Downloads prüfen können.

Die macOS-Version ist noch nicht signiert oder notarisiert, daher blockiert macOS den ersten Start. Öffnen Sie Pairdraw einmal und wählen Sie dann unter **Systemeinstellungen → Datenschutz & Sicherheit** die Option **Trotzdem öffnen**; unter macOS 13 und 14 genügt auch ein Rechtsklick auf Pairdraw in „Programme“ und **Öffnen**. Die Windows-Installationsdateien sind ebenfalls nicht signiert: Wenn SmartScreen warnt, wählen Sie **Weitere Informationen** und dann **Trotzdem ausführen**.

Der Eintrag **About**, unter macOS im Anwendungsmenü, zeigt die installierte Version. **Nach Updates suchen …**, im selben Menü und unter Windows und Linux in **Hilfe**, installiert eine neuere Version. Eine aus dem `.tar.gz` entpackte Kopie kann sich nicht selbst ersetzen und öffnet stattdessen die Versionsseite.

Nach einem Update von 0.22.5 übernimmt der erste Start Ihre Einstellungen, zuletzt verwendeten Dateien, Entwürfe, Wiederherstellungskopien und Komponentenbibliotheken. KI-Chats, Skills und offene Tabs bleiben zurück, ebenso Schlüssel, die nicht im Schlüsselbund des Systems liegen. Die früheren Daten werden nur gelesen, nie geändert.

## Systemvoraussetzungen {#system-requirements}

| Plattform | Voraussetzung |
| --- | --- |
| macOS | macOS 13 Ventura oder neuer |
| Windows | Windows 10 oder neuer |
| Linux | Ubuntu 22.04 oder eine ähnlich neue Distribution (glibc 2.35), WebKitGTK 2.38 oder neuer (API 4.1) |

- Die Pakete `.deb` und `.rpm` installieren WebKitGTK und GTK mit. WebKitGTK zeigt die Seiten des eingebauten Browsers, und ohne es startet die App nicht.
- Unter Linux braucht die Arbeitsfläche einen Vulkan- oder OpenGL-Treiber. Die Dialoge zum Öffnen und Speichern kommen vom XDG-Portal Ihres Desktops oder, ohne Portal, von `zenity`. In den Einstellungen eingegebene Schlüssel bewahrt GNOME Keyring oder KWallet auf.
- Unter Windows nutzen der eingebaute Browser und der Import von Webseiten WebView2; Windows 11 hat es, und die Installationsprogramme ergänzen es, wo es fehlt.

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
