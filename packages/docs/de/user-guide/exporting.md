---
title: Export
description: Bilder, SVG und Teilmengen als `.fig` exportieren sowie `.fig`- und `.pen`-Dokumente in Pairdraw öffnen.
---

# Export

Exportieren Sie einzelne Objekte als Bilder oder als `.fig`-Teilmengen und öffnen Sie vollständige `.fig`- oder `.pen`-Dokumente.

## Bilder exportieren

Wählen Sie ein Objekt aus und verwenden Sie den Bereich „Export“ im Eigenschaften-Panel.

Die Schaltfläche **Exportieren** oben rechts öffnet eine Karte, die je eine Datei für jede ausgewählte Ebene schreibt, oder für jeden Frame der Seite, wenn nichts ausgewählt ist. Wählen Sie PNG, JPG, WEBP, SVG, PDF, HTML oder JSX und für PNG, JPG und WEBP einen Maßstab von 1× bis 4× (zu Beginn 2×). Ein PNG kann einen transparenten Hintergrund oder die Seitenfarbe haben. Bei mehreren Dateien wählen Sie einen Ordner, und eine Datei, die fehlschlägt, lässt sich erneut versuchen.

### Exporteinstellungen

- **Maßstab:** 0,5×, 0,75×, 1×, 1,5×, 2×, 3× oder 4× (nur PNG, JPG und WEBP).
- **Format:** PNG (transparenter Hintergrund), JPG (weißer Hintergrund), WEBP (transparenter Hintergrund), SVG (Vektor), PDF oder HTML.

**Datei → Auswahl exportieren** exportiert die Auswahl als PNG, SVG oder `.fig`, und <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> exportiert sie sofort als PNG.

Sie können mehrere Exporteinstellungen hinzufügen, um dasselbe Objekt in einem Durchgang in verschiedenen Maßstäben oder Formaten zu exportieren. Die Augen-Schaltfläche zeigt eine Vorschau auf einem Schachbrettmuster.

### Exportwege

| Weg | macOS | Windows / Linux |
|--------|-----|-----------------|
| Tastenkürzel (PNG) | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>E</kbd> |
| Menü Datei | **Datei → Auswahl exportieren** (PNG, SVG oder `.fig`) | **Datei → Auswahl exportieren** (PNG, SVG oder `.fig`) |
| Eigenschaften-Panel | Die Schaltfläche **Exportieren** des Bereichs anklicken | Die Schaltfläche **Exportieren** des Bereichs anklicken |
| Oben rechts | **Exportieren** | **Exportieren** |

Ein nativer Dialog fragt, wo die Datei gespeichert werden soll.

## HTML, PDF und Qualität

- **JPG- und WEBP-Zeilen** haben ein Qualitätsfeld von 1 bis 100 (ohne Angabe 90), das mit der Ebene gespeichert wird.
- **PDF** mit mehreren ausgewählten Ebenen ergibt ein PDF mit einer Seite pro Ebene in der Reihenfolge der Auswahl, jede so groß wie ihre Ebene.
- **Datei › Rahmen als PDF exportieren…** speichert die Rahmen der Seite als ein PDF mit einer Seite pro Rahmen in Ebenenreihenfolge, jede so groß wie ihr Rahmen. Rahmen in Sektionen zählen mit, lose Formen, Texte und Gruppen nicht. Sind Ebenen ausgewählt, werden nur diese exportiert.
- **HTML** schreibt die Ebene als Webseite. Die Optionsschaltfläche neben dem Format legt fest, ob das HTML-Grundgerüst enthalten ist (eine ganze Seite oder ein Fragment zum Einfügen), ob mit CSS oder Tailwind gestaltet wird, ob Bilder eingebettet oder als separate Dateien (in einem `.assets`-Ordner neben der Datei) gespeichert werden und ob Ebenennamen (`data-name`, standardmäßig an) und Ebenen-IDs (`data-pairdraw-node-id`, standardmäßig aus) als Attribute geschrieben werden.
- Der HTML-Export übernimmt den Blendmodus einer Ebene als `mix-blend-mode`, wie der SVG-Export es bereits tut. „Linear abwedeln“ wird zu `plus-lighter`; „Linear nachbelichten“ exportiert flach, weil Chrome, Edge und Firefox `plus-darker` nicht umsetzen. „Normal“ und „Durchreichen“ fügen keinen Blendmodus hinzu.
- Im Code-Panel können Vue- und React-Komponenten Icons aus Lucide, Heroicons oder Font Awesome statt aus Iconify beziehen, React-Komponenten auch aus React Icons; ein Icon, das das Paket nicht hat, bleibt bei Iconify.

## Kopieren/Einfügen als

Neben dem Export als Datei können Sie die Auswahl über das Kontextmenü (Rechtsklick → **Kopieren/Einfügen als**) in mehreren Formaten in die Zwischenablage kopieren:

| Aktion | Kürzel (Mac) | Kürzel (Win/Linux) |
|--------|----------------|----------------------|
| Als Text kopieren | — | — |
| Als SVG kopieren | — | — |
| Als PNG kopieren | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>C</kbd> |
| Als JSX kopieren | — | — |
| Als HTML kopieren | — | — |

- **Als Text kopieren:** kopiert den sichtbaren Textinhalt der Auswahl.
- **Als SVG kopieren:** kopiert die Auswahl als SVG-Markup (zum Einfügen in Code-Editoren, Inkscape usw.).
- **Als PNG kopieren:** rendert im Maßstab 2× und kopiert in die Zwischenablage (bereit zum Einfügen in Slack, Notion usw.).
- **Als JSX kopieren:** kopiert die Pairdraw-JSX-Darstellung (kompatibel mit `renderJSX()`).
- **Als HTML kopieren:** kopiert die Auswahl als HTML-Markup.

## `.fig`-Dateien

Pairdraw verwendet für vollständige Dokumente das `.fig`-Format, dasselbe Binärformat wie Figma.

### Dateien öffnen

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Datei öffnen | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Strg</kbd> + <kbd>O</kbd> |

Ein Dateiauswahldialog öffnet sich, gefiltert auf `.fig`-, `.jam`- und `.pen`-Dateien.

Sie können auch eine `.fig`-, `.pen`- oder andere unterstützte Dokumentdatei auf das Fenster ziehen; sie öffnet sich in einem neuen Tab. Auf die Arbeitsfläche gezogene Bilder und SVG-Dateien werden stattdessen im Dokument platziert.

Beim Speichern schreibt Pairdraw die importierten `.pen`-Bibliotheken zurück, sodass eine erneut geöffnete Datei dieselben Bibliotheken verknüpft. Ein `.pen`-Dokument, das `.pen`-Bibliotheken importiert, öffnet sich mit den verwendeten Bibliothekskomponenten, gelesen aus den Dateien, die es relativ zu sich selbst nennt. Im Dokument sind sie schreibgeschützte Bibliothekskomponenten; ändern Sie sie in der Bibliothek. Komponenten, deren Bibliothek nicht gelesen werden kann, erscheinen als gestrichelte Platzhalter. Die App liest Bibliotheken aus dem Ordner des Dokuments und den Ordnern darunter. Die CLI liest Bibliotheken innerhalb des Arbeitsverzeichnisses. Skript- und Browser-Objekte, die Pairdraw nicht ausführt, öffnen sich ebenfalls als Platzhalter, die ihre Skriptdatei oder Seitenadresse behalten.

### Dateien speichern

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Speichern | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Strg</kbd> + <kbd>S</kbd> |
| Speichern unter | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>S</kbd> |

- **Speichern** überschreibt die geöffnete Datei ohne Dialog.
- **Speichern unter** öffnet einen Speicherdialog zur Wahl eines neuen Speicherorts, als `.fig` oder `.pen`.

Gespeicherte Dateien sind komprimiert und enthalten ein Vorschaubild für Dateibrowser.

Ist nichts ausgewählt, legt der Bereich **Dokument** im Eigenschaften-Panel fest, wie stark das Dokument komprimiert wird. **Schnell** entspricht Figmas eigenem Speichern. **Kleiner** und **Am kleinsten** verkleinern die Datei und brauchen länger zum Speichern; das macht sich bei großen Dokumenten am stärksten bemerkbar und bei Dateien, die überwiegend aus Bildern bestehen, am wenigsten. Die Wahl wird in der Datei gespeichert, und Figma öffnet alle drei.

### Kompatibilität in beide Richtungen

Von Pairdraw gespeicherte Dateien lassen sich in Figma öffnen und umgekehrt. Manche komplexen Dokumente verlieren dabei an Darstellungstreue; siehe [Dateiformat](/reference/file-format).

## Tastenkürzel

| Aktion | macOS | Windows / Linux |
|--------|-----|-----------------|
| Auswahl als PNG exportieren | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>E</kbd> |
| Als PNG kopieren | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>C</kbd> |
| Datei öffnen | <kbd>⌘</kbd><kbd>O</kbd> | <kbd>Strg</kbd> + <kbd>O</kbd> |
| Speichern | <kbd>⌘</kbd><kbd>S</kbd> | <kbd>Strg</kbd> + <kbd>S</kbd> |
| Speichern unter | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>S</kbd> |

## Tipps

- Für hochauflösende Bildschirme exportieren Sie im Maßstab 2× oder 3×.
- JPG verwendet immer einen weißen Hintergrund; für Transparenz nehmen Sie PNG oder WEBP.
- Den SVG-Export nutzen Sie, wenn Sie ein Vektorformat zur Weiterbearbeitung in Illustrator, Inkscape oder Code brauchen.
- Das Vorschaubild in exportierten `.fig`-Dateien ermöglicht die Vorschau in Dateibrowsern und in Figmas Dateiauswahl.
