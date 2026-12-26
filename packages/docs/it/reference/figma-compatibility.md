# Tabella delle funzionalità Figma

Confronto, funzionalità per funzionalità, tra Figma Design e lo stato attuale dell’implementazione in Pairdraw.

::: tip Legenda degli stati
✅ Supportata: la funzionalità funziona dall’inizio alla fine · 🟡 Parziale: il comportamento principale c’è, mancano alcune parti · 🔲 Non ancora implementata
:::

**Copertura:** 142 di 158 voci di funzionalità Figma affrontate: 122 ✅ completamente supportate, 20 🟡 parziali, 16 🔲 non ancora. Ultimo aggiornamento: 2026-12-26.

## Interfaccia e navigazione

| Funzionalità                     | Stato | Note                                                                                                                                                                                                                                                            |
| -------------------------------- | ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Barra degli strumenti di design | ✅ | Barra degli strumenti in basso: Sposta, Cornice/Sezione, forme, Penna/Matita, Testo, Mano, Commento; personalizzabile, con un selettore di icone |
| Pannello dei livelli (barra laterale sinistra) | ✅ | Scheda **Livelli** del pannello sinistro: vista ad albero con espansione, riordino trascinando, visibilità; larghezza regolabile |
| Pannello delle pagine            | ✅    | Aggiunta, eliminazione, rinomina delle pagine; stato della vista per pagina                                                                                                                                                                                     |
| Pannello delle proprietà (barra laterale destra) | ✅ | Aspetto, Riempimento, Contorno, Effetti, Tipografia, Layout, Guide di layout, Vincoli, Posizione, Maschera, Proprietà del componente, Colori della selezione, Esporta; larghezza regolabile |
| Zoom e panoramica                | ✅    | <kbd>Ctrl</kbd> + scorrimento, pizzico, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100%) / <kbd>⌘</kbd><kbd>1</kbd> (adatta) / <kbd>⌘</kbd><kbd>2</kbd> (selezione), <kbd>Space</kbd> + trascinamento, tasto centrale, strumento Mano (<kbd>H</kbd>) |
| Righelli dell’area di lavoro     | ✅    | Righelli in alto e a sinistra con bande della selezione e indicatori delle coordinate                                                                                                                                                                           |
| Colore di sfondo dell’area di lavoro | ✅ | Sfondo per pagina dal pannello delle proprietà                                                                                                                                                                                                                  |
| Guide dell’area di lavoro | ✅ | Trascina le guide dai righelli sull’area di lavoro o sulle cornici; selezione, spostamento, duplicazione, eliminazione e annullamento; salvate nel `.fig` |
| Menu azioni / palette dei comandi | ✅ | <kbd>⌘</kbd><kbd>K</kbd> apre **Cerca o esegui**, con le azioni dell’editor e dell’app |
| Menu contestuale                 | ✅    | Clic destro con appunti, ordine di sovrapposizione, raggruppamento, componenti, visibilità, blocco, spostamento di pagina                                                                                                                                       |
| Scorciatoie da tastiera | 🟡 | Strumenti, strumento zoom, modifica, booleane, appiattimento, maschere, componenti, allineamento, ordine, navigazione, formattazione del testo; si cambiano in **Impostazioni → Scorciatoie** |
| Trova e sostituisci              | 🟡    | Trova livelli (<kbd>⌘</kbd><kbd>F</kbd>) cerca per nome tra i livelli della pagina mostrata; nessuna ricerca o sostituzione del testo                                                                                                                          |
| Vista a contorni dei livelli     | 🔲    | Vista a fil di ferro di tutti i livelli                                                                                                                                                                                                                         |
| Miniature personalizzate dei file | 🔲   | I file salvati mostrano l’anteprima della prima pagina, come Figma senza una pagina Cover; non si può scegliere la miniatura                                                                                                                                    |
| Impostazioni di spostamento con le frecce | ✅ | Passo piccolo e grande sotto **Tasti freccia** in **Impostazioni → Area di lavoro**, 1 px e 10 px per impostazione predefinita |
| Menu dell’app | ✅ | Menu File, Modifica, Visualizza, Oggetto, Testo e Disponi |
| Strumenti di IA | 🟡 | Gli agenti di programmazione lavorano sul documento aperto tramite il server MCP integrato; foto stock, vettorializzazione delle immagini e generazione di immagini, rimozione e sostituzione dello sfondo e generazione di SVG con le tue chiavi dei servizi di immagini; nessuna chat o ricerca IA integrata |

