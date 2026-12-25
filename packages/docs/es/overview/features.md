# Características

## Archivos de Figma

Pairdraw abre y guarda archivos `.fig` directamente. La importación y exportación usan el mismo códec binario Kiwi que Figma: 605 definiciones de esquema y unos 590 campos por objeto. Guardar: <kbd>⌘</kbd><kbd>S</kbd>. Guardar como: <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copiar y pegar con Figma:** selecciona objetos en Figma, pulsa <kbd>⌘</kbd><kbd>C</kbd>, cambia a Pairdraw y usa <kbd>⌘</kbd><kbd>V</kbd>. Los rellenos, contornos, la disposición automática, el texto, los efectos, los radios de esquina y las redes vectoriales se conservan en ambas direcciones.

## Dibujo y edición

- **Formas:** rectángulo (<kbd>R</kbd>), elipse (<kbd>O</kbd>), línea (<kbd>L</kbd>), polígono y estrella.
- **Pluma:** redes vectoriales (no simples trazados), curvas de Bézier y tiradores tangentes.
- **Lápiz** (<kbd>⇧</kbd><kbd>P</kbd>): trazos a mano alzada que se suavizan en curvas editables.
- **Texto:** edición directa en el lienzo y soporte de IME; haz doble clic para entrar en el modo de edición.
- **Texto enriquecido:** negrita (<kbd>⌘</kbd><kbd>B</kbd>), cursiva (<kbd>⌘</kbd><kbd>I</kbd>), subrayado (<kbd>⌘</kbd><kbd>U</kbd>) y tachado en rangos de caracteres.
- **Disposición automática:** Flexbox y CSS Grid mediante Yoga WASM, con dirección, separación, relleno, distribución, alineación, tamaño de los hijos y pistas de cuadrícula. <kbd>⇧</kbd><kbd>A</kbd> la activa o desactiva.
- **Componentes:** creación de componentes (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>) y conjuntos, instancias con sustituciones, ranuras y sincronización en vivo.
- **Comportamientos y vista previa:** haz que los componentes funcionen como controles de Reka UI (interruptor, deslizador, pestañas, campo de texto, acordeón…) y pruébalos en vivo sobre el lienzo con <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Componentes](/es/user-guide/components#behaviours-and-preview)).
- **Capas de script:** El contenido de una capa lo dibuja un programa JavaScript guardado en el documento. Los controles `@input` se pueden enlazar a variables; los cambios en el código, las entradas o el tamaño lanzan otra ejecución, y el resultado se convierte en capas normales con un paso ([Capas de script](/user-guide/script-layers)).
- **Prototipos:** Las interacciones al hacer clic, al pasar el cursor, al pulsar, al entrar o salir el ratón o tras un retardo llevan a un marco, abren o cierran una superposición, vuelven atrás, cambian la variante de un componente o desplazan hasta una capa, con marcos que se desplazan; se reproducen en el lienzo con una transición instantánea, disuelta o con animación inteligente ([Reproducir un prototipo](/user-guide/playing-a-prototype)).
- **Variables:** valores de diseño con colecciones, modos (claro/oscuro), tipos color/número/texto/booleano y enlaces.
- **Secciones:** contenedores de organización que incorporan automáticamente los objetos superpuestos y muestran su título en una etiqueta.

## Disposición del editor

El editor se abre solo con el lienzo. Las herramientas están a la izquierda del lienzo, con el botón del panel **Capas** encima, y el zoom está en la esquina inferior derecha. El panel de propiedades aparece al seleccionar una capa y se va con la selección; un panel abierto con su botón se queda abierto. La aplicación arranca con el tema oscuro; **Ajustes → General → Tema** ofrece también Claro y Automático.

- **Buscar capas:** <kbd>⌘</kbd><kbd>F</kbd> busca por nombre entre las capas de la página mostrada, selecciona la que eliges y la lleva a la vista.
- **Extras:** el botón del regalo de la barra superior reúne puntos de partida: sistemas de diseño para activar, scripts que se colocan como capas de código y shaders listos para usar.

## Panel de propiedades

Las pestañas **Diseño** y **Código** se adaptan a la selección, con **Revisar** a su lado:

- **Apariencia:** opacidad, radio uniforme o por esquina y visibilidad.
- **Relleno:** color sólido, degradados (lineal, radial, angular, diamante y de malla) e imágenes.
- **Contorno:** color, grosor, alineación (interior, centrada, exterior), grosor por lado, extremos, uniones y guiones.
- **Efectos:** sombra exterior e interior, desenfoque de capa, fondo y primer plano.
- **Tipografía:** selector de fuentes con búsqueda y desplazamiento virtual, peso, tamaño, alineación y botones de estilo.
- **Disposición:** controles de la disposición automática cuando está activada.
- **Exportación:** escala, formato (PNG, JPG, WEBP, SVG, PDF, HTML), calidad y vista previa en vivo.
- **Código:** Design JSX, HTML y componentes de Vue y React de la selección, con estilos en CSS o Tailwind, y edición bidireccional en vivo de Design JSX que actualiza tu código a medida que cambian las capas; el elemento bajo el cursor resalta su capa en el lienzo y los problemas de diseño se subrayan en la propiedad que los causa.
- **Revisar:** revisión de diseño en vivo de la página o la selección (bajo contraste, áreas táctiles pequeñas, colores sin variable, espaciados fuera de escala), revisada mientras la pestaña está abierta, con enlace a variables con un clic ([Revisar diseños](/user-guide/checking-designs)).

## Renderizado

Pairdraw usa Skia mediante CanvasKit WASM, el mismo motor gráfico de Figma:

- degradados lineales, radiales, angulares y diamante;
- rellenos de imagen con varios modos de escala y ajustes (exposición, contraste, saturación, temperatura, matiz, iluminaciones, sombras);
- caché de efectos por objeto;
- arcos, elipses parciales y anillos;
- exclusión de objetos fuera de la vista y reutilización de herramientas de pintura;
- guías de ajuste que tienen en cuenta la rotación;
- reglas con el rango de la selección;
- resaltado que sigue la geometría real.

## Deshacer y rehacer

Todas las operaciones se pueden deshacer: creación, eliminación, movimiento, cambio de tamaño, propiedades, cambios de jerarquía, disposición y variables. Se usa un patrón de comandos inversos. Atajos: <kbd>⌘</kbd><kbd>Z</kbd> y <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Documentos con varias páginas

Puedes crear, eliminar y renombrar páginas; cada una conserva su posición y escala de vista. Haz doble clic en una página para renombrarla en el sitio.

## Pestañas con varios archivos

Se pueden abrir varios documentos en pestañas: <kbd>⌘</kbd><kbd>T</kbd> abre una pestaña nueva, <kbd>⌘</kbd><kbd>W</kbd> la cierra y <kbd>⌘</kbd><kbd>O</kbd> abre un archivo.

## Exportación

- **Imágenes:** PNG, JPG y WEBP con escala de 0,5× a 4×, desde el panel, el menú contextual o con <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG:** formas, texto con rangos de estilo, degradados, efectos y modos de fusión.
- **PDF:** una capa por página, o **Archivo → Exportar marcos a PDF…** para los marcos de la página.
- **HTML:** una página o un fragmento con CSS simple o clases de Tailwind.
- **React y JSX:** el código fuente de un componente con clases de Tailwind o estilos en línea, leído sin ejecutarlo.
- **Tailwind JSX:** HTML con clases Tailwind v4 para React o Vue.
- **Copiar como:** texto, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>) o JSX desde el menú contextual.

