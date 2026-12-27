---
layout: doc
title: Automation
description: Coding agents, CLI, JSX renderer, MCP server, and the Vue SDK.
---

# Automation

Pairdraw treats design files as data. Creating shapes, setting fills, managing auto layout, and exporting assets also work from the terminal, from coding agents, and from code.

## The bigger idea

Pairdraw is not just meant to be a design app.

It is also meant to be a toolkit: something you can embed into other products, wrap with your own UI, and use to build editing workflows that fit your own domain.

That is why the automation surface matters. The CLI, the JSX renderer, the MCP server, and the SDK let you build on the same design files as the app.

## Coding Agents

The coding agent you already use, such as Claude Code, Codex, Gemini, or Cursor, draws in the document you have open. You see its pointer on the canvas, follow it, answer its questions, and take back any step.

[Coding agents →](./coding-agents)

## Vue SDK

Build your own editors on the web with the Vue SDK. The SDK exposes editor context, canvas wiring, selection state, command models, property-panel composables, and headless primitives.

[Vue SDK →](./sdk/)

## JSX Renderer

Describe UI as JSX — the same syntax LLMs already know from React. A single call can create an entire component tree with frames, text, auto-layout, fills, and strokes. Compact, declarative, and diffable.

Going the other direction, export any selection back to JSX with Tailwind classes — useful for handing off to development or feeding designs back into an LLM.

[JSX Renderer →](./jsx-renderer)

## CLI

Inspect, lint, export, and analyze design documents without opening the editor. List pages, search nodes, extract design tokens, catch layout or accessibility issues, and render to PNG — all from the terminal with machine-readable JSON output.

The CLI also reaches the running app, so you can open, save, and switch documents, undo, and change settings while you use it.

[Inspecting Files](./cli/inspecting) · [Exporting](./cli/exporting) · [Analyzing Designs](./cli/analyzing) · [Scripting](./cli/scripting) · [Controlling the App](./cli/app-control)

## MCP Server

Connect Claude Code, Cursor, Windsurf, or any MCP-compatible client to Pairdraw. The server runs inside the app and offers 40 tools for reading, creating, and changing designs, over stdio or HTTP.

[MCP Server →](./mcp-server)

## Why Open?

Figma is a closed platform. Its MCP server still only offers a beta that writes to the canvas through `use_figma`; CDP browser access was killed in version 126. Design files live in a proprietary format on someone else's servers. Plugin development requires a custom runtime with limited APIs.

Pairdraw is the alternative: open source, MIT licensed, local, with no seat or usage-based billing, works with any MCP client, and reads and writes `.fig` files you own. Your design files are yours — inspect them, transform them, pipe them into CI, feed them to an LLM. No permission needed.
