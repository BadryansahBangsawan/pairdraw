# Pierwsze kroki

## Pobieranie aplikacji na komputer

[Strona pobierania](/pl/download) wymienia pliki najnowszej wersji, zaczynając od Twojego systemu.

Wersja dla macOS nie jest jeszcze podpisana ani poświadczona notarialnie, więc macOS blokuje pierwsze uruchomienie: kliknij Pairdraw w folderze Aplikacje prawym przyciskiem i wybierz **Otwórz** albo zezwól na to w **Ustawieniach systemowych → Prywatność i ochrona**. Każda wersja zawiera plik `SHA256SUMS` do sprawdzenia pobranych plików.

Pozycja **O programie Pairdraw**, w macOS w menu aplikacji, pokazuje zainstalowaną wersję. Nowszą wersję zainstaluj ze strony pobierania.

## Wymagania systemowe {#system-requirements}

| Platforma | Wymaganie                      |
| --------- | ------------------------------ |
| macOS     | macOS 13 Ventura lub nowszy    |

## Budowanie ze źródeł {#building-from-source}

### Wymagania

- [Bun](https://bun.sh/) (runtime i package manager)
- [Rust](https://rustup.rs/) (tylko do aplikacji na komputer)

## Instalacja

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Serwer deweloperski

```sh
bun run dev
```

Edytor webowy, z którego kodu powstaje Vue SDK, będzie dostępny pod adresem `http://localhost:1420`.

## Polecenia

| Polecenie                       | Zastosowanie                                                        |
| ------------------------------- | ------------------------------------------------------------------- |
| `bun run dev`                   | Uruchamia serwer deweloperski z HMR                                 |
| `bun run build`                 | Buduje wersję produkcyjną                                           |
| `bun run check`                 | Uruchamia oxlint i sprawdzanie typów za pomocą TypeScript 7         |
| `bun run test`                  | Uruchamia testy E2E i testy wyglądu w Playwright                    |
| `bun run test:update`           | Aktualizuje wzorcowe zrzuty ekranu                                  |
| `bun run test:unit`             | Uruchamia testy jednostkowe za pomocą bun:test                      |
| `bun run docs:dev`              | Uruchamia serwer deweloperski dokumentacji                          |
| `bun run docs:build`            | Szybko buduje dokumentację do lokalnej weryfikacji                  |
| `bun run docs:build:production` | Buduje pełną wersję dokumentacji do publikacji, w tym pliki dla LLM |

## Aplikacja na komputer

Aplikacja na komputer jest napisana w Rust, z interfejsem w Slint i natywnym rysowaniem przez Skia; jej kod źródłowy znajduje się w `rust/`. Buduje się z kopią rust-skia w `rust/target/skia-src`, której świeży klon repozytorium nie zawiera.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # App icons, needed once
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

Ostatnie polecenie umieszcza zbudowany program w **Pairdraw Native.app** w `<folder>`, z podpisem ad-hoc.
