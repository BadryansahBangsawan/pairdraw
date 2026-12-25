# Pairdraw redesign: app, agent cursors, website

**Goal:** Pairdraw looks and works like one modern product: a full canvas with floating controls, agents people can
see, follow and step back, and a website that is itself a canvas to play on.
**Status:** direction and the three added features approved by the owner on 2026-12-25 (checkpoint A), all remaining screens
and states the same day (checkpoint B). Building starts with R1. Drawings: `docs/specs/pairdraw-redesign.fig`:

| Page | Holds |
|---|---|
| Aplikasi | editor, home and following an agent (checkpoint A) |
| Editor | 16 screens: nothing selected, assets, variables, text and fonts, colour, several layers, prototype, preview, code, design check, notes, command search, menus, export, split view, small window |
| Agent | connecting, playback, a question on the canvas, the panel in every state |
| Dialog | settings (look, AI assistants, shortcuts), 11 small dialogs, 8 states |
| Beranda | first use, search with and without a result, 200 files, design systems, selected drafts with a missing file |
| Kursor agent, Design system | every pointer state; colours, type and parts |
| Website | six stops, map, download, docs, an opened file, refused files, 404, nine phone screens |

Every app screen is drawn light and dark.

## Decisions

- Look: Tinta (warm paper, ink, floating pills), with Pairdraw's own orange `#FF5B2E` as the only accent.
- The logo gives the parts their shape: its square node is the selection handle, its curve is the agent's trail, its
  orange anchor is what a person holds or has active.
- An agent shows its brand's real logo and colour everywhere (Claude Code `#D97757`, Gemini `#3186FF`, Codex, Cursor, omp),
  from the files the web app already ships (`@lobehub/icons-static-svg`, `assets/ai-logos`), and its real name instead of
  a made-up one. An unknown MCP client gets a neutral plug and the name it introduces itself with.
- Home is the canvas zoomed out: files lie there as their own frames, newest first. Opening a file zooms into it.
- The website claims only what the native app does: no in-app chat, no Cloud (ADR-002, ADR-003).

## Milestone R1: tokens and shared parts

- [ ] Colours, type, radii and motion of the "Design system" page live in one theme file, light and dark; no loose hex in screens
- [ ] Button, field, switch, segment, menu, toast, island and dock exist once, with focus, busy, disabled and error states
- [ ] Text contrast is at least 4.5:1 in both themes, measured

## Milestone R2: editor shell

- [ ] Tabs, agent island, document actions, left panel, properties, tool dock, search and zoom float over a full canvas
- [ ] Each panel folds away and comes back with a key; the choice is kept after a restart
- [ ] The bar at the selection holds fill, text, spacing, prototype and "Note for agent", and never covers the selection
- [ ] Spacing is changed by dragging it in the layout picture; typing a value still works
- [ ] A window of 900 x 600 cuts nothing off; layer names of 80 characters end in an ellipsis
- [ ] Variables open as a table over the canvas, with one column per mode; the used-by count jumps to the layers
- [ ] The colour picker names the variable that matches and says whether text on it is easy to read
- [ ] Design check lists each problem with its own Fix, shows before and after at the layer, and fixes all as one undo step
- [ ] Notes: a pin on the canvas opens the talk there; a note goes to a chosen agent; the list filters open, for agents, done
- [ ] Command search finds commands, layers and notes at once, and takes a value in place ("round the corners, 20")
- [ ] Export shows each file's progress and can be stopped; a failed file says why and can be tried again
- [ ] Settings hold the approved content in the new look, plus "Agent trails on the canvas" and "Ask me on the canvas"
- [ ] Shortcuts: a drawn keyboard shows which keys are taken, for each modifier; pressing keys finds the command; a clash offers both ways out
- [ ] Every small dialog names what it is about, keeps the safe choice reachable with Escape, and names the action on its button
- [ ] States drawn on page "Dialog": opening a large file, damaged file with the last good copy, empty canvas, messages with undo,
      new version, offline, learning steps, a folder macOS blocks