## Livelli e forme

| Funzionalità                                          | Stato | Note                                                                                                                                                                                                                                         |
| ----------------------------------------------------- | ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Strumenti forma (Rettangolo, Ellisse, Linea, Poligono, Stella) | ✅ | Tutte le forme di base; numero di lati del poligono e raggio interno della stella configurabili                                                                                                                                  |
| Cornici                                               | ✅    | Ritaglio del contenuto, sistema di coordinate indipendente, preset di creazione e ridimensionamento in stile Figma                                                                                                                           |
| Gruppi                                                | ✅    | <kbd>⌘</kbd><kbd>G</kbd> per raggruppare, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> per separare                                                                                                                                                 |
| Sezioni                                               | ✅    | Etichette del titolo, adozione automatica dei nodi sovrapposti, testo adattato alla luminanza                                                                                                                                                |
| Strumento arco (archi, semicerchi, anelli)            | ✅    | arcData con angolo iniziale e finale e raggio interno                                                                                                                                                                                        |
| Maschere                                              | ✅    | Usa come maschera (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>); tipi di maschera alfa, vettoriale e di luminanza nella sezione Maschera                                                                                                           |
| Tipi di livello e gerarchia | ✅ | Albero di livelli annidati con i tipi di livello di Figma |
| Selezionare i livelli                                 | ✅    | Clic, clic con Maiusc, selezione a riquadro                                                                                                                                                                                                  |
| Allineamento e posizione                              | ✅    | Posizione, rotazione, dimensioni nel pannello delle proprietà                                                                                                                                                                                |
| Copia e incolla di oggetti | ✅ | Appunti standard + formato binario Kiwi di Figma; Copia come testo/SVG/PNG/JSX/HTML |
| Ridimensionare i livelli in proporzione | 🟡 | Il ridimensionamento con Maiusc mantiene le proporzioni; lo strumento Scala (<kbd>K</kbd>) scala contorni, effetti e testo |
| Bloccare e sbloccare i livelli                        | ✅    | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> attiva o disattiva il blocco; i nodi bloccati non si selezionano né spostano dall’area di lavoro                                                                                                       |
| Mostrare o nascondere i livelli                       | ✅    | Icona a occhio nel pannello dei livelli + scorciatoia <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd>                                                                                                                                                  |
| Rinominare i livelli                                  | ✅    | Doppio clic per rinominare nel pannello dei livelli; <kbd>Enter</kbd>, <kbd>Escape</kbd> o uscita dal campo per confermare                                                                                                                  |
| Porta in primo piano / Porta in fondo                 | ✅    | Scorciatoie ] e [; anche nel menu contestuale                                                                                                                                                                                                |
| Spostare in una pagina                                | ✅    | Sposta i nodi selezionati tra le pagine dal menu contestuale                                                                                                                                                                                 |
| Vincoli (ridimensionamento reattivo)                  | ✅    | Sinistra, destra, centro, allungamento e scala su ogni asse nella sezione Vincoli; applicati quando il genitore cambia dimensione, anche nelle istanze                                                                                       |
| Selezione intelligente (distribuisci/allinea)         | 🟡    | Allinea, distribuisci e **Riordina** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) dal pannello e dal menu Disponi; nessuna maniglia di spaziatura per la selezione                                                                           |
| Guide di layout (colonne, righe, griglia)             | ✅    | Griglie, colonne e righe sulle cornici con numero, tipo, margine, spazio e colore; stili griglia; più cornici insieme                                                                                                                        |
| Misurare le distanze tra i livelli                    | ✅    | Tieni premuto <kbd>⌥</kbd> e passa il mouse per vedere le distanze dalla selezione                                                                                                                                                           |
| Modificare oggetti in blocco                          | ✅    | Pannello delle proprietà a selezione multipla: modifica posizione, dimensione, aspetto, riempimento, contorno, effetti su più nodi; i valori comuni si vedono normalmente, quelli diversi mostrano «Misto»                                    |
| Individuare oggetti corrispondenti                    | 🔲    | Trova livelli simili                                                                                                                                                                                                                         |
| Copia/incolla delle proprietà                         | ✅    | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> tramite gli appunti di sistema, da e verso Figma: riempimenti, contorni, effetti, angoli, stili, variabili, auto-layout tra cornici, stile del testo tra livelli di testo |
| Relazioni genitore-figlio                             | ✅    | Gerarchia completa con parentIndex, cambio di genitore trascinando                                                                                                                                                                           |

