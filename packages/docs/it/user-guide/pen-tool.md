---
title: Strumento Penna
description: Disegnare tracciati vettoriali con curve di Bézier con lo strumento Penna in Pairdraw.
---

# Strumento Penna

Lo strumento Penna crea tracciati vettoriali basati su un modello a rete vettoriale, compatibile con il formato `.fig` di Figma.

## Attivazione

Premi <kbd>P</kbd> per attivare lo strumento Penna.

## Posizionare i punti

- **Fai clic** per mettere un punto d’angolo (segmento retto)
- **Fai clic e trascina** per mettere un punto di curva con maniglie di Bézier: direzione e lunghezza del trascinamento determinano la forma della curva
  - **Tieni premuto <kbd>Space</kbd>** mentre trascini (senza rilasciare il pulsante del mouse) per spostare il punto stesso

Fai clic su più punti per costruire il tracciato un segmento alla volta. Una linea di anteprima va dall’ultimo punto al cursore mentre lo muovi.

## Chiudere un tracciato

Fai clic sul **primo punto** del tracciato per chiuderlo ad anello. I tracciati chiusi possono avere un riempimento. Torna lo strumento Sposta.

## Tracciati aperti

Premi <kbd>Enter</kbd> o <kbd>Escape</kbd> per confermare il tracciato corrente come aperto. Anche passare a un altro strumento lo conclude. I tracciati aperti non vengono riempiti.

## Reti vettoriali

I tracciati di Pairdraw usano reti vettoriali, un modello più flessibile di un semplice elenco di punti che ammette rami e topologie complesse. È lo stesso modello di Figma, quindi i tracciati fanno andata e ritorno nei file `.fig` senza perdite.

## Matita

Premi <kbd>⇧</kbd><kbd>P</kbd>, o scegli Matita dal menu dello strumento Penna nella barra, per disegnare a mano libera. Ogni tratto diventa un livello vettoriale a sé, levigato in curve che puoi modificare come qualsiasi altro tracciato, e la matita resta attiva per il tratto successivo.

- Ingrandisci per conservare più dettaglio: la curva segue il tratto entro pochi pixel dello schermo.
- Tieni premuto <kbd>Shift</kbd> per disegnare una retta, orizzontale o verticale, dal punto in cui lo hai premuto.
- Termina un tratto dove è iniziato per chiuderlo ad anello.
- Un tratto entra nella cornice che lo contiene per intero, altrimenti sulla pagina.
- I nuovi tratti contrastano con ciò su cui sono disegnati. Cambia il contorno dell’ultimo che hai disegnato e la matita mantiene quello stile.

## Scorciatoie da tastiera

| Azione | Mac | Windows / Linux |
|--------|-----|-----------------|
| Strumento Penna | <kbd>P</kbd> | <kbd>P</kbd> |
| Matita | <kbd>⇧</kbd><kbd>P</kbd> | <kbd>Shift</kbd>+<kbd>P</kbd> |
| Confermare il tracciato aperto | <kbd>Enter</kbd> o <kbd>Escape</kbd> | <kbd>Enter</kbd> o <kbd>Escape</kbd> |

## Suggerimenti

- Mentre trascini, tieni premuto <kbd>⌘</kbd>/<kbd>Ctrl</kbd> per tenere le maniglie su una linea, oppure <kbd>Option</kbd>/<kbd>Alt</kbd> per muoverne una sola.
- Trascina più a lungo quando metti un punto di curva per allargare la curva.
- Dopo aver creato un tracciato, usa il pannello delle proprietà per regolarne riempimento, contorno ed effetti.
