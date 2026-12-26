# Pairdraw e Penpot: architettura e prestazioni

Perché un confronto? Pairdraw esiste perché le piattaforme di design chiuse decidono cosa è possibile fare. Capire le differenze di architettura mostra cosa può fare diversamente un’alternativa aperta e locale.

Altri confronti, limitati a fatti verificati il 25/11/2026: [Pairdraw contro Paper](/overview/comparison-paper), [contro Figma](/overview/comparison-figma), [contro pen.dev](/overview/comparison-pen-dev). Le regole di base sono in [Open by design](/overview/open-by-design).

::: info Motore WASM di Penpot
Penpot 2.x include un motore di rendering Rust/Skia WASM (`render-wasm/v1`), attivabile tramite opzioni del server o il parametro URL `?wasm=true`. Il vecchio motore SVG rimane quello predefinito. Questa pagina considera entrambi.
:::

## 1. Architettura

### Pairdraw: client monolitico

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

**Tutto in un solo processo.** Nessun server, nessun database, nessun Docker. Il grafo di scena è una struttura Rust in memoria, disegnata con Skia nativo e impaginata con taffy.

### Penpot: client-server distribuito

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

**Almeno 5 servizi.** PostgreSQL per la persistenza, Redis (Valkey) per pub/sub e cache, MinIO per le risorse, un backend JVM, un esportatore Node.js (Chromium headless per il rendering lato server), oltre al frontend ClojureScript. L’ambiente di sviluppo richiede Docker Compose con una rete personalizzata.

### Verdetto: architettura

L’architettura a processo singolo di Pairdraw elimina:

- la latenza di rete tra frontend e backend
- il costo di serializzazione e deserializzazione ai confini tra i servizi
- la complessità dell’orchestrazione dei container
- il costo di una query al database a ogni operazione

L’architettura di Penpot è ottimizzata per **installazioni multiutente ospitate su server**. Pairdraw è ottimizzato per **prestazioni locali immediate**.

## 2. Pipeline di rendering

### Pairdraw: Rust → Skia nativo

- Il renderer chiama Skia da Rust e disegna in una texture della GPU che l’interfaccia mostra
- Nessun confine con JavaScript o WebAssembly e nessuna serializzazione per disegnare

### Penpot: JS (compilato da CLJS) → Rust WASM → Skia

Penpot 2.x include un motore Rust/Skia WASM (`render-wasm/v1`), attivabile con le opzioni del server o con `?wasm=true`. Quando è attivo, le forme passano per:

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

Quando è disattivato (impostazione predefinita), le forme vengono disegnate come albero DOM SVG tramite React/Reagent: ogni forma è un elemento del DOM.

- **1 attraversamento del confine** (JS → WASM), con un costo di serializzazione esplicito: UUID divisi in 4×u32, trasformazioni in 6×f32, riempimenti e contorni compattati in binario, proprietà di base raccolte in una struct di 104 byte per forma
- Sistema di rendering a tile con aree di interesse
- 11 superfici di rendering separate (riempimenti, contorni, ombre e così via)
- Stato globale mutabile con lo schema `unsafe { STATE.as_mut() }`
- Motore di rendering Rust di 22.000 righe

Il sistema a tile di Penpot (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) prerenderizza le tile attorno alla vista e conserva le texture in cache (fino a 1024 voci).

### Verdetto: rendering

Entrambi i progetti disegnano con Skia. Pairdraw lo chiama in modo nativo da Rust. Penpot scompone i dati ClojureScript in struct binarie, le scrive nella memoria lineare di WASM e disegna con un motore Rust di 22.000 righe. Con WASM disattivato (impostazione predefinita), Penpot disegna le forme come albero DOM SVG. Il sistema a tile di Penpot può prevalere su aree di lavoro enormi (oltre 100.000 forme) dove è visibile solo una piccola parte, ma il costo aggiuntivo è notevole.

## 3. Grafo di scena e modello dati

### **Pairdraw**

- Un grafo di scena Rust indicizzato per id del nodo
- I GUID seguono il formato `sessionID:localID` di Figma
- Accesso diretto alle proprietà, senza livelli di indirezione

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Dati distribuiti in `common/` (49.600 righe di .cljc)
- Moduli geometrici separati per layout flex (circa 6 file), layout a griglia (circa 5 file), vincoli, limiti, angoli, effetti
- Validazione dello schema a runtime (Malli)
- Per il rendering i dati devono attraversare il confine CLJS→Rust

### Verdetto: modello dati

Pairdraw legge e scrive direttamente lo schema Kiwi di Figma. Penpot mantiene un proprio sistema di tipi tra Clojure, ClojureScript e Rust, che va sincronizzato a mano.

## 4. Motore di layout

### Pairdraw: taffy

Flexbox e CSS Grid tramite la libreria taffy, nello stesso processo.

### Penpot: doppia implementazione

1. **ClojureScript** (common): `flex_layout/` (6 file), `grid_layout/` (5 o più file), implementazioni proprie
2. **Rust WASM**: `flex_layout.rs` (741 righe), `grid_layout.rs` (843 righe), riscritte da zero

Penpot mantiene **due motori di layout indipendenti** (CLJS e Rust) che devono dare risultati identici.

### Verdetto: layout

Pairdraw affida il layout a una libreria (taffy). Penpot mantiene oltre 3.000 righe circa di codice di layout proprio, duplicato in due linguaggi.

## 5. Formato dei file e compatibilità con Figma

### **Pairdraw**

- **Formato binario Kiwi nativo:** la stessa serializzazione usata internamente da Figma
- Importazione ed esportazione dirette dei file `.fig` tramite il codec Kiwi
- Incolla dagli appunti di Figma (legge il binario Kiwi di Figma dagli appunti)
- Il codec Kiwi copre lo schema dei messaggi multiutente di Figma (Pairdraw non si collega ai server di Figma)

