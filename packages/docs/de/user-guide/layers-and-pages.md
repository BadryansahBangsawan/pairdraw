---
title: Ebenen und Seiten
description: Ebenen, Seiten und das Eigenschaften-Panel in Pairdraw verwalten.
---

# Ebenen und Seiten

Die Arbeitsfläche füllt das Fenster, mit schwebenden Teilen darüber. Das linke Panel hat die Registerkarten **Ebenen**, **Elemente**, **Variablen** und **Agenten**, das Eigenschaften-Panel ist rechts, und die Werkzeuge sitzen in einem Dock unten. Beide Panels lassen sich einklappen und auf eine andere Breite ziehen. Siehe [Seitenleisten](./canvas-navigation#side-panels).

## Ebenen-Panel

Die Registerkarte **Ebenen** zeigt die Dokumenthierarchie als Baum.

### Baumansicht

Objekte erscheinen in einem aufklappbaren Baum. Klicken Sie auf den Pfeil neben einem Rahmen, einer Gruppe oder einer Komponente, um ihre Kinder auf- oder zuzuklappen.

### Per Ziehen umordnen

Ziehen Sie Ebenen, um sie umzuordnen. Weiter oben stehende Objekte werden darüber gezeichnet.

### Sichtbarkeit

Klicken Sie auf das Augensymbol einer Ebene, um sie auf der Arbeitsfläche aus- oder einzublenden. Ausgeblendete Objekte bleiben im Baum. Die Sperrschaltfläche daneben sperrt oder entsperrt die Ebene.

### Umbenennen

Doppelklicken Sie auf einen Ebenennamen, um ihn direkt umzubenennen. <kbd>Enter</kbd> oder ein Klick daneben übernimmt den Namen, <kbd>Escape</kbd> bricht ab.

### Auswahl abgleichen

Ein Klick auf eine Ebene im Panel wählt das zugehörige Objekt auf der Arbeitsfläche aus und umgekehrt. <kbd>Shift</kbd>-Klick wählt einen Bereich aus.

### Ebenen suchen {#find-layers}

Drücken Sie <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Strg</kbd> + <kbd>F</kbd>), wählen Sie **Bearbeiten → Ebenen suchen…** oder klicken Sie auf die Schaltfläche **Ebenen suchen**, um die Ebenen der angezeigten Seite nach Namen zu durchsuchen. Ein gewählter Treffer wird ausgewählt und in die Ansicht geholt.

## Seiten-Panel

Die Liste **Seiten** auf der Registerkarte **Ebenen** zeigt alle Seiten des Dokuments. Sie lässt sich einklappen, und durch Ziehen ihres Rands ändern Sie ihre Größe.

- **Seite wechseln:** Klicken Sie auf eine Seite, um sie auf der Arbeitsfläche anzuzeigen.
- **Seite hinzufügen:** Klicken Sie auf die Schaltfläche **+**.
- **Seite löschen:** Klicken Sie mit der rechten Maustaste auf eine Seite und wählen Sie **Löschen**; ein Dokument behält mindestens eine Seite.
- **Seite umbenennen:** Doppelklicken Sie auf den Seitennamen, oder klicken Sie mit der rechten Maustaste darauf und wählen Sie **Umbenennen**.
- **Seiten umordnen:** Ziehen Sie eine Seite nach oben oder unten.

Eine Seite, deren Name aus Bindestrichen besteht, wird als Trennlinie dargestellt.

## Dokumente und Wiederherstellung

Wie Sie Dateien öffnen, erstellen und verwalten, steht unter [Startseite](/user-guide/home).

Ein neues Design bleibt als Entwurf auf diesem Computer, solange es keine Datei hat; das Schließen seines Tabs fragt also nichts. Die Startseite listet Entwürfe; öffnen Sie einen, um weiterzuarbeiten, oder wählen Sie **Entwurf löschen**, um ihn zu entfernen.

Unter **Einstellungen → Dateien und Rettung** steuert **Rettungskopie ungesicherter Arbeit behalten** Entwürfe und Rettungskopien. Bietet Pairdraw **Nicht gespeicherte Arbeit wiederherstellen** an, können Sie ein Dokument wiederherstellen oder seine Rettungskopie verwerfen.

Eine geöffnete Datei behält auch ein Backup von Änderungen, die noch nicht in ihr gespeichert wurden. Öffnet sich die Datei das nächste Mal, bietet **Wiederhergestellte Änderungen** **Speichern** an, um sie in die Datei zu schreiben, **Speichern unter…**, um sie als neue Datei zu speichern, oder **Nicht speichern**, um die Datei unverändert zu lassen und das Backup zu verwerfen. Schließen des Dialogs behält das Backup für das nächste Mal.

Die Wiederherstellung bleibt auf diesem Computer; sie ersetzt weder das Speichern einer Datei noch ein Backup.

## Eigenschaften-Panel

Das Eigenschaften-Panel rechts zeigt die Eigenschaften der Auswahl. Ein Doppelklick auf den Namen an seinem oberen Rand benennt die Ebene um. Das Dock unten wechselt zwischen **Design**, **Prototyp** und **Code**.

### Registerkarte „Design“

Zeigt die Eigenschaften der ausgewählten Objekte, gegliedert in Bereiche wie:

- **Größe** und **Position:** Maße, Position und Drehung
- **Layout:** Einstellungen für [Auto-Layout](./auto-layout)
- **Schrift:** Familie, Größe, Schnitt und Abstände (bei Text sichtbar)
- **Füllung:** Volltonfarbe, Verläufe, Mesh, Bildfüllungen, Variablenbindungen
- **Kontur:** Farbe, Stärke, Enden, Verbindungen, Strichelung
- **Effekte:** Schlagschatten, innerer Schatten, Ebenen-, Hintergrund- und Vordergrundunschärfe
- **Darstellung:** Deckkraft und Mischmodus
- **Export:** siehe [Export](./exporting)

Nicht verwendete Bereiche bleiben ausgeblendet, bis Sie sie über das Menü **…** des Panels hinzufügen.

Ist nichts ausgewählt, zeigt das Panel Eigenschaften der Seite, darunter die Hintergrundfarbe der Arbeitsfläche.

Zur Designprüfung siehe [Designs prüfen](/user-guide/checking-designs).

### Registerkarte „Code“

Zeigt die Auswahl als Code. Wechseln Sie zwischen **CSS**, **Tailwind**, **JSX** und **HTML**; **Vue** und **React** stehen im Menü **…**.

## Tastenkürzel

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Ebenen suchen | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Strg</kbd> + <kbd>F</kbd> |
| Ebenen-Panel | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Eigenschaften-Panel | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Tipps

- Im Ebenen-Panel finden Sie überlappende Objekte, die auf der Arbeitsfläche schwer anzuklicken sind.
- Das [Kontextmenü](./context-menu) bietet weitere Aktionen für ausgewählte Objekte.
- Tastenkürzel für die Reihenfolge (]/[) sowie Sichtbarkeit und Sperre beschreibt [Auswählen und Bearbeiten](./selection-and-manipulation).
