---
title: Shader Mode
description: Play, scrub, and tune one shader large, with its inputs beside it.
---

# Shader Mode

Shader Mode shows a shader at full size, playing on its own, with the document's panels out of the way. Open
it from **View → Shader Mode**, or from a shader fill's **Open in Shader Mode** button in the fill picker.

The stage has:

- The shader, played live. If the GPU or browser cannot run it, the still frame is shown with a notice.
- A transport with **Play**/**Pause**, **Back to start**, and a scrubber for the animation phase, showing the
  time within the shader's duration.
- **Shader settings** beside it: the shader's inputs and effects. An input can be bound to a variable with
  **Bind input**, so the shader follows the document like any other value.
- **Done** (or <kbd>Esc</kbd>) leaves the mode. Undo and redo still reach the document.

In a read-only document the shader plays, but its settings cannot change. Shader fills themselves — presets,
effects, and stops — are covered in [Drawing shapes](/user-guide/drawing-shapes#fill).
