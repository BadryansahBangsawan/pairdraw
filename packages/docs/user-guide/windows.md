---
title: More Than One Window
description: Open several editor windows, see where files land, and what quitting asks.
---

# More Than One Window

Pairdraw can show several editor windows at once. Each window is its own editor: its own tabs, documents, selection, and history, with nothing shared but the app itself.

## Opening a Window

Choose **File → New Window**.

The new window opens on Home. The first window is labelled `main`, the next `editor-2`, `editor-3`, and so on, reusing the first free number after a window closes. That label is how the agent tools tell the windows apart.

## Which Window a File Opens In

- A file that another window already shows is opened there: that window comes forward with the document's tab, and no second copy opens.
- A file that no window shows opens in the window you open it from.
- A file that arrives from outside the app, such as **Open With** or a double-click in Finder or the file manager, follows the same rule, with the window in front. Before any window has focus, as at launch, it goes to `main`.

## What the Menus Act On

A menu command — Save, Close Tab, undo, a tool, a view toggle — runs in the focused window, because the document, tab, and selection it acts on are that window's.

**Quit** is the exception: it is the app's, not a window's.

## Quitting with Unsaved Documents

Quitting asks every editor window to confirm its own documents, and the app exits when the last one agrees.

- Each window asks about its own unsaved documents, as closing a window does.
- One window declining cancels the quit for every window.
- A quit confirmation is not the window's own close approval: if another window cancels the quit, this window asks again the next time it is closed.

Closing one window asks only about that window's documents.

## Agents and MCP

The app runs one MCP server for all its windows.

- A tool call goes to the window that most recently had focus.
- Outside `main`, a document id carries its window's label, such as `editor-2:doc-1`, so ids never collide.
- A call reaches only that window's documents. To work in another window, focus it first.
- Listing documents lists the ones in the focused window.

## What It Does Not Do

- It does not move a document between windows: opening it elsewhere focuses the window that already shows it instead.
- Windows share no undo, selection, or tabs; a document is edited in the window that has it.
- On macOS, closing every window leaves the app running, and the dock icon opens a window again.
