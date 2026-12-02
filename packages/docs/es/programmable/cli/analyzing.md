---
title: Analizar documentos con la CLI
description: Auditar colores, tipografía, espaciado y patrones repetidos en archivos .fig.
---

# Analizar documentos con la CLI

Los comandos `analyze` auditan un sistema de diseño completo desde el terminal: encuentran inconsistencias, extraen la paleta real y señalan los componentes que esperan a ser extraídos.

## Colores

```sh
pairdraw analyze colors design.fig
```

Encuentra todos los colores del archivo, cuenta su uso y muestra un histograma visual:

```
#1d1b20  ██████████████████████████████ 17155×
#49454f  ██████████████████████████████ 9814×
#ffffff  ██████████████████████████████ 8620×
#6750a4  ██████████████████████████████ 3967×
```

## Tipografía

```sh
pairdraw analyze typography design.fig
```

Enumera cada combinación de familia, tamaño y peso con su número de usos. Sirve para detectar estilos de texto aislados que convendría unificar.

## Espaciado

```sh
pairdraw analyze spacing design.fig
```

Audita los valores de separación y de margen interno en los marcos con auto layout. Ayuda a identificar inconsistencias en la escala de espaciado, por ejemplo una separación suelta de `13px` entre valores que por lo demás son `8/16/24`.

## Estructuras repetidas

```sh
pairdraw analyze clusters design.fig
```

Encuentra patrones de objetos repetidos que podrían extraerse como componentes:

```
3771× frame "container" (100% match)
     size: 40×40, structure: Frame > [Frame]

2982× instance "Checkboxes" (100% match)
     size: 48×48, structure: Instance > [Frame]
```

## Memoria de diseño

La memoria de diseño de un documento enumera los colores, fuentes, tamaños de fuente, espaciados y radios de esquina que los agentes pueden usar allí, si una edición con otro valor se deshace o solo se advierte, las decisiones registradas y los marcos fijados como ejemplos. Se configura en el panel de diseño sin nada seleccionado:

```sh
pairdraw design-memory design.fig
pairdraw design-memory design.fig --json
```

`pairdraw lint` informa de las capas cuyos valores la incumplen. Como la CLI la ejecuta una persona, `pairdraw tool call` y `pairdraw eval` nunca deshacen una edición por la memoria: los valores fuera de ella vuelven como advertencias `design_memory` (en `eval`, por stderr), y el comando termina con 0. Añade `--enforce-design-memory` para que la llamada falle y no escriba nada cuando use un color o una fuente que la memoria rechaza, como en una comprobación de CI. Las ejecuciones de `pairdraw agent` rechazan esas ediciones, igual que los agentes de la app.

## Salida JSON

Todos los comandos de análisis admiten `--json` para obtener una salida legible por máquinas:

```sh
pairdraw analyze colors design.fig --json
```

Pásala a `jq`, úsala en comprobaciones de CI o en scripts que impongan presupuestos de tokens de diseño.

Estos análisis no modifican el archivo. Para transformaciones usa [`eval`](./scripting).