### Penpot

- **Archivio ZIP** (file `.penpot`) con manifest JSON, dati JSON per file, risorse binarie e miniature (formato v3)
- SVG per il rendering predefinito e l’esportazione (motore WASM disponibile su richiesta)
- Nessuna importazione nativa dei `.fig`
- Tre versioni del formato (v1 Transit obsoleta, v2, v3 JSON in ZIP) con un sistema di migrazione

### Verdetto: formato dei file

Pairdraw ha un vantaggio netto: legge i file di Figma in modo nativo e incolla persino i dati dagli appunti di Figma. Penpot richiede esportazione e importazione manuali e non apre i file `.fig`.

## 6. Gestione dello stato e annullamento

### **Pairdraw**

Annullamento a comandi inversi: ogni voce contiene ciò che serve per applicare e invertire una modifica. Le operazioni in più passaggi si raggruppano in un unico blocco.

### Penpot

Lo stato è gestito con Potok (una libreria simile a Redux per gli atom di ClojureScript). Gli eventi implementano `UpdateEvent` (puro, stato→stato) o `WatchEvent` (effetti collaterali tramite RxJS). L’annullamento conserva i vettori di modifica inversi (al massimo 50 voci), con transazioni per raggruppare le modifiche rapide e scadenza automatica dopo 20 secondi.

### Verdetto: stato

L’approccio di Pairdraw è più semplice e leggero. Quello di Penpot si presta meglio alla collaborazione (le modifiche sono serializzabili), al prezzo di una maggiore complessità.

## 7. Esperienza di sviluppo

| Metrica                  | Pairdraw                                   | Penpot                                                    |
| ------------------------ | ------------------------------------------ | --------------------------------------------------------- |
| Ambiente di sviluppo     | Toolchain Rust e un checkout di rust-skia  | Docker Compose + JVM + Node + toolchain Rust              |
| Controllo dei tipi       | Compilatore Rust                           | A runtime (schemi Malli)                                  |
| Build                    | Cargo                                      | Avvio della JVM + compilazione CLJS + Rust WASM           |
| Desktop                  | App nativa (Rust, Slint)                   | Non disponibile (solo browser)                            |

## 8. Caratteristiche prestazionali

Sono differenze strutturali, non benchmark: i due editor non sono stati misurati fianco a fianco.

| Scenario              | Pairdraw                  | Penpot                                  |
| --------------------- | ------------------------- | --------------------------------------- |
| Avvio a freddo        | Avvii l’app               | Avvii il server, poi il client e WASM   |
| Percorso operazione   | Nello stesso processo     | Andata e ritorno di rete fino al backend |
| Disegno di un frame   | Chiamata diretta a Skia   | CLJS→JS→FFI WASM→Skia                   |
| Processi da eseguire  | L’app desktop             | JVM + Postgres + Valkey + browser       |
| Uso offline           | Completo (locale)         | Nessuno (dipende dal server)            |

## 9. Cosa fa meglio Penpot

1. **Collaborazione lato server:** modifica multiutente centralizzata con WebSocket, account utente e controllo degli accessi, collaudata su larga scala (Pairdraw non ha collaborazione in tempo reale)
2. **Sistema di plugin:** API completa per plugin con esecuzione isolata e un ecosistema di plugin (Pairdraw non ha plugin)
3. **Self-hosting:** distribuzione basata su Docker per i team (Pairdraw non ha un server)
4. **Maturità:** anni di utilizzo in produzione, collaudato su larga scala

## 10. Scripting ed estensibilità

Il server MCP di Pairdraw dà al tuo agente di programmazione **40 strumenti** per i documenti aperti nell’app, tramite stdio e HTTP, e una CLI ispeziona ed esporta i file dal terminale. Penpot ha un sistema di plugin con esecuzione isolata, ma nessuna API di scripting headless né integrazione MCP.

## Riepilogo

| Aspetto                          | Vincitore    | Motivo                                                           |
| -------------------------------- | ------------ | ---------------------------------------------------------------- |
| **Semplicità dell’architettura** | **Pairdraw** | Un solo processo contro 5 o più servizi                          |
| **Prestazioni di rendering**     | **Pairdraw** | Skia nativo contro DOM SVG (predefinito) o WASM con dati binari  |
| **Manutenibilità del codice**    | **Pairdraw** | Un solo processo contro servizi in 4 o più linguaggi             |
| **Compatibilità con Figma**      | **Pairdraw** | Codec Kiwi nativo contro nessun supporto .fig                    |
| **Esperienza desktop**           | **Pairdraw** | App nativa contro solo browser                                   |
| **Motore di layout**             | **Pairdraw** | Una libreria (taffy) contro una doppia implementazione propria   |
| **Collaborazione**               | Penpot       | Basata su server con controllo degli accessi; Pairdraw non ne ha |
| **Self-hosting**                 | Penpot       | Pronto per Docker; Pairdraw non ha un server                     |
| **Maturità dell’ecosistema**     | Penpot       | Anni di produzione contro una fase iniziale                      |

Pairdraw ha un’architettura più snella: un solo processo nativo, compatibile con Figma per progettazione. Penpot è una piattaforma full-stack con circa 299.000 righe di codice tra Clojure, ClojureScript, Rust e SCSS, oltre a un insieme di servizi Docker, collaborazione in tempo reale e un ecosistema di plugin; **Pairdraw** ha **40 strumenti MCP** per il tuo agente di programmazione, esportazione in SVG e PDF e un’app desktop nativa.
