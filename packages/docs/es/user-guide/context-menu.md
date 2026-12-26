---
title: Menú contextual
description: Acciones del menú contextual en Pairdraw — portapapeles, orden, grupos, componentes y más.
---

# Menú contextual

Haz clic con el botón derecho en el lienzo o en una capa de la lista de **Capas** para abrir el menú contextual. Si haces clic derecho sobre un objeto, se selecciona primero. Las acciones que necesitan una selección están desactivadas cuando no hay nada seleccionado.

## Copiar/Pegar como

El submenú **Copiar/Pegar como** ofrece otros formatos de portapapeles y otras formas de pegar:

| Acción | Atajo (Mac) | Atajo (Win/Linux) |
|--------|-------------|-------------------|
| Copiar como texto | — | — |
| Copiar como SVG | — | — |
| Copiar como PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Copiar como JSX | — | — |
| Copiar como HTML | — | — |
| Copiar ID del nodo | — | — |
| Copiar XPath | — | — |
| Copiar propiedades | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Pegar propiedades | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>V</kbd> |
| Pegar y reemplazar | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>R</kbd> |
| Pegar como código | — | — |
| Pegar como texto | — | — |

- **Copiar como PNG:** renderiza a 2× y pone la imagen en el portapapeles del sistema.

## Acciones del portapapeles

| Acción | Atajo (Mac) | Atajo (Win/Linux) |
|--------|-------------|-------------------|
| Copiar | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Cortar | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Pegar aquí | — | — |
| Duplicar | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Eliminar | ⌫ | <kbd>Backspace</kbd> / Delete |

**Pegar aquí** pega en el puntero, centrado en él.

## Copiar y pegar propiedades

Ambas están en el submenú **Copiar/Pegar como**.

- **Copiar propiedades** pone la capa seleccionada en el portapapeles del sistema.
- **Pegar propiedades** aplica el aspecto de la capa copiada a todas las capas seleccionadas.

## Nota para el agente

**Nota para el agente** (<kbd>C</kbd>) empieza una nota sobre la selección. Consulta [Comentarios](/user-guide/comments).

## Orden

El submenú **Orden** mueve los objetos seleccionados dentro de su padre.

| Acción | Atajo (Mac) | Atajo (Win/Linux) |
|--------|-------------|-------------------|
| Adelantar | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd> + <kbd>]</kbd> |
| Traer al frente | ] | ] |
| Atrasar | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Ctrl</kbd> + <kbd>[</kbd> |
| Enviar al fondo | [ | [ |

## Agrupar

| Acción | Atajo (Mac) | Atajo (Win/Linux) |
|--------|-------------|-------------------|
| Agrupar | <kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Selección de marco | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> |
| Desagrupar | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Añadir auto-layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

- **Desagrupar** aparece cuando hay un solo grupo seleccionado.
- **Añadir auto-layout** envuelve la selección en un nuevo marco con [disposición automática](./auto-layout).

## Acciones de componente

Las acciones de componente aparecen en morado, el color de los componentes.

| Acción | Atajo (Mac) | Atajo (Win/Linux) | Disponible en |
|--------|-------------|-------------------|---------------|
| Crear componente | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Una selección que no sea un único componente |
| Combinar como variantes | — | — | Componentes seleccionados |
| Crear instancia | — | — | Un único componente |
| Ir al componente principal | — | — | Instancias |
| Enviar cambios al componente principal | — | — | Instancias con cambios |
| Restablecer todos los cambios | — | — | Instancias con cambios |
| Separar instancia | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>B</kbd> | Instancias |

Consulta [Componentes](./components) para más detalles sobre el trabajo con componentes.

## Visibilidad y bloqueo

| Acción | Atajo (Mac) | Atajo (Win/Linux) |
|--------|-------------|-------------------|
| Ocultar / Mostrar | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Bloquear / Desbloquear | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

La etiqueta cambia según el estado actual del objeto (por ejemplo, «Ocultar» para un objeto visible y «Mostrar» para uno oculto).

## Mover a otra página

El submenú **Mover a página** lista todas las páginas salvo la actual. Aparece cuando el documento tiene más de una página. Elige una página para trasladar a ella los objetos seleccionados.

## Más elementos

Aparecen cuando encajan con la selección:

- **Recortar imagen:** en una capa cuya imagen se puede recortar.
- **Organizar automáticamente:** Separar, Separar y compactar, Agrupar en filas y las disposiciones de flujo, árbol, radial y red.
- **Añadir enlace**, **Editar enlace**, **Abrir enlace**, **Quitar enlace:** en texto.
- **Convertir a vector:** en un relleno de imagen.
- **Imagen con IA:** **Quitar fondo**, **Reemplazar fondo**, **Generar relleno de imagen**.
- **Más acciones:** **Usar como máscara**, **Aplanar**, **Contornear texto**, **Contornear trazo**, **Voltear horizontalmente**, **Voltear verticalmente**.

El clic derecho en una guía seleccionada ofrece **Eliminar guía**.

## Consejos

- El clic derecho en una zona vacía del lienzo da acceso a **Pegar aquí**, útil para colocar contenido en un lugar concreto.
- Las acciones de componente solo aparecen cuando tienen sentido (por ejemplo, «Crear instancia» solo para componentes).
- El menú contextual muestra las teclas de sus comandos: es una buena forma de descubrir atajos que aún no conoces.