- [ ] Every flow of milestone 4 still passes; frame time and typing cost are not worse than before (same measuring runs)

## Milestone R3: agents on the canvas

- [ ] An MCP client that calls a tool shows its pointer, logo and name where it works (the port of `src/app/presence`,
      which ADR-002 keeps and the native app lacks today)
- [ ] States: planning (dashed outline first), drawing, writing, reading, thinking, waiting for an answer, resting, disconnected
- [ ] An agent that works outside the view shows at the edge; a click flies there
- [ ] Follow moves the view with the agent and stops at the first pan or zoom of the person
- [ ] The Agents panel lists the steps; undoing one step leaves the person's own edits as they are
- [ ] Connecting: pick the logo, get told what to type, see the cable close when the agent answers; an agent that is not
      installed offers its command; the port being taken says so and can be tried again
- [ ] An agent that drops out mid-work leaves a choice: keep what it drew or undo it
- [ ] Playback: a person drags an agent's work back and forth step by step; the document itself does not change while they look,
      and "Back to here" is one undo step. A session of 500 steps opens without blocking the window
- [ ] Answering from the canvas: a new MCP tool asks a question with choices at a layer and waits for the answer; a timeout, a
      closed file and a disconnected agent each give the agent a clear result, never a hanging call. Choices may carry small
      pictures; free text is always possible; a second question waits its turn. Without an answer after 5 minutes the agent decides
      or stops, as the person set it
- [ ] Reduced motion replaces gliding by a short fade; three working agents cost no extra frame time while a person drags

## Milestone R4: home

- [ ] Recent files show their real frames, on a time line to the right; search, drafts and design systems are one click away
- [ ] A new design starts by dragging a size out of the dock, or with a click
- [ ] A file an agent works in shows its pointer; "Play back" shows what changed since the last visit
- [ ] Search dims what does not match and rings each found layer inside its frame; no result offers the nearest name
- [ ] Design systems are cards of their own type, colours and button; a new one starts from a website, a folder or the open file
- [ ] States: first use, no results, missing file, several selected, 200 files grouped by month; pictures load without blocking the window

## Milestone R5: website

- [ ] Six stops on one canvas: draw a box, pull back in time, throw a colour, plug in an agent, drop a file, get the app
- [ ] The visitor draws a box and it is filled by a scripted demo that says it is one; the result downloads as `.fig`
- [ ] Choosing an agent changes the logo, the pointer and the setup command
- [ ] A dropped `.fig` opens in the tab with the Rust reader as WebAssembly, loaded only when a file is dropped; nothing is sent
      over the network (checked in the network log); more than 200 MB, damaged and wrong file types get a clear message with a way on
- [ ] Download page: the visitor's own system is in front with the right file; Mac, Windows and Linux files and the beta from the release list
- [ ] Docs: an example that can be played with stands where a picture would, with its CSS, its JSX and the sentence for an agent
- [ ] A page that does not exist says so and leads back
- [ ] Without JavaScript, on a phone and for a screen reader all content stands below each other; everything works by keyboard
- [ ] LCP at most 2.5 s and INP at most 200 ms on a phone, measured; the seven languages stay complete

## Completeness

| Part | Verdict | Where | Proven |
|---|---|---|---|
| Updates of the native app | open question of milestone 4 (signing key, hosting) | not in this feature | |
| Way back | must-have: the old site stays one deployment away; the app's old look stays in git until the owner approves | R2, R5 | |
| Existing users' settings | must-have: theme, panels and shortcuts survive | R2 | |
| Accessibility | must-have | R1 to R5 | |
| Accounts, roles, jobs | not needed: a local app without accounts | | |

## Not in this feature

- An in-app AI chat (ADR-002), Cloud and shared editing (ADR-003)
- New drawing tools; this changes how the existing ones are reached
