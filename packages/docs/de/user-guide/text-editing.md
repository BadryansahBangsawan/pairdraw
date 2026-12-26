---
title: Text bearbeiten
description: Text in Pairdraw mit Formatierung, Schriften und Bearbeitung direkt auf der Arbeitsfläche erstellen und bearbeiten.
play: text
---

# Text bearbeiten

Erstellen Sie Textobjekte und bearbeiten Sie sie direkt auf der Arbeitsfläche, mit voller Unterstützung für formatierten Text.

<PlayCanvas />

## Text erstellen

Drücken Sie <kbd>T</kbd>, um das Textwerkzeug zu aktivieren, und klicken Sie auf die Arbeitsfläche. Ein leeres Textobjekt mit blinkendem Cursor erscheint; Sie können sofort lostippen.

## Direkt bearbeiten

Doppelklicken Sie auf ein vorhandenes Textobjekt, um es direkt zu bearbeiten, oder wählen Sie es aus und drücken Sie <kbd>Enter</kbd>. Ein Klick außerhalb des Textobjekts oder <kbd>Escape</kbd> übernimmt die Änderungen und beendet die Bearbeitung.


## Cursor bewegen

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Nach links/rechts | <kbd>←</kbd> / <kbd>→</kbd> | <kbd>←</kbd> / <kbd>→</kbd> |
| Nach oben/unten | <kbd>↑</kbd> / <kbd>↓</kbd> | <kbd>↑</kbd> / <kbd>↓</kbd> |
| Wortweise | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Strg</kbd> + <kbd>←</kbd> / <kbd>Strg</kbd> + <kbd>→</kbd> |
| Zum Zeilenanfang/-ende | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Pos1</kbd> / <kbd>Ende</kbd> |

Halten Sie mit einer beliebigen Bewegungstaste <kbd>Shift</kbd>, um die Auswahl zu erweitern.

## Text auswählen

- **Klicken** in ein Textobjekt setzt den Cursor.
- **Klicken und Ziehen** markiert einen Textbereich.
- **Doppelklicken** auf ein Wort wählt es aus.
- **Dreifachklicken** wählt den gesamten Text des Objekts aus.

## Formatierung

Formatieren Sie markierten Text oder, wenn nichts markiert ist, schalten Sie den Stil für das gesamte Objekt um.

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Fett | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Strg</kbd> + <kbd>B</kbd> |
| Kursiv | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Strg</kbd> + <kbd>I</kbd> |
| Unterstrichen | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Strg</kbd> + <kbd>U</kbd> |

Durchgestrichen hat kein Tastenkürzel; verwenden Sie die Schaltfläche **S**.

Die Formatierung gilt pro Zeichen.

Die Schaltflächen **B / I / U / S** stehen unter **Textdetails** im Eigenschaften-Panel. Ist **Textdetails** ausgeblendet, fügen Sie es über das Menü **…** des Panels hinzu.

## Links

Text kann auf eine Webseite oder eine E-Mail-Adresse verlinken, für den gesamten Text oder für ausgewählte Zeichen. Wenn die Ebene ausgewählt ist, wählen Sie **Link hinzufügen** unter **Textdetails** im Eigenschaften-Panel oder im Menü der Arbeitsfläche. Der Link-Editor öffnet sich unter dem Text: Geben Sie eine Adresse ein — eine reine Domain oder `name@host` erhält ihr `https://` bzw. `mailto:` — und drücken Sie <kbd>Enter</kbd>, um sie zu übernehmen, oder <kbd>Escape</kbd>, um ohne Änderungen zu schließen. Der Editor bearbeitet den Link später auch und entfernt ihn.

Ein ⌘-Klick (Strg-Klick unter Windows und Linux) auf einen Link auf der Arbeitsfläche öffnet ihn.

## Bearbeiten

| Aktion | macOS | Windows / Linux |
|--------|-------|-----------------|
| Wort vor dem Cursor löschen | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Strg</kbd> + <kbd>Backspace</kbd> |
| Bis zum Zeilenanfang löschen | <kbd>⌘</kbd><kbd>⌫</kbd> | — |
| Ausschneiden | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Strg</kbd> + <kbd>X</kbd> |
| Kopieren | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Strg</kbd> + <kbd>C</kbd> |
| Einfügen | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Strg</kbd> + <kbd>V</kbd> |

## Größenänderung und Kürzung

Die Steuerung **Größenänderung** (**Wachsen**, **Umbruch**, **Fest**) legt fest, wie das Textfeld seinem Inhalt folgt:

- **Automatische Breite** — das Feld wächst, damit jede Zeile in eine Zeile passt (Figmas automatische Breiten- und Höhenanpassung).
- **Automatische Höhe** — die Breite bleibt fest, und das Feld wächst in die Höhe, wenn der Text umbricht.
- **Fest** — das Feld behält die Größe, die Sie ihm geben.

