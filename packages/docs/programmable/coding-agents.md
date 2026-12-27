---
title: Coding agents
description: Let Claude Code, Codex, Gemini, Cursor, omp, or another MCP client draw in the document you have open, and follow, answer, pause, and undo it on the canvas.
---

# Coding agents

Pairdraw has no chat of its own. The coding agent you already use draws in the document you have open. It runs in its own window, under your own subscription, and reaches the canvas through Pairdraw's [MCP server](./mcp-server), which runs inside the app.

## Plug in an agent

1. Install the program agents start to reach Pairdraw:

   ```sh
   npm install -g @pairdraw/mcp
   ```

2. In the left panel, open **Agents** and choose **Plug in an agent**. Pick Claude Code, Codex, Gemini, Cursor, or omp. Pairdraw writes its entry into that agent's own config file. For any other client choose **Another app**, which opens **Settings → AI assistants**.
3. Restart the agent if it was open, then ask it for something, such as "Draw a login screen".

As soon as the agent calls a tool, Pairdraw shows that it is connected. [MCP server](./mcp-server#client-setup) lists every client the app can set up and how to set one up by hand.

## See what it does

- **On the canvas**, the agent has its own pointer with its logo and name, and a word for what it is doing: planning, drawing, writing, reading, or placing. An agent that works outside your view shows at the edge of the window; click it to go there.
- **Follow** moves your view with the agent. It stops as soon as you pan or zoom.
- **The Agents tab** lists who is connected and the steps each one made in this document.
- **Settings → Look and language → Agent trails on the canvas** turns the line behind a pointer on or off.

## Stay in charge

- **Pause it** holds one agent, **Pause all** every one, until you let them go on.
- **Undo a step** from the Agents tab, or **Undo all of its work**. Your own edits stay: a layer you changed after the agent keeps your change, and the app says so.
- **Play back what it did** goes through the steps one by one. The document does not change while you look. **Back to here** makes it what it was at that step, as one undo step.
- When an agent leaves in the middle of its work, you choose whether to keep what it drew or undo it.

## Answer on the canvas

An agent can ask you one question at the layer it is about, with two to four choices that may carry small pictures. Pick one, write your own answer, or choose **Let it decide**. When nobody answers within five minutes, the agent decides for itself or stops, as you set it in the question. **Settings → AI assistants → Ask me on the canvas** turns these questions off.

## Leave it a note

Select a layer and choose **Note for agent** in the bar at the selection. Write what you want and pick the agent; one that is connected is already picked. Agents are told to read their notes when they start working in a document, so if yours is already busy, ask it to read them.

The agent answers in the same [thread](/user-guide/comments) and marks the note done. **Undo** takes back what it wrote there, not what you wrote. While agents may only see the layers you select, they get no notes.

## Limit what it may do

**Settings → AI assistants** holds what every agent may do:

- **Allowed actions**: each action on its own, grouped by what it touches.
- **Only see the layers I select**: agents can read the selection and nothing else, and cannot edit.
- **Folder they can open and save in**: your home folder until you choose another.
- **Require a secret token**: on by default.

A change here takes effect after a restart of the server, which the page offers.

## Agents without the app

The [CLI](/reference/cli) reads, checks, and changes design files from a terminal, so an agent can use it where the app does not run. Give it the instructions with:

```sh
npx skills add BadryansahBangsawan/pairdraw
```
