# Primeros pasos

## Descargar la aplicación de escritorio

La [página de descargas](/es/download) muestra los archivos de la última versión, con tu propio sistema en primer lugar.

| Sistema | Procesador | Archivos |
| --- | --- | --- |
| macOS | Apple silicon, Intel | `.dmg`, `.zip` |
| Windows | x64, ARM64 | `-setup.exe`, `.msi` |
| Linux | x64, ARM64 | `.AppImage`, `.deb`, `.rpm`, `.tar.gz` |

Cada versión incluye un archivo `SHA256SUMS` para comprobar las descargas.

La versión de macOS todavía no está firmada ni notarizada, así que macOS bloquea el primer inicio. Abre Pairdraw una vez y elige después **Abrir igualmente** en **Ajustes del Sistema → Privacidad y seguridad**; en macOS 13 y 14 también sirve hacer clic derecho en Pairdraw en Aplicaciones y elegir **Abrir**. Los instaladores de Windows tampoco están firmados: cuando SmartScreen avise, elige **Más información** y luego **Ejecutar de todas formas**.

El elemento **About**, en el menú de la aplicación en macOS, muestra la versión instalada. **Buscar actualizaciones…**, en el mismo menú y en **Ayuda** en Windows y Linux, instala una versión más reciente. Una copia descomprimida del `.tar.gz` no puede reemplazarse a sí misma y abre en su lugar la página de la versión.

Después de actualizar desde 0.22.5, el primer inicio trae tus ajustes, archivos recientes, borradores, copias de recuperación y bibliotecas de componentes. Los chats de IA, las skills y las pestañas abiertas se quedan atrás, igual que las claves guardadas fuera del llavero del sistema. Los datos anteriores solo se leen, nunca se cambian.

## Requisitos del sistema {#system-requirements}

| Plataforma | Requisito |
| --- | --- |
| macOS | macOS 13 Ventura o posterior |
| Windows | Windows 10 o posterior |
| Linux | Ubuntu 22.04 o una distribución igual de reciente (glibc 2.35), WebKitGTK 2.38 o posterior (API 4.1) |

- Los paquetes `.deb` y `.rpm` instalan WebKitGTK y GTK con ellos. WebKitGTK dibuja las páginas del navegador integrado, y sin él la aplicación no arranca.
- En Linux, el lienzo necesita un controlador de Vulkan u OpenGL. Los diálogos de abrir y guardar vienen del portal XDG de tu escritorio o, si no hay portal, de `zenity`. Las claves que escribes en los ajustes las guarda GNOME Keyring o KWallet.
- En Windows, el navegador integrado y la importación de páginas web usan WebView2, que Windows 11 ya tiene y los instaladores añaden donde falta.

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
