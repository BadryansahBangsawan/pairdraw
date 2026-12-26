# Pairdraw i Penpot: architektura oraz wydajność

Po co porównywać? Pairdraw powstał, ponieważ zamknięte platformy projektowe decydują o tym, co jest możliwe. Zrozumienie różnic w architekturze pokazuje, co otwarta alternatywa działająca lokalnie może zrobić inaczej.

Inne porównania, z faktami sprawdzonymi 25.11.2026: [Pairdraw a Paper](/overview/comparison-paper), [a Figma](/overview/comparison-figma), [a pen.dev](/overview/comparison-pen-dev). Zasady, na których się opierają, są w [Open by Design](/overview/open-by-design).

::: info Renderer WASM w Penpot
Penpot 2.x zawiera renderer Rust/Skia WASM `render-wasm/v1`, włączany opcjami serwera albo parametrem `?wasm=true`. Domyślnie nadal działa stary renderer SVG. Poniżej uwzględniono oba warianty.
:::

## 1. Architektura

### Pairdraw: monolityczny klient

```
┌─────────────────────────────────┐
│        Pairdraw (Rust)          │
│  ┌───────────────────────────┐  │
│  │  Slint interface          │  │
│  │  ┌─────────┐ ┌──────────┐ │  │
│  │  │ Editor  │ │  Kiwi    │ │  │
│  │  │         │ │  Codec   │ │  │
│  │  └────┬────┘ └──────────┘ │  │
│  │  ┌────▼────────────────┐  │  │
│  │  │  Scene graph        │  │  │
│  │  └────┬────────────────┘  │  │
│  │  ┌────▼────┐ ┌──────────┐ │  │
│  │  │  Skia   │ │  taffy   │ │  │
│  │  │ (native)│ │  layout  │ │  │
│  │  └─────────┘ └──────────┘ │  │
│  └───────────────────────────┘  │
└─────────────────────────────────┘
```

**Wszystko w jednym procesie.** Bez serwera, bazy danych i Dockera. Graf sceny to struktura Rust w pamięci, rysowana natywną Skia i układana przez taffy.

### Penpot: rozproszona architektura klient-serwer

```
┌───────────────────────────────────────────────────────┐
│                    Docker Compose                      │
│  ┌──────────────┐  ┌─────────────┐  ┌──────────────┐ │
│  │   Frontend    │  │   Backend   │  │   Exporter   │ │
│  │  ClojureScript│  │   Clojure   │  │  (Chromium)  │ │
│  │  shadow-cljs  │  │   JVM       │  │              │ │
│  │  ┌─────────┐ │  │  ┌────────┐ │  └──────────────┘ │
│  │  │render-  │ │  │  │Postgres│ │                    │
│  │  │wasm     │ │  │  │Valkey  │ │  ┌──────────────┐ │
│  │  │(Rust→   │ │  │  │ MinIO  │ │  │   MCP        │ │
│  │  │ Skia    │ │  │  └────────┘ │  │   Server     │ │
│  │  │ WASM)   │ │  │             │  └──────────────┘ │
│  │  └─────────┘ │  │             │                    │
│  └──────────────┘  └─────────────┘                    │
└───────────────────────────────────────────────────────┘
```

**Co najmniej 5 usług.** PostgreSQL do przechowywania danych, Redis (Valkey) do pub/sub i pamięci podręcznej, MinIO do zasobów, część serwerowa na JVM, eksporter w Node.js (Chromium bez interfejsu do renderowania po stronie serwera) oraz interfejs w ClojureScript. Środowisko programistyczne wymaga Docker Compose z własną konfiguracją sieci.

### Werdykt: architektura

Architektura Pairdraw działająca w jednym procesie eliminuje:

- opóźnienia sieciowe między interfejsem a częścią serwerową;
- koszt serializacji i deserializacji na granicach usług;
- złożoność orkiestracji kontenerów;
- koszt zapytań do bazy danych przy każdej operacji.

Architektura Penpota jest zoptymalizowana pod **wieloosobowe wdrożenia hostowane na serwerze**. Pairdraw jest zoptymalizowany pod **natychmiastową wydajność lokalną**.

## 2. Potok renderowania

### Pairdraw: Rust → natywna Skia

- Renderer wywołuje Skia z Rust i rysuje do tekstury GPU, którą pokazuje interfejs.
- Bez granicy JavaScript ani WebAssembly i bez serializacji przed renderowaniem.

### Penpot: JS (skompilowany z CLJS) → Rust WASM → Skia

Penpot 2.x zawiera renderer Rust/Skia WASM `render-wasm/v1`, włączany opcjami serwera albo parametrem `?wasm=true`. Po jego włączeniu kształty są renderowane przez:

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

Gdy renderer jest wyłączony (domyślnie), kształty są renderowane jako drzewo SVG DOM przez React/Reagent — każdy kształt to element DOM.

