# Figma-Kompatibilität

Vergleich der Funktionen von Figma Design, Funktion für Funktion, mit dem aktuellen Stand von Pairdraw.

::: tip Status
✅ Unterstützt — funktioniert vollständig · 🟡 Teilweise — Grundfunktion vorhanden, einzelne Teile fehlen · 🔲 Noch nicht umgesetzt
:::

**Abdeckung:** 142 von 158 Funktionen berücksichtigt — 122 ✅ vollständig, 20 🟡 teilweise und 16 🔲 noch nicht umgesetzt. Stand: 2026-12-26.

## Oberfläche und Navigation

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Werkzeugleiste mit Designwerkzeugen | ✅ | Werkzeugdock unten: Verschieben, Rahmen/Abschnitt, Formen, Stift/Bleistift, Text, Hand und Kommentar; anpassbar, mit Symbolauswahl |
| Ebenen-Panel (linke Seitenleiste) | ✅ | Registerkarte **Ebenen** im linken Panel: Baumansicht mit Auf- und Zuklappen, Neuordnen durch Ziehen und Sichtbarkeitsschalter; einstellbare Breite |
| Seiten-Panel                              | ✅     | Seiten hinzufügen, löschen und umbenennen; eigener Ansichtszustand pro Seite                                                                                                                                                                                                                      |
| Eigenschaften-Panel (rechte Seitenleiste) | ✅ | Darstellung, Füllung, Kontur, Effekte, Typografie, Layout, Layout-Hilfslinien, Einschränkungen, Position, Maske, Komponenteneigenschaften, Auswahlfarben und Export; einstellbare Breite |
| Zoomen und Verschieben                    | ✅     | <kbd>Ctrl</kbd> + Mausrad, Zwei-Finger-Zoom, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100 %) / <kbd>⌘</kbd><kbd>1</kbd> (alles einpassen) / <kbd>⌘</kbd><kbd>2</kbd> (Auswahl), <kbd>Space</kbd> + Ziehen, mittlere Maustaste, Handwerkzeug (<kbd>H</kbd>) |
| Lineale                                   | ✅     | Lineale oben und links mit hervorgehobenem Auswahlbereich und Koordinatenanzeige                                                                                                                                                                                                                  |
| Hintergrundfarbe der Arbeitsfläche        | ✅     | Eigener Hintergrund pro Seite über das Eigenschaften-Panel                                                                                                                                                                                                                                        |
| Hilfslinien                               | ✅     | Aus den Linealen auf die Arbeitsfläche oder in Rahmen ziehen; auswählen, verschieben, duplizieren, löschen und rückgängig machen; in `.fig` gespeichert                                                                                                                                           |
| Aktionsmenü / Befehlspalette | ✅ | <kbd>⌘</kbd><kbd>K</kbd> öffnet **Suchen oder ausführen** mit Editor- und App-Aktionen |
| Kontextmenü                               | ✅     | Rechtsklick mit Aktionen für Zwischenablage, Reihenfolge, Gruppen, Komponenten, Sichtbarkeit, Sperre und Verschieben auf eine andere Seite                                                                                                                                                        |
| Tastenkürzel | 🟡 | Werkzeuge, Zoomwerkzeug, Bearbeiten, boolesche Operationen, Reduzieren, Masken, Komponenten, Ausrichten, Stapelreihenfolge, Navigation und Textformatierung; änderbar unter **Einstellungen → Tastenkürzel** |
| Suchen und Ersetzen                       | 🟡     | **Ebenen suchen** (<kbd>⌘</kbd><kbd>F</kbd>) durchsucht die Ebenen der angezeigten Seite nach Namen; keine Textsuche und kein Ersetzen                                                                                                                                                            |
| Ebenenkonturen                            | 🔲     | Drahtgitteransicht aller Ebenen                                                                                                                                                                                                                                                                   |
| Eigene Dateiminiaturen                    | 🔲     | Gespeicherte Dateien zeigen ihre erste Seite als Vorschau, wie Figma ohne Cover-Seite; keine Auswahl der Miniatur                                                                                                                                                                                 |
| Schrittweiten der Pfeiltasten | ✅ | Kleine und große Schrittweite unter **Pfeiltasten** in **Einstellungen → Arbeitsfläche**, standardmäßig 1 px und 10 px |
| App-Menü | ✅ | Menüs Datei, Bearbeiten, Ansicht, Objekt, Text und Anordnen |
| KI-Werkzeuge | 🟡 | Coding-Agenten arbeiten über den eingebauten MCP-Server am geöffneten Dokument; Stockfotos, Bildvektorisierung sowie Bildgenerierung, Entfernen und Ersetzen des Hintergrunds und SVG-Generierung mit eigenen Schlüsseln für Bilddienste; kein eingebauter Chat und keine KI-Suche |

