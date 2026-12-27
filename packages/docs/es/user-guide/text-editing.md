---
title: Edición de texto
description: Crear y editar texto con formato enriquecido, fuentes y edición directa en Pairdraw.
play: text
---

# Edición de texto

Crea objetos de texto y edítalos directamente en el lienzo con soporte completo de texto enriquecido.

<PlayCanvas />

## Crear texto

Pulsa <kbd>T</kbd> para activar la herramienta Texto y haz clic en el lienzo. Aparece un objeto de texto vacío con el cursor parpadeando: empieza a escribir enseguida.

## Edición directa

Haz doble clic en un objeto de texto existente para entrar en el modo de edición, o selecciónalo y pulsa <kbd>Enter</kbd>. Haz clic fuera del objeto de texto, o pulsa <kbd>Escape</kbd>, para guardar y salir.

## Mover el cursor

| Acción | Mac | Windows / Linux |
|--------|-----|-----------------|
| Izquierda/derecha | <kbd>←</kbd> / <kbd>→</kbd> | <kbd>←</kbd> / <kbd>→</kbd> |
| Arriba/abajo | <kbd>↑</kbd> / <kbd>↓</kbd> | <kbd>↑</kbd> / <kbd>↓</kbd> |
| Por palabras | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>Ctrl</kbd> + <kbd>→</kbd> |
| Inicio/final de línea | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Home</kbd> / <kbd>End</kbd> |

Mantén <kbd>Shift</kbd> con cualquier tecla de movimiento para ampliar la selección.

## Seleccionar texto

- **Un clic** dentro de un objeto de texto sitúa el cursor.
- **Clic y arrastrar** selecciona un intervalo de texto.
- **Doble clic** en una palabra la selecciona.
- **Triple clic** selecciona todo el texto del objeto.

## Formato de texto enriquecido

Aplica formato al texto seleccionado o, si no hay nada seleccionado, cambia el estilo de todo el objeto.

| Acción | Mac | Windows / Linux |
|--------|-----|-----------------|
| Negrita | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>B</kbd> |
| Cursiva | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd> + <kbd>I</kbd> |
| Subrayado | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Ctrl</kbd> + <kbd>U</kbd> |

El tachado no tiene atajo de teclado; usa el botón **S**.

El formato se aplica por carácter.

Los botones **B / I / U / S** están en **Detalles del texto**, en el panel de propiedades. Añade **Detalles del texto** desde el menú **…** del panel si está oculto.

## Enlaces

El texto puede enlazar a una página web o a una dirección de correo, en el texto entero o en los caracteres seleccionados. Con la capa seleccionada, elige **Añadir enlace** en **Detalles del texto** del panel de propiedades, o en el menú del lienzo. El editor de enlaces se abre bajo el texto: escribe una dirección — un dominio sin más o `nombre@host` gana su `https://` o `mailto:` — y pulsa <kbd>Enter</kbd> para aplicarlo, o <kbd>Escape</kbd> para cerrar sin cambios. El editor también edita el enlace más adelante y lo elimina.

⌘-clic (Ctrl-clic en Windows y Linux) sobre un enlace en el lienzo lo abre.

## Operaciones de edición

| Acción | Mac | Windows / Linux |
|--------|-----|-----------------|
| Borrar la palabra anterior al cursor | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Borrar hasta el inicio de la línea | <kbd>⌘</kbd><kbd>⌫</kbd> | — |
| Cortar | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Copiar | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Pegar | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd> |

## Redimensionado y truncamiento

El control **Redimensionado** (**Crecer**, **Ajustar**, **Fijo**) define cómo el cuadro de texto sigue a su contenido:

- **Anchura automática:** el cuadro crece para que cada línea quepa en una sola línea (el autoajuste de anchura y altura de Figma).
- **Altura automática:** la anchura queda fija y el cuadro crece a lo alto cuando el texto salta de línea.
- **Fijo:** el cuadro conserva el tamaño que le des.

