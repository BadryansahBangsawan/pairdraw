---
title: Modificare testo
description: Creare e modificare testo con formattazione, font e modifica diretta in Pairdraw.
play: text
---

# Modificare testo

Crea nodi di testo e modificali direttamente sull’area di lavoro con il supporto completo al testo formattato.

<PlayCanvas />

## Creare testo

Premi <kbd>T</kbd> per attivare lo strumento testo, poi fai clic sull’area di lavoro. Compare un nodo di testo vuoto con un cursore lampeggiante: inizia subito a scrivere.

## Modifica diretta

Fai doppio clic su un nodo di testo per entrare nella modifica diretta, oppure selezionalo e premi <kbd>Enter</kbd>. Fai clic fuori dal nodo, o premi <kbd>Escape</kbd>, per confermare e uscire.

## Muovere il cursore

| Azione                     | Mac                                                 | Windows / Linux                                                 |
| -------------------------- | --------------------------------------------------- | --------------------------------------------------------------- |
| Spostare a sinistra/destra | <kbd>←</kbd> / <kbd>→</kbd>                         | <kbd>←</kbd> / <kbd>→</kbd>                                     |
| Spostare su/giù            | <kbd>↑</kbd> / <kbd>↓</kbd>                         | <kbd>↑</kbd> / <kbd>↓</kbd>                                     |
| Spostare di una parola     | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>Ctrl</kbd> + <kbd>→</kbd> |
| Inizio/fine riga           | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Home</kbd> / <kbd>End</kbd>                                |

Tieni premuto <kbd>Shift</kbd> con un tasto di movimento per estendere la selezione.

## Selezionare il testo

- **Fai clic** in un nodo di testo per posizionare il cursore
- **Fai clic e trascina** per selezionare un intervallo
- **Fai doppio clic** su una parola per selezionarla
- **Fai triplo clic** per selezionare tutto il testo del nodo

## Testo formattato

Applica la formattazione al testo selezionato, o attivala per l’intero nodo quando non è selezionato nulla.

| Azione       | Mac                      | Windows / Linux                |
| ------------ | ------------------------ | ------------------------------ |
| Grassetto    | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>B</kbd> |
| Corsivo      | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd> + <kbd>I</kbd> |
| Sottolineato | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Ctrl</kbd> + <kbd>U</kbd> |

Il barrato non ha una scorciatoia; usa il pulsante **S**.

La formattazione si applica carattere per carattere.

I pulsanti **B / I / U / S** sono in **Dettagli testo** nel pannello delle proprietà. Aggiungi **Dettagli testo** dal menu **…** del pannello se è nascosto.

## Link

Il testo può rimandare a una pagina web o a un indirizzo email, sull’intero testo o sui caratteri selezionati. Con il livello selezionato, scegli **Aggiungi link** in **Dettagli testo** nel pannello delle proprietà o nel menu dell’area di lavoro. L’editor dei link si apre sotto il testo: scrivi un indirizzo (a un dominio semplice o a `name@host` viene aggiunto `https://` o `mailto:`) e premi <kbd>Enter</kbd> per applicarlo, o <kbd>Escape</kbd> per chiudere senza modifiche. L’editor permette anche di modificare il link in seguito e di rimuoverlo.

⌘-clic (Ctrl-clic su Windows e Linux) su un link nell’area di lavoro lo apre.

## Operazioni di modifica

| Azione                              | Mac                      | Windows / Linux                        |
| ----------------------------------- | ------------------------ | -------------------------------------- |
| Eliminare la parola prima del cursore | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Eliminare fino a inizio riga        | <kbd>⌘</kbd><kbd>⌫</kbd> | —                                      |
| Tagliare                            | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd>         |
| Copiare                             | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd>         |
| Incollare                           | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd>         |

## Ridimensionamento e troncamento

Il controllo **Ridimensionamento** (**Estendi**, **A capo**, **Fisso**) stabilisce come la casella di testo segue il contenuto:

