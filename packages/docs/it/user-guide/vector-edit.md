---
title: Modificare oggetti vettoriali
description: 'Modificare la geometria dei tracciati vettoriali: punti, maniglie di Bézier, tasti modificatori e azioni della Penna in modalità di modifica.'
---

# Modificare oggetti vettoriali

La modalità di modifica vettoriale permette di cambiare la **geometria** di una curva: posizione dei punti, forma dei segmenti e maniglie di Bézier.
In questa modalità modifichi il tracciato stesso, non le normali trasformazioni dell’oggetto.

## Entrare nella modalità

- Seleziona un oggetto vettoriale con lo strumento Sposta.
- **Fai doppio clic sulla curva**, oppure premi <kbd>Enter</kbd>.

Si attiva la modifica della geometria del vettore selezionato.

## Uscire dalla modalità

- Premi <kbd>Escape</kbd>.
- Fai clic su un punto vuoto dell’area di lavoro.
- Oppure passa a un altro strumento.

## Cosa cambia in questa modalità

- Il normale riquadro di trasformazione dell’oggetto è disattivato.
- Si possono modificare punti, segmenti e maniglie.
- Il cursore non diventa ridimensionamento/rotazione agli angoli del riquadro del livello; lo fa sopra il riquadro di trasformazione dei punti selezionati (vedi [Trasformare i punti selezionati](#transform-selected-points)).

## Azioni di base

### Spostare un punto

- Trascina un punto.
- I segmenti collegati e la forma del tracciato si aggiornano in tempo reale nell’anteprima.

### Modificare una maniglia di Bézier

- Trascina una maniglia del punto.
- Per impostazione predefinita il comportamento segue la composizione attuale delle maniglie del punto.

### Selezionare e spostare un segmento

- Fai clic su un segmento per selezionarlo. Il segmento diventa blu e mostra un pomello nel punto medio; i suoi punti restano non selezionati.
- <kbd>Shift</kbd> + clic aggiunge un segmento alla selezione, o ne toglie uno selezionato.
- Trascina un segmento per spostare i due punti che unisce, insieme al resto della selezione.

### Selezionare con un riquadro

- Trascina su uno spazio vuoto per selezionare i punti dentro il rettangolo e i segmenti tra loro.
- <kbd>Shift</kbd> + trascinamento li aggiunge alla selezione.

### Selezionare una regione

- Muovi il puntatore dentro un’area riempita: la regione sottostante viene tratteggiata con linee diagonali.
- Fai clic al suo interno per selezionare la regione e tutti i suoi punti; trascina per spostarla.
- <kbd>Shift</kbd> + clic aggiunge la regione alla selezione.

### Eliminare punti e segmenti

- Premi <kbd>Delete</kbd> o <kbd>Backspace</kbd> per eliminare la selezione.
- Un punto eliminato porta con sé i suoi segmenti.
- Un segmento eliminato porta con sé solo i punti che lascia scollegati, quindi eliminare il segmento centrale di un tracciato lo divide in due.
- Eliminando tutto si elimina il livello.

## Tagliare, unire e rimodellare

| Azione                        | Mac                                               | Windows / Linux                                 |
| ----------------------------- | ------------------------------------------------- | ----------------------------------------------- |
| Strumento taglio              | <kbd>X</kbd>                                      | <kbd>X</kbd>                                    |
| Punto levigato o d’angolo     | Doppio clic su un punto                           | Doppio clic su un punto                         |
| Raddrizzare un segmento       | <kbd>Cmd</kbd> + doppio clic                      | <kbd>Ctrl</kbd> + doppio clic                   |
| Curvare un segmento           | <kbd>Cmd</kbd> + trascinamento di un segmento     | <kbd>Ctrl</kbd> + trascinamento di un segmento  |
| Curvare, lasciando i vicini   | <kbd>Cmd</kbd> + <kbd>Option</kbd> + trascinamento | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + trascinamento |
| Unire due estremità           | <kbd>Cmd</kbd> + <kbd>J</kbd>                     | <kbd>Ctrl</kbd> + <kbd>J</kbd>                  |
| Duplicare i punti             | <kbd>Option</kbd> + trascinamento                 | <kbd>Alt</kbd> + trascinamento                  |
| Spostare i punti              | Tasti freccia                                     | Tasti freccia                                   |

- **Strumento taglio:** premi <kbd>X</kbd>, poi fai clic su un segmento per tagliarlo lì, o su un punto per separare i segmenti che vi si incontrano. Le curve mantengono la forma e una forma chiusa tagliata smette di essere riempita. Premi di nuovo <kbd>X</kbd>, <kbd>Escape</kbd> o il tasto di un altro strumento per posarlo.
- **Levigato o d’angolo:** fai doppio clic su un punto d’angolo per dargli maniglie lungo la linea tra i vicini, e doppio clic su un punto levigato per rimuoverle.
- **Raddrizzare:** <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> + doppio clic su un segmento curvo ne rimuove entrambe le maniglie.
- **Unire:** seleziona due estremità e premi <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> + <kbd>J</kbd>. I punti nello stesso posto diventano un punto solo; quelli distanti vengono uniti da un segmento retto. Unire le due estremità di un tracciato lo chiude e lo riempie.
- **Duplicare:** tieni premuto <kbd>Option</kbd>/<kbd>Alt</kbd> e trascina punti o segmenti selezionati per trascinarne una copia. La copia di un singolo punto resta unita a esso, quindi il trascinamento prolunga il tracciato.
- **Spostare:** le frecce muovono i punti selezionati della distanza impostata in **Impostazioni → Area di lavoro → Tasti freccia**, e <kbd>Shift</kbd> + freccia di quella impostata per Shift.
- **Curvare:** <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> + trascinamento di un segmento lo curva in modo che il punto afferrato segua il puntatore. Un’estremità levigata resta levigata e l’altra maniglia ruota con essa. Aggiungi <kbd>Option</kbd>/<kbd>Alt</kbd> per lasciare dove sono le maniglie dei segmenti vicini; le estremità diventano allora angoli.

## Trasformare i punti selezionati {#transform-selected-points}

Quando sono selezionati due punti o segmenti, li circonda un riquadro di trasformazione.

- Trascina un angolo o un lato per scalare i punti selezionati dal lato opposto. Tieni premuto <kbd>Shift</kbd> per mantenere le proporzioni e <kbd>Option</kbd>/<kbd>Alt</kbd> per scalare dal centro.
- Trascina appena fuori da un angolo per ruotarli attorno al centro del riquadro. Tieni premuto <kbd>Shift</kbd> per ruotare a passi di 15°.
- Punti e segmenti sotto il puntatore restano trascinabili sopra il riquadro, e ogni trasformazione si annulla in un solo passo.

## Modificatori del trascinamento delle maniglie

| Azione                              | Mac                               | Windows / Linux                  |
| ----------------------------------- | --------------------------------- | -------------------------------- |
| Continua (Smooth / Continuous)      | <kbd>Cmd</kbd> + trascinamento    | <kbd>Ctrl</kbd> + trascinamento  |
| Angolo (maniglie indipendenti)      | <kbd>Option</kbd> + trascinamento | <kbd>Alt</kbd> + trascinamento   |
| Blocco della direzione (solo lunghezza) | <kbd>Shift</kbd> + trascinamento | <kbd>Shift</kbd> + trascinamento |

### Continua: <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> + trascinamento

- La maniglia attiva resta sulla stessa linea della maniglia gemella.
- Cambia solo la lunghezza della maniglia attiva.
- Usala per transizioni morbide senza spigoli.

### Angolo: <kbd>Option</kbd>/<kbd>Alt</kbd> + trascinamento

- La maniglia attiva si modifica in modo indipendente.
- La maniglia gemella resta ferma.
- Usala per creare uno spigolo netto.

### Blocco della direzione: <kbd>Shift</kbd> + trascinamento

Per i punti con composizione **Continuous** o **Symmetric**:

- la direzione della maniglia è bloccata al valore di **prima dell’inizio del trascinamento corrente**;
- il trascinamento cambia solo la lunghezza della maniglia (o delle maniglie, secondo la composizione).

## Curvare trascinando un punto

Quando trascini un punto tenendo premuto <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>, l’editor sceglie la maniglia in base alla **direzione di attacco del segmento** in quel punto (non alla distanza dal punto vicino più prossimo).  
Funziona anche sui punti di reti vettoriali con più rami: una volta individuata, la maniglia resta bloccata per tutto il trascinamento.

## Usare la Penna in modalità di modifica

Con lo strumento Penna attivo:

- **Fai clic su un segmento** per inserire un nuovo punto (divide il segmento).
- **Fai clic sull’estremità di un tracciato aperto** per riprendere a disegnare da quel punto.
- **Option/Alt + clic su un punto** per eliminarlo (quando la topologia lo consente).

Per creare e chiudere i tracciati, vedi [Strumento Penna](./pen-tool.md).

## Flusso di lavoro pratico

1. Disegna una forma con lo strumento Penna.
2. Fai doppio clic sulla curva per entrare nella modifica vettoriale.
3. Sposta i punti per rifinire la sagoma.
4. Trascina le maniglie:
   - con <kbd>Cmd</kbd>/<kbd>Ctrl</kbd> per transizioni morbide e continue,
   - con <kbd>Option</kbd>/<kbd>Alt</kbd> per modifiche indipendenti,
   - con <kbd>Shift</kbd> per cambiare solo la lunghezza.
5. Premi <kbd>Escape</kbd> per uscire.