**Truncamiento**, en **Detalles del texto**, recorta el texto que desborda el cuadro: **Ending** añade una elipsis, y **Líneas máximas** limita cuántas líneas se dibujan antes de truncar.

## Selector de fuentes

Abre el selector de fuentes en la sección **Fuente** del panel de propiedades para cambiar la familia tipográfica. El selector ofrece:

- **Filtro de búsqueda:** escribe para acotar la lista de fuentes.
- **Vista previa:** cada nombre de fuente se dibuja con su propia tipografía.
- **Filtros:** muestra las fuentes del archivo, las del ordenador o las fuentes en línea.
- **Fuente actual:** aparece marcada con una señal de verificación.

## Variables de familia tipográfica

Una familia tipográfica puede venir de una variable de texto. En la sección **Fuente**, elige **Aplicar variable** y escoge una variable cuyo valor sea el nombre de una familia. El texto sigue entonces a la variable: cambiar el modo de la variable o su valor cambia la familia, y el editor carga las fuentes de la nueva familia.

## Texto sobre una ruta

Las capas de texto sobre ruta importadas de Figma conservan la disposición curva de sus glifos. Se trata de soporte para capas de texto sobre ruta ya importadas, no de una herramienta de dibujo para colocar texto sobre una ruta nueva.

## Peso de la fuente

Cambia el peso de la fuente en la sección **Fuente** del panel de propiedades. Los pesos disponibles dependen de la familia elegida (por ejemplo, Regular, Medium, Bold, Black).

## Fuentes variables

Cuando la fuente del texto es variable, como Inter, **Detalles del texto** muestra sus ejes (peso, tamaño óptico, anchura y otros que tenga la fuente). Escribe o arrastra un valor para fijarlo. El tamaño óptico muestra **Auto** mientras sigue al tamaño de fuente; escribe un valor o elige **Fijo** para mantenerlo.

## Origen de las fuentes

- **Fuente predeterminada:** Inter viene con la aplicación.
- **Fuentes del sistema:** las fuentes instaladas en tu ordenador.
- **Fuentes en línea:** Google Fonts, Fontsource, Bunny Fonts y Fontshare.

Activa o desactiva **Descargar las fuentes que faltan**, y elige los proveedores, en **Ajustes → Fuentes**, que se abre con el engranaje de la sección **Fuente**.

## Fuentes del documento

Suelta un archivo TTF, OTF, WOFF o WOFF2 sobre el lienzo para añadir su familia al propio documento: aparece en el selector de fuentes y viaja dentro del archivo `.fig`. Las fuentes que lleva el documento no necesitan instalación ni proveedor.

## Fuentes que faltan y sustituciones

Cuando una familia o un estilo solicitado no se puede cargar, Pairdraw muestra un aviso en lugar de dibujar en silencio una fuente alternativa.

Despliega el aviso para ver cada fuente afectada y su sustituta activa. Usa **Seleccionar capas** para localizar todos los objetos de texto afectados, **Reemplazar fuentes** para cambiar una fuente por otra disponible, o **Reintentar fuentes** después de cambiar el acceso a la red o los ajustes de los proveedores.

## Reemplazar fuentes

**Reemplazar fuentes** se abre desde el aviso de fuentes que faltan y desde el pie de cualquier menú de familias tipográficas. Lista todas las familias y estilos que usa el documento, con las fuentes que faltan primero y el número de capas de texto que dibujan con cada una. Las que faltan están seleccionadas de forma predeterminada y apuntan a Inter Regular; cualquier fila se puede desmarcar o apuntar a otra familia y estilo.

Al aplicar los reemplazos se cambian todos los lugares donde aparece la fuente de origen (la fuente propia de cada capa de texto, cada rango de caracteres que la sustituye y los estilos de texto) en un solo paso que se puede deshacer. Las demás fuentes conservan sus rangos de caracteres.

## Consejos

- El formato de texto enriquecido se conserva al abrir y guardar archivos `.fig`.
- Consulta [Componentes](./components) para ver cómo funcionan las sustituciones de texto en las instancias.
