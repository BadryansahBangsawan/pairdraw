---
title: Slides
description: Arrange a page's top-level frames as slides, present them full screen, and export them.
---

# Slides

The **Slides** tab in the left sidebar turns a page into a presentation. Top-level frames on the page become
slides in layer order; there is nothing to add but frames.

## Arrange

- Drag a slide to reorder it, or focus it and press <kbd>Alt</kbd> with the up or down arrow. Each move is
  announced with its new position.
- The panel names each slide by its number and frame name. An empty page says that top-level frames become
  slides.

## Present

**Present** (<kbd>⌘</kbd><kbd>↵</kbd> where the menu names it) starts from the selected slide, or the first;
**Present from this slide** starts at the chosen one. The presentation takes the whole window:

- Previous and next slide, with the position shown as "3 of 12".
- **Fit to screen** and **Actual size** for the slide.
- <kbd>Esc</kbd> exits.

Presenting hides the panels and the toolbar, so the slide is the only thing on screen.

## Export

The same panel exports the slides to **PDF** or **PowerPoint** (`pptx`). Both write one page or slide per
frame. The CLI can export a prototype as video; see [Exporting](/user-guide/exporting).
