# Funkcje

## Pliki Figma

Pairdraw otwiera i zapisuje natywne pliki `.fig` bez wcześniejszej konwersji. Import i eksport korzystają z tego samego binarnego kodeka Kiwi co Figma. Zapisz: <kbd>⌘</kbd><kbd>S</kbd>; Zapisz jako: <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Kopiowanie między Figmą a Pairdraw:** zaznacz obiekty w Figmie, naciśnij <kbd>⌘</kbd><kbd>C</kbd>, przejdź do Pairdraw i naciśnij <kbd>⌘</kbd><kbd>V</kbd>. Zachowywane są wypełnienia, obrysy, automatyczny układ, tekst, efekty, promienie narożników i sieci wektorowe. Wymiana działa w obie strony.

## Rysowanie i edycja

- **Figury:** prostokąt (<kbd>R</kbd>), elipsa (<kbd>O</kbd>), linia (<kbd>L</kbd>), wielokąt i gwiazda.
- **Pióro:** sieci wektorowe (a nie proste ścieżki), krzywe Béziera i uchwyty stycznych.
- **Ołówek** (<kbd>⇧</kbd><kbd>P</kbd>): odręczne pociągnięcia wygładzane do edytowalnych krzywych.
- **Tekst:** edycja bezpośrednio na obszarze roboczym i obsługa IME; dwukrotne kliknięcie włącza tryb edycji.
- **Formatowanie tekstu:** pogrubienie (<kbd>⌘</kbd><kbd>B</kbd>), kursywa (<kbd>⌘</kbd><kbd>I</kbd>), podkreślenie (<kbd>⌘</kbd><kbd>U</kbd>) i przekreślenie dla pojedynczych znaków.
- **Automatyczny układ:** Flexbox i CSS Grid: kierunek, odstępy, dopełnienie, wyrównanie w osi głównej i poprzecznej, rozmiary elementów podrzędnych i ścieżki siatki. <kbd>⇧</kbd><kbd>A</kbd> otacza zaznaczenie automatycznym układem, <kbd>⌥</kbd><kbd>⇧</kbd><kbd>A</kbd> go usuwa.
- **Komponenty:** tworzenie (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), zestawy komponentów, instancje z nadpisaniami, sloty oraz synchronizacja na żywo.
- **Zachowania i podgląd:** komponenty mogą działać jak kontrolki (przełącznik, suwak, karty…), a <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> pozwala wypróbować je w trybie Podgląd ([Komponenty](/pl/user-guide/components#behaviours-and-preview)).
- **Prototypy:** interakcje po kliknięciu, najechaniu, naciśnięciu, wejściu lub wyjściu kursora albo po opóźnieniu na warstwie prowadzą do ramki, otwierają nakładkę, zmieniają wariant komponentu, przewijają do warstwy lub ustawiają zmienną, a ramki mogą się przewijać; przejścia to natychmiastowe, przenikanie lub inteligentna animacja ([Odtwarzanie prototypu](/user-guide/playing-a-prototype)).
- **Zmienne:** tokeny projektu z kolekcjami, trybami (Light/Dark), typami Color, Float, String i Boolean oraz powiązaniami.
- **Sekcje:** kontenery porządkujące, które automatycznie przejmują obiekty i mają etykiety z tytułem.

## Układ edytora

Obszar roboczy wypełnia okno, a wszystko inne unosi się nad nim. Lewy panel ma karty Warstwy, Zasoby, Zmienne i Agenci; panel właściwości jest po prawej; dok narzędzi na dole przełącza między Design, Prototyp i Kod; powiększenie znajduje się w prawym dolnym rogu. Pasek przy zaznaczeniu zawiera najczęściej używane czynności. Aplikacja startuje w ciemnym motywie; **Ustawienia → Wygląd i język → Motyw** oferuje też Jasny i motyw systemowy.

- **Szukaj lub uruchom:** <kbd>⌘</kbd><kbd>K</kbd> wyszukuje polecenia, warstwy i notatki w jednym miejscu.
- **Znajdź warstwy:** <kbd>⌘</kbd><kbd>F</kbd> wyszukuje warstwy po nazwie.

## Panel właściwości

Panel zależy od zaznaczenia:

- **Wygląd:** przezroczystość, wspólny lub osobny promień narożników i widoczność.
- **Wypełnienie:** kolor jednolity, gradient (liniowy, radialny, kątowy, diamentowy), siatka gradientowa oraz obraz.
- **Obrys:** kolor, grubość, wyrównanie, osobna grubość boków, zakończenia, łączenia i kreskowanie.
- **Efekty:** cień zewnętrzny i wewnętrzny, rozmycie warstwy, tła i pierwszego planu.
- **Typografia:** wybór czcionki z wyszukiwaniem, odmiana, rozmiar, wyrównanie i przyciski stylu.
- **Układ:** ustawienia automatycznego układu, gdy jest włączony.
- **Eksport:** skala, format (PNG, JPG, WEBP, SVG, PDF, JSX, HTML), jakość i podgląd.
- **Kod:** zaznaczenie jako HTML, JSX, Vue lub React, ze stylami CSS lub Tailwind.
- **Kontrola projektu:** niski kontrast, małe obszary dotykowe, niepowiązane kolory, odstępy spoza skali, każdy problem z własną poprawką ([Sprawdzanie projektów](/user-guide/checking-designs)).

## Renderowanie

Natywna Skia:

- gradienty liniowe, radialne, kątowe i diamentowe;
- wypełnienia obrazami z różnymi trybami skalowania i regulacjami;
- łuki (częściowe elipsy i pierścienie);
- prowadnice przyciągania;
- linijki obszaru roboczego;
- podświetlenie zgodne z rzeczywistą geometrią.

## Cofanie i ponawianie

Każdą operację można cofnąć: tworzenie, usuwanie, przesuwanie, zmianę rozmiaru, właściwości i rodzica, zmiany układu oraz operacje na zmiennych. Skróty: <kbd>⌘</kbd><kbd>Z</kbd> i <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Dokumenty wielostronicowe

Strony można dodawać, usuwać i przemianowywać; każda zachowuje własne położenie i skalę widoku. Dwukrotne kliknięcie nazwy pozwala zmienić ją w miejscu.

## Karty z wieloma plikami

Wiele dokumentów można otworzyć w kartach. <kbd>⌘</kbd><kbd>T</kbd> otwiera nową kartę, <kbd>⌘</kbd><kbd>W</kbd> ją zamyka, a <kbd>⌘</kbd><kbd>O</kbd> otwiera plik.

## Eksport

- **Obrazy:** PNG, JPG i WEBP w skali od 0,5× do 4× — z panelu, menu kontekstowego lub skrótem <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG:** figury, tekst z zakresami stylów, gradienty, efekty i tryby mieszania.
- **PDF:** jedna warstwa na stronę albo **Plik → Eksportuj ramki do PDF…** dla ramek strony.
- **HTML:** warstwa lub strona ze zwykłym CSS albo klasami Tailwind.
- **React i JSX:** kod zaznaczenia z klasami CSS lub Tailwind.
- **Kopiuj jako:** tekst, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>), JSX lub HTML.

CLI: `pairdraw export design.fig -f jsx --style tailwind`

## Praca z agentem programistycznym

Pairdraw nie ma własnego czatu. Agent programistyczny, którego już używasz, na przykład Claude Code, Codex, Gemini, Cursor lub omp, rysuje w otwartym dokumencie przez opisany niżej serwer MCP. Każdą jego zmianę można cofnąć, a warstwy pojawiają się na obszarze roboczym w miarę dodawania. Agenci mają własny model i własny klucz.

## Wbudowana przeglądarka

Otwieraj strony internetowe w ich własnym oknie i przenoś je na obszar roboczy: zaimportuj całą stronę lub jeden wybrany element jako warstwy albo umieść zrzut widoku, strony lub elementu.

## Serwer MCP

Podłącz Claude Code, Codex, Cursor lub dowolnego klienta MCP do dokumentów otwartych w aplikacji. Serwer udostępnia 40 narzędzi, przez stdio i HTTP.

Serwer jest częścią aplikacji. Włącz swojego klienta w **Settings → AI assistants** albo dodaj wpis samodzielnie z [pełną ścieżką programu](/programmable/mcp-server#program):

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "/full/path/to/pairdraw-mcp"
    }
  }
}
```

Pełną listę narzędzi zawiera [dokumentacja narzędzi MCP](/programmable/mcp-server).

## CLI

Pliki `.fig` można przeglądać, eksportować i analizować z terminala:

```sh
pairdraw tree design.fig          # Drzewo obiektów
pairdraw find design.fig --type TEXT  # Wyszukiwanie
pairdraw export design.fig -f png     # Eksport
pairdraw analyze colors design.fig    # Analiza kolorów
pairdraw analyze clusters design.fig  # Powtarzające się struktury
```

`pairdraw documents`, `undo`, `redo` i `settings` działają na uruchomionej aplikacji ([Sterowanie aplikacją](/programmable/cli/app-control)). Zobacz [dokumentację CLI](/reference/cli).

## Podążanie za agentem

Każdy agent ma na obszarze roboczym własny wskaźnik, w swoim kolorze i ze swoją nazwą. Wybierz **Śledź**, aby widok poruszał się razem z nim. Dokumenty zostają na Twoim komputerze: nie ma wspólnych pokoi ani kont.

## Wersja komputerowa

Aplikacja dla macOS 13 lub nowszego, Windows 10 lub nowszego oraz Linuksa ([wymagania systemowe](/pl/getting-started#system-requirements)). Działa offline, zapisuje automatycznie, a w macOS i Windows korzysta z menu systemu. Wszystkie instalatory są na [stronie pobierania](/pl/download).

## Czcionki online

Gdy czcionka używana w dokumencie nie jest zainstalowana, Pairdraw pobiera ją z internetowych serwisów czcionek pozostawionych włączonymi w **Ustawienia → Czcionki**, między innymi z Google Fonts.
