# Primeros pasos

## Descargar la aplicación de escritorio

La [página de descargas](/es/download) muestra los archivos de la última versión, con tu propio sistema en primer lugar.

La versión de macOS todavía no está firmada ni notarizada, así que macOS bloquea el primer inicio: haz clic derecho en Pairdraw en Aplicaciones y elige **Abrir**, o permítelo en **Ajustes del Sistema → Privacidad y seguridad**. Cada versión incluye un archivo `SHA256SUMS` para comprobar las descargas.

El elemento **About**, en el menú de la aplicación en macOS, muestra la versión instalada. Instala una versión más reciente desde la página de descargas.

## Requisitos del sistema {#system-requirements}

| Plataforma | Requisito                    |
| ---------- | ---------------------------- |
| macOS      | macOS 13 Ventura o posterior |

## Compilación desde el código fuente {#building-from-source}

### Requisitos

- [Bun](https://bun.sh/) (gestor de paquetes y runtime)
- [Rust](https://rustup.rs/) (solo para la aplicación de escritorio)

## Instalación

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Servidor de desarrollo

```sh
bun run dev
```

Abre el editor web, de cuyo código sale el SDK de Vue, en `http://localhost:1420`.

## Comandos disponibles

| Comando                         | Descripción                                                              |
| ------------------------------- | ------------------------------------------------------------------------ |
| `bun run dev`                   | Servidor de desarrollo con HMR                                           |
| `bun run build`                 | Versión de producción                                                    |
| `bun run check`                 | Lint (oxlint) y comprobación de tipos (TypeScript 7)                     |
| `bun run test`                  | Regresión visual E2E (Playwright)                                        |
| `bun run test:update`           | Regenerar las capturas de referencia                                     |
| `bun run test:unit`             | Pruebas unitarias (bun:test)                                             |
| `bun run docs:dev`              | Servidor de desarrollo de la documentación                               |
| `bun run docs:build`            | Generar la documentación en local (compilación rápida de validación)     |
| `bun run docs:build:production` | Generar la documentación para publicarla, incluidos los archivos para LLM |

## Aplicación de escritorio

La aplicación de escritorio está escrita en Rust, con una interfaz Slint y dibujo con Skia nativo; su código fuente está en `rust/`. Se compila contra una copia de rust-skia en `rust/target/skia-src`, que un clon recién hecho no tiene.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # App icons, needed once
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

El último comando coloca un programa compilado en **Pairdraw Native.app** dentro de `<folder>`, con una firma ad hoc.