## Strumenti vettoriali

| Funzionalità                                             | Stato | Note                                                                                                                                                             |
| -------------------------------------------------------- | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Reti vettoriali                                          | ✅    | Modello compatibile con Figma, non semplici tracciati                                                                                                            |
| Strumento penna                                          | ✅    | Punti d’angolo, curve di Bézier, tracciati aperti e chiusi                                                                                                       |
| Strumento matita                                         | ✅    | Tratti a mano libera levigati in curve, <kbd>⇧</kbd> per le linee rette                                                                                          |
| Modifica dei livelli vettoriali                          | 🟡    | Seleziona e trascina punti, maniglie, segmenti e regioni; <kbd>⌘</kbd> curva; Delete divide i tracciati; la penna li estende; niente specularità o controlli d’angolo per punto |
| Operazioni booleane (unione, sottrazione, intersezione, esclusione) | ✅ | Menu Oggetto (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) e controllo nel pannello; il risultato resta un livello booleano modificabile |
| Appiattire i livelli                                     | ✅    | Appiattisci (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) dal menu Oggetto e dal menu dell’area di lavoro                                                              |
| Convertire i contorni in tracciati                       | ✅    | Converti traccia in contorno sostituisce ogni livello con contorno con il suo riempimento e un vettore del contorno, mantenendo rotazione, opacità ed effetti    |
| Convertire il testo in tracciati                         | ✅    | Converti testo in tracciato trasforma il testo in vettori dei glifi dai contorni del font                                                                        |
| Strumento di costruzione forme                           | 🔲    | Strumento booleano interattivo                                                                                                                                   |
| Tracciato con offset                                     | 🔲    | Restringe o allarga un tracciato vettoriale                                                                                                                      |
| Semplificazione del tracciato                            | 🔲    | Riduce il numero di punti del vettore                                                                                                                            |

## Testo e tipografia

