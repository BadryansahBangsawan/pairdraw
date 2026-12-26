# Pairdraw und Penpot: Architektur und Leistung im Vergleich

Warum ein Vergleich? Pairdraw gibt es, weil geschlossene Designplattformen bestimmen, was möglich ist. Die Unterschiede in der Architektur zeigen, was eine offene, lokal arbeitende Alternative anders machen kann.

Weitere Vergleiche mit Faktenstand vom 25.11.2026: [Pairdraw gegen Paper](/overview/comparison-paper), [gegen Figma](/overview/comparison-figma), [gegen pen.dev](/overview/comparison-pen-dev). Die Grundregeln dahinter stehen unter [Open by Design](/overview/open-by-design).

::: info WASM-Renderer in Penpot
Penpot 2.x enthält einen Rust/Skia-WASM-Renderer (`render-wasm/v1`), der sich über Serveroptionen oder den URL-Parameter `?wasm=true` aktivieren lässt. Standardmäßig bleibt der alte SVG-Renderer im Einsatz. Diese Seite behandelt beide.
:::

## 1. Architektur

### Pairdraw: monolithischer Client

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

**Alles in einem Prozess.** Kein Server, keine Datenbank, kein Docker. Der SceneGraph ist eine Rust-Struktur im Speicher, gezeichnet mit nativem Skia und gesetzt mit taffy.

### Penpot: verteilte Client-Server-Plattform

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

**Mindestens fünf Dienste.** PostgreSQL für die Speicherung, Redis (Valkey) für Pub/Sub und Caching, MinIO für Assets, eine JVM-Serverseite, ein Node.js-Exportdienst (Chromium ohne Oberfläche für serverseitiges Rendering) und dazu die ClojureScript-Oberfläche. Die Entwicklungsumgebung benötigt Docker Compose mit eigener Netzwerkkonfiguration.

### Fazit: Architektur

Die Architektur von Pairdraw mit einem einzigen Prozess beseitigt:

- Netzwerklatenz zwischen Oberfläche und Serverseite
- Aufwand für Serialisierung und Deserialisierung an Dienstgrenzen
- die Komplexität der Container-Orchestrierung
- Datenbankabfragen bei jeder Operation

Penpots Architektur ist auf **serverseitig gehostete Mehrbenutzerumgebungen** ausgelegt. Pairdraw ist auf **sofortige lokale Leistung** ausgelegt.

## 2. Renderablauf

### Pairdraw: Rust → natives Skia

- Der Renderer ruft Skia aus Rust auf und zeichnet in eine GPU-Textur, die die Oberfläche anzeigt
- Keine Grenze zu JavaScript oder WebAssembly und keine Serialisierung für das Rendering

### Penpot: JS (aus CLJS kompiliert) → Rust WASM → Skia

Penpot 2.x enthält einen Rust/Skia-WASM-Renderer (`render-wasm/v1`), der über Serveroptionen oder `?wasm=true` aktiviert wird. Ist er aktiv, durchlaufen Formen diesen Weg:

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

Ist er deaktiviert (Standard), werden Formen als SVG-DOM-Baum über React/Reagent gerendert; jede Form ist ein DOM-Element.

- **Ein Grenzübergang** (JS → WASM) mit ausdrücklichem Serialisierungsaufwand: UUIDs werden in 4×u32 zerlegt, Transformationen in 6×f32, Füllungen und Konturen binär gepackt, Grundeigenschaften in einer 104-Byte-Struktur pro Form gebündelt
- Kachelbasiertes Rendering mit Interessenbereichen
- 11 getrennte Renderflächen (Füllungen, Konturen, Schatten usw.)
- Globaler veränderlicher Zustand über das Muster `unsafe { STATE.as_mut() }`
- Render-Engine in Rust mit 22.000 Zeilen

Penpots Kachelsystem (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) rendert Kacheln um den sichtbaren Bereich vorab und speichert Texturen zwischen (bis zu 1.024 Einträge).

### Fazit: Rendering

Beide Projekte zeichnen mit Skia. Pairdraw ruft es nativ aus Rust auf. Penpot zerlegt ClojureScript-Daten in binär gepackte Strukturen, schreibt sie in den linearen WASM-Speicher und rendert über eine Rust-Engine mit 22.000 Zeilen. Ist WASM deaktiviert (Standard), rendert Penpot Formen als SVG-DOM-Baum. Penpots Kachelsystem kann bei extrem großen Arbeitsflächen (über 100.000 Formen) im Vorteil sein, wenn nur ein kleiner Ausschnitt sichtbar ist, doch der Aufwand ist erheblich.

