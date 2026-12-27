# Compatibilidad con Figma

Comparación, función por función, de las capacidades de Figma Design con el estado actual de la implementación en Pairdraw.

::: tip Leyenda de estados
✅ Compatible — funciona de principio a fin · 🟡 Parcial — existe el comportamiento principal, pero faltan algunas funciones · 🔲 No implementado
:::

**Cobertura:** 142 de 158 funciones de Figma abordadas — 122 ✅ completas, 20 🟡 parciales y 16 🔲 pendientes. Actualizado: 2026-12-26.

## Interfaz y navegación

| Función | Estado | Notas |
| --- | --- | --- |
| Barra de herramientas de diseño | ✅ | Barra inferior: Mover, Marco/Sección, formas, Pluma/Lápiz, Texto, Mano y Comentario; personalizable y con selector de iconos |
| Panel de capas (barra lateral izquierda) | ✅ | Pestaña **Capas** del panel izquierdo: árbol desplegable, reordenación por arrastre e interruptor de visibilidad; anchura ajustable |
| Panel de páginas | ✅ | Añadir, eliminar y renombrar páginas; vista propia por página |
| Panel de propiedades (barra lateral derecha) | ✅ | Apariencia, Relleno, Trazo, Efectos, Tipografía, Diseño, guías de disposición, Restricciones, Posición, Máscara, Propiedades del componente, Colores de la selección y Exportar; anchura ajustable |
| Zoom y desplazamiento | ✅ | <kbd>Ctrl</kbd> + rueda, pellizco, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100 %) / <kbd>⌘</kbd><kbd>1</kbd> (ajustar) / <kbd>⌘</kbd><kbd>2</kbd> (selección), <kbd>Space</kbd> + arrastrar, botón central y herramienta Mano (<kbd>H</kbd>) |
| Reglas del lienzo | ✅ | Reglas superior e izquierda con bandas de la selección e indicadores de coordenadas |
| Color de fondo del lienzo | ✅ | Fondo por página desde el panel de propiedades |
| Guías del lienzo | ✅ | Arrastra guías desde las reglas al lienzo o a los marcos; seleccionar, mover, duplicar, eliminar y deshacer; se guardan en `.fig` |
| Menú de acciones / paleta de comandos | ✅ | <kbd>⌘</kbd><kbd>K</kbd> abre **Buscar o ejecutar**, con acciones del editor y de la aplicación |
| Menú contextual | ✅ | Clic derecho con acciones de portapapeles, orden, agrupación, componentes, visibilidad, bloqueo y mover a otra página |
| Atajos de teclado | 🟡 | Herramientas, herramienta de zoom, edición, operaciones booleanas, aplanar, máscaras, componentes, alineación, orden, navegación y formato de texto; se cambian en **Ajustes → Atajos** |
| Buscar y reemplazar | 🟡 | Buscar capas (<kbd>⌘</kbd><kbd>F</kbd>) busca por nombre en las capas de la página mostrada; no hay búsqueda ni reemplazo de texto |
| Vista de contornos de capas | 🔲 | Vista de estructura alámbrica de todas las capas |
| Miniaturas de archivo personalizadas | 🔲 | Los archivos guardados muestran su primera página, como los de Figma sin página Cover; no hay selector de miniatura |
| Valores de desplazamiento con las flechas | ✅ | Distancias de paso pequeño y grande en **Teclas de flecha**, en **Ajustes → Lienzo**; 1 px y 10 px de forma predeterminada |
| Menú de la aplicación | ✅ | Menús Archivo, Editar, Ver, Objeto, Texto y Organizar |
| Herramientas de IA | 🟡 | Los agentes de programación trabajan en el documento abierto a través del servidor MCP integrado; fotos de archivo, vectorización de imágenes, y generación de imágenes, eliminación y sustitución de fondos y generación de SVG con tus propias claves de servicios de imagen; sin chat ni búsqueda con IA integrados |

## Capas y formas

