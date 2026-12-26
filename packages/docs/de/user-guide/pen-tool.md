---
title: Zeichenstift
description: Vektorpfade mit Bézierkurven mit dem Zeichenstift in Pairdraw zeichnen.
---

# Zeichenstift

Der Zeichenstift erstellt Vektorpfade auf Grundlage des Vektornetzmodells, kompatibel mit Figmas `.fig`-Format.

## Aktivieren

Drücken Sie <kbd>P</kbd>, um den Zeichenstift zu aktivieren.

## Ankerpunkte setzen

- **Klicken** setzt einen Eckpunkt (gerades Segment).
- **Klicken und Ziehen** setzt einen Kurvenpunkt mit Bézier-Tangentengriffen; Richtung und Länge des Ziehens bestimmen die Form der Kurve.
  - Halten Sie während des Ziehens (ohne die Maustaste loszulassen) <kbd>Space</kbd> gedrückt, um den Punkt selbst zu verschieben.

Setzen Sie mehrere Punkte, um einen Pfad Segment für Segment aufzubauen. Eine Vorschaulinie führt beim Bewegen vom zuletzt gesetzten Punkt zum Mauszeiger.

## Pfad schließen

Klicken Sie auf den **ersten Punkt** des Pfads, um ihn zu einer Schleife zu schließen. Geschlossene Pfade können eine Füllung haben. Das Werkzeug „Verschieben“ kehrt zurück.

## Offene Pfade

Drücken Sie <kbd>Enter</kbd> oder <kbd>Escape</kbd>, um den aktuellen Pfad als offenen Pfad zu übernehmen. Auch ein Wechsel zu einem anderen Werkzeug schließt ihn ab. Offene Pfade werden nicht gefüllt.

## Vektornetze

Pfade in Pairdraw sind Vektornetze, ein flexibleres Modell als einfache Punktlisten, das verzweigte Pfade und komplexe Strukturen erlaubt. Figma verwendet dasselbe Modell, daher bleiben Pfade in `.fig`-Dateien beim Hin- und Rückweg exakt erhalten.

## Bleistift

Drücken Sie <kbd>⇧</kbd><kbd>P</kbd> oder wählen Sie **Bleistift** im Menü des Zeichenstifts im Dock, um freihand zu zeichnen. Jeder Strich wird zu einer eigenen Vektorebene, geglättet zu Kurven, die Sie wie jeden anderen Pfad bearbeiten können, und der Bleistift bleibt für den nächsten Strich aktiv.

- Zoomen Sie hinein, um mehr Details zu behalten: Die Kurve folgt Ihrem Strich bis auf wenige Bildschirmpixel genau.
- Halten Sie <kbd>Shift</kbd>, um vom Punkt, an dem Sie die Taste gedrückt haben, gerade, horizontal oder vertikal zu zeichnen.
- Beenden Sie einen Strich dort, wo er begonnen hat, um ihn zu einer Schleife zu schließen.
- Ein Strich kommt in den Rahmen, der ihn vollständig enthält, sonst auf die Seite.
- Neue Striche heben sich von dem ab, worauf sie gezeichnet werden. Ändern Sie die Kontur des zuletzt gezeichneten Strichs, behält der Bleistift diesen Stil bei.

## Tastenkürzel

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Zeichenstift | <kbd>P</kbd> | <kbd>P</kbd> |
| Bleistift | <kbd>⇧</kbd><kbd>P</kbd> | <kbd>Shift</kbd> + <kbd>P</kbd> |
| Offenen Pfad übernehmen | <kbd>Enter</kbd> oder <kbd>Escape</kbd> | <kbd>Enter</kbd> oder <kbd>Escape</kbd> |

## Tipps

- Halten Sie beim Ziehen <kbd>⌘</kbd>/<kbd>Strg</kbd>, um die Griffe auf einer Linie zu halten, oder <kbd>Option</kbd>/<kbd>Alt</kbd>, um einen Griff allein zu bewegen.
- Ziehen Sie beim Setzen eines Kurvenpunkts weiter, um die Kurve breiter zu machen.
- Nach dem Erstellen eines Pfads passen Sie Füllung, Kontur und Effekte im Eigenschaften-Panel an.
