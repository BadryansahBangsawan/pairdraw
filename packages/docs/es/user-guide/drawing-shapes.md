---
title: Dibujar formas
description: Crear rectángulos, elipses, líneas, marcos, secciones, polígonos y estrellas en Pairdraw.
play: shapes
---

# Dibujar formas

La barra de herramientas en la parte inferior del lienzo ofrece herramientas para crear formas, marcos y secciones. Selecciona una herramienta y haz clic y arrastra sobre el lienzo para dibujar.

<PlayCanvas />

## Herramientas

| Herramienta | Tecla | Resultado |
|-------------|-------|-----------|
| Rectángulo | <kbd>R</kbd> | Dibuja un rectángulo |
| Elipse | <kbd>O</kbd> | Dibuja una elipse |
| Línea | <kbd>L</kbd> | Dibuja una línea |
| Marco | <kbd>F</kbd> o <kbd>A</kbd> | Dibuja un marco (contenedor de otros objetos) |
| Sección | <kbd>Shift</kbd> + <kbd>S</kbd> | Dibuja una sección (incorpora las capas hermanas que cubre por completo) |

## Colocar imágenes

Elige **Archivo › Colocar imagen…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd>, o <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>K</kbd> en Windows y Linux) o pulsa el botón de imagen de la barra de herramientas y escoge archivos PNG, JPEG, WebP, GIF, AVIF o SVG. Se colocan uno al lado del otro, en un solo paso que se puede deshacer. También puedes soltar archivos de imagen en el lienzo.

La herramienta **Nota adhesiva** está junto a Texto en la barra. No tiene tecla en un archivo de diseño.

## Menú de formas

El menú de la herramienta Rectángulo en la barra incluye formas adicionales:

- **Polígono:** crea un polígono de 3 lados por defecto (un triángulo).
- **Estrella:** crea una estrella de 5 puntas con un radio interior de 0,38.

Polígono y Estrella no tienen atajo de teclado; se eligen en ese menú.

## Personalizar la barra de herramientas

Haz clic derecho en la barra y elige **Personalizar barra de herramientas…**, o abre **Ajustes → Lienzo → Barra de herramientas**, para cambiarla:

- Desactiva el interruptor de una herramienta para ocultarla. Las herramientas ocultas conservan sus atajos de teclado. **Mover** siempre se muestra.
- Arrastra una herramienta para reordenarla. Si la sueltas dentro de un cuadro, se une a ese menú; si la sueltas entre cuadros, pasa a ser un botón propio; si la sueltas sobre otra herramienta, las dos comparten un menú.
- El menú **⋯** de una herramienta la sube o la baja, la agrupa o la desagrupa.

**Restablecer** recupera la disposición original.

## Dibujo con restricciones

Mantén <kbd>Shift</kbd> mientras arrastras para restringir la forma:

- Rectángulo → cuadrado (mismo ancho y alto).
- Elipse → círculo.
- Línea → se ajusta en pasos de 45°.

## Propiedades de las formas

Después de dibujar una forma, selecciónala para editar sus propiedades en el panel de propiedades.

### Relleno

Cualquier forma puede tener relleno. La sección de relleno admite:

- **Color sólido:** elígelo en el selector de color HSV o escribe un valor hexadecimal. El selector también muestra los colores del documento.
- **Degradado:** lineal, radial, angular o diamante, con paradas editables. Mientras el selector del degradado está abierto, el lienzo muestra sus tiradores: arrastra un extremo o un punto de radio para moverlo, mantén <kbd>Shift</kbd> para girarlo en pasos de 15° y arrastra el cuadrado de una parada para deslizarla por la línea.
- **Malla:** una cuadrícula de puntos de color que se mezcla sobre la capa. La pestaña **Malla** muestra cada punto: elige uno para cambiar su color, o cambia **Columnas** y **Filas** (hasta 4 en cada sentido).
- **Imagen:** elige un archivo de imagen como relleno, o pega una dirección en **URL de la imagen** y pulsa **Cargar** para descargar de la web una imagen de hasta 64 MB.


Un relleno de imagen se coloca en uno de cinco modos: **Rellenar** cubre la capa y recorta la imagen, **Ajustar** muestra la imagen entera dentro de la capa, **Estirar** estira la imagen entera a las proporciones de la capa, **Recortar** te deja elegir la parte de la imagen que se muestra y **Mosaico** repite la imagen.

Para recortar o reencuadrar una imagen en el lienzo, haz doble clic en la capa, pulsa <kbd>Enter</kbd> con ella seleccionada o elige **Recortar imagen** en su menú contextual o en su relleno de imagen. La imagen aparece entera, atenuada fuera de la capa. Arrastra los tiradores de la capa para recortar, arrastra la imagen para moverla detrás de la capa y arrastra los puntos de esquina de la imagen para escalarla. <kbd>Enter</kbd> o <kbd>Esc</kbd> termina.

