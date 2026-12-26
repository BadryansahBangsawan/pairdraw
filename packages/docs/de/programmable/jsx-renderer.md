---
title: JSX-Renderer
description: Bearbeitbare Designs mit derselben deklarativen Authoring-Bibliothek erstellen, die auch Pairdraw-Agenten verwenden.
---

# JSX-Renderer

Das Design-JSX von Pairdraw erzeugt Szenenobjekte, kein Browser-DOM. Mit lesbaren Komponentenbäumen, JavaScript-Ausdrücken und wiederverwendbaren Funktionen lassen sich bearbeitbare Designs aufbauen. Die deklarative Syntax eignet sich für AI-Agenten, Skripte und die wiederholbare Erzeugung von Oberflächen.

## Design erstellen

Das Werkzeug `render` akzeptiert JSX-Zeichenketten über [MCP](/programmable/mcp-server). In Anwendungs- oder Headless-Bibliothekscode importieren Sie `Frame`, `Text` und weitere Authoring-Exporte aus `@pairdraw/design-jsx` und erzeugen die Objekte mit `renderTree` oder `renderJSX` aus `@pairdraw/core/design-jsx`, die Icons, SVG-Umwandlung und Layout ergänzen. Um die Bäume als TSX zu schreiben, setzen Sie in der `tsconfig.json` `"jsxImportSource": "@pairdraw/design-jsx"` zusammen mit `"jsx": "react-jsx"` oder fügen der Datei den Kommentar `/** @jsxImportSource @pairdraw/design-jsx */` hinzu.

Die [gemeinsame Design-Authoring-Referenz](/reference/design-authoring) enthält ausführbare Beispiele, Hinweise zum Layout und die vollständige Übersicht der unterstützten Syntax. Sie wird aus derselben Quelle erzeugt, die Codegen-Prompts und der installierbare Agent-Skill verwenden.

## Elemente

Verwenden Sie Rahmen und Text für den Aufbau, Formobjekte für Grafiken und echte Komponenten und Instanzen für wiederverwendbare Inhalte im Editor. Eine JavaScript-Funktion allein erzeugt keine Komponentenidentität. Siehe die [Übersicht der Elemente](/reference/design-authoring#supported-syntax-inventory).

## Eigenschaften

Für inhaltsabhängige Größen verwenden Sie Hug/Fill und Flex- oder Grid-Layout. Binden Sie semantische Variablen, statt Werte zu kopieren. Siehe [Aufbau und Layout](/reference/design-authoring#composition-and-layout), [Farbe und Text](/reference/design-authoring#paint-text-and-artwork) sowie [Variablen und Komponenten](/reference/design-authoring#variables-and-components).

## Export nach JSX

```sh
pairdraw export design.fig -f jsx                   # Pairdraw format
pairdraw export design.fig -f jsx --style tailwind  # Tailwind classes
```

Exportiertes Pairdraw-JSX kann bearbeitet und erneut in das Dokument gerendert werden. Der Export schreibt ausgeblendete und gesperrte Ebenen, Constraints, Größenbegrenzungen, gestapelte Füllungen, Verlaufs- und Bildfüllungen, Konturen, Effekte, Masken und Variablenbindungen. Das erneute Rendern eines Exports bildet sie daher nach, und `pairdraw diff jsx` zeigt Änderungen an jedem davon. Rich Text mit gemischten Stilen, Vektorpfade, Layoutraster, geteilte Stile und Definitionen von Komponenteneigenschaften werden noch nicht geschrieben. Instanzen werden als Rahmen mit ihrem Inhalt geschrieben, sodass exportiertes JSX für sich allein steht. Siehe [Exporte mit der CLI](./cli/exporting).

## Visueller Vergleich

Mit JSX lassen sich strukturelle Designänderungen wie Code prüfen. Untersuchen Sie Änderungen mit `pairdraw diff jsx` und prüfen Sie danach das tatsächlich gerenderte Ergebnis; ein sauberer struktureller Diff beweist keine visuelle Gleichheit.
