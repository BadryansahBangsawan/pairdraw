# Features

## Figma .fig Files

Open and save native Figma files directly. The import/export pipeline uses the same Kiwi binary codec as Figma — 605 schema definitions, ~590 fields per node. Save with <kbd>⌘</kbd><kbd>S</kbd>, Save As with <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>. `.pen` files from Pencil open and save too.

**Copy & paste with Figma** — select nodes in Figma, <kbd>⌘</kbd><kbd>C</kbd>, switch to Pairdraw, <kbd>⌘</kbd><kbd>V</kbd>. Fills, strokes, auto-layout, text, effects, corner radii, and vector networks are preserved. Works both ways.

## Drawing & Editing

- **Shapes** — Rectangle (<kbd>R</kbd>), Ellipse (<kbd>O</kbd>), Line (<kbd>L</kbd>), Polygon, Star
- **Pen tool** — vector networks (not simple paths), bezier curves with tangent handles
- **Pencil** (<kbd>⇧</kbd><kbd>P</kbd>) — freehand strokes smoothed into editable curves
- **Text** — canvas-native editing with IME support, double-click to enter edit mode
- **Rich text** — per-character bold (<kbd>⌘</kbd><kbd>B</kbd>), italic (<kbd>⌘</kbd><kbd>I</kbd>), underline (<kbd>⌘</kbd><kbd>U</kbd>), strikethrough
- **Auto-layout** — flexbox and CSS Grid: direction, gap, padding, justify, align, child sizing, grid tracks. <kbd>⇧</kbd><kbd>A</kbd> to toggle
- **Components** — create (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), component sets, instances with override support, slots, live sync
- **Behaviours and preview** — make components work as controls (switch, slider, tabs, text field, accordion, …) and try them live with <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Components](/user-guide/components#behaviours-and-preview))
- **Prototypes** — click, hover, press, mouse enter and leave, and after-delay interactions on a layer that navigate to a frame, open or close an overlay, go back, switch a component's variant, or scroll to a layer, with frames that scroll, played on the canvas with instant, dissolve, or Smart animate transitions ([Playing a prototype](/user-guide/playing-a-prototype))
- **Variables** — design tokens with collections, modes (Light/Dark), color/float/string/boolean types, variable binding
- **Sections** — organizational containers with auto-adopting children and title pills

## Editor Layout

The canvas fills the window and everything else floats over it. The dock at the bottom holds the tools and the **Design**, **Prototype**, and **Code** modes. Layers and assets are in the panel on the left, properties in the panel on the right; <kbd>⌥</kbd><kbd>1</kbd> and <kbd>⌥</kbd><kbd>2</kbd> fold them away. A small bar at the selection holds what you change most.

- **Search or run** — <kbd>⌘</kbd><kbd>K</kbd> finds commands, pages, layers, and notes, and sets values in place: type `radius 12` and press <kbd>↩</kbd>
- **Find layers** — <kbd>⌘</kbd><kbd>F</kbd> searches the shown page's layers by name, selects the one you pick, and brings it into view

## Properties

- **Appearance** — opacity, corner radius (uniform or per-corner), visibility
- **Fill** — solid, gradient (linear/radial/angular/diamond/mesh), image
- **Stroke** — color, weight, align (inside/center/outside), per-side weights, cap, join, dash
- **Effects** — drop shadow, inner shadow, layer blur, background blur, foreground blur
- **Typography** — font picker with search, weight, size, alignment, style buttons
- **Layout** — auto-layout controls when enabled
- **Export** — scale, format (PNG, JPG, WEBP, SVG, PDF, HTML), quality

**Code** mode shows the selection as CSS, Tailwind, design JSX, or HTML, and as Vue and React components, to read and copy. **Design check** lists low contrast, small touch targets, unbound colors, and off-scale spacing, with a fix beside each finding ([Checking Designs](/user-guide/checking-designs)).

## Rendering

Skia, drawn natively on the graphics card:

- Gradient fills (linear, radial, angular, diamond)
- Image fills with scale modes and adjustments (exposure, contrast, saturation, temperature, tint, highlights, shadows)
- Arc data (partial ellipses, donuts)
- Snap guides with rotation-aware alignment
- Canvas rulers with selection badges
- Hover highlight that follows actual geometry

## Undo/Redo

Every operation is undoable — creation, deletion, moves, resizes, property changes, reparenting, layout changes, variable operations. <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Multi-Page Documents

Add, delete, rename pages. Each page has independent viewport state. Double-click to rename inline.

## Multi-File Tabs

Open multiple documents in tabs. <kbd>⌘</kbd><kbd>T</kbd> new tab, <kbd>⌘</kbd><kbd>W</kbd> close, <kbd>⌘</kbd><kbd>O</kbd> open file.

## Export

- **Image** — PNG, JPG, WEBP at configurable scale (0.5×–4×). Via panel, context menu, or <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>
- **SVG** — shapes, text with style runs, gradients, effects, blend modes
- **PDF** — one layer per page, or **File → Export Frames to PDF…** for the page's frames
- **HTML** — a page or fragment with plain CSS or Tailwind classes
- **Copy as** — text, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX, or HTML via context menu

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Work with Your Coding Agent

Pairdraw has no chat of its own. The coding agent you already use, such as Claude Code, Codex, Gemini, Cursor, or omp, draws in the document you have open through the MCP server below. Every change it makes can be undone, and its layers appear on the canvas as it adds them. Agents bring their own model and their own key.

Each agent has its own pointer on the canvas, in its colour and with its name. The Agents panel lists its steps, pauses it, follows its view, and plays back what it did. Documents stay on your computer: there are no shared rooms and no accounts.

## MCP Server

The app runs an MCP server on your computer with 39 tools that read and change the open documents. **Plug in an agent** writes the setup for the agents it knows; any other MCP client can be set up by hand:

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

See the [MCP server](/programmable/mcp-server) for setup and the full tool list.

## Built-in Browser

On macOS, open `http` and `https` pages in their own window, which shares nothing with the editor, and bring them onto the canvas: import the whole page or one picked element as layers, or place a screenshot of the view, the page, or an element.

## CLI

Inspect, export, and analyze `.fig` files from the terminal:

```sh
pairdraw tree design.fig          # Node tree
pairdraw find design.fig --type TEXT  # Search
pairdraw export design.fig -f png     # Render
pairdraw analyze colors design.fig    # Color audit
pairdraw analyze clusters design.fig  # Repeated patterns
pairdraw eval design.fig -c "..."     # Figma Plugin API
```

All commands support `--json`. Install: `npm install -g @pairdraw/cli` (or `bun add -g @pairdraw/cli`).

## Desktop

An app for macOS, Windows, and Linux. It works offline, saves automatically once a document has a file, and uses the system's own menus. Every installer is on the [download page](/download).

## Web Fonts

When a document uses a font your computer does not have, Pairdraw downloads it from Google Fonts, Fontsource, Bunny Fonts, or Fontshare. Turn it off or choose the sources in **Settings → Fonts**.
