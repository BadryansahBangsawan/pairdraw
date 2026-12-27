---
title: Seleccionar y transformar
description: Seleccionar, mover, redimensionar, rotar, duplicar y ordenar objetos en Pairdraw.
---

# Seleccionar y transformar

Los objetos seleccionados se pueden mover, redimensionar, rotar, duplicar y organizar en el lienzo.

## Selección

- **Un clic** en un objeto lo selecciona (y deselecciona todo lo demás). Un clic dentro de un marco de primer nivel selecciona un hijo directo de ese marco, como un marco anidado o un grupo, y no la capa más profunda; para seleccionar un marco de primer nivel, haz clic en su título, en cualquier punto si está vacío, o en sus huecos y su relleno si tiene disposición automática.
- **Doble clic** baja un nivel, igual que otro clic dentro de un marco, componente o instancia seleccionados.
- <kbd>⌘</kbd> + clic (<kbd>Ctrl</kbd> + clic en Windows y Linux) selecciona la capa más profunda bajo el puntero.
- <kbd>Shift</kbd> + clic añade o elimina un objeto de la selección.
- **Doble clic en el nombre de un marco o componente** sobre el lienzo para renombrarlo en el sitio.
- **Selección rectangular:** arrastra sobre una zona libre del lienzo para dibujar un rectángulo de selección; al soltar se seleccionan los objetos que intersecta. Si empieza dentro de un marco de primer nivel sin disposición automática o de una sección, selecciona las capas de ese contenedor; desde la página, un marco o una sección que contiene capas solo se selecciona si queda totalmente dentro.
- <kbd>⌘</kbd> + arrastrar (<kbd>Ctrl</kbd> + arrastrar en Windows y Linux) crea una selección rectangular que elige las capas anidadas más profundas que toca.
- <kbd>⌘</kbd><kbd>A</kbd> selecciona todos los objetos de la página actual.
- <kbd>Enter</kbd> selecciona los hijos de las capas seleccionadas; en un vector edita la ruta y en un texto edita el texto.
- <kbd>Shift</kbd> + <kbd>Enter</kbd> o <kbd>\\</kbd> selecciona el padre de las capas seleccionadas.
- <kbd>Tab</kbd> / <kbd>Shift</kbd> + <kbd>Tab</kbd> selecciona la hermana siguiente o anterior, bajando o subiendo por el panel de capas y volviendo a empezar en los extremos.
- **Un clic en una zona libre** cancela la selección.

## Mover

- **Arrastra** un objeto seleccionado para moverlo (todos los objetos seleccionados se mueven juntos).
- Las **teclas de flecha** desplazan la selección el desplazamiento pequeño, 1 px si no lo cambias.
- <kbd>Shift</kbd> + flechas desplazan el desplazamiento grande, 10 px si no lo cambias.

Ambas distancias se ajustan en **Ajustes → Lienzo → Teclas de flecha**.

## Redimensionar

La selección muestra ocho tiradores: cuatro en las esquinas y cuatro en el centro de los lados. Arrastra uno para redimensionar.

- Mantén <kbd>Shift</kbd> al arrastrar un tirador de esquina para conservar las proporciones.

## Herramienta Escalar

Pulsa <kbd>K</kbd>, o elige **Escalar** en el menú de la herramienta Mover de la barra, para escalar capas con todo su contenido: tamaños de texto, trazos, efectos, radios de esquina y espaciado del diseño automático crecen y se reducen con la capa.

Mientras la herramienta Escalar está activa, el panel de propiedades muestra el ancho y el alto de la selección, un factor de escala y una cuadrícula de anclaje. Escribir un ancho o un alto escala la selección proporcionalmente; el factor acepta `2`, `2x` o `200%`. La cuadrícula de anclaje elige el punto que se queda en su sitio. Cada escalado es un solo paso de deshacer.

## Meter y sacar de marcos

Un objeto arrastrado entra en el marco que hay bajo el puntero al soltarlo, y sale de su marco cuando lo sueltas fuera.

- <kbd>Shift</kbd> + arrastrar: limita el movimiento a un eje.
- Mantén <kbd>Space</kbd> mientras arrastras: los objetos se quedan en sus padres actuales.
- <kbd>⌃</kbd> + arrastrar (<kbd>Ctrl</kbd> + arrastrar en Windows y Linux): desactiva el ajuste magnético; si lo sueltas en un marco con disposición automática, el objeto se posiciona de forma absoluta.