## Ebenen und Formen

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Formwerkzeuge (Rechteck, Ellipse, Linie, Polygon, Stern) | ✅     | Alle Grundformen; Seitenzahl des Polygons und Innenradius des Sterns einstellbar                                                                                                                                                                        |
| Rahmen                                                   | ✅     | Beschnitt des Inhalts, eigenes Koordinatensystem sowie Erstellung und Größenvorlagen wie in Figma                                                                                                                                                       |
| Gruppen                                                  | ✅     | <kbd>⌘</kbd><kbd>G</kbd> gruppiert, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> hebt die Gruppierung auf                                                                                                                                                       |
| Abschnitte                                               | ✅     | Titelbeschriftung, automatische Übernahme überlappender Objekte und Textfarbe abhängig von der Helligkeit                                                                                                                                               |
| Bogenwerkzeug (Bögen, Halbkreise, Ringe)                 | ✅     | `arcData` mit Start- und Endwinkel sowie Innenradius                                                                                                                                                                                                    |
| Masken                                                   | ✅     | **Als Maske verwenden** (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>); Alpha-, Vektor- und Luminanzmasken im Abschnitt **Maske**                                                                                                                               |
| Ebenentypen und Hierarchie | ✅ | Verschachtelter Ebenenbaum mit den Ebenentypen von Figma |
| Ebenen auswählen                                         | ✅     | Klick, Shift-Klick und Rahmenauswahl                                                                                                                                                                                                                    |
| Ausrichtung und Position                                 | ✅     | Position, Drehung und Maße im Eigenschaften-Panel                                                                                                                                                                                                       |
| Objekte kopieren und einfügen | ✅ | Gewöhnliche Zwischenablage und Figmas Kiwi-Binärformat; Kopieren als Text/SVG/PNG/JSX/HTML |
| Ebenen proportional skalieren | 🟡 | Ziehen mit Shift behält die Proportionen; das Skalierwerkzeug (<kbd>K</kbd>) skaliert Konturen, Effekte und Text mit |
| Ebenen sperren und entsperren                            | ✅     | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> schaltet die Sperre um; gesperrte Objekte lassen sich auf der Arbeitsfläche weder auswählen noch verschieben                                                                                                       |
| Sichtbarkeit umschalten                                  | ✅     | Augensymbol im Ebenen-Panel und Tastenkürzel <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd>                                                                                                                                                                       |
| Ebenen umbenennen                                        | ✅     | Doppelklick zum direkten Umbenennen im Ebenen-Panel; <kbd>Enter</kbd>, <kbd>Escape</kbd> oder Verlassen des Felds schließt ab                                                                                                                           |
| In den Vordergrund / in den Hintergrund                  | ✅     | Tastenkürzel ] und [; auch im Kontextmenü                                                                                                                                                                                                               |
| Auf andere Seite verschieben                             | ✅     | Ausgewählte Objekte über das Kontextmenü zwischen Seiten verschieben                                                                                                                                                                                    |
| Einschränkungen (responsive Größenänderung)              | ✅     | Links, rechts, Mitte, Strecken und Skalieren je Achse im Abschnitt **Einschränkungen**; greifen bei Größenänderung des Elternobjekts, auch in Instanzen                                                                                                 |
| Intelligente Auswahl (Verteilen/Ausrichten)              | 🟡     | Ausrichten, Verteilen und **Aufräumen** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) über das Panel und das Menü **Anordnen**; keine Abstandsgriffe der intelligenten Auswahl                                                                            |
| Layout-Hilfslinien (Spalten, Zeilen, Raster)             | ✅     | Raster, Spalten und Zeilen in Rahmen mit Anzahl, Typ, Rand, Spaltenabstand und Farbe; Rasterstile; mehrere Rahmen gleichzeitig                                                                                                                          |
| Abstände zwischen Ebenen messen                          | ✅     | <kbd>⌥</kbd> halten und mit der Maus darüberfahren zeigt die Abstände zur Auswahl                                                                                                                                                                       |
| Objekte gemeinsam bearbeiten                             | ✅     | Eigenschaften-Panel für Mehrfachauswahl: Position, Größe, Darstellung, Füllung, Kontur und Effekte über mehrere Objekte hinweg bearbeiten; gemeinsame Werte erscheinen normal, abweichende als „Gemischt“                                               |
| Übereinstimmende Objekte finden                          | 🔲     | Ähnliche Ebenen suchen                                                                                                                                                                                                                                  |
| Eigenschaften kopieren und einfügen                      | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> über die Systemzwischenablage, auch von und nach Figma: Füllungen, Konturen, Effekte, Ecken, Stile, Variablen, Auto Layout zwischen Rahmen und Textstil zwischen Textebenen |
| Eltern-Kind-Beziehungen                                  | ✅     | Vollständige Hierarchie mit `parentIndex`, neues Elternobjekt durch Ziehen                                                                                                                                                                              |

