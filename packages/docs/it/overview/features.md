# Funzionalità

## File .fig di Figma

Apri e salva direttamente i file Figma nativi. La pipeline di importazione ed esportazione usa lo stesso codec binario Kiwi di Figma. Salva con <kbd>⌘</kbd><kbd>S</kbd>, salva con nome con <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Copia e incolla con Figma:** seleziona i nodi in Figma, premi <kbd>⌘</kbd><kbd>C</kbd>, passa a Pairdraw e premi <kbd>⌘</kbd><kbd>V</kbd>. Riempimenti, contorni, auto-layout, testo, effetti, raggi degli angoli e reti vettoriali vengono conservati. Funziona in entrambe le direzioni.

## Disegno e modifica

- **Forme:** Rettangolo (<kbd>R</kbd>), Ellisse (<kbd>O</kbd>), Linea (<kbd>L</kbd>), Poligono, Stella
- **Strumento penna:** reti vettoriali (non semplici tracciati), curve di Bézier con maniglie tangenti
- **Matita** (<kbd>⇧</kbd><kbd>P</kbd>): tratti a mano libera levigati in curve modificabili
- **Testo:** modifica diretta nell’area di lavoro con supporto IME, doppio clic per entrare in modifica
- **Testo formattato:** grassetto (<kbd>⌘</kbd><kbd>B</kbd>), corsivo (<kbd>⌘</kbd><kbd>I</kbd>), sottolineato (<kbd>⌘</kbd><kbd>U</kbd>) e barrato per singoli caratteri
- **Auto-layout:** flexbox e CSS Grid: direzione, intervallo, rientri, distribuzione, allineamento, dimensionamento dei figli, tracce della griglia. <kbd>⇧</kbd><kbd>A</kbd> racchiude in un auto-layout, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> lo rimuove
- **Componenti:** creazione (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), set di componenti, istanze con sostituzioni, slot, sincronizzazione automatica
- **Comportamenti e anteprima:** fai funzionare i componenti come controlli (interruttore, cursore, schede, …) e provali in Anteprima con <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> ([Componenti](/it/user-guide/components#behaviours-and-preview))
- **Prototipi:** interazioni al clic, al passaggio del mouse, alla pressione, all’ingresso e all’uscita del mouse e dopo un ritardo su un livello, che portano a un frame, aprono una sovrapposizione, cambiano la variante di un componente, scorrono fino a un livello o impostano una variabile, con frame che scorrono e transizioni istantanee, in dissolvenza o con animazione intelligente ([Riprodurre un prototipo](/user-guide/playing-a-prototype))
- **Variabili:** token di design con collezioni, modalità (Light/Dark), tipi colore, float, stringa e booleano, collegamento delle variabili
- **Sezioni:** contenitori organizzativi che adottano automaticamente i figli, con etichette del titolo

## Disposizione dell’editor

L’area di lavoro riempie la finestra e tutto il resto le galleggia sopra. Il pannello sinistro ha le schede Livelli, Risorse, Variabili e Agenti; il pannello delle proprietà è a destra; la barra degli strumenti in basso permette di passare tra Design, Prototipo e Codice; lo zoom sta nell’angolo in basso a destra. Una barra accanto alla selezione raccoglie le azioni più usate. L’app parte con il tema scuro; **Impostazioni → Aspetto e lingua → Tema** offre anche Chiaro e quello del sistema.

- **Cerca o esegui:** <kbd>⌘</kbd><kbd>K</kbd> trova comandi, livelli e note in un unico posto
- **Trova livelli:** <kbd>⌘</kbd><kbd>F</kbd> cerca i livelli per nome

## Pannello delle proprietà

Il pannello segue la selezione:

- **Aspetto:** opacità, raggio degli angoli (uniforme o per angolo), visibilità
- **Riempimento:** colore solido, sfumatura (lineare, radiale, angolare, a diamante), maglia, immagine
- **Contorno:** colore, spessore, allineamento, spessore per lato, estremità, giunzioni, tratteggio
- **Effetti:** ombra esterna, ombra interna, sfocatura livello, sfocatura sfondo, sfocatura primo piano
- **Tipografia:** scelta del font con ricerca, peso, dimensione, allineamento, pulsanti di stile
- **Layout:** controlli dell’auto-layout, quando è attivo
- **Esporta:** scala, formato (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), qualità, anteprima
- **Codice:** la selezione come HTML, JSX, Vue o React, con stili CSS o Tailwind
- **Controllo del design:** contrasto basso, aree di tocco piccole, colori non collegati, spaziature fuori scala, ognuno con la sua correzione ([Controllare i design](/user-guide/checking-designs))

## Rendering

Skia nativo:

- Riempimenti sfumati (lineari, radiali, angolari, a diamante)
- Riempimenti immagine con modalità di scala e regolazioni
- Dati degli archi (ellissi parziali, anelli)
- Guide di aggancio
- Righelli dell’area di lavoro
- Evidenziazione al passaggio che segue la geometria reale

## Annulla e ripristina

Ogni operazione si può annullare: creazione, eliminazione, spostamenti, ridimensionamenti, modifiche delle proprietà, cambio di genitore, modifiche del layout, operazioni sulle variabili. <kbd>⌘</kbd><kbd>Z</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Documenti con più pagine

Aggiungi, elimina e rinomina le pagine. Ogni pagina ha una propria vista indipendente. Fai doppio clic per rinominarla sul posto.

## Più file in schede

Apri più documenti in schede. <kbd>⌘</kbd><kbd>T</kbd> nuova scheda, <kbd>⌘</kbd><kbd>W</kbd> chiude, <kbd>⌘</kbd><kbd>O</kbd> apre un file.

## Esportazione

- **Immagine:** PNG, JPG, WEBP alla scala scelta (0,5×–4×). Dal pannello, dal menu contestuale o con <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>
- **SVG:** forme, testo con intervalli di stile, sfumature, effetti, metodi di fusione
- **PDF:** un livello per pagina, oppure **File → Esporta cornici in PDF…** per i frame della pagina
- **HTML:** un livello o una pagina con CSS semplice o classi Tailwind
- **React e JSX:** codice per la selezione, con CSS o classi Tailwind
- **Copia come:** testo, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX o HTML

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Lavorare con il tuo agente di programmazione

Pairdraw non ha una chat propria. L’agente di programmazione che usi già, come Claude Code, Codex, Gemini, Cursor o omp, disegna nel documento aperto tramite il server MCP descritto più sotto. Le sue modifiche si possono annullare e i suoi livelli compaiono sulla tela man mano che li aggiunge. Gli agenti portano il proprio modello e la propria chiave.

## Browser integrato

Apri le pagine web in una finestra propria e portale nell’area di lavoro: importa l’intera pagina o un elemento scelto come livelli, oppure inserisci uno screenshot della vista, della pagina o di un elemento.

## Server MCP

Collega Claude Code, Codex, Cursor o qualsiasi client MCP ai documenti aperti nell’app. Offre 40 strumenti, tramite stdio e HTTP.

Il server è incluso nell’app. Attiva il tuo client in **Settings → AI assistants**, oppure scrivi tu la voce con il [percorso completo del programma](/programmable/mcp-server#program):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Vedi il [riferimento degli strumenti MCP](/programmable/mcp-server) per l’elenco completo.

## CLI

Ispeziona, esporta e analizza i file `.fig` dal terminale:

```sh
pairdraw tree design.fig          # Node tree
pairdraw find design.fig --type TEXT  # Search
pairdraw export design.fig -f png     # Render
pairdraw analyze colors design.fig    # Color audit
pairdraw analyze clusters design.fig  # Repeated patterns
```

`pairdraw documents`, `undo`, `redo` e `settings` agiscono sull’app in esecuzione ([Controllare l’app](/programmable/cli/app-control)). Vedi il [riferimento della CLI](/reference/cli).

## Seguire un agente

Ogni agente ha il suo puntatore sulla tela, con il suo colore e il suo nome. Scegli **Segui** per spostare la vista insieme a lui. I documenti restano sul tuo computer: non ci sono stanze condivise né account.

## Desktop

Un’app per macOS 13 o successivo, Windows 10 o successivo e Linux ([requisiti di sistema](/it/getting-started#system-requirements)). Funziona offline, salva automaticamente e usa i menu del sistema su macOS e Windows. Tutti gli installer sono nella [pagina di download](/it/download).

## Font online

Quando un font usato da un documento non è installato, Pairdraw lo scarica dai servizi di font online che lasci attivi in **Impostazioni → Font**, tra cui Google Fonts.