## Rotar

Sitúa el puntero justo fuera de un tirador de esquina hasta que aparezca el cursor de rotación y arrastra.

- Con <kbd>Shift</kbd> + arrastrar, la rotación se ajusta en pasos de 15°.

## Duplicar

- <kbd>Alt</kbd> + arrastrar (<kbd>⌥</kbd> + arrastrar en Mac) duplica el objeto seleccionado y mueve la copia.
- <kbd>⌘</kbd><kbd>D</kbd> duplica en la misma posición; la copia de un marco de primer nivel solo, en la página o en una sección, va al primer espacio libre a su derecha.

Los duplicados conservan su nombre. Duplicar así un componente principal crea una instancia de él.

## Pegar

<kbd>⌘</kbd><kbd>V</kbd> conserva la posición copiada. Al pegar en un marco seleccionado, los objetos conservan su desplazamiento respecto al marco del que se copiaron y se centran en cualquier eje en el que no quepan; los objetos que quedarían fuera de la vista se centran en ella. Usa **Pegar aquí** del [menú contextual](./context-menu) para pegar en la posición del puntero.

## Eliminar

Pulsa <kbd>Backspace</kbd> o <kbd>Delete</kbd> para eliminar todos los objetos seleccionados.

## Orden

Cambia el orden de apilamiento de los objetos dentro de su padre:

- **]** lleva la selección al frente (arriba de la lista de hermanos).
- **[** la envía al fondo (abajo de la lista de hermanos).

## Visibilidad y bloqueo

- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> cambia la visibilidad. Los objetos ocultos no se renderizan, pero siguen en el panel de capas.
- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> cambia el bloqueo. Los objetos bloqueados no se pueden seleccionar ni mover en el lienzo.

## Mover a otra página

Mueve los objetos seleccionados a otra página desde el [menú contextual](./context-menu). Los objetos pasan al lienzo de la página de destino.

## Editar varias capas

Con varias capas seleccionadas, el panel de propiedades muestra lo que tienen en común e indica **Mixto** donde difieren; una edición las cambia todas en un solo paso de deshacer.

- Cuando las capas forman una fila o una columna, **Espaciado** muestra el hueco entre ellas; al escribir un valor se reparten de forma uniforme a partir de la primera capa.
- **Colores de la selección** lista los colores usados en la selección. Cambiar uno lo recolorea en todos los sitios de la selección donde se usa.

Con varias capas seleccionadas, una barra junto a la selección tiene botones para alinearlas y **Ordenar**.

## Secciones

Una sección incorpora las capas hermanas que cubre por completo cuando la dibujas, la mueves o la redimensionas sobre ellas.

## Atajos

| Acción | macOS | Windows / Linux |
|--------|-------|-----------------|
| Seleccionar todo | <kbd>⌘</kbd><kbd>A</kbd> | <kbd>Ctrl</kbd> + <kbd>A</kbd> |
| Duplicar | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Duplicar y mover | <kbd>⌥</kbd> + arrastrar | <kbd>Alt</kbd> + arrastrar |
| Herramienta Escalar | <kbd>K</kbd> | <kbd>K</kbd> |
| Mover en un solo eje | <kbd>⇧</kbd> + arrastrar | <kbd>Shift</kbd> + arrastrar |
| Conservar el padre actual | <kbd>Space</kbd> al arrastrar | <kbd>Space</kbd> al arrastrar |
| Mover sin ajuste magnético | <kbd>⌃</kbd> + arrastrar | <kbd>Ctrl</kbd> + arrastrar |
| Eliminar | <kbd>⌫</kbd> / Delete | <kbd>Backspace</kbd> / Delete |
| Mover 1 px | <kbd>Arrow keys</kbd> | Flechas |
| Mover 10 px | <kbd>⇧</kbd> + flechas | <kbd>Shift</kbd> + <kbd>Arrow</kbd> keys |
| Llevar al frente | ] | ] |
| Enviar al fondo | [ | [ |
| Visibilidad | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Bloqueo | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

## Consejos

- Usa el panel de [Capas y páginas](./layers-and-pages) para ver y reordenar objetos que se solapan.
- Consulta el [Menú contextual](./context-menu) para acciones adicionales como agrupar o crear componentes.
