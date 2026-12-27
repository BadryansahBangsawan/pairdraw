# Pairdraw y Penpot: comparación de arquitectura y rendimiento

¿Por qué comparar? Pairdraw existe porque las plataformas de diseño cerradas controlan lo que es posible. Entender las diferencias de arquitectura muestra qué puede hacer de otro modo una alternativa abierta y local.

Otras comparaciones, con datos comprobados el 25/11/2026: [Pairdraw frente a Paper](/overview/comparison-paper), [frente a Figma](/overview/comparison-figma), [frente a pen.dev](/overview/comparison-pen-dev). Las reglas de base están en [Open by Design](/overview/open-by-design).

::: info Renderizador WASM de Penpot
Penpot 2.x incluye el renderizador Rust/Skia WASM `render-wasm/v1`, que se activa mediante opciones del servidor o el parámetro de URL `?wasm=true`. El antiguo renderizador SVG sigue siendo el predeterminado. Esta página tiene en cuenta ambos.
:::

## 1. Arquitectura

### Pairdraw: cliente monolítico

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

**Todo en un solo proceso.** Sin servidor, sin base de datos y sin Docker. El grafo de escena es una estructura de Rust en memoria, dibujada con Skia nativo y dispuesta con taffy.

### Penpot: cliente-servidor distribuido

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

**Un mínimo de 5 servicios.** PostgreSQL para la persistencia, Redis (Valkey) para publicación/suscripción y caché, MinIO para almacenar recursos, un servidor JVM, un exportador Node.js (Chromium sin interfaz para renderizar en el servidor) y la interfaz en ClojureScript. El entorno de desarrollo requiere Docker Compose con una red personalizada.

### Veredicto: arquitectura

La arquitectura de un solo proceso de Pairdraw elimina:

- la latencia de red entre interfaz y servidor;
- el coste de serializar y deserializar en los límites entre servicios;
- la complejidad de orquestar contenedores;
- el coste de consultar la base de datos en cada operación.

La arquitectura de Penpot está optimizada para **despliegues multiusuario alojados en un servidor**. Pairdraw está optimizado para un **rendimiento local inmediato**.

## 2. Proceso de renderizado

### Pairdraw: Rust → Skia nativo

- El renderizador llama a Skia desde Rust y dibuja en una textura de GPU que muestra la interfaz.
- No hay límite de JavaScript ni de WebAssembly, ni serialización para renderizar.

### Penpot: JS (compilado desde CLJS) → Rust WASM → Skia

Penpot 2.x incluye un renderizador Rust/Skia WASM (`render-wasm/v1`) que se activa mediante opciones del servidor o `?wasm=true`. Cuando está activado, las formas se renderizan así:

```
ClojureScript (compiled to JS)
  → decompose to primitives + binary-pack into WASM linear memory
  → Rust WASM (via Emscripten C FFI)
  → skia-safe (Rust Skia bindings)
  → Skia (WebGL)
```

Cuando está desactivado (lo predeterminado), las formas se renderizan como un árbol DOM de SVG mediante React/Reagent: cada forma es un elemento DOM.

- **1 cruce de límite** (JS → WASM), con un coste de serialización explícito: los UUID se dividen en 4×u32, las transformaciones en 6×f32, los rellenos y contornos se empaquetan en binario y las propiedades básicas se agrupan en una estructura de 104 bytes por forma.
- Sistema de renderizado por teselas con áreas de interés.
- 11 superficies de renderizado separadas (rellenos, contornos, sombras, etc.).
- Estado global mutable mediante el patrón `unsafe { STATE.as_mut() }`.
- Motor de renderizado en Rust de 22.000 líneas.

El sistema de teselas de Penpot (`TileViewbox`, `TileTextureCache`, `TILE_SIZE_MULTIPLIER`) renderiza de antemano las teselas alrededor de la vista y almacena texturas en caché (hasta 1024 entradas).

### Veredicto: renderizado

