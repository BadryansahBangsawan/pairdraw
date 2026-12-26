# Pairdraw et Penpot : architecture et performances

Pourquoi comparer ? Pairdraw existe parce que les plateformes de design fermées décident de ce qui est possible. Comprendre les différences d’architecture montre ce qu’une alternative ouverte et locale peut faire autrement.

Autres comparaisons, avec des faits vérifiés le 25/11/2026 : [Pairdraw face à Paper](/overview/comparison-paper), [face à Figma](/overview/comparison-figma), [face à pen.dev](/overview/comparison-pen-dev). Les règles de fond sont sur [Open by Design](/overview/open-by-design).

::: info Moteur WASM de Penpot
Penpot 2.x inclut un moteur de rendu Rust/Skia WASM (`render-wasm/v1`) qui s’active par des options serveur ou le paramètre d’URL `?wasm=true`. L’ancien moteur SVG reste celui par défaut. Cette page couvre les deux.
:::

## 1. Architecture

### Pairdraw : un client monolithique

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

**Tout tient dans un seul processus.** Pas de serveur, pas de base de données, pas de Docker. Le graphe de scène est une structure Rust en mémoire, dessinée avec Skia natif et disposée avec taffy.

### Penpot : client-serveur distribué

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

**Au moins cinq services.** PostgreSQL pour la persistance, Redis (Valkey) pour la diffusion de messages et le cache, MinIO pour le stockage des ressources, un serveur JVM, un exportateur Node.js (Chromium sans interface pour le rendu côté serveur) et l’interface ClojureScript. L’environnement de développement exige Docker Compose avec un réseau personnalisé.

### Verdict : architecture

L’architecture à processus unique de Pairdraw supprime :

- la latence réseau entre l’interface et le serveur
- le coût de sérialisation et de désérialisation aux frontières entre services
- la complexité de l’orchestration de conteneurs
- le coût des requêtes en base de données à chaque opération

L’architecture de Penpot est optimisée pour les **déploiements multiutilisateurs hébergés sur un serveur**. Pairdraw est optimisé pour des **performances locales instantanées**.

## 2. Chaîne de rendu

### Pairdraw : Rust → Skia natif

- Le moteur de rendu appelle Skia depuis Rust et dessine dans une texture GPU que l’interface affiche
- Aucune frontière JavaScript ou WebAssembly, et aucune sérialisation pour le rendu

### Penpot : JS (compilé depuis CLJS) → Rust WASM → Skia

Penpot 2.x inclut un moteur de rendu Rust/Skia WASM (`render-wasm/v1`), à activer par des options serveur ou `?wasm=true`. Lorsqu’il est activé, les formes sont rendues par cette chaîne :

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

Lorsqu’il est désactivé (par défaut), les formes sont rendues sous forme d’arbre DOM SVG via React/Reagent : chaque forme est un élément DOM.

- **Une seule frontière franchie** (JS → WASM), avec un coût de sérialisation explicite : les UUID sont découpés en 4×u32, les transformations en 6×f32, les remplissages et contours sont encodés en binaire, et les propriétés de base sont regroupées dans une structure de 104 octets par forme
- Un système de rendu par tuiles avec des zones d’intérêt
- Onze surfaces de rendu distinctes (remplissages, contours, ombres, etc.)
- Un état global mutable via le motif `unsafe { STATE.as_mut() }`
- Un moteur de rendu Rust de 22 000 lignes

Le système de tuiles de Penpot (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) prérend les tuiles autour de la zone visible et met les textures en cache (jusqu’à 1 024 entrées).

### Verdict : rendu

Les deux projets dessinent avec Skia. Pairdraw l’appelle nativement depuis Rust. Penpot décompose les données ClojureScript en structures encodées en binaire, les écrit dans la mémoire linéaire WASM et effectue le rendu avec un moteur Rust de 22 000 lignes. Lorsque WASM est désactivé (par défaut), Penpot rend les formes sous forme d’arbre DOM SVG. Le système de tuiles de Penpot peut l’emporter sur des canevas extrêmement grands (plus de 100 000 formes) dont seule une petite partie est visible, mais son surcoût est important.

