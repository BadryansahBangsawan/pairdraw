---
title: Disegnare forme
description: Creare rettangoli, ellissi, linee, frame, sezioni, poligoni e stelle in Pairdraw.
play: shapes
---

# Disegnare forme

La barra degli strumenti in basso nell’area di lavoro offre gli strumenti per creare forme, cornici e sezioni. Scegli uno strumento, poi fai clic e trascina sull’area di lavoro per disegnare.

<PlayCanvas />

## Strumenti della barra

| Strumento | Scorciatoia | Descrizione |
|-----------|-------------|-------------|
| Rettangolo | <kbd>R</kbd> | Disegna un rettangolo |
| Ellisse | <kbd>O</kbd> | Disegna un’ellisse |
| Linea | <kbd>L</kbd> | Disegna una linea |
| Cornice | <kbd>F</kbd> o <kbd>A</kbd> | Disegna una cornice (contenitore per altri nodi) |
| Sezione | <kbd>Shift</kbd> + <kbd>S</kbd> | Disegna una sezione (accoglie i fratelli che copre per intero) |

## Inserire immagini

Scegli **File → Inserisci immagine…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd>, o <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>K</kbd> su Windows e Linux) oppure fai clic sul pulsante immagine della barra, poi scegli file PNG, JPEG, WebP, GIF, AVIF o SVG. Vengono affiancati in un solo passo annullabile. Puoi anche trascinare i file immagine sull’area di lavoro.

Lo strumento **Nota adesiva** sta con Testo nella barra. Nei file di design non ha un tasto.

## Menu delle forme

Il menu dello strumento Rettangolo nella barra include altre forme:

- **Poligono:** crea un poligono con 3 lati per impostazione predefinita (triangolo)
- **Stella:** crea una stella a 5 punte con raggio interno 0.38

Poligono e Stella non hanno scorciatoie da tastiera: scegli da quel menu.

## Personalizzare la barra degli strumenti

Fai clic destro sulla barra e scegli **Personalizza barra degli strumenti…**, oppure apri **Impostazioni → Area di lavoro → Barra degli strumenti**, per modificarla:

- Disattiva l’interruttore di uno strumento per nasconderlo. Gli strumenti nascosti mantengono la scorciatoia. **Sposta** è sempre visibile.
- Trascina uno strumento per riordinarlo. Rilasciato dentro un riquadro entra in quel menu; rilasciato tra due riquadri diventa un pulsante a sé; rilasciato su un altro strumento, i due condividono un menu.
- Il menu **⋯** di uno strumento lo sposta su o giù, lo raggruppa o lo separa.

**Reimposta** ripristina la disposizione originale.

## Disegno vincolato

Tieni premuto <kbd>Shift</kbd> mentre trascini per vincolare la forma:

- Rettangolo → quadrato (larghezza e altezza uguali)
- Ellisse → cerchio
- Linea → si aggancia a passi di 45°

## Proprietà delle forme

Dopo aver disegnato una forma, selezionala per modificarne le proprietà nel pannello delle proprietà.

### Riempimento

Ogni forma può avere un riempimento. La sezione supporta:

- **Colore solido:** scegli dal selettore colore HSV o scrivi un valore hex. Il selettore elenca anche i colori del documento.
- **Sfumatura:** Lineare, Radiale, Angolare o a Diamante, con punti modificabili. Mentre il selettore della sfumatura è aperto, l’area di lavoro mostra le maniglie: trascina un’estremità o un punto del raggio per spostarlo, tieni premuto <kbd>Shift</kbd> per ruotare a passi di 15° e trascina il quadratino di un punto per farlo scorrere lungo la linea
- **Maglia:** una griglia di punti colorati che si fonde sul livello. La scheda Maglia mostra ogni punto: selezionane uno per ricolorarlo, o cambia **Colonne** e **Righe** (fino a 4 per direzione)
- **Immagine:** scegli un file immagine come riempimento, oppure incolla un indirizzo in **URL dell'immagine** e scegli **Carica** per scaricare dal web un’immagine fino a 64 MB

Un riempimento immagine si posiziona in uno di cinque modi: **Riempi** copre il livello e ritaglia l’immagine, **Adatta** mostra l’immagine intera dentro il livello, **Allunga** deforma l’immagine intera secondo le proporzioni del livello, **Ritaglia** permette di scegliere la parte da mostrare e **Affianca** ripete l’immagine.

Per ritagliare o reinquadrare un’immagine sull’area di lavoro, fai doppio clic sul livello, premi <kbd>Enter</kbd> con il livello selezionato oppure scegli **Ritaglia immagine** dal suo menu contestuale o dal riempimento immagine. L’immagine intera appare, sbiadita fuori dal livello. Trascina le maniglie del livello per ritagliare, trascina l’immagine per spostarla dietro il livello e trascina i punti d’angolo dell’immagine per scalarla. <kbd>Enter</kbd> o <kbd>Esc</kbd> per terminare.