```sh
pairdraw export design.fig -f jsx --style tailwind
```

## Trabajar con tu agente de programación

Pairdraw no tiene chat propio. El agente de programación que ya usas, como Claude Code, Codex, Gemini, Cursor u omp, dibuja en el documento abierto a través del servidor MCP descrito más abajo. Todos sus cambios se pueden deshacer y sus capas aparecen en el lienzo a medida que las añade. Cada agente trae su propio modelo y su propia clave.

## Navegador integrado

Las páginas `http` y `https` se abren en una ventana propia de la aplicación de escritorio que no comparte nada con el editor, y se pueden llevar al lienzo: importa la página entera o un elemento elegido como capas, o coloca una captura de la vista, de la página o de un elemento.

## Servidor MCP

Claude Code, Cursor, Windsurf y otros clientes MCP pueden leer y modificar archivos `.fig` sin interfaz o el documento abierto en el editor en ejecución con 142 herramientas. Están disponibles dos transportes: stdio y HTTP.

```sh
npm install -g @pairdraw/mcp
```

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "pairdraw-mcp"
    }
  }
}
```

Consulta la [referencia de herramientas MCP](/programmable/mcp-server) para ver la lista completa.

## CLI

La CLI examina, exporta y analiza archivos `.fig` desde la terminal:

```sh
pairdraw tree design.fig              # Árbol del documento
pairdraw find design.fig --type TEXT  # Búsqueda
pairdraw export design.fig -f png     # Exportación
pairdraw analyze colors design.fig    # Análisis de colores
pairdraw analyze clusters design.fig  # Estructuras repetidas
pairdraw eval design.fig -c "..."     # Figma Plugin API
```

Con la aplicación de escritorio abierta, omite el archivo para controlar el editor en vivo mediante RPC:

```sh
pairdraw tree                     # Documento en vivo
pairdraw export -f png            # Captura del lienzo
```

Todos los comandos admiten `--json`. Instalación: `npm install -g @pairdraw/cli` o `bun add -g @pairdraw/cli`.

## Seguir a un agente

Cada agente tiene su propio puntero en el lienzo, con su color y su nombre. Haz clic en un agente para seguir su vista. Los documentos se quedan en tu ordenador: no hay salas compartidas ni cuentas.

## Escritorio

Una app para macOS 13 o posterior, Windows 10 o posterior y Linux con WebKitGTK 2.40 o posterior. Funciona sin conexión, guarda automáticamente y usa los menús del sistema. Todos los instaladores están en la [página de descarga](/es/download).

## Complementos

En **Ajustes → Aplicación → Complementos** se instalan manifiestos de complementos, y el comando de un complemento se ejecuta desde la paleta de comandos sobre el documento abierto, después de preguntar qué puede hacer. Solo se ejecuta un complemento a la vez y el acceso a la red se rechaza ([Complementos](/user-guide/plugins)).

## Carga alternativa desde Google Fonts

Si una fuente no está disponible localmente, Pairdraw la descarga automáticamente desde Google Fonts. No hace falta instalarla manualmente al abrir archivos `.fig` con fuentes desconocidas.
