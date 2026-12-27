---
title: Auto-Layout
description: Flex- und Grid-Layout in Pairdraw — Richtung, Abstand, Innenabstand, Ausrichtung, Größenmodi der Kinder und CSS-Grid-Spuren.
play: auto-layout
---

# Auto-Layout

Auto-Layout positioniert die untergeordneten Objekte eines Rahmens automatisch. Es gibt zwei Modi: **Flex** (horizontaler oder vertikaler Verlauf) und **Grid** (Zeilen und Spalten mit einstellbaren Spurgrößen).

<PlayCanvas />

## Auto-Layout aktivieren

- Rahmen auswählen und <kbd>⇧</kbd><kbd>A</kbd> (<kbd>Shift</kbd> + <kbd>A</kbd>) drücken, um Auto-Layout ein- oder auszuschalten.
- Freie Objekte ohne übergeordneten Rahmen auswählen und <kbd>⇧</kbd><kbd>A</kbd> drücken, um sie in einen neuen Auto-Layout-Rahmen einzuschließen.

Beim Einschließen einer Auswahl sortiert Pairdraw die Objekte nach ihrer sichtbaren Position: bei horizontalem Layout von links nach rechts, bei vertikalem von oben nach unten.

## Richtung

Legen Sie mit **Fluss** im Bereich „Layout“ fest, wie die Kinder angeordnet werden, und schalten Sie den Umbruch mit **Layout umbrechen** in den **Layoutdetails** ein:

- **Horizontal:** von links nach rechts.
- **Vertikal:** von oben nach unten.
- **Umbruch:** Reicht der Platz nicht, beginnt eine weitere Zeile oder Spalte.

## Abstände

### Abstand

Der Raum zwischen benachbarten Kindern. Ein einzelner Wert gilt zwischen allen Kindern.

### Innenabstand

Der Raum zwischen dem Rand des Rahmens und seinen Kindern. Stellen Sie einen einheitlichen Wert für alle Seiten ein oder klappen Sie die Einstellung auf, um jede Seite einzeln festzulegen (oben, rechts, unten, links).

## Ausrichtung

### Verteilung (Hauptachse)

Bestimmt, wie die Kinder entlang der Layoutrichtung verteilt werden. Stellen Sie dies mit dem Raster **Ausrichtung** in den **Layoutdetails** ein:

- **Anfang:** Die Kinder sammeln sich am Anfang.
- **Mitte:** Die Kinder werden zentriert.
- **Ende:** Die Kinder sammeln sich am Ende.
- **Zwischenraum:** Die Kinder werden mit gleichem Abstand dazwischen verteilt; wählen Sie **Auto** im Menü des Abstandsfelds.
- **Abstand ringsum:** Jedes Kind erhält zusätzlich zum Abstand einen gleichen Anteil des freien Raums, je zur Hälfte auf beiden Seiten; die Option steht im Menü des Abstandsfelds.

### Ausrichtung (Querachse)

Dasselbe Raster bestimmt, wie die Kinder senkrecht zur Layoutrichtung positioniert werden:

- **Anfang:** am Anfang ausgerichtet.
- **Mitte:** zentriert.
- **Ende:** am Ende ausgerichtet.

Um ein Kind über die Querachse zu strecken, stellen Sie seine Größe auf dieser Achse auf **Füllen**.

## Größenmodi der Kinder

Jedes Kind in einem Auto-Layout-Rahmen kann einen eigenen Größenmodus haben:

- **Fest:** verwendet die eingestellte Breite oder Höhe des Kindes.
- **Füllen:** belegt den verfügbaren Raum im übergeordneten Rahmen.
- **An Inhalt anpassen:** schrumpft auf die Größe des Inhalts.

Die erste tatsächliche Änderung einer Breite oder Höhe schaltet nur diese Achse auf „Fest“. Der Fokus eines Feldes allein verändert den Modus nicht.

## Konturen ins Layout einbeziehen

Standardmäßig ordnet ein Auto-Layout-Rahmen seinen Inhalt so an, als hätte keine Ebene eine Kontur, wie in Figma. Schalten Sie in den **Layoutdetails** **Konturen ins Layout einbeziehen** ein, um Platz für Konturen zu schaffen: Die Kontur des Rahmens selbst schiebt seinen Inhalt nach innen, und die äußeren Konturen seiner Kinder belegen Raum zwischen ihnen.

Ein fester Auto-Layout-Rahmen ist nie kleiner als der Raum, den sein Innenabstand beansprucht, zuzüglich der inneren Konturen, die er zählt, wenn **Konturen ins Layout einbeziehen** eingeschaltet ist. Wird er kleiner gesetzt, wächst er auf diesen Raum, wie in Figma. Ein Rahmen, der vor dieser Änderung kleiner als sein Innenabstand gespeichert wurde, behält beim Öffnen der Datei seine gespeicherte Größe und wächst bei der nächsten Bearbeitung auf seinen Innenabstand.

## Per Ziehen umsortieren

Innerhalb eines Auto-Layout-Rahmens ziehen Sie ein Kind, um es zwischen seinen Geschwistern neu einzuordnen. Eine Einfügemarke zeigt, wo das Kind abgelegt wird. Ein Objekt, das Sie von anderswo in einen Auto-Layout-Rahmen ziehen, wird auf dieselbe Weise eingefügt; in einem umbrechenden Rahmen landet es in der Zeile unter dem Cursor. Zeichnen Sie innerhalb eines Auto-Layout-Rahmens, wird das neue Objekt am Ende seines Verlaufs angefügt.