| Función | Estado | Notas |
| --- | --- | --- |
| Herramientas de forma (rectángulo, elipse, línea, polígono, estrella) | ✅ | Todas las formas básicas; número de lados del polígono y radio interior de la estrella configurables |
| Marcos | ✅ | Recorte del contenido, sistema de coordenadas propio y preajustes de creación y tamaño como los de Figma |
| Grupos | ✅ | <kbd>⌘</kbd><kbd>G</kbd> agrupa y <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> desagrupa |
| Secciones | ✅ | Etiquetas de título, adopción automática de nodos superpuestos y texto adaptado a la luminancia |
| Herramienta de arco (arcos, semicírculos, anillos) | ✅ | arcData con ángulos inicial y final y radio interior |
| Máscaras | ✅ | Usar como máscara (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>); máscaras de tipo alfa, vectorial y de luminancia en la sección Máscara |
| Tipos de capa y jerarquía | ✅ | Árbol de capas anidado con los tipos de capa de Figma |
| Selección de capas | ✅ | Clic, clic con mayúsculas y selección por recuadro |
| Alineación y posición | ✅ | Posición, rotación y dimensiones en el panel de propiedades |
| Copiar y pegar objetos | ✅ | Portapapeles estándar y formato binario Kiwi de Figma; copiar como texto/SVG/PNG/JSX/HTML |
| Escalar capas proporcionalmente | 🟡 | Redimensionar con mayúsculas mantiene las proporciones; la herramienta Escala (<kbd>K</kbd>) escala trazos, efectos y texto |
| Bloquear y desbloquear capas | ✅ | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> alterna el bloqueo; los nodos bloqueados no se seleccionan ni se mueven desde el lienzo |
| Mostrar u ocultar capas | ✅ | Icono del ojo en el panel de capas y atajo <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> |
| Renombrar capas | ✅ | Doble clic para renombrar en el panel de capas; <kbd>Enter</kbd>, <kbd>Escape</kbd> o perder el foco confirman |
| Traer al frente / Enviar al fondo | ✅ | Atajos ] y [; también en el menú contextual |
| Mover a una página | ✅ | Mover los nodos seleccionados entre páginas desde el menú contextual |
| Restricciones (cambio de tamaño adaptable) | ✅ | Izquierda, derecha, centro, estirar y escalar en cada eje, en la sección Restricciones; se aplican al cambiar el tamaño del padre, también en instancias |
| Selección inteligente (distribuir/alinear) | 🟡 | Alinear, distribuir y **Ordenar** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) desde el panel y el menú Organizar; sin tiradores de separación de selección inteligente |
| Guías de disposición (columnas, filas, cuadrícula) | ✅ | Cuadrículas, columnas y filas en marcos con cantidad, tipo, margen, medianil y color; estilos de cuadrícula; varios marcos a la vez |
| Medir distancias entre capas | ✅ | Mantén <kbd>⌥</kbd> y pasa el cursor para ver las distancias desde la selección |
| Editar objetos en bloque | ✅ | Panel de propiedades con selección múltiple: editar posición, tamaño, apariencia, relleno, trazo y efectos de varios nodos; los valores comunes se muestran normalmente y los distintos como «Mixto» |
| Identificar objetos coincidentes | 🔲 | Buscar capas similares |
| Copiar y pegar propiedades | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> a través del portapapeles del sistema, hacia y desde Figma: rellenos, trazos, efectos, esquinas, estilos, variables, diseño automático entre marcos y estilo de texto entre capas de texto |
| Relaciones padre-hijo | ✅ | Jerarquía completa con parentIndex y cambio de padre arrastrando |

## Herramientas vectoriales

