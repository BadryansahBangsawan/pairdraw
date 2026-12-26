---
title: Text Editing
description: Creating and editing text with rich formatting, fonts, and inline editing in Pairdraw.
play: text
---

# Text Editing

Create text nodes and edit them directly on the canvas with full rich text support.

<PlayCanvas />

## Creating Text

Press <kbd>T</kbd> to activate the text tool, then click on the canvas. An empty text node appears with a blinking cursor — start typing immediately.

## Inline Editing

Double-click any existing text node to enter inline editing mode, or select it and press <kbd>Enter</kbd>. Click outside the text node, or press <kbd>Escape</kbd>, to commit and exit editing.

## Cursor Navigation

| Action                 | Mac                                                 | Windows / Linux                                                 |
| ---------------------- | --------------------------------------------------- | --------------------------------------------------------------- |
| Move left/right        | <kbd>←</kbd> / <kbd>→</kbd>                         | <kbd>←</kbd> / <kbd>→</kbd>                                     |
| Move up/down           | <kbd>↑</kbd> / <kbd>↓</kbd>                         | <kbd>↑</kbd> / <kbd>↓</kbd>                                     |
| Move by word           | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>Ctrl</kbd> + <kbd>→</kbd> |
| Move to line start/end | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Home</kbd> / <kbd>End</kbd>                                |

Hold <kbd>Shift</kbd> with any movement key to extend the selection.

## Text Selection

- **Click** inside a text node to position the cursor
- **Click + drag** to select a range of text
- **Double-click** a word to select it
- **Triple-click** to select all text in the node

## Rich Text Formatting

Apply formatting to selected text, or toggle the style for the entire node when nothing is selected.

| Action    | Mac                      | Windows / Linux                |
| --------- | ------------------------ | ------------------------------ |
| Bold      | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>B</kbd> |
| Italic    | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd> + <kbd>I</kbd> |
| Underline | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Ctrl</kbd> + <kbd>U</kbd> |

Strikethrough has no keyboard shortcut; use the **S** toggle button.

Formatting is applied per character.

The **B / I / U / S** toggle buttons are under **Text details** in the properties panel. Add **Text details** from the panel's **…** menu if it is hidden.

## Links

Text can link to a web page or an email address, on the whole text or on selected characters. With the layer selected, choose **Add link** under **Text details** in the properties panel, or in the canvas menu. The link editor opens under the text: type an address — a bare domain or `name@host` gains its `https://` or `mailto:` — and press <kbd>Enter</kbd> to apply it, or <kbd>Escape</kbd> to close without changes. The editor also edits the link later and removes it.

⌘-click (Ctrl-click on Windows and Linux) a link on the canvas to open it.

## Editing Operations

| Action                    | Mac                      | Windows / Linux                        |
| ------------------------- | ------------------------ | -------------------------------------- |
| Delete word before cursor | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Delete to line start      | <kbd>⌘</kbd><kbd>⌫</kbd> | —                                      |
| Cut                       | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd>         |
| Copy                      | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd>         |
| Paste                     | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd>         |

## Resizing and Truncation

The **Resizing** control (**Grow**, **Wrap**, **Fixed**) sets how the text box follows its content:

- **Auto width** — the box grows to fit each line on one line (Figma's width-and-height auto-resize).
- **Auto height** — the width stays fixed and the box grows taller as the text wraps.
- **Fixed size** — the box keeps the size you give it.

**Truncation** under **Text details** clips text that overflows the box: **Ending** adds an ellipsis, and **Maximum lines** caps how many lines draw before it truncates.

## Font Picker

Open the font picker in the Font section of the properties panel to change the font family. The picker features:

- **Search filter** — type to narrow the font list
- **Font preview** — each font name is rendered in its own typeface
- **Filters** — show the fonts of the file, of the computer, or online fonts
- **Current font** — marked with a check

## Font Family Variables

A font family can come from a string variable. In the Font section, choose **Apply variable** and pick a variable whose value is a font family name. The text then follows the variable: switching the variable's mode, or changing its value, changes the family, and the editor loads the new family's fonts.

## Text on a Path

Imported Figma text-on-path layers retain their curved glyph layout. This is support for existing imported path-text layers, not a separate drawing tool for attaching text to a new path.

## Font Weight

Change the font weight in the Font section of the properties panel. Available weights depend on the selected font family (e.g., Regular, Medium, Bold, Black).

## Variable Fonts

When the text's font is variable, such as Inter, **Text details** lists its axes (weight, optical size, width, and any others the font has). Type or drag a value to set it. Optical size reads **Auto** while it follows the font size; set a value, or choose **Fixed**, to hold it.

## Font Sources

- **Default font** — Inter comes with the app
- **System fonts** — the fonts installed on your computer
- **Online fonts** — Google Fonts, Fontsource, Bunny Fonts, and Fontshare

Turn **Download missing fonts** on or off, and choose providers, in **Settings → Fonts**, which the gear in the Font section opens.

## Document Fonts

Drop a TTF, OTF, WOFF, or WOFF2 file onto the canvas to add its family to the document itself: the
family appears in the font picker and travels inside the `.fig` file.
Fonts the document carries need no install and no provider.

## Missing Fonts and Substitutions

When a requested family or style cannot be loaded, Pairdraw shows a warning instead of silently drawing a fallback.

Expand the warning to see every affected face and its active substitute. Use **Select layers** to locate all affected text nodes, **Replace fonts** to swap a face for one that is available, or **Retry fonts** after changing network access or provider settings.

## Replacing Fonts

**Replace fonts** opens from the missing-fonts warning and from the footer of any font-family menu. It lists every family and style the document uses, with missing faces first and the number of text layers that draw in each. Missing faces are selected by default and point at Inter Regular; any row can be unchecked or pointed at another family and style.

Applying replacements changes every place the source face appears — each text layer's own font, every character range that overrides it, and text styles — in one undoable step. Other fonts keep their character ranges.

## Tips

- Rich text formatting is preserved when opening and saving .fig files.
- See [Components](./components) for how text overrides work in component instances.
