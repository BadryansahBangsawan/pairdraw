---
title: Capas y páginas
description: Gestionar las capas, las páginas y el panel de propiedades en Pairdraw.
---

# Capas y páginas

El lienzo ocupa la ventana, con las partes flotando encima. El panel izquierdo tiene las pestañas **Capas**, **Recursos**, **Variables** y **Agentes**, el panel de propiedades está a la derecha y las herramientas están en una barra en la parte inferior. Ambos paneles se pueden plegar y arrastrar a otra anchura. Consulta [Paneles laterales](./canvas-navigation#side-panels).

## Panel de capas

La pestaña **Capas** muestra la jerarquía del documento como un árbol.

### Vista de árbol

Los objetos aparecen en un árbol plegable. Haz clic en la flecha junto a un marco, grupo o componente para desplegar o plegar sus hijos.

### Reordenar arrastrando

Arrastra las capas para cambiar su orden. Los objetos más arriba en la lista se dibujan encima.

### Visibilidad

Haz clic en el icono del ojo junto a una capa para ocultarla o mostrarla en el lienzo. Los objetos ocultos siguen en el árbol. El botón de candado de al lado bloquea o desbloquea la capa.

### Renombrar

Haz doble clic en el nombre de una capa para renombrarla en el sitio. Pulsa <kbd>Enter</kbd> o haz clic fuera para confirmar, o <kbd>Escape</kbd> para cancelar.

### Selección sincronizada

Al hacer clic en una capa del panel se selecciona el objeto correspondiente en el lienzo, y viceversa. <kbd>Shift</kbd> + clic selecciona un intervalo.

### Buscar capas {#find-layers}

Pulsa <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), elige **Editar → Buscar capas…** o haz clic en el botón **Buscar capas** para buscar por nombre entre las capas de la página mostrada. Al elegir un resultado se selecciona esa capa y se lleva a la vista.

## Panel de páginas

La lista **Páginas** de la pestaña **Capas** muestra todas las páginas del documento. Se puede plegar, y puedes arrastrar su borde para redimensionarla.

- **Cambiar de página:** haz clic en una página para mostrarla en el lienzo.
- **Añadir página:** pulsa el botón **+**.
- **Eliminar página:** haz clic derecho en una página y elige **Eliminar**; un documento conserva al menos una página.
- **Renombrar página:** haz doble clic en el nombre de la página, o haz clic derecho y elige **Renombrar**.
- **Reordenar páginas:** arrastra una página arriba o abajo.

Una página cuyo nombre son guiones se dibuja como una línea divisoria.

## Documentos y recuperación

Consulta [Inicio](/user-guide/home) para abrir, crear y gestionar archivos.

Un diseño nuevo se conserva como borrador en este ordenador mientras no tiene archivo, así que cerrar su pestaña no pregunta nada. Inicio lista los borradores; abre uno para continuar, o elige **Eliminar borrador** para quitarlo.

En **Ajustes → Archivos y recuperación**, **Guardar una copia de recuperación del trabajo sin guardar** controla los borradores y las copias de recuperación. Cuando Pairdraw ofrece **Recuperar trabajo no guardado**, puedes restaurar un documento o descartar su copia de recuperación.

Un archivo que abriste también guarda una copia de seguridad de los cambios que aún no se han guardado con él. La próxima vez que ese archivo se abra, **Cambios recuperados** ofrece **Guardar** para escribirlos en el archivo, **Guardar como…** para guardarlos como un archivo nuevo, o **No guardar** para dejar el archivo como está y descartar la copia. Cerrar el diálogo conserva la copia para la próxima vez.

La recuperación se queda en este ordenador; no sustituye a guardar un archivo ni a hacer una copia de seguridad.

## Panel de propiedades

El panel de propiedades, a la derecha, muestra las propiedades de la selección. Haz doble clic en el nombre de arriba para renombrar la capa. La barra inferior cambia entre **Diseño**, **Prototipo** y **Código**.

### Pestaña Diseño

Muestra las propiedades de los objetos seleccionados, organizadas en secciones como:

- **Tamaño** y posición: dimensiones, posición y rotación.
- **Diseño:** controles de [disposición automática](./auto-layout).
- **Fuente:** familia, tamaño, peso y espaciado (visible en texto).
- **Relleno:** color sólido, degradados, malla, rellenos de imagen y enlaces a variables.
- **Trazo:** color, grosor, extremos, uniones y guiones.
- **Efectos:** sombra exterior, sombra interior, desenfoque de capa, desenfoque de fondo y desenfoque de primer plano.
- **Apariencia:** opacidad y modo de fusión.
- **Exportar:** consulta [Exportar](./exporting).

Las secciones que no se usan quedan ocultas hasta que las añades desde el menú **…** del panel.

Sin ningún objeto seleccionado, el panel muestra las propiedades de la página, incluido el color de fondo del lienzo.

Para la revisión del diseño, consulta [Revisar diseños](/user-guide/checking-designs).

### Pestaña Código

Muestra la selección como código. Cambia entre **CSS**, **Tailwind**, **JSX** y **HTML**; **Vue** y **React** están en el menú **…**.

## Atajos de teclado

| Acción | Mac | Windows / Linux |
|--------|-----|-----------------|
| Buscar capas | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Panel de capas | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Panel de propiedades | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Consejos

- Usa el panel de capas para encontrar objetos solapados difíciles de seleccionar en el lienzo.
- El [menú contextual](./context-menu) ofrece acciones adicionales para los objetos seleccionados.
- Consulta [Seleccionar y transformar](./selection-and-manipulation) para los atajos de orden (]/[) y los de visibilidad y bloqueo.
