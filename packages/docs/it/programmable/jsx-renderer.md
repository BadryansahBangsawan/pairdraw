---
title: Renderer JSX
description: Crea design modificabili con la stessa libreria di authoring dichiarativo degli agenti Pairdraw.
---

# Renderer JSX

Il JSX di design di Pairdraw crea nodi della scena, non il DOM del browser. Puoi usare alberi di componenti leggibili, espressioni JavaScript e funzioni riutilizzabili per costruire design modificabili.

## Creare design

Lo strumento `render` accetta stringhe JSX tramite [MCP](/programmable/mcp-server). Nel codice dell’applicazione o di una libreria headless, importa `Frame`, `Text` e gli altri elementi di authoring da `@pairdraw/design-jsx`, poi crea i nodi con `renderTree` o `renderJSX` di `@pairdraw/core/design-jsx`, che aggiungono icone, conversione SVG e layout. Per scrivere gli alberi in TSX, imposta `"jsxImportSource": "@pairdraw/design-jsx"` insieme a `"jsx": "react-jsx"` in `tsconfig.json`, oppure aggiungi al file un commento `/** @jsxImportSource @pairdraw/design-jsx */`.

Il [riferimento condiviso per l’authoring di design](/reference/design-authoring) contiene esempi eseguibili, indicazioni sul layout e l’inventario della sintassi supportata. È generato dalla stessa fonte usata dai prompt di generazione del codice e dalla skill installabile per gli agenti.

## Elementi

Usa frame e testo per la composizione, nodi forma per la grafica e componenti e istanze veri per il contenuto riutilizzabile nell’editor. Una funzione JavaScript da sola non crea l’identità di un componente. Vedi l’[inventario degli elementi](/reference/design-authoring#supported-syntax-inventory).

## Proprietà di stile

Usa Hug/Fill e flex o grid per dimensioni guidate dal contenuto. Collega variabili semantiche invece di copiare i valori. Vedi [composizione e layout](/reference/design-authoring#composition-and-layout), [colori e testo](/reference/design-authoring#paint-text-and-artwork) e [variabili e componenti](/reference/design-authoring#variables-and-components).

## Esportare in JSX

```sh
pairdraw export design.fig -f jsx                   # Pairdraw format
pairdraw export design.fig -f jsx --style tailwind  # Tailwind classes
```

Il JSX Pairdraw esportato si può modificare e renderizzare di nuovo nel documento. L’export scrive livelli nascosti e bloccati, vincoli, limiti di dimensione, riempimenti sovrapposti, sfumature e immagini, contorni, effetti, maschere e collegamenti alle variabili, così il rendering di un export li riproduce e `pairdraw diff jsx` mostra le modifiche a ognuno. Testo formattato con stili misti, tracciati vettoriali, griglie di layout, stili condivisi e definizioni delle proprietà dei componenti non vengono ancora scritti. Le istanze sono scritte come frame con il loro contenuto, quindi il JSX esportato è autonomo. Vedi [Export dalla CLI](./cli/exporting).

## Confronto visivo

Il JSX rende le modifiche strutturali di un design revisionabili come codice. Usa `pairdraw diff jsx` per esaminare i cambiamenti, poi verifica il risultato effettivamente renderizzato; un confronto strutturale pulito non dimostra l’equivalenza visiva.