## Vektorwerkzeuge

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Vektornetze                                                             | ✅     | Figma-kompatibles Modell, keine einfachen Pfade                                                                                                                                         |
| Stiftwerkzeug                                                           | ✅     | Eckpunkte, Bézierkurven, offene und geschlossene Pfade                                                                                                                                  |
| Bleistiftwerkzeug                                                       | ✅     | Freihandstriche werden zu Kurven geglättet, <kbd>⇧</kbd> für gerade Linien                                                                                                              |
| Vektorebenen bearbeiten                                                 | 🟡     | Punkte, Griffe, Segmente und Flächen auswählen und ziehen; <kbd>⌘</kbd> biegt; Löschen trennt Pfade auf; der Stift verlängert sie; keine Spiegelung und keine Eckeinstellungen je Punkt |
| Boolesche Operationen (Vereinen, Subtrahieren, Schneiden, Ausschließen) | ✅     | Menü **Objekt** (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) und Steuerelement im Panel; die Ergebnisse bleiben bearbeitbare boolesche Ebenen    |
| Ebenen abflachen                                                        | ✅     | **Abflachen** (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) im Menü **Objekt** und im Kontextmenü der Arbeitsfläche                                                                            |
| Konturen in Pfade umwandeln                                             | ✅     | **Kontur in Pfad umwandeln** ersetzt jede Ebene mit Kontur durch ihre Füllung und einen Konturvektor; Drehung, Deckkraft und Effekte bleiben erhalten                                   |
| Text in Pfade umwandeln                                                 | ✅     | **Text in Pfade umwandeln** macht aus Text Glyphenvektoren aus den Umrissen der Schrift                                                                                                 |
| Formerstellungswerkzeug                                                 | 🔲     | Interaktives Werkzeug für boolesche Operationen                                                                                                                                         |
| Pfad versetzen                                                          | 🔲     | Vektorpfad nach innen oder außen versetzen                                                                                                                                              |
| Pfad vereinfachen                                                       | 🔲     | Anzahl der Vektorpunkte verringern                                                                                                                                                      |

