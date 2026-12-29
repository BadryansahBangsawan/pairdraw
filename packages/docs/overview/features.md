# Features

## Figma .fig Files

Open and save native Figma files directly. The import/export pipeline uses the same Kiwi binary codec as Figma. Save with <kbd>⌘</kbd><kbd>S</kbd>, Save As with <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copy & paste with Figma** — select nodes in Figma, <kbd>⌘</kbd><kbd>C</kbd>, switch to Pairdraw, <kbd>⌘</kbd><kbd>V</kbd>. Fills, strokes, auto-layout, text, effects, corner radii, and vector networks are preserved. Works both ways.

## Drawing & Editing

- **Shapes** — Rectangle (<kbd>R</kbd>), Ellipse (<kbd>O</kbd>), Line (<kbd>L</kbd>), Polygon, Star
- **Pen tool** — vector networks (not simple paths), bezier curves with tangent handles
- **Pencil** (<kbd>⇧</kbd><kbd>P</kbd>) — freehand strokes smoothed into editable curves
- **Text** — canvas-native editing with IME support, double-click to enter edit mode
- **Rich text** — per-character bold (<kbd>⌘</kbd><kbd>B</kbd>), italic (<kbd>⌘</kbd><kbd>I</kbd>), underline (<kbd>⌘</kbd><kbd>U</kbd>), strikethrough
- **Auto-layout** — flexbox and CSS Grid: direction, gap, padding, justify, align, child sizing, grid tracks. <kbd>⇧</kbd><kbd>A</kbd> wraps in auto layout, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> removes it
- **Components** — create (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), component sets, instances with override support, slots, live sync
- **Behaviours and preview** — make components work as controls (switch, slider, tabs, …) and try them in Preview with <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Components](/user-guide/components#behaviours-and-preview))
- **Prototypes** — click, hover, press, mouse enter and leave, and after-delay interactions on a layer that navigate to a frame, open an overlay, switch a component's variant, scroll to a layer, or set a variable, with frames that scroll and instant, dissolve, or Smart animate transitions ([Playing a prototype](/user-guide/playing-a-prototype))
- **Variables** — design tokens with collections, modes (Light/Dark), color/float/string/boolean types, variable binding
- **Sections** — organizational containers with auto-adopting children and title pills

## Editor Layout

The canvas fills the window, and everything else floats over it. The left panel has the tabs Layers, Assets, Variables, and Agents; the properties panel is at the right; the tool dock at the bottom switches between Design, Prototype, and Code; the zoom sits in the bottom right corner. A bar at the selection holds its most used actions. The app starts in the dark theme; **Settings → Look and language → Theme** also offers Light and the system's own.

- **Search or run** — <kbd>⌘</kbd><kbd>K</kbd> finds commands, layers, and notes in one place
- **Find layers** — <kbd>⌘</kbd><kbd>F</kbd> searches the layers by name

## Properties Panel

The panel follows the selection:

- **Appearance** — opacity, corner radius (uniform or per-corner), visibility
- **Fill** — solid, gradient (linear/radial/angular/diamond), mesh, image
- **Stroke** — color, weight, align, per-side weights, cap, join, dash
- **Effects** — drop shadow, inner shadow, layer blur, background blur, foreground blur
- **Typography** — font picker with search, weight, size, alignment, style buttons
- **Layout** — auto-layout controls when enabled
- **Export** — scale, format (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), quality, preview
- **Code** — the selection as HTML, JSX, Vue, or React, styled with CSS or Tailwind
- **Design check** — low contrast, small touch targets, unbound colors, off-scale spacing, each with its own fix ([Checking Designs](/user-guide/checking-designs))

## Rendering

Native Skia:

- Gradient fills (linear, radial, angular, diamond)
- Image fills with scale modes and adjustments
- Arc data (partial ellipses, donuts)
- Snap guides
- Canvas rulers
- Hover highlight that follows actual geometry

## Undo/Redo

Every operation is undoable — creation, deletion, moves, resizes, property changes, reparenting, layout changes, variable operations. <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Multi-Page Documents

Add, delete, rename pages. Each page has independent viewport state. Double-click to rename inline.

## Multi-File Tabs

Open multiple documents in tabs. <kbd>⌘</kbd><kbd>T</kbd> new tab, <kbd>⌘</kbd><kbd>W</kbd> close, <kbd>⌘</kbd><kbd>O</kbd> open file.

## Export

- **Image** — PNG, JPG, WEBP at a chosen scale (0.5×–4×). Via panel, context menu, or <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>
- **SVG** — shapes, text with style runs, gradients, effects, blend modes
- **PDF** — one layer per page, or **File → Export Frames to PDF…** for the page's frames
- **HTML** — a layer or page with plain CSS or Tailwind classes
- **React and JSX** — code for the selection, with CSS or Tailwind classes
- **Copy as** — text, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX, or HTML

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Work with Your Coding Agent

Pairdraw has no chat of its own. The coding agent you already use, such as Claude Code, Codex, Gemini, Cursor, or omp, draws in the document you have open through the MCP server below. Its changes can be undone, and its layers appear on the canvas as it adds them. Agents bring their own model and their own key.

## Built-in Browser

Open web pages in their own window and bring them onto the canvas: import the whole page or one picked element as layers, or place a screenshot of the view, the page, or an element.

## MCP Server

Connect Claude Code, Codex, Cursor, or any MCP client to the documents open in the app. It offers 40 tools, over stdio and HTTP.

The server ships with the app. Turn on your client in **Settings → AI assistants**, or write the entry yourself with the [full path of the program](/programmable/mcp-server#program):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

See [MCP Tools reference](/programmable/mcp-server) for the full tool list.

## CLI

Inspect, export, and analyze `.fig` files from the terminal:

```sh
pairdraw tree design.fig          # Node tree
pairdraw find design.fig --type TEXT  # Search
pairdraw export design.fig -f png     # Render
pairdraw analyze colors design.fig    # Color audit
pairdraw analyze clusters design.fig  # Repeated patterns
```

`pairdraw documents`, `undo`, `redo`, and `settings` act on the running app ([Controlling the App](/programmable/cli/app-control)). See the [CLI reference](/reference/cli).

## Follow an Agent

Each agent has its own pointer on the canvas, in its colour and with its name. Choose **Follow** to move the view with it. Documents stay on your computer: there are no shared rooms and no accounts.

## Desktop

An app for macOS 13 or later, Windows 10 or later, and Linux ([system requirements](/getting-started#system-requirements)). It works offline, saves automatically, and uses the system's own menus on macOS and Windows. Every installer is on the [download page](/download).

## Online Fonts

When a font a document uses isn't installed, Pairdraw downloads it from the online font services you leave on in **Settings → Fonts**, Google Fonts among them.
