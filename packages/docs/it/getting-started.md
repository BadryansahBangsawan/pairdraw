# Primi passi

## Scarica l’applicazione desktop

La [pagina dei download](/it/download) elenca i file dell’ultima versione, con il tuo sistema in primo piano.

| Sistema | Processore | File |
| --- | --- | --- |
| macOS | Apple silicon, Intel | `.dmg`, `.zip` |
| Windows | x64, ARM64 | `-setup.exe`, `.msi` |
| Linux | x64, ARM64 | `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |

Ogni versione include un file `SHA256SUMS` per verificare i download.

La versione per macOS non è ancora firmata né notarizzata, quindi macOS ne blocca il primo avvio. Apri Pairdraw una volta, poi scegli **Apri comunque** in **Impostazioni di Sistema → Privacy e sicurezza**; su macOS 13 e 14 basta anche fare clic destro su Pairdraw in Applicazioni e scegliere **Apri**. Anche gli installer per Windows non sono firmati: quando SmartScreen avvisa, scegli **Ulteriori informazioni** e poi **Esegui comunque**.

La voce **Informazioni su Pairdraw**, nel menu dell’applicazione su macOS, mostra la versione installata. **Verifica aggiornamenti…**, nello stesso menu e in **Aiuto** su Windows e Linux, installa una versione più recente. Una copia estratta dal `.tar.gz` non può sostituirsi da sola e apre invece la pagina della versione.

Dopo un aggiornamento dalla 0.22.5, il primo avvio porta con sé impostazioni, file recenti, bozze, copie di ripristino e librerie di componenti. Le chat con l’IA, le skill e le schede aperte restano indietro, così come le chiavi conservate fuori dal portachiavi di sistema. I dati precedenti vengono solo letti, mai modificati.

## Requisiti di sistema {#system-requirements}

| Piattaforma | Requisito |
| --- | --- |
| macOS | macOS 13 Ventura o successivo |
| Windows | Windows 10 o successivo |
| Linux | Ubuntu 22.04 o una distribuzione altrettanto recente (glibc 2.35), WebKitGTK 2.38 o successivo (API 4.1) |

- I pacchetti `.deb` e `.rpm` installano con sé WebKitGTK e GTK. WebKitGTK disegna le pagine del browser integrato, e senza di esso l’app non si avvia.
- Su Linux la tela ha bisogno di un driver Vulkan o OpenGL. Le finestre di apertura e salvataggio arrivano dal portale XDG del desktop o, senza portale, da `zenity`. Le chiavi inserite nelle impostazioni sono conservate da GNOME Keyring o KWallet.
- Su Windows il browser integrato e l’importazione di pagine web usano WebView2, che Windows 11 ha già e gli installer aggiungono dove manca.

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