## Text und Typografie

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Textwerkzeug und Bearbeitung | ✅ | Bearbeiten auf der Arbeitsfläche, Cursor, Auswahl und Wortauswahl, Ziehen zum Auswählen, Doppel- und Dreifachklick, formatierte Textbereiche (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, Schaltfläche **S**) |
| Text auf Pfad                                     | 🟡     | Importiert, rendert, wählt aus, skaliert, bearbeitet und exportiert Figma-`TEXT_PATH`; zum Bearbeiten einzelner Zeichen müssen die Umrisse der verwendeten Schrift lokal verfügbar sein                                                                         |
| Textdarstellung (Paragraph API) | ✅ | Absatzlayout von Skia für Shaping, Zeilenumbruch und Metriken |
| Schriften laden (Systemschriften) | ✅ | Standardschrift Inter, installierte Systemschriften und heruntergeladene Webschriften |
| Schriftfamilie und Schnitt | ✅ | Schriftwahl mit Suche und Mustern; Schnittwahl im Eigenschaften-Panel |
| Schriftgröße und Zeilenhöhe                       | ✅     | Im Abschnitt **Typografie** bearbeitbar                                                                                                                                                                                                                         |
| Textausrichtung                                   | ✅     | Links, zentriert, rechts und Blocksatz; vertikal oben, Mitte und unten                                                                                                                                                                                          |
| Textstile | 🟡 | Formatierung einzelner Zeichen beim Bearbeiten; wendet benannte Textstile aus `.fig`, Bibliotheken und Design-Tokens an und erstellt einen aus der Auswahl; keine Oberfläche zum Bearbeiten eines Stils |
| Größenmodi für Text (automatisch, fest, anpassen) | ✅     | **Automatische Breite**, **Automatische Höhe** und **Fest** im Abschnitt **Layout**                                                                                                                                                                             |
| Aufzählungen und nummerierte Listen               | ✅     | Verschachtelte Aufzählungen und nummerierte Listen mit Listen- und Absatzabstand und hängenden Markierungen; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd>                                                                                                |
| Links im Text | ✅ | Web- oder E-Mail-Link auf einem ganzen Text oder einem Bereich im Typografie-Panel oder im Menü der Arbeitsfläche hinzufügen, ändern und entfernen; Links bleiben über `.fig`, Zwischenablage und HTML erhalten |
| Emojis und Sonderzeichen                          | ✅     | Farbige Emojis werden mit der System-Emoji-Schrift gezeichnet, als ein Zeichen bearbeitet und bleiben in `.fig` und der Zwischenablage erhalten                                                                                                                 |
| OpenType-Funktionen                               | 🟡     | Jede in einer Datei gesetzte Funktion wird dargestellt und bleibt erhalten; das Panel schaltet nur Ligaturen, kontextuelle Alternativen und Unterschneidung                                                                                                     |
| Variable Schriften | ✅ | Benannte Stile werden mit ihren Achsenwerten gezeichnet, und die optische Größe folgt wie in Figma der Schriftgröße; der Bereich Typografie setzt jede Achse, die optische Größe lässt sich von Hand festlegen |
| CJK-Text                                          | ✅     | Sprachabhängige CJK-Ersatzschriften werden vor dem ersten Zeichnen geladen, einschließlich traditionellem Chinesisch und aufgeteilten Webschriften                                                                                                              |
| RTL-Text                                          | ✅     | Textrichtung automatisch, LTR oder RTL mit arabischer Formung; Auto Layout verläuft von rechts nach links                                                                                                                                                       |
| Icon-Schriften | ✅ | Material Symbols werden aus Googles variablen Schriften in jeder Stärke, Füllung und Grad gezeichnet; die Symbolauswahl ergänzt Iconify-Sets |

