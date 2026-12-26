---
layout: doc
title: Automatisierung
description: Coding-Agenten, CLI, JSX-Renderer, MCP-Server und das Vue SDK.
---

# Automatisierung

Pairdraw behandelt Designdateien als Daten. Formen erstellen, Füllungen setzen, Auto-Layout verwalten und Ressourcen exportieren funktioniert auch im Terminal, aus Coding-Agenten und aus Code heraus.

## Die größere Idee

Pairdraw soll nicht nur eine Design-App sein.

Es soll auch ein Baukasten sein: etwas, das Sie in andere Produkte einbetten, mit einer eigenen Oberfläche versehen und für Bearbeitungsabläufe nutzen können, die zu Ihrem eigenen Fachgebiet passen.

Deshalb sind die Automatisierungsschnittstellen wichtig. Mit der CLI, dem JSX-Renderer, dem MCP-Server und dem SDK bauen Sie auf denselben Designdateien auf wie die App.

## Coding-Agenten

Der Coding-Agent, den Sie schon nutzen, etwa Claude Code, Codex, Gemini oder Cursor, zeichnet im geöffneten Dokument. Sie sehen seinen Zeiger auf der Arbeitsfläche, folgen ihm, beantworten seine Fragen und nehmen jeden Schritt zurück.

[Coding-Agenten →](/programmable/coding-agents)

## Vue SDK

Bauen Sie mit dem Vue SDK eigene Editoren für das Web. Das SDK stellt Editor-Kontext, Anbindung der Arbeitsfläche, Auswahlzustand, Befehlsmodelle, Composables für Eigenschaftspanels und Headless-Primitive bereit.

[Vue SDK →](./sdk/)

## JSX-Renderer

Beschreiben Sie eine Oberfläche als JSX — dieselbe Syntax, die Sprachmodelle bereits aus React kennen. Ein einziger Aufruf kann einen vollständigen Komponentenbaum aus Rahmen, Text, Auto-Layout, Füllungen und Konturen erstellen. Kompakt, deklarativ und vergleichbar.

In der Gegenrichtung exportiert Pairdraw jede Auswahl zurück als JSX mit Tailwind-Klassen — nützlich für die Übergabe an die Entwicklung oder um Designs wieder in ein Sprachmodell einzuspeisen.

[JSX-Renderer →](./jsx-renderer)

## CLI

Die CLI untersucht, prüft, exportiert und analysiert Designdokumente ohne geöffneten Editor. Sie listet Seiten auf, sucht Objekte, extrahiert Designtoken, findet Layout- und Barrierefreiheitsprobleme und rendert PNG — alles im Terminal mit maschinenlesbarer JSON-Ausgabe.

Die CLI erreicht außerdem die laufende App, sodass Sie Dokumente öffnen, speichern und wechseln, Änderungen rückgängig machen und Einstellungen ändern können, während Sie die App benutzen.

[Dateien untersuchen](./cli/inspecting) · [Export](./cli/exporting) · [Designs analysieren](./cli/analyzing) · [Skripte](./cli/scripting) · [App steuern](/programmable/cli/app-control)

## MCP-Server

Verbinden Sie Claude Code, Cursor, Windsurf oder jeden anderen MCP-kompatiblen Client mit Pairdraw. Der Server läuft in der App und bietet 40 Werkzeuge zum Lesen, Erstellen und Ändern von Designs, über stdio oder HTTP.

[MCP-Server →](/programmable/mcp-server)

## Warum offen? {#why-open}

Figma ist eine geschlossene Plattform. Sein MCP-Server bietet bisher nur eine Beta, die über `use_figma` in die Zeichenfläche schreibt; der Browserzugriff über CDP wurde mit Version 126 abgeschaltet. Designdateien liegen in einem proprietären Format auf fremden Servern. Die Plugin-Entwicklung erfordert eine eigene Laufzeitumgebung mit eingeschränkten APIs.

Pairdraw ist die Alternative: Open Source, MIT-lizenziert, lokal, ohne Abrechnung pro Platz oder Nutzung, funktioniert mit jedem MCP-Client und liest und schreibt `.fig`-Dateien, die Ihnen gehören. Ihre Designdateien gehören Ihnen — untersuchen Sie sie, wandeln Sie sie um, verarbeiten Sie sie in CI oder übergeben Sie sie einem Sprachmodell. Ohne um Erlaubnis zu fragen.