### Contorno

Aggiungi un bordo a qualsiasi forma. Le proprietà del contorno includono:

- **Larghezza:** uniforme, o per lato con **Lati del contorno**
- **Colore:** colore solido con opacità
- **Allineamento:** Interno, Centro o Esterno rispetto al bordo della forma
- **Estremità:** None, Round, Square, Arrow Lines, Arrow Equilateral
- **Giunzioni:** Miter, Bevel, Round
- **Tratto tratteggiato:** tratti e spazi

### Raggio degli angoli

Disponibile per rettangoli, cornici, componenti, istanze, poligoni e stelle. Attiva l’interruttore degli angoli indipendenti per impostare separatamente ogni angolo (in alto a sinistra, in alto a destra, in basso a sinistra, in basso a destra); gli angoli di un poligono o di una stella condividono un solo raggio, che arrotonda anche gli angoli interni.

Sull’area di lavoro, passa il mouse su un rettangolo selezionato per vedere una maniglia dentro ogni angolo e trascinane una per arrotondare. Gli angoli uguali cambiano insieme e quelli diversi uno alla volta; tieni premuto <kbd>⌥</kbd> per scambiare i due comportamenti e <kbd>⇧</kbd> per arrotondare alle decine. Un poligono o una stella ha una sola maniglia del raggio, sotto la punta superiore, che arrotonda tutti gli angoli; trascina la maniglia sulla punta successiva intorno al centro per cambiare il numero di punte, e la maniglia di una stella sul primo punto interno verso il centro o lontano da esso per cambiarne il rapporto. Le maniglie si nascondono quando la forma è larga meno di 108 pixel sullo schermo; ingrandisci per raggiungerle.

### Archi di ellisse

Seleziona un’ellisse per vedere il suo arco nel pannello delle proprietà: **Inizio** è l’angolo di partenza dell’arco, in gradi; **Ampiezza** è la parte del giro completo che copre, in percentuale; **Rapporto** è la dimensione del foro centrale, in percentuale dell’ellisse, per anelli e grafici a ciambella. Scrivi un valore o usa le maniglie dell’ellisse sull’area di lavoro.

### Effetti

Aggiungi effetti visivi dalla sezione Effetti:

- **Ombra esterna:** scostamento, raggio di sfocatura, estensione, colore
- **Ombra interna:** gli stessi controlli, disegnata dentro la forma
- **Sfocatura livello:** sfoca l’intero nodo
- **Sfocatura sfondo:** sfoca il contenuto dietro il nodo
- **Sfocatura primo piano:** sfoca il contenuto davanti

Fai clic su **+** per aggiungere un effetto. Usa l’icona a occhio per attivarlo o disattivarlo.

## Cornici e sezioni

Le **cornici** sono contenitori. Trascina le forme in una cornice per farne figli, o inizia a disegnare al suo interno: una nuova forma entra nella cornice sotto il punto di partenza. Disegnare una cornice sopra nodi esistenti vi mette dentro quelli non bloccati che copre per intero. Le nuove cornici ritagliano il contenuto (disattiva **Ritaglia contenuto** per mostrare i figli all’esterno) e supportano l’[auto-layout](./auto-layout).

Seleziona lo strumento Cornice per sfogliare nel pannello delle proprietà preset richiudibili per telefoni, tablet, desktop, presentazioni, orologi, carta, social media, risorse della Figma Community e dispositivi archiviati. Scegliendo un preset si crea una cornice di quella dimensione e si torna allo strumento Sposta.

Le **sezioni** sono contenitori che accolgono i nodi fratelli che coprono per intero quando vengono disegnate, spostate o ridimensionate. Servono a organizzare aree di lavoro grandi in zone logiche.

## Scorciatoie da tastiera

| Azione | Mac | Windows / Linux |
|--------|-----|-----------------|
| Strumento Rettangolo | <kbd>R</kbd> | <kbd>R</kbd> |
| Strumento Ellisse | <kbd>O</kbd> | <kbd>O</kbd> |
| Strumento Linea | <kbd>L</kbd> | <kbd>L</kbd> |
| Strumento Cornice | <kbd>F</kbd> o <kbd>A</kbd> | <kbd>F</kbd> o <kbd>A</kbd> |
| Strumento Sezione | <kbd>⇧</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>S</kbd> |
| Vincola a quadrato/cerchio | <kbd>Shift</kbd> + trascinamento | <kbd>Shift</kbd> + trascinamento |

## Suggerimenti

- Le sezioni possono stare sulla pagina o in un’altra sezione, non dentro le cornici.
- Usa cornici con [auto-layout](./auto-layout) per costruire layout reattivi.
- [Esporta](./exporting) singole forme o gruppi come immagini dal pannello delle proprietà.
