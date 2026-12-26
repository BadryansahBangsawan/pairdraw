---
title: Selezionare e trasformare
description: Selezionare, spostare, ridimensionare, ruotare, duplicare e organizzare i nodi in Pairdraw.
---

# Selezionare e trasformare

Seleziona gli oggetti per spostarli, ridimensionarli, ruotarli, duplicarli e organizzarli sull’area di lavoro.

## Selezionare

- **Fai clic** su un nodo per selezionarlo (tutto il resto viene deselezionato). Un clic dentro una cornice di primo livello seleziona il figlio diretto di quella cornice, come una cornice annidata o un gruppo, invece del livello più profondo; seleziona una cornice di primo livello dal suo titolo, in qualsiasi punto quando è vuota, oppure dai suoi spazi e margini interni quando ha l’auto-layout
- **Fai doppio clic** per scendere di un livello, o fai di nuovo clic dentro una cornice, un componente o un’istanza selezionati
- <kbd>⌘</kbd> + clic (<kbd>Ctrl</kbd> + clic su Windows e Linux) seleziona il livello più profondo sotto il cursore
- <kbd>Shift</kbd> + clic per aggiungere o togliere un nodo dalla selezione
- **Fai doppio clic sul nome di una cornice o di un componente** sopra di esso nell’area di lavoro per rinominarlo sul posto
- **Selezione a riquadro:** trascina su un’area vuota per disegnare un rettangolo di selezione; i nodi che interseca vengono selezionati al rilascio. Se parte dentro una cornice di primo livello senza auto-layout o dentro una sezione, seleziona i livelli di quel contenitore; dalla pagina, una cornice o sezione che contiene livelli viene selezionata solo se è racchiusa per intero
- <kbd>⌘</kbd> + trascinamento (<kbd>Ctrl</kbd> + trascinamento su Windows e Linux) disegna un riquadro che seleziona i livelli annidati più profondi che tocca
- <kbd>⌘</kbd><kbd>A</kbd>: seleziona tutti i nodi della pagina corrente
- <kbd>Enter</kbd>: seleziona i figli dei livelli selezionati; su un vettore modifica il tracciato e su un testo modifica il testo
- <kbd>Shift</kbd> + <kbd>Enter</kbd> o <kbd>\\</kbd>: seleziona il genitore dei livelli selezionati
- <kbd>Tab</kbd> / <kbd>Shift</kbd> + <kbd>Tab</kbd>: seleziona il fratello successivo o precedente, scendendo o salendo nel pannello dei livelli e ricominciando alle estremità
- **Fai clic su un’area vuota:** deseleziona tutto

## Spostare

- **Trascina** un nodo selezionato per spostarlo (tutti i nodi selezionati si muovono insieme)
- **Tasti freccia:** spostano i nodi selezionati del passo piccolo, 1 px se non modificato
- <kbd>Shift</kbd> + tasti freccia: spostano del passo grande, 10 px se non modificato

Imposta le due distanze in **Impostazioni → Area di lavoro → Tasti freccia**.

## Ridimensionare

I nodi selezionati mostrano 8 maniglie (4 angoli + 4 punti medi dei lati). Trascina una maniglia per ridimensionare.

- <kbd>Shift</kbd> + trascinamento di una maniglia d’angolo mantiene le proporzioni

## Strumento Scala

Premi <kbd>K</kbd>, o scegli **Scala** dal menu dello strumento Sposta nella barra degli strumenti, per scalare i livelli con tutto ciò che contengono: dimensioni del testo, contorni, effetti, raggi degli angoli e spaziature dell’auto-layout crescono e si riducono con il livello.

Con lo strumento Scala attivo, il pannello delle proprietà mostra larghezza e altezza della selezione, un fattore di scala e una griglia del punto di ancoraggio. Scrivendo una larghezza o un’altezza la selezione viene scalata in proporzione; il fattore accetta `2`, `2x` o `200%`. La griglia sceglie il punto che resta fermo. Ogni ridimensionamento è un solo passo di annullamento.

## Spostare dentro e fuori dalle cornici

Un nodo trascinato finisce nella cornice sotto il cursore quando lo rilasci, e lascia la sua cornice quando lo rilasci fuori.

- <kbd>Shift</kbd> + trascinamento: blocca il movimento su un asse
- Tieni premuto <kbd>Space</kbd> mentre trascini: i nodi restano nei genitori attuali
- <kbd>⌃</kbd> + trascinamento (<kbd>Ctrl</kbd> + trascinamento su Windows e Linux): disattiva l’aggancio; rilasciato in una cornice con auto-layout, il nodo viene posizionato in modo assoluto