| Función | Estado | Notas |
| --- | --- | --- |
| Redes vectoriales | ✅ | Modelo compatible con Figma, no simples trazados |
| Herramienta Pluma | ✅ | Puntos de esquina, curvas de Bézier y trazados abiertos o cerrados |
| Herramienta Lápiz | ✅ | Trazos a mano alzada suavizados en curvas; <kbd>⇧</kbd> para líneas rectas |
| Editar capas vectoriales | 🟡 | Seleccionar y arrastrar puntos, tiradores, segmentos y regiones; <kbd>⌘</kbd> curva; Suprimir divide trazados; la pluma los prolonga; sin reflejo ni controles de esquina por punto |
| Operaciones booleanas (unión, resta, intersección, exclusión) | ✅ | Menú Objeto (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) y control del panel; el resultado sigue siendo una capa booleana editable |
| Aplanar capas | ✅ | Aplanar (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) desde el menú Objeto y el del lienzo |
| Convertir trazos en trazados | ✅ | Contornear trazo sustituye cada capa con trazo por su relleno y un vector del trazo, conservando rotación, opacidad y efectos |
| Convertir texto en trazados | ✅ | Contornear texto convierte el texto en vectores de glifos a partir de los contornos de la fuente |
| Herramienta creadora de formas | 🔲 | Herramienta booleana interactiva |
| Desplazar trazado | 🔲 | Contraer o expandir un trazado vectorial |
| Simplificar trazado | 🔲 | Reducir el número de puntos vectoriales |

## Texto y tipografía

| Función | Estado | Notas |
| --- | --- | --- |
| Herramienta de texto y edición directa | ✅ | Edición en el lienzo, cursor, selección y selección de palabras, arrastrar para seleccionar, doble y triple clic y rangos de estilo de texto enriquecido (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, botón **S**) |
| Texto en un trazado | 🟡 | Importa, renderiza, selecciona, redimensiona, edita y exporta `TEXT_PATH` de Figma; editar caracteres requiere que los contornos de la fuente referenciada estén disponibles en local |
| Renderizado de texto (Paragraph API) | ✅ | Disposición de párrafos de Skia para la composición de glifos, los saltos de línea y las métricas |
| Carga de fuentes (fuentes del sistema) | ✅ | Inter de forma predeterminada, fuentes instaladas en el sistema y fuentes web descargadas |
| Familia y peso de la fuente | ✅ | Selector de fuentes con búsqueda y muestras; selección de peso en el panel de propiedades |
| Tamaño de fuente y altura de línea | ✅ | Editables en la sección de tipografía |
| Alineación del texto | ✅ | Izquierda, centro, derecha y justificado; alineación vertical arriba, centro y abajo |
| Estilos de texto | 🟡 | Estilo por carácter al editar; aplica estilos de texto con nombre de `.fig`, bibliotecas y tokens de diseño, y crea uno a partir de la selección; no hay interfaz para editar un estilo |
| Modos de tamaño del texto (auto, fijo, ajustar) | ✅ | Anchura automática, Altura automática y tamaño Fijo en Diseño |
| Listas con viñetas y numeradas | ✅ | Listas anidadas con viñetas y numeradas, con separación de lista y de párrafo y marcadores colgantes; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd> |
| Enlaces en el texto | ✅ | Añadir, editar o quitar un enlace web o de correo en un texto entero o en un rango desde el panel Tipografía o el menú del lienzo; los enlaces se conservan en `.fig`, el portapapeles y HTML |
| Emojis y símbolos inteligentes | ✅ | Los emojis en color se dibujan con la fuente de emojis del sistema, se editan como un solo carácter y se conservan en `.fig` y el portapapeles |
| Funciones OpenType | 🟡 | Todas las funciones que define un archivo se renderizan y se conservan; el panel solo activa o desactiva ligaduras, alternativas contextuales e interletraje |
| Fuentes variables | ✅ | Los estilos con nombre se dibujan con los valores de sus ejes y el tamaño óptico sigue al tamaño de fuente, como en Figma; la sección Tipografía ajusta cualquier eje y el tamaño óptico se puede fijar a mano |
| Soporte de texto CJK | ✅ | Las fuentes CJK de reserva según el idioma se cargan antes del primer pintado, incluidos el chino tradicional y las fuentes web divididas |
| Soporte de texto RTL | ✅ | Dirección del texto automática, LTR o RTL con composición del árabe; el diseño automático fluye de derecha a izquierda |
| Fuentes de iconos | ✅ | Material Symbols se dibuja con las fuentes variables de Google con cualquier peso, relleno y grado; el selector de iconos añade colecciones de Iconify |

## Color, degradados e imágenes