Ambos proyectos dibujan con Skia. Pairdraw lo llama de forma nativa desde Rust. Penpot descompone los datos de ClojureScript en estructuras empaquetadas en binario, las escribe en la memoria lineal de WASM y renderiza con un motor Rust de 22.000 líneas. Con WASM desactivado (lo predeterminado), Penpot renderiza las formas como un árbol DOM de SVG. El sistema de teselas de Penpot puede ganar en lienzos extremadamente grandes (más de 100.000 formas) en los que solo se ve una zona pequeña, pero su coste es considerable.

## 3. Grafo de escena y modelo de datos

### **Pairdraw**

- Un grafo de escena de Rust indexado por el id del nodo.
- Los GUID siguen el formato `sessionID:localID` de Figma.
- Acceso directo a las propiedades, sin capas de indirección.

### Penpot

```clojure
;; 20+ type definition files in common/src/app/common/types/
;; shapes_builder.cljc, shapes_helpers.cljc
;; Separate type systems for: color, component, container, fills,
;; grid, modifiers, objects_map, page, path, etc.
```

- Datos repartidos por `common/` (49.600 líneas de .cljc).
- Módulos de geometría separados para la disposición flex (unos 6 archivos), la disposición en cuadrícula (unos 5 archivos), restricciones, límites, esquinas y efectos.
- Validación de esquemas en tiempo de ejecución (Malli).
- Los datos tienen que cruzar el límite CLJS→Rust para renderizarse.

### Veredicto: modelo de datos

Pairdraw lee y escribe directamente el esquema Kiwi de Figma. Penpot mantiene su propio sistema de tipos en Clojure, ClojureScript y Rust, y tiene que sincronizar a mano los tres.

## 4. Motor de disposición

### Pairdraw: taffy

Flexbox y CSS Grid mediante la biblioteca taffy, dentro del proceso.

### Penpot: doble implementación

1. **ClojureScript** (common): `flex_layout/` (6 archivos), `grid_layout/` (más de 5 archivos), implementaciones propias.
2. **Rust WASM**: `flex_layout.rs` (741 líneas), `grid_layout.rs` (843 líneas), reimplementadas desde cero.

Penpot mantiene **dos motores de disposición independientes** (CLJS y Rust) que deben producir resultados idénticos.

### Veredicto: disposición

Pairdraw delega la disposición en una biblioteca (taffy). Penpot mantiene más de 3.000 líneas de código de disposición propio duplicado en dos lenguajes.

## 5. Formato de archivo y compatibilidad con Figma

### **Pairdraw**

- **Formato binario Kiwi nativo**: la misma serialización que Figma usa internamente.
- Importación y exportación directas de archivos `.fig` mediante el códec Kiwi.
- Pegado desde el portapapeles de Figma (lee el binario Kiwi de Figma desde el portapapeles).
- El códec Kiwi cubre el esquema de mensajes multijugador de Figma (Pairdraw no se conecta a los servidores de Figma).

### Penpot

- **Archivo ZIP** (archivos `.penpot`) con manifiestos JSON, datos JSON por archivo, recursos binarios y miniaturas (formato v3).
- SVG para el renderizado y la exportación predeterminados (hay un renderizador WASM opcional).
- Sin importación nativa de `.fig`.
- Tres versiones del formato (v1 Transit heredado, v2 y v3 JSON dentro de ZIP) con un sistema de migración.

### Veredicto: formato de archivo

Pairdraw tiene una ventaja importante: lee archivos de Figma de forma nativa e incluso pega datos del portapapeles de Figma. Penpot requiere exportar e importar a mano y no puede abrir archivos `.fig`.

## 6. Gestión del estado y deshacer

### **Pairdraw**

Deshacer con comandos inversos: cada entrada guarda lo necesario para aplicar y revertir un cambio. Soporte de lotes para operaciones de varios pasos.

### Penpot

La gestión del estado usa Potok (una biblioteca tipo Redux para átomos de ClojureScript). Los eventos implementan `UpdateEvent` (estado→estado puro) o `WatchEvent` (efectos secundarios mediante RxJS). Deshacer almacena vectores de cambios inversos (50 entradas como máximo), con transacciones que agrupan los cambios rápidos y caducan solas a los 20 segundos.

### Veredicto: estado

