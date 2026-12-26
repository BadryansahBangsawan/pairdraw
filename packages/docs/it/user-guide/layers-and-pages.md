---
title: Livelli e pagine
description: Gestire livelli, pagine e pannello delle proprietà in Pairdraw.
---

# Livelli e pagine

L’area di lavoro riempie la finestra, con le parti galleggianti sopra. Il pannello sinistro ha le schede **Livelli**, **Risorse**, **Variabili** e **Agenti**, il pannello delle proprietà è a destra e gli strumenti stanno in una barra in basso. Entrambi i pannelli si possono richiudere e trascinare a un’altra larghezza. Vedi [Pannelli laterali](./canvas-navigation#side-panels).

## Pannello dei livelli

La scheda **Livelli** mostra la gerarchia del documento ad albero.

### Vista ad albero

I nodi sono mostrati in un albero richiudibile. Fai clic sulla freccia accanto a una cornice, un gruppo o un componente per espandere o richiudere i figli.

### Riordinare trascinando

Trascina i livelli per riordinarli. I nodi più in alto nell’elenco vengono disegnati sopra.

### Mostrare e nascondere

Fai clic sull’icona a occhio di un livello per nasconderlo o mostrarlo sull’area di lavoro. I nodi nascosti restano nell’albero. Il pulsante del lucchetto accanto blocca o sblocca il livello.

### Rinominare

Fai doppio clic sul nome di un livello per rinominarlo sul posto. Premi <kbd>Enter</kbd> o fai clic altrove per confermare, <kbd>Escape</kbd> per annullare.

### Selezione sincronizzata

Fare clic su un livello nel pannello seleziona il nodo corrispondente sull’area di lavoro, e viceversa. <kbd>Shift</kbd> + clic seleziona un intervallo.

### Trovare i livelli

Premi <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), scegli **Modifica → Trova livelli…** oppure fai clic sul pulsante **Cerca livelli** per cercare per nome tra i livelli della pagina mostrata. Scegliendo un risultato, quel livello viene selezionato e portato in vista.

## Pannello delle pagine

L’elenco **Pagine** nella scheda **Livelli** mostra tutte le pagine del documento. Si può richiudere, e puoi trascinarne il bordo per ridimensionarlo.

- **Cambia pagina:** fai clic su una pagina per mostrarla sull’area di lavoro
- **Aggiungi pagina:** fai clic sul pulsante **+**
- **Eliminare una pagina:** fai clic destro su una pagina e scegli **Elimina**; un documento conserva sempre almeno una pagina
- **Rinominare una pagina:** fai doppio clic sul nome della pagina, oppure fai clic destro e scegli **Rinomina**
- **Riordinare le pagine:** trascina una pagina in su o in giù

Una pagina il cui nome è fatto di trattini viene disegnata come linea di separazione.

## Documenti e ripristino

Vedi [Home](/user-guide/home) per aprire, creare e gestire i file.

Un nuovo design viene conservato come bozza su questo computer finché non ha un file, quindi chiudere la sua scheda non chiede nulla. La Home elenca le bozze; aprine una per continuarla, oppure scegli **Elimina bozza** per rimuoverla.

In **Impostazioni → File e recupero**, **Conserva una copia di recupero del lavoro non salvato** controlla le bozze e le copie di recupero. Quando Pairdraw propone **Recupera il lavoro non salvato**, puoi ripristinare un documento o scartare la sua copia di recupero.

Un file che hai aperto conserva anche una copia delle modifiche con cui non è ancora stato salvato. La volta successiva che apri quel file, **Modifiche recuperate** offre **Salva** per scriverle nel file, **Salva con nome…** per salvarle come nuovo file o **Non salvare** per lasciare il file com’è e scartare la copia. Chiudendo la finestra la copia resta per la volta successiva.

Il recupero resta su questo computer; non sostituisce il salvataggio di un file o un backup.

## Pannello delle proprietà

Il pannello delle proprietà a destra mostra le proprietà della selezione. Fai doppio clic sul nome in cima per rinominare il livello. La barra in basso permette di passare tra **Design**, **Prototipo** e **Codice**.

### Scheda Design

Mostra le proprietà dei nodi selezionati, organizzate in sezioni come:

- **Dimensione** e posizione: dimensioni, posizione e rotazione
- **Layout:** controlli dell’[auto-layout](./auto-layout)
- **Font:** famiglia, dimensione, peso e spaziatura (visibile per il testo)
- **Riempimento:** colore solido, sfumature, maglia, riempimenti immagine, collegamenti alle variabili
- **Contorno:** colore, spessore, estremità, giunzioni, tratteggi
- **Effetti:** ombra esterna, ombra interna, sfocatura livello, sfocatura sfondo, sfocatura primo piano
- **Aspetto:** opacità e metodo di fusione
- **Esporta:** vedi [Esportare](./exporting)

Le sezioni non in uso restano nascoste finché non le aggiungi dal menu **…** del pannello.

Quando non è selezionato alcun nodo, il pannello mostra le proprietà della pagina, compreso il colore di sfondo dell’area di lavoro.

Per il controllo del design, vedi [Controllare i design](/user-guide/checking-designs).

### Scheda Codice

Mostra la selezione come codice. Passa tra **CSS**, **Tailwind**, **JSX** e **HTML**; **Vue** e **React** sono nel menu **…**.

## Scorciatoie da tastiera

| Azione | Mac | Windows / Linux |
|--------|-----|-----------------|
| Trovare i livelli | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Pannello dei livelli | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Pannello delle proprietà | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Suggerimenti

- Usa il pannello dei livelli per trovare nodi sovrapposti difficili da cliccare sull’area di lavoro.
- Il [menu contestuale](./context-menu) offre altre azioni per i nodi selezionati.
- Vedi [Selezionare e trasformare](./selection-and-manipulation) per le scorciatoie dell’ordine (]/[) e per mostrare, nascondere e bloccare.