## Farben, Verläufe und Bilder

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Farbwähler (HSV)                        | ✅     | Farbfläche, Farbton- und Alpha-Regler, Hex sowie Felder für RGB, HSL, HSB und OkHCL                                        |
| Volltonfüllungen                        | ✅     | Hex-Farbe mit Deckkraft                                                                                                    |
| Linearer Verlauf                        | ✅     | Farbstopps und Transformationsgriffe                                                                                       |
| Radialer Verlauf | ✅ | Mit Skia-Shadern gerendert |
| Winkelverlauf                           | ✅     | Konischer Verlauf (Sweep)                                                                                                  |
| Diamantverlauf                          | ✅     | Rautenförmiger Verlauf mit vier Punkten                                                                                    |
| Bildfüllungen                           | ✅     | **Füllen**, **Einpassen**, **Zuschneiden** und **Kacheln**, mit Kachelgröße und Drehung um 90°                             |
| Musterfüllungen                         | 🟡     | Aus Figma importierte Musterfüllungen werden dargestellt und bleiben erhalten; keine Auswahl zum Erstellen oder Bearbeiten |
| Mischmodi                               | ✅     | Mischmodi für Ebenen, Füllungen und Effekte, mit Durchreichen (Pass through) für Gruppen und Rahmen                        |
| Bilder und Videos hinzufügen            | 🟡     | PNG, JPEG, GIF, WebP, AVIF und SVG auf die Arbeitsfläche ziehen oder einfügen; kein Video                                  |
| Bildeigenschaften anpassen | ✅ | Belichtung, Kontrast, Sättigung, Temperatur, Tönung, Lichter und Tiefen |
| Bild zuschneiden | ✅ | **Bild zuschneiden** in der Auswahl der Bildfüllung schneidet auf der Arbeitsfläche zu |
| Pipette                                 | ✅     | <kbd>I</kbd> oder die Schaltfläche im Farbwähler; nimmt die gerenderte Arbeitsfläche mit einer Lupe der Pixel unter dem Zeiger auf, <kbd>Alt</kbd> zielt auf die Kontur |
| Farben in gemischter Auswahl bearbeiten | ✅     | **Auswahlfarben** ändert eine Farbe überall in einer Mehrfachauswahl                                                       |
| Farbmodelle (RGB, HSL, HSB, Hex)        | ✅     | Felder für Hex, RGB, HSL, HSB und OkHCL mit Warnung bei Farben außerhalb des Farbraums                                     |

