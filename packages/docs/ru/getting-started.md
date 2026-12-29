# Начало работы

## Скачать приложение для компьютера

На [странице загрузки](/ru/download) перечислены файлы последней версии, причём файлы для вашей системы показаны первыми.

Сборка для macOS ещё не подписана и не нотаризована, поэтому macOS блокирует первый запуск: щёлкните Pairdraw в папке «Программы» правой кнопкой и выберите **Открыть** или разрешите запуск в **Системных настройках → Конфиденциальность и безопасность**. Каждая версия содержит файл `SHA256SUMS` для проверки загрузок.

Пункт **О программе** в меню приложения в macOS показывает установленную версию. Новую версию установите со страницы загрузки.

## Системные требования {#system-requirements}

| Платформа | Требование                 |
| --------- | -------------------------- |
| macOS     | macOS 13 Ventura или новее |

## Сборка из исходного кода {#building-from-source}

### Что потребуется

- [Bun](https://bun.sh/) (менеджер пакетов и среда выполнения)
- [Rust](https://rustup.rs/) (только для приложения для компьютера)

## Установка

```sh
git clone https://github.com/BadryansahBangsawan/pairdraw.git
cd pairdraw
bun install
```

## Сервер для разработки

```sh
bun run dev
```

По адресу `http://localhost:1420` откроется веб-редактор, из кода которого собран Vue SDK.

## Доступные команды

| Команда                         | Назначение                                                  |
| ------------------------------- | ----------------------------------------------------------- |
| `bun run dev`                   | Сервер разработки с HMR                                     |
| `bun run build`                 | Сборка для публикации                                       |
| `bun run check`                 | Lint (oxlint) и проверка типов (TypeScript 7)               |
| `bun run test`                  | E2E-тесты визуальной регрессии (Playwright)                 |
| `bun run test:update`           | Заново создать эталонные снимки экрана                      |
| `bun run test:unit`             | Модульные тесты (bun:test)                                  |
| `bun run docs:dev`              | Сервер разработки документации                              |
| `bun run docs:build`            | Локальная сборка документации (быстрая проверочная сборка)  |
| `bun run docs:build:production` | Сборка документации для публикации, включая файлы для LLM   |

## Приложение для компьютера

Приложение для компьютера написано на Rust, с интерфейсом на Slint и нативной отрисовкой Skia; его исходный код находится в `rust/`. Оно собирается с копией репозитория rust-skia в `rust/target/skia-src`, которой нет в свежем клоне.

```sh
cargo test --release --manifest-path rust/desktop/Cargo.toml   # Tests
bun run generate:icons --target desktop                        # App icons, needed once
PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native \
  cargo build --release --manifest-path rust/mcp/Cargo.toml -p pairdraw-mcp-stdio
PAIRDRAW_MCP_PROGRAM=rust/mcp/target/release/pairdraw-mcp \
  sh rust/desktop/packaging/macos/bundle.sh <built program> <folder>
```

Последняя команда помещает собранную программу в **Pairdraw Native.app** в папке `<folder>` с ad-hoc-подписью.
