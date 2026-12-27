---
title: Privacy
description: Pairdraw sends no usage data. What it connects to over the network, and when.
---

# Privacy

- Pairdraw sends no usage data: no daily ping, no analytics, no usage statistics, and no crash reports, from any build.
- Your designs, file names, layer names, text, and keys never leave your device unless you send them to a service yourself, such as an image service, or let an agent read them.
- There is no account and no Pairdraw server. Documents are files on your computer.
- **Settings → Problem log** keeps its records on this device. They leave it only when you copy or save them.
- Keys for image services are kept in the system's keychain.

## Network requests

Pairdraw works offline. The features below connect only when you use them, and only to the service named.

| Feature          | Where it connects                                                                                                                                                                                                                         |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Fonts            | Google Fonts, Fontsource, Bunny Fonts, or Fontshare, for a font a document uses that is not installed. The request names the family and the style, never your text. Turn it off or choose the sources in **Settings → Fonts** |
| Icons            | The Iconify API, when you search or insert icons                                                                                                                                                                                          |
| Stock photos     | Unsplash or Pexels, with your own key, when you search them or place one of their photos                                                                                                                                                  |
| Image services   | The service you set up in **Settings → Images**, with your own key, when you create or edit an image, remove a background, or turn an image into vectors                                                                                  |
| Built-in browser | The `http` and `https` pages you open in it                                                                                                                                                                                               |
| Coding agents    | Agents such as Claude Code run on their own and talk to their own services under your own subscription. Pairdraw talks to them on this computer only; what they read from a document goes where you let them send it                       |

**Settings → AI assistants** decides what agents may read and change, and can limit them to the layers you select ([MCP server](/programmable/mcp-server#what-agents-may-do)).

The app and this page are open source, so you can check every request it makes in [the repository](https://github.com/BadryansahBangsawan/pairdraw).
