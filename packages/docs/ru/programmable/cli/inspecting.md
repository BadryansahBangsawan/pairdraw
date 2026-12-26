---
title: Просмотр документов
description: Дерево объектов, поиск по имени и типу и просмотр свойств из терминала.
---

# Просмотр документов

CLI позволяет изучать документы дизайна без запуска редактора.

::: tip Установка

```sh
npm install -g @pairdraw/cli
# or
bun add -g @pairdraw/cli
```

:::

## Общие сведения

Краткий обзор — количество страниц, общее число объектов, используемые шрифты и размер файла:

```sh
pairdraw info design.fig
```

`--json` добавляет `diagnostics` — массив `{ kind, count }` для того, что читатель Figma не смог использовать, — и `diagnosticComponents`, массив `{ id, name, count, reasons }`, группирующий те же записи по компоненту. Компонент, который не проходит только из-за слоёв из незагруженной библиотеки, получает `library-not-loaded`. Путь свойства, все слои которого есть в файле, но не под экземпляром, сохранившим его, — это сохранённое состояние из другого содержимого: `diagnostics` оставляет его с причиной `stale-target`, а `diagnosticComponents` исключает его из предупреждения. Текстовый вид показывает количества и имена основных компонентов строкой `Reader notes`. Предупреждения никогда не завершают команду ошибкой; они говорят, что компонент, слот или переменная могут выглядеть иначе.

## Диагностика шрифтов {#font-diagnostics}

Команда сообщает запрошенные начертания, доступные источники, замены и затронутые слои:

```sh
pairdraw fonts design.fig
pairdraw fonts design.fig --json
```

Команда проверяет все страницы документа по шрифтам, доступным на компьютере с CLI, без загрузки онлайн-шрифтов. Начертания получают статус `available`, `substituted` или `unresolved`; вывод JSON содержит `faithful`, `faces` и `issues`.

[Политики шрифтов при экспорте](./exporting#font-substitution-policy) позволяют предупреждать о заменах или отклонять их при растровом экспорте и экспорте в PDF из файла.

## Дерево объектов

Выводит всю иерархию объектов:

```sh
pairdraw tree design.fig
```

```
[0] [page] "Getting started" (0:46566)
  [0] [section] "" (0:46567)
    [0] [frame] "Body" (0:46568)
      [0] [frame] "Introduction" (0:46569)
        [0] [frame] "Introduction Card" (0:46570)
          [0] [frame] "Guidance" (0:46571)
```

## Поиск объектов

По типу:

```sh
pairdraw find design.fig --type TEXT
```

По имени:

```sh
pairdraw find design.fig --name "Button"
```

Оба параметра можно сочетать, чтобы сузить результаты.

## Запросы XPath

Селекторы XPath находят объекты по типу, атрибутам и положению в дереве:

```sh
pairdraw query design.fig "//FRAME"
```

### Полезные шаблоны

**По типу:**

```sh
pairdraw query design.fig "//TEXT"                    # All text nodes
pairdraw query design.fig "//COMPONENT"               # All components
pairdraw query design.fig "//INSTANCE"                # All instances
```

**По атрибутам:**

```sh
pairdraw query design.fig "//FRAME[@width < 300]"                # Frames under 300px wide
pairdraw query design.fig "//*[@cornerRadius > 0]"               # Rounded corners
pairdraw query design.fig "//*[@visible = false]"                # Hidden nodes
pairdraw query design.fig "//TEXT[@fontSize >= 24]"              # Large text
pairdraw query design.fig "//*[@opacity < 1]"                    # Semi-transparent nodes
```

**По имени и текстовому содержимому:**

```sh
pairdraw query design.fig "//TEXT[contains(@name, 'Button')]"    # Name contains 'Button'
pairdraw query design.fig "//TEXT[contains(@text, 'Hello')]"     # Text content contains 'Hello'
```

**По иерархии:**

```sh
pairdraw query design.fig "//SECTION//TEXT"            # Text inside sections
pairdraw query design.fig "//FRAME/TEXT"               # Direct text children of frames
pairdraw query design.fig "//COMPONENT_SET//INSTANCE"  # Instances inside component sets
```

### Доступные атрибуты

`name`, `width`, `height`, `x`, `y`, `visible`, `opacity`, `cornerRadius`, `fontSize`, `fontFamily`, `fontWeight`, `layoutMode`, `itemSpacing`, `paddingTop`, `paddingRight`, `paddingBottom`, `paddingLeft`, `strokeWeight`, `rotation`, `locked`, `blendMode`, `text`, `lineHeight`, `letterSpacing`

### Пример вывода

```
  Found 5 nodes

[0] [frame] "Logo  92×32" (0:9)
[1] [frame] "logo-short-6  31×32" (0:10)
[2] [frame] "wrapper  128×73" (0:20)
[3] [frame] "pen-drawing  148×52" (0:21)
[4] [frame] "surprised-emoji  32×32" (0:26)
```

## Свойства объекта

Показывает все свойства объекта по его идентификатору:

```sh
pairdraw node design.fig --id 1:23
```

## Страницы

Список всех страниц документа:

```sh
pairdraw pages design.fig
```

Команды, работающие с одной страницей — `tree`, `find`, `query`, `analyze overlaps`, `export`, `eval`, `tool call` и команды `diff`, сравнивающие слои, — принимают её как `--page` с именем или `--page-id` с идентификатором из `pairdraw pages`, но не оба сразу. Например:

```sh
pairdraw tree design.fig --page "Components"
pairdraw find design.fig --page-id 0:46566 --type TEXT
```

## Переменные

Список переменных дизайна и их коллекций:

```sh
pairdraw variables design.fig
```

## Запущенное приложение

Эти команды читают файлы. О работе с документом, открытым в приложении, см. [Управление приложением](/programmable/cli/app-control).

## Проверка качества

Проверка документов на проблемы с именами, компоновкой, структурой и доступностью:

```sh
pairdraw lint design.fig
pairdraw lint design.pen --preset strict
pairdraw lint design.fig --rule color-contrast
pairdraw lint design.fig --list-rules
pairdraw lint design.fig --fix -o fixed.fig
```

Добавьте `--json`, чтобы получить машиночитаемый вывод: каждое сообщение содержит `fix` и `suggestions` в виде данных. `--fix` применяет безопасные исправления — привязывает цвета к подходящим переменным цвета и округляет геометрию до целых пикселей — и записывает результат в файл `.fig`, указанный в `-o`.

## Предупреждения импорта

Когда команда открывает файл `.pen`, в котором названо что-то неразрешимое, она выводит предупреждение в stderr, а stdout оставляет для результата: переменные, которые файл не определяет (читаются со своими запасными значениями), файлы изображений, которые она не может прочитать (их заливки пропускаются), и типы узлов, которых этот читатель не знает (читаются как рамки-заглушки). Команда всё равно завершается успешно, поэтому проверяйте stderr, если файл выглядит не так, как ожидалось.

```sh
pairdraw info design.pen 2>warnings.txt
```

## Вывод JSON

Все команды поддерживают `--json` для машиночитаемого вывода — передавайте результат в `jq`, сценарии CI или другие программы:

```sh
pairdraw tree design.fig --json | jq '.[] | .name'
```