Halten Sie beim Ziehen <kbd>⌃</kbd> (<kbd>Strg</kbd> unter Windows und Linux), um Auto-Layout zu ignorieren: Das Objekt wird dort, wo Sie loslassen, als absolut positioniertes Kind abgelegt.

## Eigenschaften-Panel

Ist ein Auto-Layout-Rahmen ausgewählt, zeigt der Bereich „Layout“ im Eigenschaften-Panel den Fluss und ein Bild von Innenabstand und Abstand. Die **Layoutdetails** enthalten Größenbegrenzungen, Ausrichtung, Abstand, Innenabstand, Umbruch und Rasterspuren; blenden Sie sie im Menü **⋯** des Panels ein, falls sie nicht angezeigt werden.

## Griffe auf der Arbeitsfläche

Wählen Sie einen einzelnen Flex-Rahmen aus, und die Arbeitsfläche zeigt wie in Figma Griffe für Innenabstand und Abstand. Fahren Sie über eine Innenabstandsfläche oder den Raum zwischen zwei Kindern, um ihn einzufärben; ein Doppelklick auf einen eingefärbten Wert bearbeitet ihn.

- Ziehen Sie eine Innenabstandsfläche, um diese Seite zu ändern. Halten Sie <kbd>⇧</kbd> (<kbd>Shift</kbd>), um den Wert in Schritten von 10 zu verändern. Halten Sie <kbd>⌥</kbd> (<kbd>Alt</kbd>), um die gegenüberliegende Seite derselben Achse mitzuändern, oder <kbd>⌥</kbd><kbd>⇧</kbd> (<kbd>Alt</kbd> + <kbd>Shift</kbd>) für alle vier.
- Ziehen Sie den Abstand zwischen den Kindern, um den **Objektabstand** zu ändern. Bei eingeschaltetem **Umbruch** bearbeitet der Raum zwischen den umbrochenen Zeilen den **Abstand der Querachse**.
- Halten Sie <kbd>⇧</kbd>, während Sie einen Abstand ziehen, um ihn in denselben Schritten zu verändern.
- Die Griffe werden ausgeblendet, wenn ein Wert null ist, wenn der Abstand auf **Zwischenraum** steht und auf generierten Frames. Eine Instanz kann ihren eigenen Innenabstand und ihre Abstände bearbeiten; dies wird als Instanzüberschreibung festgehalten. Ein Ziehvorgang zeigt eine Vorschau auf der Arbeitsfläche und wird als ein Rückgängig-Schritt übernommen.

## Tastenkürzel

| Aktion | Mac | Windows / Linux |
|--------|-----|-----------------|
| Auto-Layout ein-/ausschalten | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

## CSS Grid

Das Grid-Layout ordnet Kinder in Zeilen und Spalten mit ausdrücklich festgelegten Spurgrößen an.

### Grid aktivieren

Wählen Sie einen Rahmen aus und wählen Sie in der Einstellung **Fluss** des Bereichs „Layout“ **Rasterlayout**, um von Flex zu Grid zu wechseln.

### Spurgrößen

Spalten- und Zeilenspuren lassen sich mit drei Größenmodi festlegen:

- **Füllen (fr):** Bruchteil; teilt den verfügbaren Raum anteilig auf.
- **Fest (px):** feste Größe in Pixeln.
- **Auto:** passt sich dem Inhalt an.

Beispiel: Drei Spalten mit `1fr 200px 1fr` ergeben eine feste mittlere Spalte mit flexiblen Seiten.

Setzen Sie einen Grid-Rahmen auf **An Inhalt anpassen**, um ihn auf seine Spuren und Abstände zu bemessen. Auf einer angepassten Achse nimmt eine Bruchteil-Spur (`fr`) die Größe ihres Inhalts an, statt Raum aufzuteilen, und Minimum und Maximum des Rahmens gelten weiterhin.

### Grid-Abstände

Horizontale (Spalten-) und vertikale (Zeilen-)Abstände zwischen den Zellen lassen sich getrennt einstellen.

### Positionierung der Kinder

Kinder werden automatisch in Zeilenreihenfolge auf die Zellen verteilt. Mit Startspalte, Startzeile und Spannweite in den Layout-Eigenschaften des Kindes überschreiben Sie die Platzierung.

### JSX- und Tailwind-Export

Grid-Layouts werden als JSX mit Tailwind-Klassen exportiert: `grid grid-cols-3`, `gap-x-4 gap-y-2`, `col-start-2 row-span-2`.

## Tipps

- Auto-Layout wird direkt nach dem Erstellen neu berechnet, sodass sich die Auswahlbegrenzung sofort aktualisiert.
- Verschachteln Sie Auto-Layout-Rahmen für komplexe, anpassungsfähige Layouts (zum Beispiel ein vertikaler Rahmen mit horizontalen Zeilen).
- Mit „Füllen“ nimmt ein Kind den verbleibenden Raum ein, wie `flex-grow: 1` in CSS.
- Grid eignet sich für Dashboards, Galerien und Formulare, also alles mit zweidimensionaler Struktur.
- Wie Sie die Rahmen erstellen, auf die Auto-Layout wirkt, beschreibt [Formen zeichnen](./drawing-shapes).
- Auto-Layout in wiederverwendbaren Komponenten beschreibt [Komponenten](./components).