- **Larghezza automatica:** la casella si allarga per tenere ogni riga su una sola riga (il ridimensionamento automatico di larghezza e altezza di Figma).
- **Altezza automatica:** la larghezza resta fissa e la casella si allunga quando il testo va a capo.
- **Fisso:** la casella mantiene la dimensione che le dai.

**Troncamento** in **Dettagli testo** taglia il testo che esce dalla casella: **Ending** aggiunge i puntini di sospensione e **Righe massime** limita quante righe vengono disegnate prima del troncamento.

## Scelta del font

Apri il selettore del font nella sezione Font del pannello delle proprietà per cambiare la famiglia. Il selettore offre:

- **Filtro di ricerca:** scrivi per restringere l’elenco
- **Anteprima del font:** ogni nome è disegnato con il proprio carattere
- **Filtri:** mostra i font del file, del computer o quelli online
- **Font attuale:** indicato con un segno di spunta

## Variabili per la famiglia del font

La famiglia del font può venire da una variabile di testo. Nella sezione Font scegli **Applica variabile** e seleziona una variabile il cui valore è il nome di una famiglia. Il testo segue poi la variabile: cambiando la modalità della variabile, o il suo valore, cambia la famiglia e l’editor carica i font della nuova.

## Testo su tracciato

I livelli di testo su tracciato importati da Figma mantengono la disposizione curva dei glifi. È il supporto ai livelli importati, non uno strumento per agganciare testo a un nuovo tracciato.

## Peso del font

Cambia il peso nella sezione Font del pannello delle proprietà. I pesi disponibili dipendono dalla famiglia (per esempio Regular, Medium, Bold, Black).

## Font variabili

Quando il font del testo è variabile, come Inter, **Dettagli testo** elenca i suoi assi (peso, dimensione ottica, larghezza e gli altri che il font ha). Scrivi o trascina un valore per impostarlo. La dimensione ottica indica **Auto** finché segue la dimensione del font; imposta un valore o scegli **Fisso** per bloccarla.

## Origini dei font

- **Font predefinito:** Inter è incluso nell’app
- **Font di sistema:** i font installati sul computer
- **Font online:** Google Fonts, Fontsource, Bunny Fonts e Fontshare

Attiva o disattiva **Scarica i font mancanti**, e scegli i fornitori, in **Impostazioni → Font**, che si apre con l’ingranaggio della sezione Font.

## Font del documento

Trascina un file TTF, OTF, WOFF o WOFF2 sull’area di lavoro per aggiungere la sua famiglia al documento: la
famiglia compare nel selettore del font e viaggia dentro il file `.fig`.
I font contenuti nel documento non richiedono installazione né fornitore.

## Font mancanti e sostituzioni

Quando una famiglia o uno stile richiesto non si può caricare, Pairdraw mostra un avviso invece di disegnare in silenzio un font di ripiego.

Espandi l’avviso per vedere ogni stile interessato e il sostituto attivo. Usa **Seleziona livelli** per trovare tutti i nodi di testo interessati, **Sostituisci caratteri** per scambiare uno stile con uno disponibile, o **Riprova i font** dopo aver cambiato l’accesso alla rete o le impostazioni dei fornitori.

## Sostituire i font

**Sostituisci caratteri** si apre dall’avviso dei font mancanti e dal fondo di qualsiasi menu delle famiglie. Elenca ogni famiglia e stile usati dal documento, con gli stili mancanti per primi e il numero di livelli di testo disegnati con ciascuno. Gli stili mancanti sono selezionati e puntano a Inter Regular; ogni riga si può deselezionare o indirizzare a un’altra famiglia e stile.

Applicando le sostituzioni si cambia ogni punto in cui compare il font di partenza (il font di ciascun livello di testo, ogni intervallo di caratteri che lo sostituisce e gli stili di testo) in un solo passo annullabile. Gli altri font mantengono i loro intervalli.

## Suggerimenti

- La formattazione del testo si conserva quando apri e salvi file `.fig`.
- Vedi [Componenti](./components) per come funzionano le sostituzioni di testo nelle istanze.