| Función | Estado | Notas |
| --- | --- | --- |
| Selector de color (HSV) | ✅ | Área de color, deslizadores de tono y alfa, hexadecimal y campos RGB, HSL, HSB y OkHCL |
| Rellenos sólidos | ✅ | Color hexadecimal con opacidad |
| Degradado lineal | ✅ | Puntos de degradado y tiradores de transformación |
| Degradado radial | ✅ | Renderizado con shaders de Skia |
| Degradado angular | ✅ | Soporte de degradado cónico |
| Degradado de diamante | ✅ | Degradado de diamante de cuatro puntas |
| Rellenos de imagen | ✅ | Llenar, ajustar, recortar y mosaico, con escala del mosaico y rotación de 90° |
| Rellenos de patrón | 🟡 | Los rellenos de patrón importados de Figma se renderizan y se conservan; no hay selector para crearlos ni editarlos |
| Modos de fusión | ✅ | Modos de fusión de capa, relleno y efecto, con paso a través en grupos y marcos |
| Añadir imágenes y vídeos | 🟡 | Suelta o pega PNG, JPEG, GIF, WebP, AVIF y SVG en el lienzo; sin vídeo |
| Ajuste de propiedades de imagen | ✅ | Exposición, contraste, saturación, temperatura, matiz, iluminaciones y sombras |
| Recortar una imagen | ✅ | **Recortar imagen** en el selector del relleno de imagen recorta en el lienzo |
| Cuentagotas | ✅ | <kbd>I</kbd> o el botón del selector de color; toma la muestra del lienzo renderizado con una lupa de los píxeles bajo el puntero; <kbd>Alt</kbd> apunta al trazo |
| Edición de color en selecciones mixtas | ✅ | Colores de la selección cambia un color en todas partes dentro de una selección múltiple |
| Modelos de color (RGB, HSL, HSB, Hex) | ✅ | Campos hexadecimal, RGB, HSL, HSB y OkHCL con avisos de gama |

## Efectos y propiedades