| Funzionalità                           | Stato | Note                                                                                                                                                                                                    |
| -------------------------------------- | ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Strumento testo e modifica diretta | ✅ | Modifica nell’area di lavoro, cursore/selezione/selezione di parole, selezione trascinando, doppio e triplo clic, intervalli di stile del testo formattato (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, pulsante **S**) |
| Testo su tracciato                     | 🟡    | Importa, disegna, seleziona, ridimensiona, modifica ed esporta il `TEXT_PATH` di Figma; per modificare i caratteri servono i contorni del font disponibili in locale                                    |
| Rendering del testo (Paragraph API) | ✅ | Layout dei paragrafi di Skia per shaping, a capo e metriche |
| Caricamento dei font (font di sistema) | ✅ | Inter predefinito, font di sistema installati e font web scaricati |
| Famiglia e peso del font | ✅ | Selettore del font con ricerca ed esempi; scelta del peso nel pannello delle proprietà |
| Dimensione del font e interlinea       | ✅    | Modificabili nella sezione tipografia                                                                                                                                                                   |
| Allineamento del testo                 | ✅    | Sinistra, centro, destra e giustificato; allineamento verticale in alto, al centro e in basso                                                                                                           |
| Stili di testo | 🟡 | Stile per carattere durante la modifica; applica gli stili di testo con nome da `.fig`, librerie e token di design e ne crea uno dalla selezione; nessuna interfaccia per modificare uno stile |
| Modalità di ridimensionamento del testo (auto, fisso, hug) | ✅ | Larghezza automatica, Altezza automatica e Fisso in Layout                                                                                                                               |
| Elenchi puntati e numerati             | ✅    | Elenchi puntati e numerati annidati, con spaziatura di elenco e paragrafo e marcatori sporgenti; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd>                                                   |
| Link nel testo | ✅ | Aggiungi, modifica o rimuovi un link web o email su un intero testo o su un intervallo dal pannello Tipografia o dal menu dell’area di lavoro; i link fanno andata e ritorno tramite `.fig`, appunti e HTML |
| Emoji e simboli intelligenti           | ✅    | Le emoji a colori usano il font emoji di sistema, si modificano come un solo carattere e sopravvivono a `.fig` e agli appunti                                                                           |
| Funzionalità OpenType                  | 🟡    | Ogni funzionalità impostata da un file viene disegnata e conservata; il pannello attiva solo legature, alternative contestuali e crenatura                                                              |
| Font variabili | ✅ | Gli stili con nome usano i loro valori degli assi e la dimensione ottica segue la dimensione del font, come in Figma; la sezione Tipografia imposta qualsiasi asse, e la dimensione ottica si può impostare a mano |
| Supporto per testo CJK                 | ✅    | I font di ripiego CJK sensibili alla lingua si caricano prima del primo disegno, compresi il cinese tradizionale e i font web suddivisi                                                                 |
| Supporto per testo RTL                 | ✅    | Direzione del testo Auto, LTR o RTL con shaping arabo; l’auto-layout scorre da destra a sinistra                                                                                                        |
| Font di icone | ✅ | Material Symbols si disegnano dai font variabili di Google con qualsiasi peso, riempimento e grado; il selettore di icone aggiunge i set di Iconify |

## Colori, sfumature e immagini

| Funzionalità                      | Stato | Note                                                                                 |
| --------------------------------- | ----- | ------------------------------------------------------------------------------------ |
| Selettore colore (HSV)            | ✅    | Area colore, cursori di tonalità e alfa, campi hex, RGB, HSL, HSB e OkHCL            |
| Riempimenti pieni                 | ✅    | Colore hex con opacità                                                               |
| Sfumatura lineare                 | ✅    | Punti della sfumatura, maniglie di trasformazione                                    |
| Sfumatura radiale | ✅ | Disegnata con shader Skia |
| Sfumatura angolare                | ✅    | Supporto della sfumatura conica                                                      |
| Sfumatura a diamante              | ✅    | Sfumatura a diamante a quattro punte                                                 |
| Riempimenti immagine              | ✅    | Riempi, Adatta, Ritaglia e Affianca, con scala della piastrella e rotazione di 90°   |
| Riempimenti a motivo              | 🟡    | I motivi importati da Figma si disegnano e si conservano; nessun selettore per crearli o modificarli |
| Metodi di fusione                 | ✅    | Metodi di fusione di livello, riempimento ed effetto, con pass-through per gruppi e cornici |
| Aggiungere immagini e video       | 🟡    | Trascina o incolla PNG, JPEG, GIF, WebP, AVIF e SVG sull’area di lavoro; niente video |
| Regolazione delle immagini | ✅ | Esposizione, contrasto, saturazione, temperatura, tinta, luci e ombre |
| Ritagliare un’immagine | ✅ | **Ritaglia immagine** nel selettore del riempimento immagine ritaglia sull’area di lavoro |
| Strumento contagocce              | ✅    | <kbd>I</kbd> o il pulsante del selettore colore; campiona l’area di lavoro disegnata con una lente sui pixel sotto il puntatore, <kbd>Alt</kbd> mira al contorno |
| Modifica del colore in selezione mista | ✅ | Colori della selezione cambia un colore ovunque in una selezione multipla            |
| Modelli di colore (RGB, HSL, HSB, Hex) | ✅ | Campi Hex, RGB, HSL, HSB e OkHCL con avvisi di gamut                                 |

