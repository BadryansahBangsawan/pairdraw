---
title: Checking Designs
description: Find accessibility, consistency, and structure issues with the design check.
---

# Checking Designs

While **Design check** is open, Pairdraw checks the current page as you work and points out layers that break common design rules: text that is hard to read, controls that are too small to tap, colors that should use a variable, and spacing off the scale.

## Design Check Panel {#lint-panel}

With nothing selected, choose **Design check** in the properties panel. It takes the panel's place and shows how many issues there are to look at.

- **Filter by severity** shows the scope and severity filters. **Page** lists every issue on the current page; **Selection** narrows the list to the selected layers and everything inside them; **Document** lists every page's issues. **Errors**, **Warnings**, and **Suggestions** switch each severity on and off.
- Issues are grouped by rule, most severe first. The first group starts open.

Hover an issue to highlight its layer on the canvas. Click it to select the layer, switching pages and bringing it into view if needed.

## Fixing Issues

A row that can be fixed in one step shows a button:

- A hardcoded color that matches one of the document's color variables binds to it (link button).
- Subpixel positions and sizes round to whole pixels. Values that auto layout or text resizing sets, and vector artwork and the parts of groups, are left alone.
- Off-scale corner radius and spacing change to the nearest scale value, text below the minimum size grows to it, text that is hard to read gets another color, and a small touch target grows (wand button). These change the design.
- A group converts to a frame in place, keeping its layers, position, and look (frame button), and a hidden layer can be deleted (trash button). Neither is offered for locked layers or layers inside a component or instance, whose structure belongs to the component.

A group with fixes also has **Fix** for all its rows, and the button at the bottom fixes every fixable issue. Every fix is a single undo step.

Other issues show the value that needs attention, so you can fix them in the properties panel.

## In the Code Panel

While it is open, the Code tab checks the page too and underlines errors and warnings on the Design JSX, HTML, Vue, or React of their layers, on the property that causes the issue when there is one, such as `size={10}` for small text, or the class that styles the layer. Hover the underline to read the issue. The underlines follow your edits while you change the code live.

## Rules

The **Rules** menu (**⋯**) in the Design check panel switches between rule presets:

- **Recommended** — balanced defaults for everyday work.
- **Strict** — every rule as a warning or error.
- **Accessibility** — contrast, touch target size, and text size only.

Turn off a single rule from its group's menu. **Turn on turned-off rules** in the **Rules** menu brings them back. Presets and turned-off rules are saved between sessions.

The same rules run from the command line with `pairdraw lint`; see [Inspecting Files](/programmable/cli/inspecting).

## Design Memory

A design memory keeps a document's design rules for the agents that work in it: the colors, fonts, font sizes, spacing, and corner radii they may use, decisions written down about them, and frames pinned as examples to follow. With nothing selected, choose **Design rules** in the properties panel; a document without a memory gets one that allows its variables and styles and proposes the values its pages use most.

In the dialog, each group can include the document's variables and styles, add values of its own, and choose what happens when an agent uses another value:

- **Undo the edit** — the agent's edit is put back and it is told the nearest allowed values, so it tries again. Colors and fonts start here.
- **Warn** — the edit goes through and the agent is told which values are off. Font sizes, spacing, and radii start here, since they have real exceptions such as hairlines.
- **Off** — the group is not checked.

Your own edits are never undone. Values outside the memory show in the design check, whoever made them, with a fix to the nearest allowed value and **Allow**, which adds the value to the memory.

Agents are judged on the values they write: a color or font outside the memory is undone even when your layers already use it. Duplicating, grouping, flattening, or converting layers that already exist keeps their values, and the colors Pairdraw gives a new layer by default only warn. A variable or style an agent creates, changes, or rescopes is judged on every value it would then let in, and an agent cannot change, switch off, or remove the memory itself.

With a layer selected, the **Design memory for this layer** section learns values from it and pins it as an example. Agents read the memory through MCP with the `design_memory` tool; they can write decisions down.

The memory is kept in the document's `.fig` or `.pen` file.