| Función | Estado | Notas |
| --- | --- | --- |
| Sombra exterior | ✅ | Desplazamiento, radio de desenfoque y color |
| Sombra interior | ✅ | Efecto de sombra hacia dentro |
| Desenfoque de capa | ✅ | Desenfoque gaussiano de la capa |
| Desenfoque de fondo | ✅ | Desenfoca el contenido detrás de la capa |
| Desenfoque de primer plano | ✅ | Desenfoque en primer plano |
| Grosor del trazo | ✅ | Configurable en el panel de propiedades |
| Extremo del trazo (redondo, cuadrado, flecha) | ✅ | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL` |
| Unión del trazo (inglete, bisel, redonda) | ✅ | Los tres tipos de unión |
| Patrones de guiones | ✅ | Patrón de trazo y hueco |
| Alineación del trazo | ✅ | Interior, centrada o exterior, con renderizado por recorte igual que Figma |
| Grosor de trazo por lado | ✅ | Campos superior, derecho, inferior e izquierdo en **Lados del trazo** |
| Radio de esquina | ✅ | Radio uniforme o por esquina con interruptor propio en el panel de propiedades; tiradores en el lienzo en rectángulos, polígonos y estrellas |
| Suavizado de esquinas (estilo iOS) | ✅ | Deslizador de suavizado en Apariencia; las esquinas suavizadas se renderizan, se discontinúan y se conservan como las de Figma |
| Varios rellenos y trazos por capa | ✅ | Añadir, quitar, ocultar y fusionar cualquier número de rellenos y trazos; los trazos admiten degradados e imágenes |

## Diseño automático

| Función | Estado | Notas |
| --- | --- | --- |
| Flujo horizontal y vertical | ✅ | Disposición Flexbox |
| Activar o desactivar el diseño automático (<kbd>⇧</kbd><kbd>A</kbd>) | ✅ | Se activa en un marco o envuelve la selección |
| Separación (espacio entre hijos) | ✅ | Configurable en el panel de propiedades |
| Relleno interno (uniforme y por lado) | ✅ | Los cuatro lados por separado |
| Distribución del contenido | ✅ | Inicio, centro, fin y espacio entre; el espacio alrededor es solo de Pairdraw y Figma lo lee como espacio entre |
| Alineación de los elementos | ✅ | Inicio, centro, fin y estirar |
| Tamaño de los hijos (fijo, llenar, ajustar) | ✅ | Modos de tamaño por hijo |
| Ajuste en varias líneas | ✅ | Flex wrap para disposiciones de varias líneas |
| Flujo de diseño automático en cuadrícula | ✅ | Cuadrícula con pistas de columnas y filas, separaciones y extensiones |
| Flujos combinados (anidados) | ✅ | Marcos con diseño automático anidados con distintas direcciones |
| Reordenar arrastrando dentro del diseño automático | ✅ | Indicador visual de inserción |
| Anchura y altura mínimas y máximas | ✅ | Mínimo y máximo de anchura y altura en Diseño, vinculables a variables numéricas |

## Componentes y sistemas de diseño

| Función | Estado | Notas |
| --- | --- | --- |
| Crear componentes | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> crea a partir de un marco o grupo, o envuelve la selección; la interfaz de propiedades admite texto, visibilidad, intercambio de instancia y variantes |
| Conjuntos de componentes | ✅ | Crear un conjunto combina componentes; creación de variantes multidimensionales dispersas con validación de duplicados y predeterminada arriba a la izquierda |
| Instancias de componentes | ✅ | Exploración en Recursos, inserción, propiedades y sustituciones editables, cambio de variante, sincronización en vivo y revisión de actualizaciones |
| Variantes | ✅ | Combinaciones multidimensionales dispersas, creación, cambio en instancias, validación de duplicados y reserva arriba a la izquierda |
| Propiedades de componentes | ✅ | Propiedades booleanas, de texto, de intercambio de instancia y de slot; exponer instancias anidadas y reordenar desde el panel |
| Propagación de sustituciones | ✅ | Los cambios del componente principal se propagan a todas las instancias; las sustituciones se conservan |
| Variables (color, número, texto, booleano) | ✅ | Los cuatro tipos en el editor de variables, con alias, fórmulas y valores por modo; vinculadas a pinturas, tamaños, espaciados, tipografía, visibilidad y texto |
| Colecciones y modos de variables | ✅ | Colecciones con modos; aplica un modo, o Automático, a capas y páginas desde Apariencia |
| Estilos (color, texto, efecto, disposición) | 🟡 | Aplicar, desvincular y crear estilos de relleno, trazo, texto, efecto y cuadrícula; también se aplican estilos de `.fig`, bibliotecas y tokens de diseño; no hay interfaz para editar un estilo |
| Bibliotecas (publicar, compartir, actualizar) | ✅ | Revisiones inmutables, publicación selectiva, activación, revisión de actualizaciones acotada, revinculación y persistencia en `.fig` |
| Enviar cambios al componente principal | ✅ | Aplica las sustituciones de una instancia a su componente principal y las borra de la instancia |
| Separar instancia | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> convierte la instancia de nuevo en un marco |
| Ir al componente principal | ✅ | Ir al componente de origen, también en otra página |

## Prototipado

| Función | Estado | Notas |
| --- | --- | --- |
| Conexiones de prototipo | ✅ | La sección Prototipo añade interacciones; el lienzo dibuja las conexiones de la capa seleccionada como flechas discontinuas; se guardan como reacciones de prototipo de Figma |
| Activadores (clic, cursor, arrastre, etc.) | 🟡 | Al hacer clic, Al pasar el cursor, Mientras se pulsa, Al entrar el ratón, Al salir el ratón y Tras un retardo; sin activadores de arrastre ni de tecla |
| Acciones (navegar, superposición, desplazar, etc.) | 🟡 | Navegar a, Abrir superposición, Cerrar superposición, Atrás, Cambiar a, Desplazar a, Establecer variable, Cambiar modo y Condicional; sin intercambiar superposición ni acciones de enlace |
| Animaciones y transiciones | 🟡 | Instantánea, Disolver y Animación inteligente, con curvas predefinidas, Bézier personalizada y muelle personalizado; sin mover, empujar ni deslizar |
| Animación inteligente | 🟡 | Mueve posición, tamaño, rotación, opacidad, radio de esquina y rellenos sólidos de las capas coincidentes, y funde el resto |
| Superposiciones | 🟡 | Abrir y cerrar una superposición sobre el marco; siempre ajustada a la ventana, sin posición |
| Comportamiento de desplazamiento y desbordamiento | ✅ | El desplazamiento del desbordamiento funciona con la rueda y arrastrando; las capas pueden desplazarse con su padre, quedarse fijas o adherirse |
| Componentes interactivos | ✅ | Cambiar a entre variantes, definido una vez en el componente principal; Al pasar el cursor y Mientras se pulsa vuelven atrás |
| Flujos de prototipo | 🔲 | Puntos de partida con nombre |
| Variables en prototipos | ✅ | Acciones de establecer variable, cambiar modo y condicional |
| Curvas y animaciones de muelle | ✅ | Curvas predefinidas, Bézier personalizada y muelle personalizado |
| Presentar y reproducir prototipos | 🟡 | La vista previa reproduce un prototipo en la ventana, con pantalla completa y pantalla anterior y siguiente; sin presentación a otras personas |

## Importación y exportación

| Función | Estado | Notas |
| --- | --- | --- |
| Importación de archivos .fig | ✅ | Códec Kiwi completo: 605 definiciones de esquema y unos 590 campos por `NodeChange` |
| Exportación de archivos .fig | ✅ | Codificación Kiwi, compresión Zstd y generación de miniatura; `COMPONENT`/COMPONENT_SET se asignan a `SYMBOL` para la ida y vuelta |
| Guardar / Guardar como | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>; diálogos nativos |
| Portapapeles de Figma (pegar) | ✅ | Decodifica el binario Kiwi del portapapeles de Figma |
| Portapapeles de Figma (copiar) | ✅ | Codifica un binario Kiwi que Figma puede leer |
| Importación de archivos de Sketch | 🔲 | Lectura de archivos .sketch |
| Exportación de imagen/SVG/PDF | ✅ | PNG, JPG, WEBP, SVG, PDF con fuentes incrustadas cuando sus archivos se pueden incrustar, y HTML |
| Historial de versiones | 🔲 | Sin versiones guardadas |
| Copiar recursos entre herramientas | ✅ | Portapapeles de Figma (binario Kiwi); copiar como texto/SVG/PNG/JSX/HTML |

## API de plugins y scripting

| Función | Estado | Notas |
| --- | --- | --- |
| Comando eval con la Plugin API de Figma | ✅ | `pairdraw eval` en la CLI, sobre archivos; la aplicación no ejecuta plugins ni scripts |

## Colaboración y Dev Mode

| Función | Estado | Notas |
| --- | --- | --- |
| Comentarios (fijar, hilo, resolver) | ✅ | La herramienta Comentario (<kbd>C</kbd>) fija hilos en capas, con respuestas, resolución y una lista filtrable; se guardan en `.fig` |
| Multijugador en tiempo real | 🔲 | Sin edición en directo con otras personas |
| Chat de cursor | 🔲 | Burbujas de chat junto al cursor |
| Ramas y fusiones | 🔲 | Ramas de versiones para archivos de diseño |
| Dev Mode (inspeccionar) | 🟡 | **Código**, en la barra de herramientas, muestra la selección como design JSX, HTML, Vue o React con CSS o Tailwind; no hay modo de inspección con medidas |
| Code Connect | 🔲 | Vincular componentes de diseño con el código |
| Fragmentos de código | 🟡 | Design JSX, HTML, Vue y React con CSS o Tailwind y valores basados en tokens; sin Swift, Kotlin ni Compose |
| Exportación a Tailwind CSS v4 | ✅ | Exporta como HTML con clases de utilidad de Tailwind desde el panel Código, la CLI o por programa |
| Figma para VS Code | 🔲 | Integración como extensión del editor |
| Servidor MCP | ✅ | Integrado en la aplicación, por stdio y HTTP; herramientas para documentos, capas, variables, exportación, el navegador y servicios de imagen |
| Herramientas de la CLI | ✅ | Comandos como info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool y shell |

## Figma Draw

| Función | Estado | Notas |
| --- | --- | --- |
| Herramientas de ilustración | 🔲 | Herramientas de dibujo especializadas de Figma Draw |
| Transformaciones de patrones | 🔲 | Crear patrones repetidos con transformaciones |
