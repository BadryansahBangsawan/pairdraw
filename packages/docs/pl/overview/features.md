# Funkcje

## Pliki Figma

Pairdraw otwiera i zapisuje natywne pliki `.fig` bez wcześniejszej konwersji. Import i eksport korzystają z tego samego binarnego kodeka Kiwi co Figma: 605 definicji schematu i około 590 pól dla każdego obiektu. Zapisz: <kbd>⌘</kbd><kbd>S</kbd>; Zapisz jako: <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>.

**Kopiowanie między Figmą a Pairdraw:** zaznacz obiekty w Figmie, naciśnij <kbd>⌘</kbd><kbd>C</kbd>, przejdź do Pairdraw i naciśnij <kbd>⌘</kbd><kbd>V</kbd>. Zachowywane są wypełnienia, obrysy, automatyczny układ, tekst, efekty, promienie narożników i sieci wektorowe. Wymiana działa w obie strony.

## Rysowanie i edycja

- **Figury:** prostokąt (<kbd>R</kbd>), elipsa (<kbd>O</kbd>), linia (<kbd>L</kbd>), wielokąt i gwiazda.
- **Pióro:** sieci wektorowe (a nie proste ścieżki), krzywe Béziera i uchwyty stycznych.
- **Ołówek** (<kbd>⇧</kbd><kbd>P</kbd>): odręczne pociągnięcia wygładzane do edytowalnych krzywych.
- **Tekst:** edycja bezpośrednio na obszarze roboczym i obsługa IME; dwukrotne kliknięcie włącza tryb edycji.
- **Formatowanie tekstu:** pogrubienie (<kbd>⌘</kbd><kbd>B</kbd>), kursywa (<kbd>⌘</kbd><kbd>I</kbd>), podkreślenie (<kbd>⌘</kbd><kbd>U</kbd>) i przekreślenie dla pojedynczych znaków.
- **Automatyczny układ:** Flexbox i CSS Grid przez Yoga WASM; kierunek, odstępy, dopełnienie, wyrównanie w osi głównej i poprzecznej, rozmiary elementów podrzędnych i ścieżki siatki. Przełącznik: <kbd>⇧</kbd><kbd>A</kbd>.
- **Komponenty:** tworzenie (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd>), zestawy komponentów, instancje z nadpisaniami, sloty oraz synchronizacja na żywo.
- **Zachowania i podgląd:** komponenty mogą działać jak kontrolki Reka UI (przełącznik, suwak, karty, pole tekstowe, akordeon…), a <kbd>⌥</kbd><kbd>⌘</kbd><kbd>↩</kbd> pozwala wypróbować je na żywo nad obszarem roboczym ([Komponenty](/pl/user-guide/components#behaviours-and-preview)).
- **Warstwy skryptów:** zawartość warstwy rysuje program JavaScript zapisany w dokumencie. Kontrolki `@input` można wiązać ze zmiennymi; zmiana kodu, danych wejściowych lub rozmiaru uruchamia ponownie skrypt, a wynik jednym krokiem zamienia się w zwykłe warstwy ([Warstwy skryptów](/user-guide/script-layers)).
- **Prototypy:** interakcje po kliknięciu, najechaniu, naciśnięciu, wejściu lub wyjściu kursora albo po opóźnieniu prowadzą do ramki, otwierają lub zamykają nakładkę, wracają, zmieniają wariant komponentu albo przewijają do warstwy, a ramki mogą się przewijać; można je odtwarzać na obszarze roboczym z natychmiastowym przejściem, przenikaniem lub inteligentną animacją ([Odtwarzanie prototypu](/user-guide/playing-a-prototype)).
- **Zmienne:** tokeny projektu z kolekcjami, trybami (Light/Dark), typami Color, Float, String i Boolean oraz powiązaniami.
- **Sekcje:** kontenery porządkujące, które automatycznie przejmują obiekty i mają etykiety z tytułem.

## Układ edytora

Edytor otwiera się na samym obszarze roboczym. Narzędzia stoją przy lewej krawędzi obszaru roboczego, nad nimi przełącznik panelu warstw, a powiększenie znajduje się w prawym dolnym rogu. Panel właściwości pojawia się po zaznaczeniu warstwy i znika razem z zaznaczeniem; panel otwarty przełącznikiem pozostaje otwarty. Aplikacja startuje w ciemnym motywie; **Ustawienia → Ogólne → Motyw** oferuje też Jasny i Automatycznie.

- **Znajdź warstwy:** <kbd>⌘</kbd><kbd>F</kbd> wyszukuje warstwy wyświetlanej strony po nazwie, zaznacza wybraną i przewija do niej widok.
- **Dodatki:** przycisk z prezentem na górnym pasku zbiera materiały na dobry początek: systemy projektowe do włączenia, skrypty umieszczane jako warstwy kodu i gotowe shadery.

## Panel właściwości

Zawartość kart „Design” i „Kod” zależy od zaznaczenia; obok nich jest karta „Sprawdź”.

- **Wygląd:** przezroczystość, wspólny lub osobny promień narożników i widoczność.
- **Wypełnienie:** kolor jednolity, gradient (liniowy, radialny, kątowy, diamentowy, siatkowy) oraz obraz.
- **Obrys:** kolor, grubość, wyrównanie (wewnątrz, środek, na zewnątrz), osobna grubość boków, zakończenia, łączenia i kreskowanie.
- **Efekty:** cień zewnętrzny i wewnętrzny, rozmycie warstwy, tła i pierwszego planu.
- **Typografia:** wybór czcionki z wyszukiwaniem i wirtualnym przewijaniem, odmiana, rozmiar, wyrównanie i przyciski stylu.
- **Układ:** ustawienia automatycznego układu, gdy jest włączony.
- **Eksport:** skala, format (PNG, JPG, WEBP, SVG, PDF, HTML), jakość i podgląd na żywo.
- **Kod:** Design JSX, HTML oraz komponenty Vue i React dla zaznaczenia, ze stylami CSS lub Tailwind; dwukierunkowa edycja Design JSX na żywo aktualizuje kod wraz ze zmianami warstw. Element pod kursorem obrysowuje swoją warstwę na obszarze roboczym, a problemy projektowe są podkreślone przy właściwości, która je powoduje.
- **Sprawdź:** lint projektu na żywo dla strony lub zaznaczenia: niski kontrast, małe obszary dotykowe, niepowiązane kolory, odstępy spoza skali. Sprawdzanie działa, gdy karta jest otwarta, a zmienną można powiązać jednym kliknięciem ([Sprawdzanie projektów](/user-guide/checking-designs)).

## Renderowanie

Pairdraw używa Skia przez CanvasKit WASM — tego samego silnika graficznego co Figma:

- gradienty liniowe, radialne, kątowe i diamentowe;
- wypełnienia obrazami z różnymi trybami skalowania i regulacjami (ekspozycja, kontrast, nasycenie, temperatura, odcień, światła, cienie);
- efekty z pamięcią podręczną dla każdego obiektu;
- łuki, częściowe elipsy i pierścienie;
- pomijanie obiektów poza widokiem i ponowne użycie pędzli;
- prowadnice przyciągania z uwzględnieniem obrotu;
- linijki z zakresem zaznaczenia;
- podświetlenie zgodne z rzeczywistą geometrią.

## Cofanie i ponawianie

Każdą operację można cofnąć: tworzenie, usuwanie, przesuwanie, zmianę rozmiaru, właściwości i rodzica, zmiany układu oraz operacje na zmiennych. Mechanizm opiera się na poleceniach odwrotnych. Skróty: <kbd>⌘</kbd><kbd>Z</kbd> i <kbd>⇧</kbd><kbd>⌘</kbd><kbd>Z</kbd>.

## Dokumenty wielostronicowe

Strony można dodawać, usuwać i przemianowywać; każda zachowuje własne położenie i skalę widoku. Dwukrotne kliknięcie nazwy pozwala zmienić ją w miejscu.

## Karty z wieloma plikami

Wiele dokumentów można otworzyć w kartach. <kbd>⌘</kbd><kbd>T</kbd> otwiera nową kartę, <kbd>⌘</kbd><kbd>W</kbd> ją zamyka, a <kbd>⌘</kbd><kbd>O</kbd> otwiera plik.

## Eksport

- **Obrazy:** PNG, JPG i WEBP w skali od 0,5× do 4× — z panelu, menu kontekstowego lub skrótem <kbd>⇧</kbd><kbd>⌘</kbd><kbd>E</kbd>.
- **SVG:** figury, tekst z zakresami stylów, gradienty, efekty i tryby mieszania.
- **PDF:** jedna warstwa na stronę albo **Plik → Eksportuj ramki do PDF…** dla ramek strony.
- **HTML:** strona lub fragment ze zwykłym CSS albo klasami Tailwind.
- **React i JSX:** kod źródłowy komponentu z klasami Tailwind lub stylami inline, odczytywany bez uruchamiania.
- **Tailwind JSX:** HTML z klasami Tailwind v4, gotowy dla React lub Vue.
- **Kopiuj jako:** tekst, SVG, PNG (<kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd>) albo JSX przez menu kontekstowe.

CLI:

```sh
pairdraw export design.fig -f jsx --style tailwind
```

## Praca z agentem kodującym

Pairdraw nie ma własnego czatu. Agent kodujący, którego już używasz, na przykład Claude Code, Codex, Gemini, Cursor lub omp, rysuje w otwartym dokumencie przez opisany niżej serwer MCP. Każdą jego zmianę można cofnąć, a warstwy pojawiają się na płótnie w miarę dodawania. Agenci mają własny model i własny klucz.

## Wbudowana przeglądarka

Strony `http` i `https` otwierają się we własnym oknie aplikacji komputerowej, które nie dzieli niczego z edytorem, i można je przenieść na obszar roboczy: zaimportować całą stronę lub wybrany element jako warstwy albo umieścić zrzut widoku, strony lub elementu.

## Serwer MCP

Claude Code, Cursor, Windsurf i inni klienci MCP mogą odczytywać i zmieniać pliki `.fig` bez interfejsu lub dokument otwarty w działającym edytorze. Dostępne są 142 narzędzia oraz dwa transporty: stdio i HTTP.

```sh
npm install -g @pairdraw/mcp
```

```json
{
  "mcpServers": {
    "pairdraw": {
      "command": "pairdraw-mcp"
    }
  }
}
```

Pełną listę narzędzi zawiera [dokumentacja narzędzi MCP](/programmable/mcp-server).

## CLI

Pliki `.fig` można przeglądać, eksportować i analizować z terminala:

```sh
pairdraw tree design.fig              # Drzewo obiektów
pairdraw find design.fig --type TEXT  # Wyszukiwanie
pairdraw export design.fig -f png     # Eksport
pairdraw analyze colors design.fig    # Analiza kolorów
pairdraw analyze clusters design.fig  # Powtarzające się struktury
pairdraw eval design.fig -c "..."     # Figma Plugin API
```

Gdy aplikacja na komputer działa, pomiń plik, aby sterować otwartym edytorem przez RPC:

```sh
pairdraw tree                     # Otwarty dokument
pairdraw export -f png            # Zrzut obszaru roboczego
```

Wszystkie polecenia obsługują `--json`. Instalacja: `npm install -g @pairdraw/cli` albo `bun add -g @pairdraw/cli`.

## Podążanie za agentem

Każdy agent ma na płótnie własny wskaźnik, w swoim kolorze i ze swoją nazwą. Kliknij agenta, aby podążać za jego widokiem. Dokumenty zostają na Twoim komputerze: nie ma wspólnych pokoi ani kont.

## Wersja komputerowa

Aplikacja dla macOS 13 lub nowszego, Windows 10 lub nowszego i Linuksa z WebKitGTK 2.40 lub nowszym. Działa offline, zapisuje automatycznie i korzysta z menu systemu. Wszystkie instalatory są na [stronie pobierania](/pl/download).

## Wtyczki

W **Ustawienia → Aplikacja → Wtyczki** można instalować manifesty wtyczek, a polecenie wtyczki uruchamia się z palety poleceń; działa ono na otwartym dokumencie po zapytaniu, co może robić. Jednocześnie działa jedna wtyczka, a dostęp do sieci jest odrzucany ([Wtyczki](/user-guide/plugins)).

## Zastępcze ładowanie Google Fonts

Jeśli czcionka nie jest dostępna lokalnie, Pairdraw automatycznie pobiera ją z Google Fonts. Przy otwieraniu plików `.fig` z nieznanymi czcionkami ręczna instalacja nie jest potrzebna.
