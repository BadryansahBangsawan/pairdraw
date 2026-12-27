---
title: Checking Designs
description: Find accessibility, consistency, and structure issues with the design check, and set the rules agents follow.
---

# Checking Designs

The design check looks at the current page as you work and points out layers that break common design rules: text that is hard to read, controls that are too small to tap, colors that should use a variable, and spacing off the scale. It runs beside the editor, so drawing does not wait for it.

## The Design Check

With nothing selected, the properties panel shows **Design check** with the number of findings to look at. Click it to open the list.

- **Page** lists every issue on the current page; **Selection** narrows the list to the selected layers and everything inside them; **Document** lists every page's issues, tagging the ones on other pages. Clicking one of those switches to its page. Pages of a large `.fig` file that have not been opened yet are checked once you open them.
- Issues are grouped by rule, most severe first. Errors and warnings start expanded; suggestions start collapsed.
- The severity buttons filter errors, warnings, and suggestions on and off.
- Hover a group title to read what the rule checks and why.

Hover an issue to highlight its layer on the canvas. Click it to select the layer; if it is off screen, the canvas pans to it, and zooms out only when the layer does not fit.

## Fixing Issues

Rows that can be fixed in one step show a button on hover:

- A hardcoded color that matches one of the document's color variables binds to it (link button). The row names the variable.
- Subpixel positions and sizes round to whole pixels. Values that auto layout or text resizing sets, and vector artwork and the parts of groups, are left alone.
- Off-scale corner radius and spacing change to the nearest scale value, and text below the minimum size grows to it (wand button). These change the design, so they apply one row at a time.
- A group converts to a frame in place, keeping its layers, position, and look (frame button), and a hidden layer can be deleted (trash button). Neither is offered for locked layers or layers inside a component or instance, whose structure belongs to the component.

Binding colors and rounding pixels keep the design as it looks, so their groups also offer **Bind all** or **Fix all**. Every fix is a single undo step.

Other issues show the value that needs attention, such as a contrast ratio or a touch target size, so you can fix them in the properties panel.

## Rules

The **Rules** menu switches between rule presets:

- **Recommended** — balanced defaults for everyday work.
- **Strict** — every rule as a warning or error.
- **Accessibility** — contrast, touch target size, and text size only.

Turn off a single rule from its group's menu. **Turn on turned-off rules** there brings them back. Presets and turned-off rules are saved between sessions.

The same rules run from the command line with `pairdraw lint`; see [Inspecting Files](/programmable/cli/inspecting).

## Design Memory

A design memory keeps a document's design rules for the agents that work in it: the colors, fonts, font sizes, spacing, and corner radii they may use, decisions written down about them, and frames pinned as examples to follow. With nothing selected, the **Design rules** row of the properties panel shows what it holds; **Create from this document** starts one that allows the document's variables and styles and proposes the values its pages use most.

In the dialog, each group can include the document's variables and styles, add values of its own, and choose what happens when an agent uses another value:

- **Undo the edit** — the agent's edit is put back and it is told the nearest allowed values, so it tries again. Colors and fonts start here.
- **Warn** — the edit goes through and the agent is told which values are off. Font sizes, spacing, and radii start here, since they have real exceptions such as hairlines.
- **Off** — the group is not checked.

Your own edits are never undone. Values outside the memory show in the design check, whoever made them, with a fix to the nearest allowed value and **Allow**, which adds the value to the memory.

Agents are judged on the values they write: a color or font outside the memory is undone even when your layers already use it. Duplicating, grouping, flattening, or converting layers that already exist keeps their values, and the colors Pairdraw gives a new layer by default only warn. A variable or style an agent creates, changes, or rescopes is judged on every value it would then let in, and an agent cannot change, switch off, or remove the memory itself.

With a frame selected, **Design memory for this layer** learns values from it and pins it as an example. Agents read the memory through MCP with the [`design_memory`](/programmable/mcp-server#design-memory) tool, which also lets them write decisions down and pin examples; `pairdraw design-memory` prints it from the command line. A program that writes through CLI commands such as `pairdraw tool call` or `pairdraw eval` counts as you and is only warned.

The memory is kept in the document's `.fig` or `.pen` file.
