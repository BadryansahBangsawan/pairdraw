---
title: Menu contestuale
description: Azioni del menu contestuale in Pairdraw — appunti, ordine, raggruppamento, componenti e altro.
---

# Menu contestuale

Fai clic destro sull’area di lavoro o su un livello nell’elenco dei livelli per aprire il menu contestuale. Se fai clic destro su un nodo, viene prima selezionato. Le azioni che richiedono una selezione sono disattivate quando non è selezionato nulla.

## Copia/Incolla come

Il sottomenu **Copia/Incolla come** offre altri formati per gli appunti e altri modi di incollare:

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) |
|--------|-------------------|-------------------------|
| Copia come testo | — | — |
| Copia come SVG | — | — |
| Copia come PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Copia come JSX | — | — |
| Copia come HTML | — | — |
| Copia ID nodo | — | — |
| Copia XPath | — | — |
| Copia proprietà | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Incolla proprietà | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>V</kbd> |
| Incolla per sostituire | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>R</kbd> |
| Incolla come codice | — | — |
| Incolla come testo | — | — |

- **Copia come PNG:** esegue il rendering a 2× e mette l’immagine negli appunti di sistema

## Azioni degli appunti

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) |
|--------|-------------------|-------------------------|
| Copia | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Taglia | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Incolla qui | — | — |
| Duplica | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Elimina | ⌫ | <kbd>Backspace</kbd> / Delete |

**Incolla qui** incolla al puntatore, centrato su di esso.

## Copiare e incollare le proprietà

Entrambe le voci sono nel sottomenu **Copia/Incolla come**.

- **Copia proprietà** mette il livello selezionato negli appunti di sistema.
- **Incolla proprietà** applica l’aspetto del livello copiato a tutti i livelli selezionati.

## Nota per l’agente

**Nota per l’agente** (<kbd>C</kbd>) inizia una nota sulla selezione. Vedi [Commenti](/user-guide/comments).

## Ordine

Il sottomenu **Ordine** sposta i nodi selezionati all’interno del loro genitore.

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) |
|--------|-------------------|-------------------------|
| Porta avanti | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd> + <kbd>]</kbd> |
| Porta in primo piano | ] | ] |
| Porta indietro | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Ctrl</kbd> + <kbd>[</kbd> |
| Porta in secondo piano | [ | [ |

## Raggruppamento

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) |
|--------|-------------------|-------------------------|
| Raggruppa | <kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Inserisci selezione in cornice | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> |
| Separa | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Aggiungi auto-layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

- **Separa** compare quando è selezionato un solo gruppo
- **Aggiungi auto-layout** racchiude la selezione in una nuova cornice con [auto-layout](./auto-layout)

## Azioni sui componenti

Le azioni sui componenti sono mostrate in viola, in linea con il colore dei componenti.

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) | Disponibile per |
|--------|-------------------|-------------------------|-----------------|
| Crea componente | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Una selezione diversa da un singolo componente |
| Combina come varianti | — | — | Componenti selezionati |
| Crea istanza | — | — | Un singolo componente |
| Vai al componente principale | — | — | Istanze |
| Invia le modifiche al componente principale | — | — | Istanze con modifiche |
| Ripristina tutte le modifiche | — | — | Istanze con modifiche |
| Scollega istanza | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>B</kbd> | Istanze |

Vedi [Componenti](./components) per i dettagli su come lavorare con i componenti.

## Visibilità e blocco

| Azione | Scorciatoia (Mac) | Scorciatoia (Win/Linux) |
|--------|-------------------|-------------------------|
| Nascondi / Mostra | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Blocca / Sblocca | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

L’etichetta cambia secondo lo stato attuale del nodo (per esempio «Nascondi» per un nodo visibile, «Mostra» per uno nascosto).

## Spostare in una pagina

Il sottomenu **Sposta nella pagina** elenca tutte le pagine tranne quella corrente. Compare quando il documento ha più di una pagina. Scegli una pagina per spostarvi i nodi selezionati.

## Altre voci

Queste compaiono quando si adattano alla selezione:

- **Ritaglia immagine:** su un livello la cui immagine si può ritagliare
- **Disponi automaticamente:** Distanzia, Distanzia e compatta, Compatta in righe e i layout a flusso, ad albero, radiale e a rete
- **Aggiungi link**, **Modifica link**, **Apri link**, **Rimuovi link:** sul testo
- **Converti in vettore:** su un riempimento immagine
- **Immagine IA:** **Rimuovi sfondo**, **Sostituisci sfondo**, **Genera riempimento immagine**
- **Altre azioni:** **Usa come maschera**, **Appiattisci**, **Converti testo in tracciato**, **Converti traccia in contorno**, **Rifletti orizzontalmente**, **Rifletti verticalmente**

Facendo clic destro su una guida selezionata compare **Rimuovi guida**.

## Suggerimenti

- Il clic destro su un’area vuota dà accesso a **Incolla qui**, utile per mettere il contenuto in un punto preciso.
- Le azioni sui componenti compaiono solo quando servono (per esempio «Crea istanza» solo sui componenti).
- Il menu contestuale mostra i tasti dei suoi comandi: è un buon modo per scoprire le scorciatoie che non conosci ancora.