### Contorno

Añade un contorno a cualquier forma. Sus propiedades son:

- **Grosor:** común o por lado con **Lados del trazo**.
- **Color:** color sólido con opacidad.
- **Alineación:** **Interior**, **Centro** o **Exterior** respecto al borde de la forma.
- **Extremos:** ninguno, redondo, cuadrado, flecha de líneas o flecha equilátera.
- **Uniones:** en ángulo, biselada o redonda.
- **Guiones:** longitud del trazo y del hueco.

### Radio de esquina

Disponible para rectángulos, marcos, componentes, instancias, polígonos y estrellas. Pulsa el botón de esquinas independientes para ajustar cada esquina (superior izquierda, superior derecha, inferior izquierda, inferior derecha) por separado; las esquinas de un polígono o una estrella comparten un radio, que también redondea sus esquinas interiores.

En el lienzo, pasa el puntero por un rectángulo seleccionado para ver un tirador dentro de cada esquina y arrastra uno para redondear las esquinas. Las esquinas iguales cambian juntas y las distintas de una en una; mantén <kbd>⌥</kbd> para intercambiar ambos comportamientos y <kbd>⇧</kbd> para redondear a decenas. Un polígono o una estrella tiene un solo tirador de radio, debajo de su punta superior, que redondea todas sus esquinas; arrastra el tirador de su siguiente punta alrededor del centro para cambiar el número de puntas, y el tirador de la primera punta interior de una estrella hacia el centro o alejándolo para cambiar su proporción. Los tiradores se ocultan mientras la forma mide menos de 108 píxeles en pantalla; acerca el zoom para alcanzarlos.

### Arcos de elipse

Selecciona una elipse para ver su arco en el panel de propiedades: **Inicio** es el ángulo en el que empieza el arco, en grados; **Barrido** es la parte de la vuelta completa que cubre, en porcentaje; y **Proporción** es el tamaño del hueco central, como porcentaje de la elipse, para anillos y gráficos de rosquilla. Escribe un valor o usa los tiradores de la elipse en el lienzo.

### Efectos

Añade efectos visuales desde la sección **Efectos**:

- **Sombra exterior:** desplazamiento, radio de desenfoque, extensión y color.
- **Sombra interior:** los mismos controles, renderizada dentro de la forma.
- **Desenfoque de capa:** desenfoca el objeto entero.
- **Desenfoque de fondo:** desenfoca el contenido que hay detrás del objeto.
- **Desenfoque** (de primer plano): desenfoca el contenido que hay delante.

Pulsa **+** para añadir un efecto. Pulsa el icono del ojo para activar o desactivar un efecto.

## Marcos y secciones

Los **marcos** son contenedores. Arrastra formas a un marco para convertirlas en hijos, o empieza a dibujar dentro de uno: una forma nueva entra en el marco que hay bajo el punto donde empiezas. Dibujar un marco sobre objetos existentes mete dentro los no bloqueados que cubre por completo. Los marcos nuevos recortan su contenido (desactiva **Recortar contenido** para que los hijos se vean fuera), y admiten [disposición automática](./auto-layout).

Elige la herramienta Marco para ver en el panel de propiedades preajustes plegables para teléfonos, tabletas, escritorios, presentaciones, relojes, papel, redes sociales, recursos de Figma Community y dispositivos archivados. Al elegir un preajuste se crea un marco de ese tamaño y se vuelve a la herramienta Mover.

Las **secciones** son contenedores que incorporan las capas hermanas que cubren por completo al dibujarlas, moverlas o redimensionarlas. Sirven para organizar lienzos grandes en zonas lógicas.

## Atajos de teclado

| Acción | Mac | Windows / Linux |
|--------|-----|-----------------|
| Herramienta Rectángulo | <kbd>R</kbd> | <kbd>R</kbd> |
| Herramienta Elipse | <kbd>O</kbd> | <kbd>O</kbd> |
| Herramienta Línea | <kbd>L</kbd> | <kbd>L</kbd> |
| Herramienta Marco | <kbd>F</kbd> o <kbd>A</kbd> | <kbd>F</kbd> o <kbd>A</kbd> |
| Herramienta Sección | <kbd>⇧</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>S</kbd> |
| Restringir a cuadrado/círculo | <kbd>Shift</kbd> + arrastrar | <kbd>Shift</kbd> + arrastrar |

## Consejos

- Las secciones pueden estar en la página o dentro de otra sección, no dentro de marcos.
- Usa marcos con [disposición automática](./auto-layout) para crear diseños adaptables.
- [Exporta](./exporting) formas o grupos sueltos como imágenes desde el panel de propiedades.
