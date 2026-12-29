# Funktionen

## Figma-Dateien

Pairdraw öffnet und speichert native Figma-Dateien direkt. Import und Export verwenden denselben Kiwi-Binärcodec wie Figma. Speichern: <kbd>⌘</kbd><kbd>S</kbd>, Speichern unter: <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Kopieren und Einfügen mit Figma:** Objekte in Figma auswählen, <kbd>⌘</kbd><kbd>C</kbd> drücken, zu Pairdraw wechseln und mit <kbd>⌘</kbd><kbd>V</kbd> einfügen. Füllungen, Konturen, Auto-Layout, Text, Effekte, Eckenradien und Vektornetzwerke bleiben erhalten. Das funktioniert in beide Richtungen.

## Zeichnen und Bearbeiten

- **Formen:** Rechteck (<kbd>R</kbd>), Ellipse (<kbd>O</kbd>), Linie (<kbd>L</kbd>), Polygon und Stern.
- **Zeichenstift:** Vektornetzwerke statt einfacher Pfade, Bézierkurven mit Tangentengriffen.
- **Bleistift** (<kbd>⇧</kbd><kbd>P</kbd>): Freihandstriche, die zu bearbeitbaren Kurven geglättet werden.
- **Text:** Bearbeitung direkt auf der Arbeitsfläche, IME-Unterstützung und Doppelklick zum Wechsel in den Bearbeitungsmodus.
- **Formatierter Text:** Fett (<kbd>⌘</kbd><kbd>B</kbd>), Kursiv (<kbd>⌘</kbd><kbd>I</kbd>), Unterstrichen (<kbd>⌘</kbd><kbd>U</kbd>) und Durchgestrichen für einzelne Zeichen.
- **Auto-Layout:** Flexbox und CSS Grid mit Richtung, Abstand, Innenabstand, Verteilung, Ausrichtung, Größenmodi der Kinder und Rasterspuren. <kbd>⇧</kbd><kbd>A</kbd> umschließt mit Auto-Layout, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> entfernt es.
- **Komponenten:** Erstellen (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), Komponentensätze, Instanzen mit Überschreibungen, Slots und Live-Synchronisierung.
- **Verhalten und Vorschau:** Komponenten arbeiten als Steuerelemente (Schalter, Schieberegler, Tabs, …) und lassen sich mit <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> in der Vorschau ausprobieren ([Komponenten](/de/user-guide/components#behaviours-and-preview)).
- **Prototypen:** Klick-, Hover-, Drück-, Mauseintritts-, Mausaustritts- und Verzögerungsinteraktionen auf einer Ebene führen zu einem Frame, öffnen eine Überlagerung, wechseln die Variante einer Komponente, scrollen zu einer Ebene oder setzen eine Variable; mit scrollenden Frames und sofortigem Übergang, Überblenden oder Smart Animate ([Prototyp abspielen](/user-guide/playing-a-prototype)).
- **Variablen:** Designtoken mit Sammlungen, Modi wie Hell und Dunkel, den Typen Color, Float, String und Boolean sowie Variablenbindungen.
- **Sektionen:** Container zur Organisation, die überlappende Objekte automatisch übernehmen und ihren Titel als Etikett zeigen.

## Aufbau des Editors

Die Arbeitsfläche füllt das Fenster, alles andere schwebt darüber. Das linke Panel hat die Registerkarten Ebenen, Elemente, Variablen und Agenten; das Eigenschaften-Panel ist rechts; das Werkzeugdock unten wechselt zwischen Design, Prototyp und Code; der Zoom sitzt in der rechten unteren Ecke. Eine Leiste an der Auswahl enthält deren meistgenutzte Aktionen. Die App startet im dunklen Thema; **Einstellungen → Aussehen und Sprache → Thema** bietet außerdem Hell und das Thema des Systems.

- **Suchen oder ausführen:** <kbd>⌘</kbd><kbd>K</kbd> findet Befehle, Ebenen und Notizen an einem Ort.
- **Ebenen suchen:** <kbd>⌘</kbd><kbd>F</kbd> durchsucht die Ebenen nach Namen.

## Eigenschaften-Panel

Das Panel folgt der Auswahl:

- **Darstellung:** Deckkraft, einheitlicher oder separater Eckenradius und Sichtbarkeit.
- **Füllung:** Volltonfarbe, Verlauf (linear, radial, Winkel, Diamant), Mesh und Bild.
- **Kontur:** Farbe, Stärke, Ausrichtung, separate Stärke pro Seite, Enden, Verbindungen und Strichelung.
- **Effekte:** Schlagschatten, innerer Schatten sowie Ebenen-, Hintergrund- und Vordergrundunschärfe.
- **Typografie:** Schriftwahl mit Suche, Schnitt, Größe, Ausrichtung und Formatierungsschaltflächen.
- **Layout:** Einstellungen des Auto-Layouts, wenn es aktiviert ist.
- **Export:** Maßstab, Format (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), Qualität und Vorschau.
- **Code:** die Auswahl als HTML, JSX, Vue oder React, gestaltet mit CSS oder Tailwind.
- **Designprüfung:** geringer Kontrast, kleine Touch-Ziele, nicht gebundene Farben und Abstände außerhalb der Skala, jeweils mit eigener Korrektur ([Designs prüfen](/user-guide/checking-designs)).

## Darstellung

Natives Skia:

- lineare, radiale, Winkel- und Diamantverläufe;
- Bildfüllungen mit Skalierungsarten und Anpassungen;
- Bögen (partielle Ellipsen, Ringe);
- Fanglinien;
- Lineale auf der Arbeitsfläche;
- Hervorhebung beim Überfahren entlang der tatsächlichen Geometrie.

## Rückgängig und Wiederholen

Jede Operation lässt sich rückgängig machen: Erstellen, Löschen, Verschieben, Größenänderung, Eigenschaftsänderungen, Wechsel des übergeordneten Objekts, Layoutänderungen und Variablenoperationen. Tastenkürzel: <kbd>⌘</kbd><kbd>Z</kbd> und <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Mehrseitige Dokumente

Seiten können hinzugefügt, gelöscht und umbenannt werden. Jede Seite behält ihre eigene Ansichtsposition und Vergrößerung. Ein Doppelklick benennt eine Seite direkt um.

## Mehrere Dateien in Tabs

Mehrere Dokumente lassen sich in Tabs öffnen: <kbd>⌘</kbd><kbd>T</kbd> öffnet einen neuen Tab, <kbd>⌘</kbd><kbd>W</kbd> schließt ihn, <kbd>⌘</kbd><kbd>O</kbd> öffnet eine Datei.

## Export

- **Bilder:** PNG, JPG und WEBP in einstellbarem Maßstab (0,5× bis 4×), über das Panel, das Kontextmenü oder <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG:** Formen, Text mit Stilbereichen, Verläufe, Effekte und Mischmodi.
- **PDF:** eine Ebene pro Seite, oder **Datei → Rahmen als PDF exportieren…** für die Frames der Seite.
- **HTML:** eine Ebene oder Seite mit reinem CSS oder Tailwind-Klassen.
- **React und JSX:** Code für die Auswahl, mit CSS oder Tailwind-Klassen.
- **Kopieren als:** Text, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX oder HTML.

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Mit Ihrem Coding-Agenten arbeiten

Pairdraw hat keinen eigenen Chat. Der Coding-Agent, den Sie schon nutzen, etwa Claude Code, Codex, Gemini, Cursor oder omp, zeichnet über den MCP-Server weiter unten im geöffneten Dokument. Jede seiner Änderungen lässt sich rückgängig machen, und seine Ebenen erscheinen auf der Arbeitsfläche, während er sie hinzufügt. Agenten bringen ihr eigenes Modell und ihren eigenen Schlüssel mit.

## Integrierter Browser

Öffnen Sie Webseiten in einem eigenen Fenster und holen Sie sie auf die Arbeitsfläche: die ganze Seite oder ein ausgewähltes Element als Ebenen importieren oder einen Screenshot der Ansicht, der Seite oder eines Elements ablegen.

## MCP-Server

Verbinden Sie Claude Code, Codex, Cursor oder einen anderen MCP-Client mit den in der App geöffneten Dokumenten. Er bietet 40 Werkzeuge, über stdio und HTTP.

Der Server wird mit der App ausgeliefert. Aktivieren Sie Ihren Client unter **Settings → AI assistants** oder schreiben Sie den Eintrag selbst mit dem [vollständigen Pfad des Programms](/programmable/mcp-server#program):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Die vollständige Werkzeugliste steht in der [MCP-Referenz](/programmable/mcp-server).

## CLI

`.fig`-Dateien lassen sich im Terminal untersuchen, exportieren und analysieren:

```sh
pairdraw tree design.fig              # Objektbaum
pairdraw find design.fig --type TEXT  # Suche
pairdraw export design.fig -f png     # Rendern
pairdraw analyze colors design.fig    # Farbanalyse
pairdraw analyze clusters design.fig  # Wiederkehrende Strukturen
```

`pairdraw documents`, `undo`, `redo` und `settings` wirken auf die laufende App ([Die App steuern](/programmable/cli/app-control)). Siehe die [CLI-Referenz](/reference/cli).

## Einem Agenten folgen

Jeder Agent hat einen eigenen Zeiger auf der Arbeitsfläche, in seiner Farbe und mit seinem Namen. Wählen Sie **Folgen**, um die Ansicht mit ihm zu bewegen. Dokumente bleiben auf Ihrem Computer: Es gibt keine geteilten Räume und keine Konten.

## Desktop

Eine App für macOS 13 oder neuer, Windows 10 oder neuer und Linux ([Systemvoraussetzungen](/de/getting-started#system-requirements)). Sie arbeitet offline, speichert automatisch und nutzt unter macOS und Windows die Menüs des Systems. Alle Installationsdateien stehen auf der [Download-Seite](/de/download).

## Online-Schriften

Ist eine Schrift, die ein Dokument verwendet, nicht installiert, lädt Pairdraw sie von den Online-Schriftdiensten herunter, die Sie unter **Einstellungen → Schriften** eingeschaltet lassen, darunter Google Fonts.
