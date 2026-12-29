# Pierwsze kroki

## Pobieranie aplikacji na komputer

[Strona pobierania](/pl/download) wymienia pliki najnowszej wersji, zaczynając od Twojego systemu.

| System | Procesor | Pliki |
| --- | --- | --- |
| macOS | Apple silicon, Intel | `.dmg`, `.zip` |
| Windows | x64, ARM64 | `-setup.exe`, `.msi` |
| Linux | x64, ARM64 | `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |

Każda wersja zawiera plik `SHA256SUMS` do sprawdzenia pobranych plików.

Wersja dla macOS nie jest jeszcze podpisana ani poświadczona notarialnie, więc macOS blokuje pierwsze uruchomienie. Otwórz Pairdraw raz, a potem wybierz **Otwórz mimo to** w **Ustawieniach systemowych → Prywatność i ochrona**; w macOS 13 i 14 wystarczy też kliknąć Pairdraw w folderze Aplikacje prawym przyciskiem i wybrać **Otwórz**. Instalatory dla Windows również nie są podpisane: gdy SmartScreen ostrzega, wybierz **Więcej informacji**, a potem **Uruchom mimo to**.

Pozycja **O programie Pairdraw**, w macOS w menu aplikacji, pokazuje zainstalowaną wersję. **Sprawdź aktualizacje…**, w tym samym menu, a w Windows i Linux w menu **Pomoc**, instaluje nowszą wersję. Kopia rozpakowana z `.tar.gz` nie może zastąpić samej siebie i zamiast tego otwiera stronę wydania.

Po aktualizacji z 0.22.5 pierwsze uruchomienie przenosi ustawienia, ostatnie pliki, szkice, kopie do odzyskania i biblioteki komponentów. Czaty z AI, skille i otwarte karty zostają, podobnie jak klucze trzymane poza pękiem kluczy systemu. Wcześniejsze dane są tylko odczytywane, nigdy zmieniane.

## Wymagania systemowe {#system-requirements}

| Platforma | Wymaganie |
| --- | --- |
| macOS | macOS 13 Ventura lub nowszy |
| Windows | Windows 10 lub nowszy |
| Linux | Ubuntu 22.04 lub równie nowa dystrybucja (glibc 2.35), WebKitGTK 2.38 lub nowszy (API 4.1) |

- Pakiety `.deb` i `.rpm` instalują razem z aplikacją WebKitGTK i GTK. WebKitGTK rysuje strony wbudowanej przeglądarki i bez niego aplikacja się nie uruchomi.
- W systemie Linux obszar roboczy potrzebuje sterownika Vulkan lub OpenGL. Okna otwierania i zapisywania pochodzą z portalu XDG środowiska graficznego, a bez portalu z `zenity`. Klucze wpisane w ustawieniach przechowuje GNOME Keyring lub KWallet.
- W Windows wbudowana przeglądarka i import stron internetowych korzystają z WebView2, który Windows 11 ma, a instalatory dodają tam, gdzie go brakuje.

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