El enfoque de Pairdraw es más sencillo y cuesta menos. El de Penpot se adapta mejor a la colaboración (los cambios son serializables), pero a costa de más complejidad.

## 7. Experiencia de desarrollo

| Métrica                  | Pairdraw                                       | Penpot                                             |
| ------------------------ | ---------------------------------------------- | -------------------------------------------------- |
| Entorno de desarrollo    | Herramientas de Rust y una copia de rust-skia  | Docker Compose + JVM + Node + herramientas de Rust |
| Comprobación de tipos    | Compilador de Rust                             | En tiempo de ejecución (esquemas Malli)            |
| Compilación              | Cargo                                          | Arranque de la JVM + compilación CLJS + Rust WASM  |
| Escritorio               | Aplicación nativa (Rust, Slint)                | No disponible (solo navegador)                     |

## 8. Características de rendimiento

Son diferencias de estructura, no mediciones: ningún editor se ha medido frente al otro.

| Escenario                   | Pairdraw                  | Penpot                                         |
| --------------------------- | ------------------------- | ---------------------------------------------- |
| Arranque en frío            | Abrir la aplicación       | Arrancar el servidor y luego el cliente y WASM |
| Recorrido de una operación  | Dentro del proceso        | Ida y vuelta por la red hasta el servidor      |
| Fotograma                   | Llamada directa a Skia    | CLJS→JS→WASM FFI→Skia                          |
| Procesos en marcha          | La app de escritorio      | JVM + Postgres + Valkey + navegador            |
| Funcionamiento sin conexión | Completo (local primero)  | Ninguno (depende del servidor)                 |

## 9. Qué hace mejor Penpot

1. **Colaboración en el servidor:** edición multiusuario centralizada con WebSockets, cuentas de usuario y control de acceso, probada a escala (Pairdraw no tiene colaboración en directo).
2. **Sistema de plugins:** API de plugins completa con ejecución aislada y un ecosistema de plugins (Pairdraw no tiene plugins).
3. **Alojamiento propio:** despliegue para equipos basado en Docker (Pairdraw no tiene servidor).
4. **Madurez:** años de uso en producción, probado a escala.

## 10. Scripts y extensibilidad

El servidor MCP de Pairdraw da a tu agente de programación **40 herramientas** para los documentos abiertos en la aplicación, por stdio y HTTP, y una CLI examina y exporta archivos desde la terminal. Penpot tiene un sistema de plugins con ejecución aislada, pero no una API de scripts sin interfaz ni integración MCP.

## Resumen

| Dimensión                          | Ganador      | Motivo                                                               |
| ---------------------------------- | ------------ | -------------------------------------------------------------------- |
| **Simplicidad de la arquitectura** | **Pairdraw** | Un solo proceso frente a 5 o más servicios                           |
| **Rendimiento de renderizado**     | **Pairdraw** | Skia nativo frente a DOM de SVG (predeterminado) o WASM empaquetado en binario |
| **Mantenibilidad del código**      | **Pairdraw** | Un solo proceso frente a servicios en 4 o más lenguajes              |
| **Compatibilidad con Figma**       | **Pairdraw** | Códec Kiwi nativo frente a ningún soporte de `.fig`                  |
| **Experiencia de escritorio**      | **Pairdraw** | Aplicación nativa frente a solo navegador                            |
| **Motor de disposición**           | **Pairdraw** | Una biblioteca (taffy) frente a doble implementación propia          |
| **Colaboración**                   | Penpot       | Basada en servidor con control de acceso; Pairdraw no tiene ninguna  |
| **Alojamiento propio**             | Penpot       | Listo para Docker; Pairdraw no tiene servidor                        |
| **Madurez del ecosistema**         | Penpot       | Años de producción frente a una fase temprana                        |

Pairdraw es más ligero en su arquitectura: un solo proceso nativo, compatible con Figma por diseño. Penpot es una plataforma completa con unas 299.000 líneas en Clojure, ClojureScript, Rust y SCSS, además de una flota de servicios Docker, colaboración en tiempo real y un ecosistema de plugins; **Pairdraw** tiene **40 herramientas MCP** para tu propio agente de programación, exportación SVG y PDF, y una aplicación de escritorio nativa.
