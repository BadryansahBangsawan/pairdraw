---
title: Pairdraw vs pen.dev
description: How Pairdraw and pen.dev differ in agent metering, sharing, prototypes, and pricing, and how .pen files move between them.
---

# Pairdraw vs pen.dev

pen.dev and Pairdraw both read and write `.pen` files, both keep the design next to the code, and both put an agent on the canvas. The practical difference is what the agent is allowed to do per month and what happens to the file when you stop paying.

pen.dev facts on this page were checked on 2026-11-25 at the linked sources. Pairdraw facts describe the native desktop app.

## Who each one suits

**Pairdraw** fits people who want the file on disk with no account, no day counter on agent use, a Figma file written back out, and an editor they can fork. It is the lighter setup for a solo designer or a small team that already pays for a model.

**pen.dev** fits teams that want a polished web app with hosted models, parallel agents with variation modes, and share links they do not have to host. It ships a hosted editor at `app.pen.dev` and seven interface languages beyond English ([changelog](https://www.pen.dev/changelog)).

## Side by side

|                          | Pairdraw                                                                                                                                                                                                                  | pen.dev                                                                                                                                                                       |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Document and files       | `.pen` and `.fig` on disk, no account ([exporting](/user-guide/exporting))                                                                                                                                                | `.pen` JSON in the repository; account and hosted share snapshots ([docs](https://docs.pen.dev/))                                                                             |
| Account                  | None ([README](https://github.com/BadryansahBangsawan/pairdraw#readme))                                                                                                                                                   | Account for the app and shares ([pricing](https://pen.dev/pricing))                                                                                                           |
| Agent access             | MCP over stdio and HTTP, and a CLI ([MCP server](/programmable/mcp-server)) | On-canvas agent chat, MCP from external clients, VS Code extension, CLI ([docs](https://docs.pen.dev/))                                                                       |
| Agent limits             | No call cap. Using an external agent over MCP costs nothing extra; design memory refuses off-system colours and fonts ([design memory](/programmable/mcp-server#design-memory))                                           | Free plan is 5 days per month designing with an agent, including through MCP; Pro runs daily with up to 3 parallel agents, Ultra up to 6 ([pricing](https://pen.dev/pricing)) |
| Price                    | Free, MIT. You pay your model provider ([LICENSE](https://github.com/BadryansahBangsawan/pairdraw/blob/main/LICENSE))                                                                                                     | Free; Pro $16 per user per month billed yearly; Ultra $48; Enterprise custom ([pricing](https://pen.dev/pricing))                                                             |
| Components               | Components, sets, instances, slots, Reka UI behaviours ([components](/user-guide/components))                                                                                                                             | Components, slots, variables and themes, component sets shared across files ([pen.dev](https://pen.dev/))                                                                     |
| Prototypes               | Click, hover, press, delay triggers, overlays, scrolling frames, Smart animate ([prototype](/user-guide/playing-a-prototype)) | No prototype player is listed in the documentation or changelog; sharing is snapshot links (checked 2026-11-25) ([docs](https://docs.pen.dev/))                               |
| Tokens and design memory | Variables with collections, modes, formulas; drift check and sync ([variables](/user-guide/variables))                                                                                                                    | Variables and themes; token mapping is agent-mediated per request, with no continuous code link ([design to code](https://docs.pen.dev/design-and-code/design-to-code))       |
| Import                   | `.fig`, `.pen`, Figma clipboard, HTML paste, pages from the built-in browser ([exporting](/user-guide/exporting), [browser](/user-guide/browser)) | `.fig` (layouts, styles, images), Figma paste, a web page through the built-in browser or extension ([changelog](https://www.pen.dev/changelog))                              |
| Export                   | PNG, JPG, WEBP, SVG, PDF, HTML, CSS, Tailwind, React, Vue, JSX, `.fig` and `.pen` ([exporting](/user-guide/exporting)) | `.pen`, HTML and Tailwind, CSS, SVG (including a ZIP of individual vectors), PNG, JPG, WEBP ([changelog, 2026-11-05](https://www.pen.dev/changelog))                          |
| Interface languages      | Nine translated locales, Indonesian among them ([settings](/user-guide/settings)) | Seven beyond English, Indonesian among them ([changelog](https://www.pen.dev/changelog))                                                                                      |
| Open source              | MIT editor, CLI, and packages ([LICENSE](https://github.com/BadryansahBangsawan/pairdraw/blob/main/LICENSE), [reuse manifest](https://github.com/BadryansahBangsawan/pairdraw/blob/main/REUSE.toml)) | Closed source ([pen.dev](https://pen.dev/))                                                                                                                                   |

## Where pen.dev is better

- **A web app you do not host.** `app.pen.dev` opened to everyone on 2026-10-01; document tabs and comments arrived on 2026-10-22 ([changelog](https://www.pen.dev/changelog)). Pairdraw is a desktop app, with no hosted or browser version.
- **Parallel agents with variation modes.** Pro runs 3 agents at once and Ultra 6, with divide-and-conquer and separate-version modes ([changelog, 2026-11-12](https://www.pen.dev/changelog)). Pairdraw has no variation modes.
- **Share links with per-snapshot permissions.** A viewer may comment or download the `.pen`, decided per snapshot ([changelog, 2026-10-22](https://www.pen.dev/changelog)). Pairdraw has no share links.
- **Hosted models without a key.** Its plans include model credits, so a first session needs no provider account ([pricing](https://pen.dev/pricing)). Pairdraw has no models of its own: you connect a coding agent with its own.
- **Shader categories.** pen.dev lists 75 shader categories ([changelog](https://www.pen.dev/changelog)). Pairdraw draws the shader fills a file holds but has no shader gallery or editor.

## Moving from pen.dev

1. **Open the file.** Drag the `.pen` onto the window, File → Open, or open it from the CLI ([exporting](/user-guide/exporting)).
2. **Keep the design memory with the file.** Pairdraw writes the allowed values, decisions, and pinned examples into both `.fig` and `.pen` files, so reopening either format in Pairdraw keeps the memory ([checking designs](/user-guide/checking-designs)).
3. **Rebuild what only exists on their server.** Share links with per-snapshot permissions and hosted model credits belong to pen.dev's account. In Pairdraw you share the file, and your coding agent brings the model.
4. **Nothing is metered per day.** Agent use over MCP is limited by your provider, not by Pairdraw, and the [design memory](/user-guide/checking-designs) replaces plan-level guardrails.

## Sources

Checked 2026-11-25: [pen.dev](https://pen.dev/), [pricing](https://pen.dev/pricing), [changelog](https://www.pen.dev/changelog), [docs.pen.dev](https://docs.pen.dev/), [design to code](https://docs.pen.dev/design-and-code/design-to-code). Pairdraw facts come from the native app's source in [this repository](https://github.com/BadryansahBangsawan/pairdraw).