## Effekte und Eigenschaften

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Schlagschatten | ✅ | Versatz, Unschärferadius und Farbe |
| Innerer Schatten                                | ✅     | Nach innen gerichteter Schatten                                                                                                                 |
| Ebenenunschärfe                                 | ✅     | Gaußsche Unschärfe auf der Ebene                                                                                                                |
| Hintergrundunschärfe                            | ✅     | Macht den Inhalt hinter der Ebene unscharf                                                                                                      |
| Vordergrundunschärfe                            | ✅     | Unschärfe im Vordergrund                                                                                                                        |
| Konturstärke                                    | ✅     | Im Eigenschaften-Panel einstellbar                                                                                                              |
| Linienenden (rund, eckig, Pfeil)                | ✅     | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL`                                                                                   |
| Linienverbindungen (Gehrung, abgeschrägt, rund) | ✅     | Alle drei Verbindungsarten                                                                                                                      |
| Strichmuster                                    | ✅     | Muster aus Strich und Lücke                                                                                                                     |
| Konturausrichtung                               | ✅     | Innen, Mitte und Außen mit beschnittbasiertem Rendering wie in Figma                                                                            |
| Separate Konturstärke pro Seite | ✅ | Felder Oben/Rechts/Unten/Links unter **Strichseiten** |
| Eckenradius                                     | ✅     | Einheitlicher Radius oder Radius je Ecke mit Umschalter im Eigenschaften-Panel; Griffe auf der Arbeitsfläche für Rechtecke, Polygone und Sterne |
| Eckenglättung (iOS-Stil)                        | ✅     | Regler **Eckenglättung** im Abschnitt **Darstellung**; geglättete Ecken werden wie in Figma gerendert, gestrichelt und bleiben erhalten         |
| Mehrere Füllungen und Konturen pro Ebene        | ✅     | Beliebig viele Füllungen und Konturen hinzufügen, entfernen, ausblenden und mischen; Konturen können Verläufe und Bilder verwenden              |

## Auto Layout

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Horizontaler und vertikaler Fluss | ✅ | Flexbox-Layout |
| Auto Layout umschalten (<kbd>⇧</kbd><kbd>A</kbd>) | ✅     | Auf einem Rahmen umschalten oder die Auswahl einschließen                                                                                                   |
| Abstand zwischen Kindern                          | ✅     | Im Eigenschaften-Panel einstellbar                                                                                                                          |
| Innenabstand (einheitlich und je Seite)           | ✅     | Alle vier Seiten unabhängig voneinander                                                                                                                     |
| Verteilung (justify content)                      | ✅     | Anfang, Mitte, Ende und gleichmäßige Verteilung (space-between); „Abstand ringsum“ (space-around) gibt es nur in Pairdraw, Figma liest es als space-between |
| Ausrichtung (align items)                         | ✅     | Anfang, Mitte, Ende und Strecken                                                                                                                            |
| Größe der Kinder (fest, füllen, anpassen)         | ✅     | Größenmodus je Kind                                                                                                                                         |
| Umbruch                                           | ✅     | Flex-Umbruch für mehrzeilige Anordnungen                                                                                                                    |
| Grid als Auto-Layout-Fluss | ✅ | Rasterlayout mit Spalten- und Zeilenspuren, Abständen und Spans |
| Kombinierte Flüsse (verschachtelt)                | ✅     | Verschachtelte Auto-Layout-Rahmen mit unterschiedlichen Richtungen                                                                                          |
| Neuordnen durch Ziehen im Auto Layout             | ✅     | Sichtbare Einfügemarkierung                                                                                                                                 |
| Mindest- und Höchstbreite und -höhe               | ✅     | Mindest- und Höchstbreite und -höhe im Abschnitt **Layout**, an Zahlenvariablen bindbar                                                                     |

## Komponenten und Designsysteme

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Komponenten erstellen                                 | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> erstellt eine Komponente aus einem Rahmen oder einer Gruppe oder schließt die Auswahl ein; die Oberfläche für Komponenteneigenschaften unterstützt Text, Sichtbarkeit, Instanztausch und Varianten |
| Komponentensätze                                      | ✅     | **Komponentensatz erstellen** fasst Komponenten zusammen; mehrdimensionale, lückenhafte Varianten mit Prüfung auf Duplikate und der Variante oben links als Standard                                                                    |
| Komponenteninstanzen                                  | ✅     | Durchsuchen und Einfügen über **Elemente**, bearbeitbare Komponenteneigenschaften und Überschreibungen, Variantenwechsel, Live-Synchronisierung und Prüfung von Aktualisierungen                                                        |
| Varianten                                             | ✅     | Mehrdimensionale, lückenhafte Kombinationen, Erstellung, Wechsel in Instanzen, Prüfung auf Duplikate und Rückfall auf die Variante oben links                                                                                           |
| Komponenteneigenschaften                              | ✅     | Boolean-, Text-, Instanztausch- und Slot-Eigenschaften; verschachtelte Instanzen freigeben und im Panel neu anordnen                                                                                                                    |
| Weitergabe von Überschreibungen                       | ✅     | Änderungen an der Hauptkomponente gelangen in alle Instanzen; Überschreibungen bleiben erhalten                                                                                                                                         |
| Variablen (Color, Number, String, Boolean) | ✅ | Alle vier Typen im Variableneditor mit Aliasen, Formeln und Werten pro Modus; gebunden an Farben, Größen, Abstände, Typografie, Sichtbarkeit und Text |
| Variablensammlungen und Modi                          | ✅     | Sammlungen mit Modi; einen Modus oder **Automatisch** im Abschnitt **Darstellung** auf Ebenen und Seiten anwenden                                                                                                                       |
| Stile (Farbe, Text, Effekt, Layout) | 🟡 | Füll-, Kontur-, Text-, Effekt- und Rasterstile anwenden, lösen und erstellen; auch Stile aus `.fig`, Bibliotheken und Design-Tokens gelten; keine Oberfläche zum Bearbeiten eines Stils |
| Bibliotheken (veröffentlichen, teilen, aktualisieren) | ✅ | Unveränderliche Revisionen, selektives Veröffentlichen, Aktivieren, gezielte Prüfung von Aktualisierungen, Neuverknüpfen und Speicherung in `.fig` |
| Instanz lösen                                         | ✅     | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> wandelt eine Instanz zurück in einen Rahmen                                                                                                                                                        |
| Zur Hauptkomponente                                   | ✅     | Springt zur Quellkomponente, auch seitenübergreifend                                                                                                                                                                                    |
| Zur Hauptkomponente | ✅ | Springt zur Quellkomponente, auch auf andere Seiten |

## Prototypen

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Prototypverbindungen                          | ✅     | Der Abschnitt **Prototyp** fügt Interaktionen hinzu; die Arbeitsfläche zeigt die Verbindungen einer ausgewählten Ebene als gestrichelte Pfeile; gespeichert als Figma-Prototypreaktionen |
| Auslöser (Klick, Hover, Ziehen usw.)          | 🟡     | **Bei Klick**, **Beim Darüberfahren**, **Beim Drücken**, **Maus hinein**, **Maus hinaus** und **Nach Verzögerung**; keine Zieh- oder Tastenauslöser                                      |
| Aktionen (Navigieren, Überlagern, Scrollen usw.) | 🟡 | Navigieren zu, Überlagerung öffnen, Überlagerung schließen, Zurück, Wechseln zu, Scrollen zu, Variable setzen, Modus wechseln und Bedingung; kein Austauschen der Überlagerung und keine Link-Aktionen |
| Animationen und Übergänge | 🟡 | Sofort, Überblenden und Smart Animate, mit Easing-Voreinstellungen, eigener Bézierkurve und eigener Feder; kein Verschieben, Wegdrücken oder Hineingleiten |
| Smart Animate | 🟡 | Bewegt Position, Größe, Drehung, Deckkraft, Eckenradius und Volltonfüllungen passender Ebenen und blendet den Rest |
| Overlays                                      | 🟡     | Overlay über dem Frame öffnen und schließen; immer an das Fenster angepasst, ohne Position                                                                                               |
| Scrollen und Überlauf | ✅ | Überlauf-Scrollen läuft mit Mausrad und Ziehen; Ebenen können mit dem übergeordneten Element scrollen, fest stehen oder haften |
| Interaktive Komponenten                       | ✅     | **Ändern zu** zwischen Varianten, einmal an der Hauptkomponente festgelegt; **Beim Darüberfahren** und **Beim Drücken** wechseln zurück                                                  |
| Prototypabläufe                               | 🔲     | Benannte Startpunkte                                                                                                                                                                     |
| Variablen in Prototypen | ✅ | Aktionen zum Setzen einer Variable, zum Moduswechsel und Bedingungen |
| Easing- und Federanimationen | ✅ | Easing-Voreinstellungen, eigene Bézierkurve und eigene Feder |
| Prototypen präsentieren und abspielen | 🟡 | Die Vorschau spielt einen Prototyp im Fenster ab, mit Vollbild sowie vorherigem und nächstem Bildschirm; keine Präsentation für andere Personen |

## Import und Export

| Funktion | Status | Hinweise |
| --- | --- | --- |
| `.fig`-Import                       | ✅     | Vollständiger Kiwi-Codec: 605 Schemadefinitionen, rund 590 Felder pro `NodeChange`                                                                                  |
| `.fig`-Export                       | ✅     | Kiwi-Kodierung, Zstd-Kompression und Erzeugung der Miniatur; `COMPONENT`/`COMPONENT_SET` werden für den Rundweg auf `SYMBOL` abgebildet                             |
| Speichern / Speichern unter | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>; native Dialoge |
| Figma-Zwischenablage (Einfügen)     | ✅     | Dekodiert das Kiwi-Binärformat aus der Figma-Zwischenablage                                                                                                         |
| Figma-Zwischenablage (Kopieren)     | ✅     | Kodiert Kiwi-Binärdaten, die Figma lesen kann                                                                                                                       |
| Sketch-Import                       | 🔲     | Einlesen von `.sketch`-Dateien                                                                                                                                      |
| Export als Bild/SVG/PDF | ✅ | PNG, JPG, WEBP, SVG, PDF mit eingebetteten Schriften, soweit sich deren Dateien einbetten lassen, und HTML |
| Versionsverlauf | 🔲 | Keine gespeicherten Versionen |
| Assets zwischen Werkzeugen kopieren | ✅ | Figma-Zwischenablage (Kiwi-Binärformat), Kopieren als Text/SVG/PNG/JSX/HTML |

## Plugin API und Skripte

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Eval-Befehl mit Figma Plugin API | ✅ | `pairdraw eval` in der CLI, für Dateien; die App führt keine Plugins oder Skripte aus |

## Zusammenarbeit und Entwicklermodus

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Kommentare (anheften, Thread, erledigen) | ✅     | Das Kommentarwerkzeug (<kbd>C</kbd>) heftet Threads an Ebenen, mit Antworten, Erledigen und filterbarer Liste; in `.fig` gespeichert                                                                               |
| Echtzeit-Multiplayer | 🔲 | Keine gemeinsame Live-Bearbeitung mit anderen |
| Cursor-Chat                              | 🔲     | Chatblasen direkt am Cursor                                                                                                                                                                                        |
| Verzweigen und Zusammenführen            | 🔲     | Versionszweige für Designdateien                                                                                                                                                                                   |
| Entwicklermodus (Inspektion) | 🟡 | **Code** im Werkzeugdock zeigt die Auswahl als Design-JSX, HTML, Vue oder React mit CSS oder Tailwind; kein Inspektionsmodus mit Maßlinien |
| Code Connect                             | 🔲     | Designkomponenten mit Code verknüpfen                                                                                                                                                                              |
| Code-Snippets                            | 🟡     | Design-JSX, HTML, Vue und React mit CSS oder Tailwind und Token-bewussten Werten; kein Swift, Kotlin oder Compose                                                                                                  |
| Tailwind-CSS-v4-Export                   | ✅     | Export als HTML mit Tailwind-Utility-Klassen aus dem Code-Panel, der CLI oder programmatisch                                                                                                                       |
| Figma for VS Code                        | 🔲     | Integration als Editor-Plugin                                                                                                                                                                                      |
| MCP-Server | ✅ | In die App eingebaut, über stdio und HTTP; Werkzeuge für Dokumente, Ebenen, Variablen, Export, den Browser und Bilddienste |
| CLI-Werkzeuge | ✅ | Befehle, darunter info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool und shell |

## Figma Draw

| Funktion | Status | Hinweise |
| --- | --- | --- |
| Illustrationswerkzeuge | 🔲     | Die spezialisierten Zeichenwerkzeuge von Figma Draw      |
| Mustertransformationen | 🔲     | Sich wiederholende Muster mit Transformationen erstellen |