## 3. Graphe de scène et modèle de données

### **Pairdraw**

- Un graphe de scène Rust indexé par identifiant de nœud
- Des GUID au format Figma `sessionID:localID`
- Un accès direct aux propriétés, sans couche d’indirection

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Données réparties dans `common/` (49 600 lignes de `.cljc`)
- Modules de géométrie distincts pour la disposition flex (environ 6 fichiers), la disposition en grille (environ 5 fichiers), les contraintes, les limites, les coins et les effets
- Validation des schémas à l’exécution (Malli)
- Les données doivent franchir la frontière CLJS → Rust pour le rendu

### Verdict : modèle de données

Pairdraw lit et écrit directement le schéma Kiwi de Figma. Penpot maintient son propre système de types en Clojure, ClojureScript et Rust, ce qui impose de synchroniser les trois à la main.

## 4. Moteur de disposition

### Pairdraw : taffy

Flexbox et CSS Grid par la bibliothèque taffy, dans le même processus.

### Penpot : double implémentation

1. **ClojureScript** (common) : `flex_layout/` (6 fichiers), `grid_layout/` (5 fichiers ou plus), des implémentations maison
2. **Rust WASM** : `flex_layout.rs` (741 lignes), `grid_layout.rs` (843 lignes), réécrits de zéro

Penpot maintient **deux moteurs de disposition indépendants** (CLJS et Rust) qui doivent produire des résultats identiques.

### Verdict : disposition

Pairdraw délègue la disposition à une bibliothèque (taffy). Penpot maintient plus de 3 000 lignes de code de disposition maison, dupliquées dans deux langages.

## 5. Format de fichier et compatibilité Figma

### **Pairdraw**

- **Format binaire Kiwi natif** : la même sérialisation que celle utilisée en interne par Figma
- Import et export directs des fichiers `.fig` grâce au codec Kiwi
- Collage depuis le presse-papiers de Figma (lecture du binaire Kiwi de Figma dans le presse-papiers)
- Le codec Kiwi couvre le schéma des messages multijoueurs de Figma (Pairdraw ne se connecte pas aux serveurs de Figma)

### Penpot

- **Archive ZIP** (fichiers `.penpot`) contenant des manifestes JSON, des données JSON par fichier, des ressources binaires et des miniatures (format v3)
- SVG pour le rendu et l’export par défaut (moteur WASM disponible en option)
- Pas d’import `.fig` natif
- Trois versions de format (v1 Transit historique, v2, v3 JSON dans un ZIP) avec un système de migration

### Verdict : format de fichier

Pairdraw a un avantage net : il lit nativement les fichiers Figma et peut même coller les données du presse-papiers de Figma. Penpot exige un export et un import manuels et ne peut pas ouvrir les fichiers `.fig`.

## 6. Gestion de l’état et annulation

### **Pairdraw**

Annulation par commandes inverses : chaque entrée contient ce qu’il faut pour appliquer et inverser une modification. Les lots regroupent les opérations en plusieurs étapes.

### Penpot

La gestion de l’état utilise Potok (une bibliothèque à la Redux pour les atomes ClojureScript). Les événements implémentent `UpdateEvent` (état → état, sans effet de bord) ou `WatchEvent` (effets de bord via RxJS). L’annulation stocke des vecteurs de changements inverses (50 entrées au maximum), avec des transactions qui regroupent les changements rapides et expirent automatiquement après 20 secondes.

### Verdict : état

L’approche de Pairdraw est plus simple et moins coûteuse. Celle de Penpot convient mieux à la collaboration (les changements sont sérialisables), au prix d’une plus grande complexité.

## 7. Expérience de développement