## 3. SceneGraph und Datenmodell

### **Pairdraw**

- Ein Rust-SceneGraph, indiziert nach Knoten-ID
- GUIDs im Figma-Format `sessionID:localID`
- Direkter Zugriff auf Eigenschaften, ohne Zwischenschichten

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Daten verteilt über `common/` (49.600 Zeilen `.cljc`)
- Eigene Geometriemodule für Flex-Layout (rund 6 Dateien), Grid-Layout (rund 5 Dateien), Constraints, Begrenzungen, Ecken und Effekte
- Schemavalidierung zur Laufzeit (Malli)
- Daten müssen für das Rendering die Grenze von CLJS zu Rust überqueren

### Fazit: Datenmodell

Pairdraw liest und schreibt Figmas Kiwi-Schema direkt. Penpot pflegt ein eigenes Typsystem über Clojure, ClojureScript und Rust hinweg, das zwischen allen drei Sprachen von Hand synchron gehalten werden muss.

## 4. Layout-Engine

### Pairdraw: taffy

Flexbox und CSS Grid über die Bibliothek taffy, im selben Prozess.

### Penpot: doppelte Implementierung

1. **ClojureScript** (common): `flex_layout/` (6 Dateien), `grid_layout/` (5+ Dateien), eigene Implementierungen
2. **Rust WASM**: `flex_layout.rs` (741 Zeilen), `grid_layout.rs` (843 Zeilen), von Grund auf neu implementiert

Penpot pflegt **zwei unabhängige Layout-Engines** (CLJS und Rust), die identische Ergebnisse liefern müssen.

### Fazit: Layout

Pairdraw überlässt das Layout einer Bibliothek (taffy). Penpot pflegt über 3.000 Zeilen eigenen Layoutcode, doppelt in zwei Sprachen.

## 5. Dateiformat und Figma-Kompatibilität

### **Pairdraw**

- **Natives Kiwi-Binärformat**, dieselbe Serialisierung, die Figma intern verwendet
- Direkter Import und Export von `.fig`-Dateien über den Kiwi-Codec
- Einfügen aus der Figma-Zwischenablage (liest Figmas Kiwi-Binärdaten aus der Zwischenablage)
- Der Kiwi-Codec deckt Figmas Multiplayer-Nachrichtenschema ab (Pairdraw verbindet sich nicht mit Figmas Servern)

### Penpot

- **ZIP-Archiv** (`.penpot`-Dateien) mit JSON-Manifesten, JSON-Daten pro Datei, binären Assets und Vorschaubildern (Format v3)
- SVG für das Standard-Rendering und den Export (optionaler WASM-Renderer verfügbar)
- Kein nativer `.fig`-Import
- Drei Formatversionen (v1 mit veraltetem Transit, v2, v3 mit JSON in ZIP) mit Migrationssystem

### Fazit: Dateiformat

Pairdraw hat hier einen deutlichen Vorteil: Es liest Figma-Dateien nativ und fügt sogar Daten aus der Figma-Zwischenablage ein. Penpot erfordert manuellen Export und Import und kann `.fig`-Dateien nicht öffnen.

## 6. Zustandsverwaltung und Rückgängig

### **Pairdraw**

Rückgängig mit inversen Befehlen: Jeder Eintrag hält fest, was nötig ist, um eine Änderung anzuwenden und umzukehren. Batch-Unterstützung für mehrstufige Vorgänge.

### Penpot

Die Zustandsverwaltung nutzt Potok (eine Redux-ähnliche Bibliothek für ClojureScript-Atome). Ereignisse implementieren `UpdateEvent` (reine Zustandsübergänge) oder `WatchEvent` (Nebenwirkungen über RxJS). Rückgängig speichert inverse Änderungsvektoren (höchstens 50 Einträge), fasst schnelle Änderungen in Transaktionen zusammen und lässt sie nach 20 Sekunden automatisch ablaufen.

### Fazit: Zustand

Pairdraws Ansatz ist einfacher und verursacht weniger Aufwand. Penpots Ansatz eignet sich besser für Zusammenarbeit (Änderungen sind serialisierbar), allerdings auf Kosten der Komplexität.