## Ruotare

Passa il mouse appena fuori da una maniglia d’angolo per vedere il cursore di rotazione. Trascina per ruotare.

- <kbd>Shift</kbd> + trascinamento aggancia la rotazione a passi di 15°

## Duplicare

- <kbd>Alt</kbd> + trascinamento (<kbd>⌥</kbd> + trascinamento su Mac): duplica il nodo selezionato e sposta la copia
- <kbd>⌘</kbd><kbd>D</kbd>: duplica sul posto; la copia di una cornice di primo livello isolata, sulla pagina o in una sezione, va nel primo spazio libero alla sua destra

I duplicati mantengono il nome. Duplicare così un componente principale ne crea un’istanza.

## Incollare

<kbd>⌘</kbd><kbd>V</kbd> mantiene la posizione copiata. Incollati in una cornice selezionata, i nodi mantengono lo scostamento dalla cornice da cui sono stati copiati e vengono centrati lungo gli assi in cui non entrano; i nodi che finirebbero fuori vista vengono centrati nella vista. Usa **Incolla qui** nel [menu contestuale](./context-menu) per incollare al cursore.

## Eliminare

Premi <kbd>Backspace</kbd> o <kbd>Delete</kbd> per rimuovere tutti i nodi selezionati.

## Ordine di sovrapposizione

Cambia l’ordine dei nodi all’interno del loro genitore:

- **]**: porta in primo piano (cima dell’elenco dei fratelli)
- **[**: porta in secondo piano (fondo dell’elenco dei fratelli)

## Visibilità e blocco

- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd>: mostra o nasconde. I nodi nascosti non vengono disegnati ma restano nel pannello dei livelli.
- <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd>: blocca o sblocca. I nodi bloccati non si selezionano né si spostano sull’area di lavoro.

## Spostare in una pagina

Sposta i nodi selezionati in un’altra pagina dal [menu contestuale](./context-menu). I nodi diventano figli dell’area di lavoro della pagina di destinazione.

## Modificare più livelli

Con più livelli selezionati, il pannello delle proprietà mostra ciò che hanno in comune e indica **Misto** dove differiscono; una modifica li cambia tutti in un solo passo di annullamento.

- Quando i livelli formano una riga o una colonna, **Spaziatura** mostra lo spazio tra loro; scrivendo un valore vengono distanziati in modo uniforme a partire dal primo livello.
- **Colori della selezione** elenca i colori usati nella selezione. Cambiandone uno lo si ricolora ovunque è usato nella selezione.

Con più livelli selezionati, una barra accanto alla selezione ha i pulsanti per allinearli e **Riordina**.

## Sezioni

Una sezione accoglie i nodi fratelli che copre per intero quando la disegni, la sposti o la ridimensioni sopra di loro.

## Scorciatoie da tastiera

| Azione | Mac | Windows / Linux |
|--------|-----|-----------------|
| Seleziona tutto | <kbd>⌘</kbd><kbd>A</kbd> | <kbd>Ctrl</kbd> + <kbd>A</kbd> |
| Duplica | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Duplica e sposta | <kbd>⌥</kbd> + trascinamento | <kbd>Alt</kbd> + trascinamento |
| Strumento Scala | <kbd>K</kbd> | <kbd>K</kbd> |
| Sposta lungo un asse | <kbd>⇧</kbd> + trascinamento | <kbd>Shift</kbd> + trascinamento |
| Mantieni il genitore attuale | <kbd>Space</kbd> durante il trascinamento | <kbd>Space</kbd> durante il trascinamento |
| Sposta senza aggancio | <kbd>⌃</kbd> + trascinamento | <kbd>Ctrl</kbd> + trascinamento |
| Elimina | <kbd>⌫</kbd> / Delete | <kbd>Backspace</kbd> / Delete |
| Sposta di 1 px | <kbd>Arrow keys</kbd> | Arrow keys |
| Sposta di 10 px | <kbd>⇧</kbd> + Arrow keys | <kbd>Shift</kbd> + <kbd>Arrow</kbd> keys |
| Porta in primo piano | ] | ] |
| Porta in secondo piano | [ | [ |
| Mostra/nascondi | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Blocca/sblocca | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

## Suggerimenti

- Usa il pannello [Livelli e pagine](./layers-and-pages) per vedere e riordinare i nodi quando si sovrappongono.
- Vedi [Menu contestuale](./context-menu) per altre azioni, come il raggruppamento e la creazione di componenti.