| Mesure                     | Pairdraw                                   | Penpot                                       |
| -------------------------- | ------------------------------------------ | -------------------------------------------- |
| Mise en place              | Outils Rust et une copie de rust-skia      | Docker Compose, JVM, Node et outils Rust     |
| Vérification des types     | Compilateur Rust                           | À l’exécution (schémas Malli)                |
| Build                      | Cargo                                      | Démarrage JVM, compilation CLJS et Rust WASM |
| Bureau                     | Application native (Rust, Slint)           | Aucun (navigateur uniquement)                |

## 8. Performances

Ce sont des différences de structure, pas des mesures : aucun des deux éditeurs n’a été mesuré face à l’autre.

| Scénario               | Pairdraw                           | Penpot                                      |
| ---------------------- | ---------------------------------- | ------------------------------------------- |
| Démarrage à froid      | Lancer l’application               | Démarrer le serveur, puis le client et WASM |
| Chemin d’une opération | Dans le processus                  | Aller-retour réseau vers le serveur         |
| Rendu d’une image      | Appel direct à Skia                | CLJS → JS → WASM FFI → Skia                 |
| Processus à lancer     | L’application de bureau            | JVM, Postgres, Valkey et navigateur         |
| Hors ligne             | Complet (architecture locale)      | Aucun (dépend du serveur)                   |

## 9. Ce que Penpot fait mieux

1. **Collaboration côté serveur :** édition multiutilisateur centralisée avec WebSockets, comptes utilisateurs et contrôle d’accès, éprouvée à grande échelle (Pairdraw n’a pas de collaboration en direct)
2. **Système de plugins :** API de plugins complète avec exécution isolée et écosystème de plugins (Pairdraw n’a pas de plugins)
3. **Auto-hébergement :** déploiement d’équipe basé sur Docker (Pairdraw n’a pas de serveur)
4. **Maturité :** des années d’utilisation en production, éprouvé à grande échelle

## 10. Scripts et extensibilité

Le serveur MCP de Pairdraw donne à votre agent de code **39 outils** pour les documents ouverts dans l’application, en stdio et HTTP, et une CLI examine et exporte des fichiers depuis le terminal. Penpot a un système de plugins avec exécution isolée, mais pas d’API de scripts sans interface ni d’intégration MCP.

## Résumé

| Domaine                          | Gagnant      | Pourquoi                                                          |
| -------------------------------- | ------------ | ----------------------------------------------------------------- |
| **Simplicité de l’architecture** | **Pairdraw** | Un seul processus contre au moins cinq services                   |
| **Performances de rendu**        | **Pairdraw** | Skia natif contre DOM SVG (par défaut) ou WASM encodé en binaire  |
| **Maintenabilité du code**       | **Pairdraw** | Un seul processus contre des services dans au moins 4 langages    |
| **Compatibilité Figma**          | **Pairdraw** | Codec Kiwi natif contre aucune prise en charge de `.fig`          |
| **Expérience bureau**            | **Pairdraw** | Application native contre navigateur uniquement                   |
| **Moteur de disposition**        | **Pairdraw** | Une bibliothèque (taffy) contre une double implémentation maison  |
| **Collaboration**                | Penpot       | Basée sur un serveur avec contrôle d’accès ; Pairdraw n’en a pas  |
| **Auto-hébergement**             | Penpot       | Prêt pour Docker ; Pairdraw n’a pas de serveur                    |
| **Maturité de l’écosystème**     | Penpot       | Des années de production contre un stade précoce                  |

Pairdraw est plus léger sur le plan de l’architecture : un seul processus natif, compatible avec Figma par conception. Penpot est une plateforme complète d’environ 299 000 lignes en Clojure, ClojureScript, Rust et SCSS, avec une flotte de services Docker, la collaboration en temps réel et un écosystème de plugins ; **Pairdraw** a **39 outils MCP** pour votre propre agent de code, l’export SVG et PDF, et une application de bureau native.
