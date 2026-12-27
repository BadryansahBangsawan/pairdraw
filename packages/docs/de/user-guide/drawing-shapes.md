---
title: Formen zeichnen
description: Rechtecke, Ellipsen, Linien, Rahmen, Sektionen, Polygone und Sterne in Pairdraw erstellen.
play: shapes
---

# Formen zeichnen

Das Werkzeugdock am unteren Rand der Arbeitsfläche enthält Werkzeuge für Formen, Rahmen und Sektionen. Wählen Sie ein Werkzeug und klicken und ziehen Sie auf der Arbeitsfläche, um zu zeichnen.

<PlayCanvas />

## Werkzeuge

| Werkzeug | Taste | Beschreibung |
|----------|-------|----------|
| Rechteck | <kbd>R</kbd> | Zeichnet ein Rechteck |
| Ellipse | <kbd>O</kbd> | Zeichnet eine Ellipse |
| Linie | <kbd>L</kbd> | Zeichnet eine Linie |
| Rahmen | <kbd>F</kbd> oder <kbd>A</kbd> | Zeichnet einen Rahmen (Container für andere Objekte) |
| Abschnitt | <kbd>Shift</kbd> + <kbd>S</kbd> | Zeichnet eine Sektion (übernimmt die Geschwister, die sie vollständig abdeckt) |

## Bilder platzieren

Wählen Sie **Datei → Bild platzieren…** (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>K</kbd>, unter Windows und Linux <kbd>Shift</kbd> + <kbd>Strg</kbd> + <kbd>K</kbd>) oder klicken Sie auf die Bild-Schaltfläche im Dock und wählen Sie PNG-, JPEG-, WebP-, GIF-, AVIF- oder SVG-Dateien. Sie werden nebeneinander platziert, als ein Schritt, den Sie rückgängig machen können. Sie können Bilddateien auch auf die Arbeitsfläche ziehen.

Das Werkzeug **Haftnotiz** sitzt im Dock beim Text. Es hat in einer Designdatei keine Taste.

## Formenmenü

Das Menü des Rechteckwerkzeugs im Dock enthält weitere Formen:

- **Polygon:** erstellt standardmäßig ein Polygon mit 3 Seiten (Dreieck).
- **Stern:** erstellt einen fünfzackigen Stern mit einem Innenradius von 0,38.

Polygon und Stern haben kein Tastenkürzel; wählen Sie sie in diesem Menü.

## Werkzeugleiste anpassen

Klicken Sie mit der rechten Maustaste auf das Dock und wählen Sie **Werkzeugleiste anpassen…**, oder öffnen Sie **Einstellungen → Arbeitsfläche → Werkzeugleiste**, um sie zu ändern:

- Schalten Sie den Schalter eines Werkzeugs aus, um es auszublenden. Ausgeblendete Werkzeuge behalten ihre Tastenkürzel. **Verschieben** wird immer angezeigt.
- Ziehen Sie ein Werkzeug, um es neu einzuordnen. In einem Kasten abgelegt, wird es Teil dieses Menüs; zwischen Kästen abgelegt, wird es eine eigene Schaltfläche; auf einem anderen Werkzeug abgelegt, teilen sich beide ein Menü.
- Das Menü **⋯** eines Werkzeugs verschiebt es nach oben oder unten, gruppiert es oder löst die Gruppierung.

**Zurücksetzen** stellt die ursprüngliche Anordnung wieder her.

## Proportionen beibehalten

Halten Sie beim Ziehen <kbd>Shift</kbd>, um die Form einzuschränken:

- Rechteck → Quadrat (gleiche Breite und Höhe)
- Ellipse → Kreis
- Linie → rastet in 45°-Schritten ein

## Eigenschaften von Formen

Nach dem Zeichnen wählen Sie eine Form aus, um ihre Eigenschaften im Eigenschaften-Panel zu bearbeiten.

### Füllung

Jede Form kann eine Füllung haben. Der Bereich „Füllung“ unterstützt:

- **Volltonfarbe:** Wählen Sie die Farbe im HSV-Farbwähler oder geben Sie einen Hex-Wert ein. Der Wähler listet auch die Dokumentfarben.
- **Verlauf:** linear, radial, Winkel oder Diamant mit bearbeitbaren Farbstopps. Solange die Auswahl des Verlaufs geöffnet ist, zeigt die Arbeitsfläche seine Griffe: Ziehen Sie ein Ende oder einen Radiuspunkt, um ihn zu verschieben, halten Sie <kbd>Shift</kbd>, um in 15°-Schritten zu drehen, und ziehen Sie das Quadrat eines Farbstopps, um ihn entlang der Linie zu verschieben.
- **Netz:** ein Raster farbiger Punkte, das über die Ebene ineinander übergeht. Der Netz-Reiter zeigt jeden Punkt: Wählen Sie einen zum Umfärben aus oder ändern Sie **Spalten** und **Zeilen** (jeweils bis zu 4).
- **Bild:** Wählen Sie eine Bilddatei als Füllung oder fügen Sie eine Adresse in **Bild-URL** ein und wählen Sie **Laden**, um ein Bild mit bis zu 64 MB aus dem Web zu laden.

Eine Bildfüllung wird in einem von fünf Modi platziert: **Füllen** deckt die Ebene ab und beschneidet das Bild, **Einpassen** zeigt das ganze Bild innerhalb der Ebene, **Strecken** streckt das ganze Bild auf die Proportionen der Ebene, **Zuschneiden** lässt Sie den sichtbaren Bildausschnitt wählen, und **Kacheln** wiederholt das Bild.

Um ein Bild auf der Arbeitsfläche zuzuschneiden oder neu auszurichten, doppelklicken Sie auf die Ebene, drücken Sie bei ausgewählter Ebene <kbd>Enter</kbd> oder wählen Sie **Bild zuschneiden** im Kontextmenü oder in der Bildfüllung. Das ganze Bild erscheint, außerhalb der Ebene abgeblendet. Ziehen Sie die Griffe der Ebene zum Zuschneiden, ziehen Sie das Bild, um es hinter der Ebene zu verschieben, und ziehen Sie die Eckpunkte des Bildes, um es zu skalieren. <kbd>Enter</kbd> oder <kbd>Esc</kbd> beendet den Modus.

### Kontur

Fügen Sie jeder Form einen Umriss hinzu. Zu den Kontureigenschaften gehören:

- **Stärke:** einheitlich oder pro Seite über **Konturseiten**.
- **Farbe:** Volltonfarbe mit Deckkraft.
- **Ausrichtung:** innen, mittig oder außen an der Formgrenze.
- **Enden:** keine, rund, quadratisch, Linienpfeil, Dreieckspfeil.
- **Verbindungen:** Gehrung, abgeschrägt, rund.
- **Strichelung:** Strich und Lücke.

### Eckenradius

Verfügbar für Rechtecke, Rahmen, Komponenten, Instanzen, Polygone und Sterne. Klicken Sie auf den Schalter für unabhängige Ecken, um jede Ecke (oben links, oben rechts, unten links, unten rechts) einzeln festzulegen; die Ecken eines Polygons oder Sterns teilen sich einen Radius, der auch die inneren Ecken abrundet.

Fahren Sie auf der Arbeitsfläche über ein ausgewähltes Rechteck, erscheint in jeder Ecke ein Griff; ziehen Sie einen, um die Ecken abzurunden. Gleiche Ecken ändern sich gemeinsam, unterschiedliche einzeln; halten Sie <kbd>⌥</kbd>, um das umzukehren, und <kbd>⇧</kbd>, um auf Zehner zu runden. Ein Polygon oder Stern hat einen Radiusgriff unterhalb seiner oberen Spitze, der alle Ecken abrundet; ziehen Sie den Griff an der nächsten Spitze um die Mitte, um die Anzahl der Spitzen zu ändern, und beim Stern den Griff an der ersten inneren Spitze zur Mitte hin oder von ihr weg, um sein Verhältnis zu ändern. Die Griffe sind ausgeblendet, solange die Form auf dem Bildschirm weniger als 108 Pixel misst; zoomen Sie hinein, um sie zu erreichen.