- **Jedno przejście granicy** (JS → WASM) z wyraźnym kosztem serializacji: identyfikatory UUID dzielone na 4×u32, transformacje na 6×f32, wypełnienia i obrysy pakowane binarnie, a podstawowe właściwości zbierane w 104-bajtową strukturę dla każdego kształtu.
- Renderowanie kafelkowe z obszarami zainteresowania.
- 11 osobnych powierzchni renderowania (wypełnienia, obrysy, cienie itd.).
- Globalny zmienny stan według wzorca `unsafe { STATE.as_mut() }`.
- Silnik renderowania w Rust liczący 22 000 wierszy.

System kafelków Penpota (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) renderuje z wyprzedzeniem kafelki wokół widoku i przechowuje tekstury w pamięci podręcznej (do 1024 wpisów).

### Werdykt: renderowanie

Oba projekty rysują za pomocą Skia. Pairdraw wywołuje ją natywnie z Rust. Penpot rozkłada dane ClojureScript na binarnie spakowane struktury, zapisuje je w pamięci liniowej WASM i renderuje przez silnik Rust liczący 22 000 wierszy. Gdy WASM jest wyłączony (domyślnie), Penpot renderuje kształty jako drzewo SVG DOM. System kafelków Penpota może wygrać na bardzo dużych obszarach roboczych (ponad 100 000 kształtów), gdy widoczny jest tylko niewielki fragment — ale jego narzut jest znaczny.

## 3. SceneGraph i model danych

### **Pairdraw**

- Graf sceny w Rust indeksowany identyfikatorami obiektów.
- Identyfikatory GUID w formacie Figma `sessionID:localID`.
- Bezpośredni dostęp do właściwości — bez warstw pośrednich.

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Dane rozłożone w katalogu `common/` (49 600 wierszy `.cljc`).
- Osobne moduły geometrii dla układu Flex (około 6 plików), układu Grid (około 5 plików), ograniczeń, granic, narożników i efektów.
- Sprawdzanie schematów podczas działania (Malli).
- Dane muszą przekroczyć granicę CLJS → Rust, aby zostały wyrenderowane.

### Werdykt: model danych

Pairdraw bezpośrednio odczytuje i zapisuje schemat Kiwi Figmy. Penpot utrzymuje własny system typów w Clojure, ClojureScript i Rust, który trzeba ręcznie synchronizować między wszystkimi trzema językami.

## 4. Silnik układu

### Pairdraw: taffy

Flexbox i CSS Grid przez bibliotekę taffy, w tym samym procesie.

### Penpot: dwie implementacje

1. **ClojureScript** (`common`): `flex_layout/` (6 plików), `grid_layout/` (ponad 5 plików) — własne implementacje.
2. **Rust WASM**: `flex_layout.rs` (741 wierszy), `grid_layout.rs` (843 wiersze) — napisane od nowa.

Penpot utrzymuje **dwa niezależne silniki układu** (CLJS i Rust), które muszą dawać identyczne wyniki.

### Werdykt: układ

Pairdraw deleguje układ do biblioteki (taffy). Penpot utrzymuje ponad 3 000 wierszy własnego kodu układu, zduplikowanego w dwóch językach.

## 5. Format plików i zgodność z Figmą

### **Pairdraw**

- **Natywny binarny format Kiwi** — ta sama serializacja, której Figma używa wewnętrznie.
- Bezpośredni import i eksport plików `.fig` przez kodek Kiwi.
- Wklejanie ze schowka Figmy (odczyt binarnych danych Kiwi Figmy ze schowka).
- Kodek Kiwi obejmuje schemat wiadomości współpracy Figmy (Pairdraw nie łączy się z serwerami Figmy).

### Penpot

- **Archiwum ZIP** (pliki `.penpot`) z manifestami JSON, danymi JSON dla każdego pliku, zasobami binarnymi i miniaturami (format v3).
- SVG do domyślnego renderowania i eksportu (dostępny opcjonalny renderer WASM).
- Brak natywnego importu `.fig`.
- Trzy wersje formatu (v1 — starszy Transit, v2, v3 — JSON w ZIP) z systemem migracji.

### Werdykt: format plików

Pairdraw ma tu znaczną przewagę — natywnie odczytuje pliki Figmy, a nawet wkleja dane ze schowka Figmy. Penpot wymaga ręcznego eksportu i importu i nie otwiera plików `.fig`.

## 6. Zarządzanie stanem i cofanie

### **Pairdraw**

Cofanie oparte na poleceniach odwrotnych: każdy wpis przechowuje to, co potrzebne do zastosowania i odwrócenia jednej zmiany. Obsługa partii dla operacji wieloetapowych.

### Penpot

