# Primi passi

## Scarica l’applicazione desktop

La [pagina dei download](/it/download) elenca i file dell’ultima versione, con il tuo sistema in primo piano.

La versione per macOS non è ancora firmata né notarizzata, quindi macOS ne blocca il primo avvio: fai clic destro su Pairdraw in Applicazioni e scegli **Apri**, oppure consentilo in **Impostazioni di Sistema → Privacy e sicurezza**. Ogni versione include un file `SHA256SUMS` per verificare i download.

La voce **Informazioni su Pairdraw**, nel menu dell’applicazione su macOS, mostra la versione installata. Installa una versione più recente dalla pagina dei download.

## Requisiti di sistema {#system-requirements}

| Piattaforma | Requisito                      |
| ----------- | ------------------------------ |
| macOS       | macOS 13 Ventura o successivo  |

## Compilazione dal codice sorgente {#building-from-source}

### Requisiti

- [Bun](https://bun.sh/) (package manager e runtime)
- [Rust](https://rustup.rs/) (solo per l’applicazione desktop)

## Installazione

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Server di sviluppo

```sh
bun run dev
```

Apre l’editor web, dal cui codice nasce il Vue SDK, all’indirizzo `http://localhost:1420`.

## Script disponibili

| Comando                         | Descrizione                                                              |
| ------------------------------- | ------------------------------------------------------------------------ |
| `bun run dev`                   | Server di sviluppo con HMR                                               |
| `bun run build`                 | Build di produzione                                                      |
| `bun run check`                 | Lint (oxlint) e controllo dei tipi (TypeScript 7)                        |
| `bun run test`                  | Regressione visiva E2E (Playwright)                                      |
| `bun run test:update`           | Rigenera gli screenshot di riferimento                                   |
| `bun run test:unit`             | Unit test (bun:test)                                                     |
| `bun run docs:dev`              | Server di sviluppo della documentazione                                  |
| `bun run docs:build`            | Compila la documentazione in locale (build rapida di verifica)           |
| `bun run docs:build:production` | Compila la documentazione pubblicabile, compresi i file per gli LLM     |

## Applicazione desktop

L’applicazione desktop è scritta in Rust, con un’interfaccia Slint e disegno nativo con Skia; il sorgente è in `rust/`. Si compila a partire da un checkout di rust-skia in `rust/target/skia-src`, che un clone appena creato non ha.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Test
bun run generate:icons --target desktop                        # Icone dell’app, serve una volta
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

L’ultimo comando inserisce un programma compilato in **Pairdraw Native.app** dentro `<folder>`, con una firma ad hoc.