### Ellipsenbögen

Wählen Sie eine Ellipse aus, um ihren Bogen im Eigenschaften-Panel zu sehen: **Start** ist der Winkel, an dem der Bogen beginnt, in Grad; **Bogen** gibt an, wie viel der vollen Umdrehung er abdeckt, in Prozent; und **Verhältnis** ist die Größe des Lochs in der Mitte als Prozentsatz der Ellipse, für Ringe und Donut-Diagramme. Geben Sie einen Wert ein oder nutzen Sie die Griffe der Ellipse auf der Arbeitsfläche.

### Effekte

Fügen Sie im Bereich „Effekte“ visuelle Effekte hinzu:

- **Schlagschatten:** Versatz, Unschärferadius, Ausbreitung, Farbe.
- **Innerer Schatten:** dieselben Einstellungen, innerhalb der Form gerendert.
- **Ebenenunschärfe:** macht das gesamte Objekt unscharf.
- **Hintergrundunschärfe:** macht den Inhalt hinter dem Objekt unscharf.
- **Vordergrund-Weichzeichnung:** macht den Inhalt davor unscharf.

Klicken Sie auf **+**, um einen Effekt hinzuzufügen. Mit dem Augensymbol schalten Sie einen Effekt ein oder aus.

## Rahmen und Sektionen

**Rahmen** sind Container. Ziehen Sie Formen in einen Rahmen, um sie unterzuordnen, oder beginnen Sie, in einem Rahmen zu zeichnen: Eine neue Form kommt in den Rahmen unter dem Startpunkt. Zeichnen Sie einen Rahmen über vorhandene Objekte, legt er die nicht gesperrten, die er vollständig abdeckt, in sich hinein. Neue Rahmen beschneiden ihren Inhalt (schalten Sie **Inhalt zuschneiden** aus, damit Kinder auch außerhalb sichtbar sind), und Rahmen unterstützen [Auto-Layout](./auto-layout).

Wählen Sie das Rahmenwerkzeug, um im Eigenschaften-Panel aufklappbare Vorlagen für Smartphones, Tablets, Desktops, Präsentationen, Uhren, Papier, soziale Medien, Figma-Community-Assets und archivierte Geräte zu durchsuchen. Eine Vorlage erstellt einen Rahmen in dieser Größe und kehrt zum Werkzeug „Verschieben“ zurück.

**Sektionen** sind Container, die beim Zeichnen, Verschieben oder Vergrößern die Geschwisterobjekte übernehmen, die sie vollständig abdecken. Sie helfen, große Arbeitsflächen in logische Bereiche zu gliedern.

## Tastenkürzel

| Aktion | macOS | Windows / Linux |
|--------|-----|-----------------|
| Rechteckwerkzeug | <kbd>R</kbd> | <kbd>R</kbd> |
| Ellipsenwerkzeug | <kbd>O</kbd> | <kbd>O</kbd> |
| Linienwerkzeug | <kbd>L</kbd> | <kbd>L</kbd> |
| Rahmenwerkzeug | <kbd>F</kbd> oder <kbd>A</kbd> | <kbd>F</kbd> oder <kbd>A</kbd> |
| Abschnittswerkzeug | <kbd>⇧</kbd><kbd>S</kbd> | <kbd>Shift</kbd> + <kbd>S</kbd> |
| Auf Quadrat/Kreis einschränken | <kbd>Shift</kbd> + Ziehen | <kbd>Shift</kbd> + Ziehen |

## Tipps

- Sektionen können auf der Seite oder in einer anderen Sektion liegen, nicht in Rahmen.
- Rahmen mit [Auto-Layout](./auto-layout) eignen sich für anpassungsfähige Layouts.
- [Exportieren](./exporting) Sie einzelne Formen oder Gruppen über das Eigenschaften-Panel als Bilder.
