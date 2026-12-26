---
layout: doc
title: Automazione
description: Agenti di programmazione, CLI, renderer JSX, server MCP e Vue SDK.
---

# Automazione

Pairdraw tratta i file di design come dati. Creare forme, impostare riempimenti, gestire l’auto-layout ed esportare risorse funzionano anche dal terminale, dagli agenti di programmazione e dal codice.

## L'idea più ampia

Pairdraw non vuole essere solo un'app di design.

Vuole essere anche un insieme di strumenti: qualcosa che puoi incorporare in altri prodotti, avvolgere con la tua interfaccia e usare per costruire flussi di editing adatti al tuo settore.

Per questo l'automazione è importante. La CLI, il renderer JSX, il server MCP e l'SDK ti permettono di costruire sugli stessi file di design dell'app.

## Agenti di programmazione

L’agente di programmazione che usi già, come Claude Code, Codex, Gemini o Cursor, disegna nel documento che hai aperto. Vedi il suo puntatore sulla tela, lo segui, rispondi alle sue domande e annulli qualsiasi passaggio.

[Agenti di programmazione →](/programmable/coding-agents)

## Vue SDK

Crea i tuoi editor per il web con il Vue SDK. L'SDK espone il contesto dell'editor, il collegamento dell'area di lavoro, lo stato della selezione, i modelli dei comandi, i composable dei pannelli delle proprietà e primitive senza interfaccia.

[Vue SDK →](./sdk/)

## Renderer JSX

Descrivi l'interfaccia in JSX, la stessa sintassi che i modelli linguistici conoscono già da React. Una sola chiamata può creare un intero albero di componenti con frame, testo, auto-layout, riempimenti e contorni. Compatto, dichiarativo e facile da confrontare.

Nella direzione opposta, puoi esportare qualsiasi selezione in JSX con classi Tailwind: utile per consegnare il lavoro allo sviluppo o per restituire i design a un modello linguistico.

[Renderer JSX →](./jsx-renderer)

## CLI

Esamina, controlla con il lint, esporta e analizza documenti di design senza aprire l'editor. Elenca pagine, cerca nodi, estrai token di design, individua problemi di layout o di accessibilità ed esegui il rendering in PNG, tutto dal terminale e con output JSON leggibile dalle macchine.

La CLI raggiunge anche l’app in esecuzione, quindi puoi aprire, salvare e cambiare documento, annullare e modificare le impostazioni mentre la usi.

[Esaminare i file](./cli/inspecting) · [Esportare](./cli/exporting) · [Analizzare i design](./cli/analyzing) · [Scripting](./cli/scripting) · [Controllare l'app](/programmable/cli/app-control)

## Server MCP

Collega a Pairdraw Claude Code, Cursor, Windsurf o qualsiasi client compatibile con MCP. Il server gira dentro l’app e offre 39 strumenti per leggere, creare e modificare design, tramite stdio o HTTP.

[Server MCP →](/programmable/mcp-server)

## Perché aperto?

Figma è una piattaforma chiusa. Il suo server MCP offre per ora solo una beta che scrive sulla tela tramite `use_figma`; l’accesso CDP dal browser è stato eliminato nella versione 126. I file di design vivono in un formato proprietario sui server di qualcun altro. Sviluppare plugin richiede un runtime personalizzato con API limitate.

Pairdraw è l'alternativa: open source, con licenza MIT, locale, senza fatturazione per postazione o a consumo, funziona con qualsiasi client MCP e legge e scrive file `.fig` di tua proprietà. I tuoi file di design sono tuoi: esaminali, trasformali, inviali alla CI, forniscili a un modello linguistico. Senza chiedere il permesso a nessuno.
