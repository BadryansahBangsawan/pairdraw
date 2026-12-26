---
title: Comments
description: Leave comments pinned to the canvas, reply, resolve, and mark a note for an agent.
---

# Comments

Comments are threads pinned to the canvas and saved in the document, so they travel with the file.

## Leave a comment

Choose the **Comment** tool (<kbd>C</kbd>) and click the canvas to pin a note, or drag a ring around an
area. Write the note and press <kbd>Enter</kbd>; <kbd>Shift</kbd> + <kbd>Enter</kbd> starts a new line. While
the tool is active, the right panel lists the document's **Notes**. <kbd>⇧</kbd><kbd>C</kbd> shows or hides
comment pins.

## Note for agent

Select one layer and choose **Note for agent** in the bar at the selection or in the canvas menu to start a
note on it. **For which agent** on a note picks **No agent**, **Claude Code**, **Codex**, **Gemini**,
**Cursor**, or **omp**, and changing it on an open note reassigns it. When one of them is connected, it is
picked from the start.

The agent reads its notes with the [`notes` tool](/programmable/mcp-server), answers in the thread, and marks
the note done. A note with **No agent** is for nobody: agents only learn that there is one.

## Read and reply

Each thread shows its replies and who wrote them. **Reply** adds to the thread; **Resolve** hides it from the
open list until **Show resolved comments** is on; **Reopen** puts it back. A comment can be deleted with its
replies, after a confirmation. **Go to comment** brings its layer and spot into view.

The list's **Open**, **For agents**, and **Done** filters and **Filter and sort** narrow it: only the current
page, only your threads, resolved comments, and newest or oldest first. **Search comments** finds threads by
their text.
