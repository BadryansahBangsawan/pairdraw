---
layout: doc
title: Automatyzacja
description: Agenci programistyczni, CLI, renderer JSX, serwer MCP i Vue SDK.
---

# Automatyzacja

Pairdraw traktuje pliki projektowe jak dane. Tworzenie kształtów, ustawianie wypełnień, zarządzanie automatycznym układem i eksport zasobów działają także z terminala, z agentów programistycznych i z kodu.

## Szersza idea

Pairdraw nie ma być wyłącznie aplikacją do projektowania.

Ma być także zestawem narzędzi: czymś, co można osadzić w innych produktach, opakować własnym interfejsem i wykorzystać do budowy procesów edycji dopasowanych do własnej dziedziny.

Dlatego narzędzia automatyzacji są tak ważne. CLI, renderer JSX, serwer MCP i SDK pozwalają budować na tych samych plikach projektowych co aplikacja.

## Agenci programistyczni

Agent programistyczny, z którego już korzystasz, taki jak Claude Code, Codex, Gemini czy Cursor, rysuje w otwartym dokumencie. Widzisz jego wskaźnik na obszarze roboczym, możesz za nim podążać, odpowiadać na jego pytania i cofnąć każdy krok.

[Agenci programistyczni →](/programmable/coding-agents)

## Vue SDK

Twórz własne edytory w przeglądarce za pomocą Vue SDK. SDK udostępnia kontekst edytora, podłączenie obszaru roboczego, stan zaznaczenia, modele poleceń, composables dla paneli właściwości i komponenty bez narzuconego wyglądu.

[Vue SDK →](./sdk/)

## Renderer JSX

Opisuj interfejs za pomocą JSX — tej samej składni, którą modele językowe znają z Reacta. Jedno wywołanie może utworzyć całe drzewo komponentów z ramkami, tekstem, automatycznym układem, wypełnieniami i obwiedniami. Zapis jest zwięzły, deklaratywny i łatwy do porównywania.

W drugą stronę dowolne zaznaczenie można wyeksportować z powrotem do JSX z klasami Tailwind — to przydatne przy przekazywaniu projektu do implementacji albo przy przekazywaniu projektów z powrotem modelowi językowemu.

[Renderer JSX →](./jsx-renderer)

## CLI

Przeglądaj, sprawdzaj lintem, eksportuj i analizuj dokumenty bez uruchamiania edytora. Wyświetlaj strony, szukaj obiektów, wydobywaj tokeny projektu, wykrywaj problemy z układem lub dostępnością i renderuj do PNG — wszystko z terminala, z wyjściem JSON do przetwarzania maszynowego.

CLI łączy się też z uruchomioną aplikacją, więc podczas pracy możesz otwierać, zapisywać i przełączać dokumenty, cofać zmiany i zmieniać ustawienia.

[Przeglądanie plików](./cli/inspecting) · [Eksport](./cli/exporting) · [Analiza](./cli/analyzing) · [Skrypty](./cli/scripting) · [Sterowanie aplikacją](/programmable/cli/app-control)

## Serwer MCP

Podłącz do Pairdraw Claude Code, Cursor, Windsurf lub dowolnego klienta zgodnego z MCP. Serwer działa wewnątrz aplikacji i udostępnia 39 narzędzi do odczytu, tworzenia i zmieniania projektów, przez stdio lub HTTP.

[Serwer MCP →](/programmable/mcp-server)

## Dlaczego otwartość?

Figma jest platformą zamkniętą. Jej serwer MCP oferuje nadal tylko betę, która zapisuje na kanwie przez `use_figma`; dostęp do przeglądarki przez CDP został zablokowany w wersji 126. Pliki projektowe są przechowywane w zastrzeżonym formacie na cudzych serwerach. Tworzenie wtyczek wymaga osobnego środowiska uruchomieniowego z ograniczonym API.

Pairdraw jest alternatywą: otwarte źródła, licencja MIT, działa lokalnie, bez opłat za stanowisko ani za użycie, współpracuje z dowolnym klientem MCP oraz odczytuje i zapisuje pliki `.fig`, które należą do Ciebie. Twoje pliki projektowe należą do Ciebie — sprawdzaj je, przekształcaj, przetwarzaj w CI i przekazuj modelowi językowemu. Bez pytania o pozwolenie.
