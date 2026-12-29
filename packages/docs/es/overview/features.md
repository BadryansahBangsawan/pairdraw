# Características

## Archivos .fig de Figma

Pairdraw abre y guarda archivos nativos de Figma directamente. La importación y exportación usan el mismo códec binario Kiwi que Figma. Guardar: <kbd>⌘</kbd><kbd>S</kbd>. Guardar como: <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copiar y pegar con Figma:** selecciona objetos en Figma, pulsa <kbd>⌘</kbd><kbd>C</kbd>, cambia a Pairdraw y usa <kbd>⌘</kbd><kbd>V</kbd>. Los rellenos, trazos, el diseño automático, el texto, los efectos, los radios de esquina y las redes vectoriales se conservan. Funciona en ambas direcciones.

## Dibujo y edición

- **Formas:** rectángulo (<kbd>R</kbd>), elipse (<kbd>O</kbd>), línea (<kbd>L</kbd>), polígono y estrella.
- **Pluma:** redes vectoriales (no simples trazados), curvas de Bézier con tiradores tangentes.
- **Lápiz** (<kbd>⇧</kbd><kbd>P</kbd>): trazos a mano alzada que se suavizan en curvas editables.
- **Texto:** edición directa en el lienzo con soporte de IME; haz doble clic para entrar en el modo de edición.
- **Texto enriquecido:** negrita (<kbd>⌘</kbd><kbd>B</kbd>), cursiva (<kbd>⌘</kbd><kbd>I</kbd>), subrayado (<kbd>⌘</kbd><kbd>U</kbd>) y tachado por carácter.
- **Diseño automático:** flexbox y CSS Grid: dirección, separación, relleno, distribución, alineación, tamaño de los hijos y pistas de cuadrícula. <kbd>⇧</kbd><kbd>A</kbd> envuelve en diseño automático, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> lo quita.
- **Componentes:** creación (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), conjuntos de componentes, instancias con sustituciones, slots y sincronización en vivo.
- **Comportamientos y vista previa:** haz que los componentes funcionen como controles (interruptor, deslizador, pestañas…) y pruébalos en Vista previa con <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Componentes](/es/user-guide/components#behaviours-and-preview)).
- **Prototipos:** interacciones al hacer clic, al pasar el cursor, al pulsar, al entrar o salir el ratón y tras un retardo en una capa que llevan a un marco, abren una superposición, cambian la variante de un componente, desplazan hasta una capa o establecen una variable, con marcos que se desplazan y transiciones instantáneas, disueltas o con animación inteligente ([Reproducir un prototipo](/user-guide/playing-a-prototype)).
- **Variables:** valores de diseño con colecciones, modos (claro/oscuro), tipos color/número/texto/booleano y enlaces a variables.
- **Secciones:** contenedores de organización que adoptan automáticamente a los hijos y muestran su título en una etiqueta.

## Disposición del editor

El lienzo ocupa la ventana y todo lo demás flota encima. El panel izquierdo tiene las pestañas **Capas**, **Recursos**, **Variables** y **Agentes**; el panel de propiedades está a la derecha; la barra de herramientas inferior cambia entre **Diseño**, **Prototipo** y **Código**; el zoom está en la esquina inferior derecha. Una barra junto a la selección contiene sus acciones más usadas. La aplicación arranca con el tema oscuro; **Ajustes → Aspecto e idioma → Tema** ofrece también Claro y el del sistema.

- **Buscar o ejecutar:** <kbd>⌘</kbd><kbd>K</kbd> encuentra comandos, capas y notas en un solo sitio.
- **Buscar capas:** <kbd>⌘</kbd><kbd>F</kbd> busca las capas por nombre.

## Panel de propiedades

El panel sigue a la selección:

- **Apariencia:** opacidad, radio de esquina (uniforme o por esquina) y visibilidad.
- **Relleno:** color sólido, degradado (lineal, radial, angular, diamante), de malla e imagen.
- **Trazo:** color, grosor, alineación, grosor por lado, extremos, uniones y guiones.
- **Efectos:** sombra exterior, sombra interior, desenfoque de capa, desenfoque de fondo y desenfoque de primer plano.
- **Tipografía:** selector de fuentes con búsqueda, peso, tamaño, alineación y botones de estilo.
- **Diseño:** controles del diseño automático cuando está activado.
- **Exportar:** escala, formato (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), calidad y vista previa.
- **Código:** la selección como HTML, JSX, Vue o React, con estilos en CSS o Tailwind.
- **Revisión del diseño:** bajo contraste, áreas táctiles pequeñas, colores sin variable y espaciados fuera de escala, cada uno con su propia corrección ([Revisar diseños](/user-guide/checking-designs)).

## Renderizado

Skia nativo:

- rellenos degradados (lineal, radial, angular, diamante);
- rellenos de imagen con modos de escala y ajustes;
- datos de arco (elipses parciales, anillos);
- guías de ajuste;
- reglas del lienzo;
- resaltado al pasar el cursor que sigue la geometría real.

## Deshacer y rehacer

Todas las operaciones se pueden deshacer: creación, eliminación, movimientos, cambios de tamaño, cambios de propiedades, cambios de jerarquía, cambios de diseño y operaciones con variables. <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Documentos con varias páginas

Puedes añadir, eliminar y renombrar páginas. Cada página conserva su propia vista. Haz doble clic para renombrarla en el sitio.

## Pestañas con varios archivos

Se pueden abrir varios documentos en pestañas. <kbd>⌘</kbd><kbd>T</kbd> abre una pestaña nueva, <kbd>⌘</kbd><kbd>W</kbd> la cierra y <kbd>⌘</kbd><kbd>O</kbd> abre un archivo.

## Exportación

- **Imagen:** PNG, JPG y WEBP a la escala que elijas (0,5×–4×), desde el panel, el menú contextual o con <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG:** formas, texto con rangos de estilo, degradados, efectos y modos de fusión.
- **PDF:** una capa por página, o **Archivo → Exportar marcos a PDF…** para los marcos de la página.
- **HTML:** una capa o una página con CSS simple o clases de Tailwind.
- **React y JSX:** código de la selección, con CSS o clases de Tailwind.
- **Copiar como:** texto, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX o HTML.

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Trabajar con tu agente de programación

Pairdraw no tiene chat propio. El agente de programación que ya usas, como Claude Code, Codex, Gemini, Cursor u omp, dibuja en el documento que tienes abierto a través del servidor MCP descrito más abajo. Sus cambios se pueden deshacer y sus capas aparecen en el lienzo a medida que las añade. Cada agente trae su propio modelo y su propia clave.

## Navegador integrado

Abre páginas web en su propia ventana y llévalas al lienzo: importa la página entera o un elemento elegido como capas, o coloca una captura de la vista, de la página o de un elemento.

## Servidor MCP

Conecta Claude Code, Codex, Cursor o cualquier cliente MCP a los documentos abiertos en la aplicación. Ofrece 40 herramientas, por stdio y HTTP.

El servidor viene incluido en la aplicación. Activa tu cliente en **Settings → AI assistants** o escribe tú la entrada con la [ruta completa del programa](/programmable/mcp-server#program):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Consulta la [referencia de herramientas MCP](/programmable/mcp-server) para ver la lista completa.

## CLI

Examina, exporta y analiza archivos `.fig` desde la terminal:

```sh
pairdraw tree design.fig          # Árbol de nodos
pairdraw find design.fig --type TEXT  # Búsqueda
pairdraw export design.fig -f png     # Renderizado
pairdraw analyze colors design.fig    # Auditoría de colores
pairdraw analyze clusters design.fig  # Patrones repetidos
```

`pairdraw documents`, `undo`, `redo` y `settings` actúan sobre la aplicación en ejecución ([Controlar la aplicación](/programmable/cli/app-control)). Consulta la [referencia de la CLI](/reference/cli).

## Seguir a un agente

Cada agente tiene su propio puntero en el lienzo, con su color y su nombre. Elige **Seguir** para mover la vista con él. Los documentos se quedan en tu ordenador: no hay salas compartidas ni cuentas.

## Escritorio

Una app para macOS 13 o posterior, Windows 10 o posterior y Linux ([requisitos del sistema](/es/getting-started#system-requirements)). Funciona sin conexión, guarda automáticamente y usa los menús del sistema en macOS y Windows. Todos los instaladores están en la [página de descarga](/es/download).

## Fuentes en línea

Cuando una fuente que usa un documento no está instalada, Pairdraw la descarga de los servicios de fuentes en línea que dejes activados en **Ajustes → Fuentes**, entre ellos Google Fonts.