**Kürzung** unter **Textdetails** schneidet Text ab, der über das Feld hinausgeht: **Auslassung am Ende** fügt eine Ellipse hinzu, und **Maximale Zeilen** begrenzt, wie viele Zeilen gezeichnet werden, bevor gekürzt wird.

## Schriftauswahl

Öffnen Sie die Schriftauswahl im Bereich „Schrift“ des Eigenschaften-Panels, um die Schriftfamilie zu ändern. Die Auswahl bietet:

- **Suchfilter:** Tippen grenzt die Schriftliste ein.
- **Schriftvorschau:** Jeder Schriftname wird in seiner eigenen Schrift dargestellt.
- **Filter:** zeigen die Schriften der Datei, des Computers oder Online-Schriften.
- **Aktuelle Schrift:** mit einem Häkchen markiert.

## Schriftfamilie aus Variablen

Eine Schriftfamilie kann aus einer String-Variable kommen. Wählen Sie im Bereich „Schrift“ **Variable anwenden** und wählen Sie eine Variable, deren Wert der Name einer Schriftfamilie ist. Der Text folgt dann der Variable: Ein Wechsel des Variablenmodus oder eine Änderung ihres Werts ändert die Familie, und der Editor lädt die Schriften der neuen Familie.

## Text auf einem Pfad

Aus Figma importierte Text-auf-Pfad-Ebenen behalten ihre gekrümmte Glyphenanordnung. Das unterstützt vorhandene importierte Pfadtext-Ebenen; ein eigenes Zeichenwerkzeug, um Text an einen neuen Pfad zu hängen, gibt es nicht.

## Schriftschnitt

Den Schriftschnitt ändern Sie im Bereich „Schrift“ des Eigenschaften-Panels. Welche Schnitte verfügbar sind, hängt von der gewählten Schriftfamilie ab (zum Beispiel Regular, Medium, Bold, Black).

## Variable Schriften

Ist die Schrift des Textes variabel, etwa Inter, listet **Textdetails** ihre Achsen (Stärke, optische Größe, Breite und weitere, die die Schrift hat). Geben Sie einen Wert ein oder ziehen Sie, um ihn zu setzen. Die optische Größe zeigt **Automatisch**, solange sie der Schriftgröße folgt; setzen Sie einen Wert oder wählen Sie **Fest**, um sie zu halten.

## Schriftquellen

- **Standardschrift:** Inter wird mit der App geliefert.
- **Systemschriften:** die auf Ihrem Computer installierten Schriften.
- **Online-Schriften:** Google Fonts, Fontsource, Bunny Fonts und Fontshare.

Schalten Sie **Fehlende Schriften laden** ein oder aus und wählen Sie Anbieter unter **Einstellungen → Schriften**, die das Zahnrad im Bereich „Schrift“ öffnet.

## Dokumentschriften

Ziehen Sie eine TTF-, OTF-, WOFF- oder WOFF2-Datei auf die Arbeitsfläche, um ihre Familie in das Dokument selbst aufzunehmen: Sie erscheint in der Schriftauswahl und reist in der `.fig`-Datei mit. Schriften, die das Dokument mitbringt, brauchen keine Installation und keinen Anbieter.

## Fehlende Schriften und Ersatzschriften

Kann eine angeforderte Familie oder ein Schnitt nicht geladen werden, zeigt Pairdraw eine Warnung, statt stillschweigend eine Ersatzschrift zu zeichnen.

Klappen Sie die Warnung auf, um jeden betroffenen Schnitt und seinen aktiven Ersatz zu sehen. Mit **Ebenen auswählen** finden Sie alle betroffenen Textobjekte, mit **Schriften ersetzen** tauschen Sie einen Schnitt gegen einen verfügbaren, und mit **Schriften erneut laden** versuchen Sie es nach einer Änderung des Netzwerkzugangs oder der Anbietereinstellungen erneut.

## Schriften ersetzen

**Schriften ersetzen** öffnet sich aus der Warnung zu fehlenden Schriften und aus der Fußzeile jedes Schriftfamilienmenüs. Die Liste zeigt jede Familie und jeden Schnitt, den das Dokument verwendet, fehlende zuerst, und die Zahl der Textebenen, die damit gezeichnet werden. Fehlende Schnitte sind standardmäßig ausgewählt und zeigen auf Inter Regular; jede Zeile lässt sich abwählen oder auf eine andere Familie und einen anderen Schnitt richten.

Das Anwenden ändert jede Stelle, an der der Ausgangsschnitt vorkommt — die eigene Schrift jeder Textebene, jeden Zeichenbereich, der sie überschreibt, und Textstile — in einem Schritt, der sich rückgängig machen lässt. Andere Schriften behalten ihre Zeichenbereiche.

## Tipps

- Formatierungen bleiben beim Öffnen und Speichern von `.fig`-Dateien erhalten.
- Wie Textüberschreibungen in Komponenteninstanzen funktionieren, beschreibt [Komponenten](./components).