## Effetti e proprietà

| Funzionalità                       | Stato | Note                                                                                                                         |
| ---------------------------------- | ----- | ---------------------------------------------------------------------------------------------------------------------------- |
| Ombra esterna | ✅ | Scostamento, raggio di sfocatura e colore |
| Ombra interna                      | ✅    | Effetto di ombra verso l’interno                                                                                             |
| Sfocatura livello                  | ✅    | Sfocatura gaussiana sul livello                                                                                              |
| Sfocatura sfondo                   | ✅    | Sfoca il contenuto dietro il livello                                                                                         |
| Sfocatura primo piano              | ✅    | Sfocatura in primo piano                                                                                                     |
| Spessore del contorno              | ✅    | Configurabile nel pannello delle proprietà                                                                                   |
| Estremità del contorno (tonda, quadrata, freccia) | ✅ | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL`                                              |
| Giunzione del contorno (vivo, smusso, tonda) | ✅ | Tutti e tre i tipi di giunzione                                                                                    |
| Tratteggi                          | ✅    | Motivo del contorno con tratti e spazi                                                                                       |
| Allineamento del contorno          | ✅    | Interno, centro ed esterno con disegno basato sul ritaglio, come Figma                                                       |
| Spessori del contorno per lato     | ✅    | Campi Alto, Destra, Basso e Sinistra sotto **Lati del contorno** |
| Raggio degli angoli                | ✅    | Raggio uniforme e per angolo con interruttore indipendente nel pannello delle proprietà; maniglie sull’area di lavoro su rettangoli, poligoni e stelle |
| Levigatura degli angoli (stile iOS) | ✅   | Cursore in Aspetto; gli angoli levigati si disegnano, si tratteggiano e si conservano come quelli di Figma                   |
| Più riempimenti/contorni per livello | ✅  | Aggiungi, rimuovi, nascondi e fondi un numero qualsiasi di riempimenti e contorni; i contorni accettano sfumature e immagini |

## Auto-layout

| Funzionalità                                  | Stato | Note                                                                                                 |
| --------------------------------------------- | ----- | ---------------------------------------------------------------------------------------------------- |
| Flusso orizzontale e verticale | ✅ | Layout flexbox |
| Attiva/disattiva auto-layout (<kbd>⇧</kbd><kbd>A</kbd>) | ✅ | Attiva sulla cornice o racchiude la selezione                                              |
| Spaziatura tra i figli                        | ✅    | Configurabile nel pannello delle proprietà                                                           |
| Rientri (uniformi e per lato)                 | ✅    | Tutti e quattro i lati separatamente                                                                 |
| Justify content                               | ✅    | Inizio, centro, fine, spazio tra; lo spazio attorno esiste solo in Pairdraw e Figma lo legge come spazio tra |
| Align items                                   | ✅    | Inizio, centro, fine, allungato                                                                      |
| Dimensionamento dei figli (fixed, fill, hug)  | ✅    | Modalità per ogni figlio                                                                             |
| A capo                                        | ✅    | Flex wrap per layout su più righe                                                                    |
| Flusso auto-layout a griglia | ✅ | Layout a griglia con tracce di colonne e righe, spazi, estensioni |
| Flussi combinati (annidati)                   | ✅    | Cornici auto-layout annidate con direzioni diverse                                                   |
| Riordino trascinando nell’auto-layout         | ✅    | Indicatore visivo del punto di inserimento                                                           |
| Larghezza e altezza min/max                   | ✅    | Larghezza e altezza minime e massime in Layout, collegabili a variabili numeriche                    |

## Componenti e design system

| Funzionalità                               | Stato | Note                                                                                                                                                             |
| ------------------------------------------ | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Creare componenti                          | ✅    | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> crea da una cornice o un gruppo o racchiude la selezione; l’interfaccia delle proprietà supporta testo, visibilità, scambio di istanza e varianti |
| Set di componenti                          | ✅    | **Crea set di componenti** unisce i componenti; varianti multidimensionali sparse con controllo dei duplicati e predefinita in alto a sinistra                   |
| Istanze dei componenti                     | ✅    | Sfoglia in Risorse, inserimento, proprietà e sostituzioni modificabili, cambio di variante, sincronizzazione automatica e revisione degli aggiornamenti          |
| Varianti                                   | ✅    | Combinazioni multidimensionali sparse, creazione, cambio nelle istanze, controllo dei duplicati e ripiego in alto a sinistra                                     |
| Proprietà del componente                   | ✅    | Proprietà booleane, di testo, di scambio istanza e slot; esponi le istanze nidificate e riordina dal pannello                                                    |
| Propagazione delle sostituzioni            | ✅    | Le modifiche al componente principale arrivano a tutte le istanze; le sostituzioni restano                                                                       |
| Variabili (colore, numero, stringa, booleano) | ✅ | Tutti e quattro i tipi nell’editor delle variabili con alias, formule e valori per modalità; collegate a colori, dimensioni, spaziature, tipografia, visibilità e testo |
| Collezioni e modalità di variabili         | ✅    | Collezioni con modalità; applica una modalità, o Auto, a livelli e pagine da Aspetto                                                                             |
| Stili (colore, testo, effetto, layout) | 🟡 | Applica, scollega e crea stili di riempimento, contorno, testo, effetto e griglia; si applicano anche gli stili da `.fig`, librerie e token di design; nessuna interfaccia per modificare uno stile |
| Librerie (pubblicare, condividere, aggiornare) | ✅ | Revisioni immutabili, pubblicazione selettiva, abilitazione, revisione mirata degli aggiornamenti, ricollegamento e persistenza nel `.fig` |
| Invia le modifiche al componente principale | ✅   | Applica le sostituzioni di un’istanza al suo componente principale e le rimuove dall’istanza                                                                     |
| Scollegare un’istanza                      | ✅    | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> riconverte l’istanza in cornice                                                                                            |
| Vai al componente principale               | ✅    | Raggiunge il componente di origine, anche in un’altra pagina                                                                                                     |

## Prototipazione

| Funzionalità                              | Stato | Note                                                                                                                                          |
| ----------------------------------------- | ----- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Connessioni del prototipo                 | ✅    | La sezione Prototipo aggiunge le interazioni; l’area di lavoro disegna le connessioni del livello selezionato come frecce tratteggiate; salvate come reazioni del prototipo di Figma |
| Attivatori (clic, passaggio, trascinamento, ecc.) | 🟡 | Al clic, Al passaggio del mouse, Durante la pressione, Ingresso del mouse, Uscita del mouse e Dopo un ritardo; niente trascinamento o tasti |
| Azioni (navigazione, sovrapposizione, scorrimento, ecc.) | 🟡 | Vai a, Apri sovrapposizione, Chiudi sovrapposizione, Indietro, Cambia in, Scorri fino a, Imposta variabile, Cambia modalità e Condizionale; nessuno scambio di sovrapposizione o azione di link |
| Animazioni e transizioni | 🟡 | Immediata, Dissolvenza e Animazione intelligente, con preset di easing, Bézier e molla personalizzati; niente spostamento, spinta o scorrimento |
| Animazione intelligente | 🟡 | Muove posizione, dimensione, rotazione, opacità, raggio degli angoli e riempimenti pieni dei livelli corrispondenti, e dissolve il resto |
| Sovrapposizioni                           | 🟡    | Apre e chiude una sovrapposizione sopra la cornice; sempre adattata alla finestra, senza posizione                                            |
| Scorrimento e overflow | ✅ | Lo scorrimento dell’overflow funziona con la rotella e il trascinamento; i livelli possono scorrere con il genitore, restare fissi o agganciarsi |
| Componenti interattivi                    | ✅    | Cambia in tra varianti, impostato una volta sul componente principale; Al passaggio del mouse e Durante la pressione tornano indietro         |
| Flussi del prototipo                      | 🔲    | Punti di partenza con nome                                                                                                                    |
| Variabili nei prototipi | ✅ | Azioni imposta variabile, cambia modalità e condizionale |
| Animazioni con easing e molla | ✅ | Preset di easing, Bézier e molla personalizzati |
| Presentare e riprodurre prototipi | 🟡 | Anteprima riproduce un prototipo nella finestra, a schermo intero e con schermata precedente e successiva; nessuna presentazione ad altre persone |

## Importazione ed esportazione

| Funzionalità              | Stato | Note                                                                                                                                                      |
| ------------------------- | ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Importazione di file .fig | ✅    | Codec Kiwi completo: 605 definizioni dello schema, circa 590 campi per `NodeChange`                                                                       |
| Esportazione di file .fig | ✅ | Codifica Kiwi + compressione Zstd + generazione della miniatura; `COMPONENT`/COMPONENT_SET mappati su `SYMBOL` per l’andata e ritorno |
| Salva / Salva con nome | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>; finestre di dialogo native |
| Appunti di Figma (incolla) | ✅   | Decodifica il binario Kiwi dagli appunti di Figma                                                                                                         |
| Appunti di Figma (copia)  | ✅    | Codifica un binario Kiwi che Figma può leggere                                                                                                            |
| Importazione di file Sketch | 🔲  | Lettura dei file .sketch                                                                                                                                  |
| Esportazione immagine/SVG/PDF | ✅ | PNG, JPG, WEBP, SVG, PDF con font incorporati quando i file lo consentono, e HTML |
| Cronologia delle versioni | 🔲 | Nessuna versione salvata |
| Copiare risorse tra strumenti | ✅ | Appunti di Figma (binario Kiwi), Copia come testo/SVG/PNG/JSX/HTML |

## API per plugin e scripting

| Funzionalità                       | Stato | Note                                                                                   |
| ---------------------------------- | ----- | -------------------------------------------------------------------------------------- |
| Comando eval con la Plugin API di Figma | ✅ | `pairdraw eval` nella CLI, sui file; l’app non esegue plugin né script |

## Collaborazione e Dev Mode

| Funzionalità                    | Stato | Note                                                                                                                                                                             |
| ------------------------------- | ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Commenti (fissa, discussione, risolvi) | ✅ | Lo strumento Commento (<kbd>C</kbd>) fissa discussioni ai livelli con risposte, risoluzione ed elenco filtrabile; salvate nel `.fig`                                           |
| Multiutente in tempo reale | 🔲 | Nessuna modifica in tempo reale con altre persone |
| Chat al cursore                 | 🔲    | Fumetti di chat accanto al cursore                                                                                                                                               |
| Rami e unione                   | 🔲    | Rami di versione per i file di design                                                                                                                                            |
| Dev Mode (ispezione) | 🟡 | **Codice** nella barra degli strumenti mostra la selezione come JSX di design, HTML, Vue o React con CSS o Tailwind; nessuna modalità di ispezione con quote |
| Code Connect                    | 🔲    | Collegare i componenti di design al codice                                                                                                                                       |
| Frammenti di codice             | 🟡    | JSX di design, HTML, Vue e React con CSS o Tailwind e valori che usano i token; niente Swift, Kotlin o Compose                                                                   |
| Esportazione Tailwind CSS v4    | ✅    | Esporta come HTML con classi utility di Tailwind dal pannello Codice, dalla CLI o da programma                                                                                   |
| Figma per VS Code               | 🔲    | Integrazione con l’editor                                                                                                                                                        |
| Server MCP | ✅ | Integrato nell’app, tramite stdio e HTTP; strumenti per documenti, livelli, variabili, esportazione, browser e servizi di immagini |
| Strumenti CLI | ✅ | Comandi tra cui info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool e shell |

## Figma Draw

| Funzionalità       | Stato | Note                                      |
| ------------------ | ----- | ----------------------------------------- |
| Strumenti di illustrazione | 🔲 | Gli strumenti di disegno specifici di Figma Draw |
| Trasformazioni di motivi | 🔲 | Creare motivi ripetuti con trasformazioni |
