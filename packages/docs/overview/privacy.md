---
title: Privacy
description: Pairdraw sends no usage data. What it connects to over the network, and when.
---

# Privacy

- Pairdraw sends no usage data: no daily ping, no analytics, no usage statistics, and no crash reports.
- Your designs, file names, layer names, text, and keys never leave your device unless you send them to a service yourself, such as an image service or your coding agent's provider.
- **Settings → Problem log** keeps its record on this device; it leaves only when you copy or save it.

## Network requests

Pairdraw is local-first. These are the services it connects to, and when.

| Feature          | Where it connects                                                                                                  |
| ---------------- | ------------------------------------------------------------------------------------------------------------------ |
| Coding agents    | Your agent, such as Claude Code or Codex, runs on your computer and talks to its own provider under your account   |
| Fonts            | Google Fonts, Fontsource, Bunny Fonts, and Fontshare, for fonts that are not installed; switch them off in **Settings → Fonts** |
| Icons            | The Iconify API, when you search or insert icons                                                                   |
| Stock photos     | Unsplash or Pexels, with your own key, when you search them or place one of their photos                           |
| Image tools      | The service you choose, with your own key: OpenAI or a compatible address, remove.bg, Recraft, fal.ai, or QuiverAI |
| Images by address | The address an agent gives for an image fill                                                                      |
| Built-in browser | The pages you open in it                                                                                           |
| Updates          | The releases on GitHub, shortly after the start and with **Check for Updates…**; a new version is downloaded only when you choose it |

The app and this page are open source, so you can check every request it makes in [the repository](https://github.com/BadryansahBangsawan/pairdraw).