## 7. Entwicklererfahrung

| Metrik       | Pairdraw                              | Penpot                                       |
| ------------ | ------------------------------------- | -------------------------------------------- |
| Einrichtung  | Rust-Toolchain und rust-skia-Checkout | Docker Compose, JVM, Node und Rust-Toolchain |
| Typprüfung   | Rust-Compiler                         | Zur Laufzeit (Malli-Schemas)                 |
| Build        | Cargo                                 | JVM-Start, CLJS-Kompilierung, Rust WASM      |
| Desktop      | Native App (Rust, Slint)              | Keine (nur Browser)                          |

## 8. Leistungsmerkmale

Das sind strukturelle Unterschiede, keine Benchmarks: Beide Editoren wurden nicht nebeneinander gemessen.

| Szenario          | Pairdraw             | Penpot                               |
| ----------------- | -------------------- | ------------------------------------ |
| Kaltstart         | App starten          | Server starten, dann Client und WASM |
| Weg einer Operation | Im Prozess         | Netzwerk-Roundtrip zum Backend       |
| Render-Frame      | Direkter Skia-Aufruf | CLJS → JS → WASM-FFI → Skia          |
| Laufende Prozesse | Die Desktop-App      | JVM, Postgres, Valkey und Browser    |
| Offlinefähigkeit  | Vollständig (lokal)  | Keine (serverabhängig)               |

## 9. Was Penpot besser macht

1. **Serverseitige Zusammenarbeit:** zentrale Mehrbenutzerbearbeitung mit WebSockets, Benutzerkonten und Zugriffskontrolle, im großen Maßstab erprobt (Pairdraw hat keine Live-Zusammenarbeit)
2. **Plugin-System:** vollständige Plugin-API mit isolierter Ausführung und einem Ökosystem von Plugins (Pairdraw hat keine Plugins)
3. **Selbsthosting:** Docker-basierte Bereitstellung für Teams (Pairdraw hat keinen Server)
4. **Reife:** jahrelanger Produktionseinsatz, im großen Maßstab erprobt

## 10. Skripte und Erweiterbarkeit

Der MCP-Server von Pairdraw gibt Ihrem Coding-Agenten **40 Werkzeuge** für die in der App geöffneten Dokumente, über stdio und HTTP, und eine CLI untersucht und exportiert Dateien im Terminal. Penpot hat ein Plugin-System mit isolierter Ausführung, aber keine Skript-API ohne Oberfläche und keine MCP-Integration.

## Zusammenfassung

| Bereich                  | Vorteil      | Grund                                                        |
| ------------------------ | ------------ | ------------------------------------------------------------ |
| **Einfache Architektur** | **Pairdraw** | Ein Prozess statt mindestens fünf Diensten                   |
| **Renderleistung**       | **Pairdraw** | Natives Skia statt SVG-DOM (Standard) oder binär gepacktem WASM |
| **Wartbarkeit des Codes** | **Pairdraw** | Ein Prozess statt Dienste in mindestens vier Sprachen       |
| **Figma-Kompatibilität** | **Pairdraw** | Nativer Kiwi-Codec statt keiner `.fig`-Unterstützung         |
| **Desktop-Erlebnis**     | **Pairdraw** | Native App statt nur Browser                                 |
| **Layout-Engine**        | **Pairdraw** | Eine Bibliothek (taffy) statt eigener doppelter Implementierung |
| **Zusammenarbeit**       | Penpot       | Serverbasiert mit Zugriffskontrolle; Pairdraw hat keine      |
| **Selbsthosting**        | Penpot       | Docker-fertig; Pairdraw hat keinen Server                    |
| **Reife des Ökosystems** | Penpot       | Jahrelanger Produktionseinsatz statt früher Phase            |

Pairdraw ist architektonisch schlanker: ein nativer Prozess, von Grund auf Figma-kompatibel. Penpot ist eine Full-Stack-Plattform mit rund 299.000 Zeilen in Clojure, ClojureScript, Rust und SCSS sowie einer Flotte von Docker-Diensten, Echtzeit-Zusammenarbeit und einem Plugin-Ökosystem; **Pairdraw** hat **39 MCP-Werkzeuge** für Ihren eigenen Coding-Agenten, SVG- und PDF-Export und eine native Desktop-App.
