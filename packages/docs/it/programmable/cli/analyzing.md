---
title: Analizzare i design
description: Esaminare colori, tipografia, spaziature e strutture ripetute nei file .fig.
---

# Analizzare i design

I comandi `analyze` esaminano un intero design system dal terminale: trovano le incoerenze, estraggono la palette reale e segnalano i componenti che aspettano di essere estratti.

## Colori

```sh
pairdraw analyze colors design.fig
```

Trova tutti i colori del file, ne conta gli utilizzi e mostra un istogramma visivo:

```
#1d1b20  ██████████████████████████████ 17155×
#49454f  ██████████████████████████████ 9814×
#ffffff  ██████████████████████████████ 8620×
#6750a4  ██████████████████████████████ 3967×
```

## Tipografia

```sh
pairdraw analyze typography design.fig
```

Elenca ogni combinazione di famiglia, dimensione e peso del font con il numero di utilizzi. È utile per individuare stili di testo isolati che andrebbero unificati.

## Spaziatura

```sh
pairdraw analyze spacing design.fig
```

Esamina i valori di spaziatura e di spaziatura interna nei frame con Auto-layout. Aiuta a trovare incoerenze nella scala delle spaziature, per esempio una spaziatura isolata di `13px` tra valori che altrimenti sono `8/16/24`.

## Strutture ripetute

```sh
pairdraw analyze clusters design.fig
```

Trova schemi di nodi ripetuti che potrebbero essere estratti in componenti:

```
3771× frame "container" (100% match)
     size: 40×40, structure: Frame > [Frame]

2982× instance "Checkboxes" (100% match)
     size: 48×48, structure: Instance > [Frame]
```

## Memoria di design

La memoria di design di un documento elenca i colori, i font, le dimensioni del carattere, le spaziature e i raggi degli angoli che gli agenti possono usare lì, se una modifica con un altro valore viene annullata o solo segnalata, le decisioni annotate e i frame fissati come esempi. Si imposta nel pannello design quando non c’è nulla di selezionato:

```sh
pairdraw design-memory design.fig
pairdraw design-memory design.fig --json
```

`pairdraw lint` segnala i livelli i cui valori la violano. Poiché la CLI viene eseguita da una persona, `pairdraw tool call` e `pairdraw eval` non annullano mai una modifica per la memoria: i valori al di fuori di essa tornano come avvisi `design_memory` (per `eval`, su stderr), e il comando termina con 0. Passa `--enforce-design-memory` per far fallire la chiamata e non scrivere nulla quando usa un colore o un font che la memoria rifiuta, come in un controllo CI. Le esecuzioni di `pairdraw agent` rifiutano queste modifiche, come vengono rifiutati gli agenti nell’app.

## Output JSON

Tutti i comandi `analyze` supportano `--json` per un output leggibile dalle macchine:

```sh
pairdraw analyze colors design.fig --json
```

Passalo a `jq`, usalo nei controlli di CI o in script che impongono un limite al numero di token di design.