Zarządzanie stanem korzysta z Potok (biblioteki podobnej do Redux dla atomów ClojureScript). Zdarzenia implementują `UpdateEvent` (czysta funkcja stan → stan) lub `WatchEvent` (skutki uboczne przez RxJS). Cofanie przechowuje odwrotne wektory zmian (maksymalnie 50 wpisów), z transakcjami grupującymi szybkie zmiany i automatycznym wygasaniem po 20 sekundach.

### Werdykt: stan

Podejście Pairdraw jest prostsze i ma mniejszy narzut. Podejście Penpota lepiej nadaje się do współpracy (zmiany można serializować), ale kosztem złożoności.

## 7. Wygoda programowania

| Wskaźnik                 | Pairdraw                             | Penpot                                           |
| ------------------------ | ------------------------------------ | ------------------------------------------------ |
| Przygotowanie środowiska | Zestaw narzędzi Rust i kopia rust-skia | Docker Compose, JVM, Node i zestaw narzędzi Rust |
| Sprawdzanie typów        | Kompilator Rust                      | Podczas działania (schematy Malli)               |
| Budowanie                | Cargo                                | Start JVM, kompilacja CLJS i Rust WASM           |
| Aplikacja komputerowa    | Natywna aplikacja (Rust, Slint)      | Brak (tylko przeglądarka)                        |

## 8. Charakterystyka wydajności

To różnice w budowie, nie pomiary: żadnego z edytorów nie zmierzono obok drugiego.

| Scenariusz          | Pairdraw                    | Penpot                              |
| ------------------- | --------------------------- | ----------------------------------- |
| Zimny start         | Uruchomienie aplikacji      | Start serwera, potem klienta i WASM |
| Droga operacji      | W tym samym procesie        | Wymiana sieciowa z serwerem         |
| Klatka              | Bezpośrednie wywołanie Skia | CLJS → JS → WASM FFI → Skia         |
| Uruchomione procesy | Aplikacja na komputer       | JVM, Postgres, Valkey i przeglądarka |
| Praca bez sieci     | Pełna (architektura lokalna) | Brak (zależność od serwera)        |

## 9. W czym Penpot jest lepszy

1. **Współpraca po stronie serwera** — scentralizowana edycja wieloosobowa przez WebSockets, z kontami użytkowników i kontrolą dostępu, sprawdzona na dużą skalę (Pairdraw nie ma współpracy na żywo).
2. **System wtyczek** — pełne API wtyczek z wykonaniem w izolacji i ekosystemem wtyczek (Pairdraw nie ma wtyczek).
3. **Samodzielne wdrożenie** — wdrożenie zespołowe oparte na Dockerze (Pairdraw nie ma serwera).
4. **Dojrzałość** — lata użycia produkcyjnego, sprawdzony na dużą skalę.

## 10. Skrypty i rozszerzanie

Serwer MCP Pairdraw daje Twojemu agentowi programistycznemu **39 narzędzi** do dokumentów otwartych w aplikacji, przez stdio i HTTP, a CLI przegląda i eksportuje pliki z terminala. Penpot ma system wtyczek z wykonaniem w izolacji, ale nie ma API do skryptów bez interfejsu ani integracji MCP.

## Podsumowanie

| Obszar                      | Przewaga     | Powód                                                              |
| --------------------------- | ------------ | ------------------------------------------------------------------ |
| **Prostota architektury**   | **Pairdraw** | Jeden proces zamiast co najmniej 5 usług                           |
| **Wydajność renderowania**  | **Pairdraw** | Natywna Skia zamiast SVG DOM (domyślnie) lub binarnie pakowanego WASM |
| **Łatwość utrzymania kodu** | **Pairdraw** | Jeden proces zamiast usług w co najmniej 4 językach                |
| **Zgodność z Figmą**        | **Pairdraw** | Natywny kodek Kiwi zamiast braku obsługi `.fig`                    |
| **Aplikacja komputerowa**   | **Pairdraw** | Natywna aplikacja zamiast tylko przeglądarki                       |
| **Silnik układu**           | **Pairdraw** | Biblioteka (taffy) zamiast dwóch własnych implementacji            |
| **Współpraca**              | Penpot       | Oparta na serwerze z kontrolą dostępu; Pairdraw jej nie ma         |
| **Samodzielne wdrożenie**   | Penpot       | Gotowy do Dockera; Pairdraw nie ma serwera                         |
| **Dojrzałość ekosystemu**   | Penpot       | Lata użycia produkcyjnego zamiast wczesnego etapu rozwoju          |

Pairdraw ma oszczędniejszą architekturę — jeden natywny proces i zgodność z Figmą od podstaw. Penpot to pełna platforma z około 299 tys. wierszy w Clojure, ClojureScript, Rust i SCSS oraz flotą usług Docker, współpracą w czasie rzeczywistym i ekosystemem wtyczek; **Pairdraw** ma **39 narzędzi MCP** dla Twojego agenta programistycznego, eksport SVG i PDF oraz natywną aplikację na komputer.
