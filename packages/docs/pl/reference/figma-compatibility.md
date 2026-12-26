# Zgodność z Figmą

Porównanie funkcji Figma Design, jedna po drugiej, z obecnym stanem implementacji w Pairdraw.

::: tip Legenda
✅ Obsługiwane — funkcja działa w pełnym zakresie · 🟡 Częściowo — podstawowe działanie istnieje, ale brakuje części funkcji · 🔲 Jeszcze niezaimplementowane
:::

**Pokrycie:** uwzględniono 142 ze 158 funkcji Figmy — 122 ✅ w pełni obsługiwane, 20 🟡 częściowo i 16 🔲 jeszcze nie. Ostatnia aktualizacja: 2026-12-26.

## Interfejs i nawigacja

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Pasek narzędzi projektowych | ✅ | Dok narzędzi na dole: Przesuń, Ramka/Sekcja, kształty, Pióro/Ołówek, Tekst, Dłoń, Komentarz; konfigurowalny, z wyborem ikon |
| Panel warstw (lewy panel boczny) | ✅ | Karta **Warstwy** lewego panelu: drzewo z rozwijaniem i zwijaniem, zmianą kolejności przez przeciąganie i przełączaniem widoczności; zmienna szerokość |
| Panel stron | ✅ | Dodawanie, usuwanie i zmiana nazw stron; widok zapamiętywany dla każdej strony |
| Panel właściwości (prawy panel boczny) | ✅ | Wygląd, Wypełnienie, Obrys, Efekty, Typografia, Układ, siatki układu, Ograniczenia, Pozycja, Maska, Właściwości komponentu, Kolory zaznaczenia, Eksport; zmienna szerokość |
| Powiększanie i przesuwanie | ✅ | <kbd>Ctrl</kbd> + przewijanie, gest uszczypnięcia, <kbd>⌘</kbd><kbd>+</kbd> / <kbd>⌘</kbd><kbd>−</kbd> / <kbd>⌘</kbd><kbd>0</kbd> (100%) / <kbd>⌘</kbd><kbd>1</kbd> (dopasowanie) / <kbd>⌘</kbd><kbd>2</kbd> (zaznaczenie), <kbd>Space</kbd> + przeciąganie, środkowy przycisk myszy, narzędzie Dłoń (<kbd>H</kbd>) |
| Linijki obszaru roboczego | ✅ | Linijki u góry i po lewej z pasami zaznaczenia i etykietami współrzędnych |
| Kolor tła obszaru roboczego | ✅ | Tło osobne dla każdej strony, w panelu właściwości |
| Prowadnice | ✅ | Prowadnice przeciągane z linijek na obszar roboczy lub ramki; zaznaczanie, przesuwanie, powielanie, usuwanie i cofanie; zapisywane w `.fig` |
| Menu działań / paleta poleceń | ✅ | <kbd>⌘</kbd><kbd>K</kbd> otwiera **Szukaj lub uruchom** z działaniami edytora i aplikacji |
| Menu kontekstowe | ✅ | Prawy przycisk myszy: schowek, kolejność warstw, grupowanie, komponenty, widoczność, blokada, przenoszenie na stronę |
| Skróty klawiszowe | 🟡 | Narzędzia, lupa, edycja, operacje logiczne, spłaszczanie, maski, komponenty, wyrównanie, kolejność, nawigacja, formatowanie tekstu; zmienisz je w **Ustawienia → Skróty** |
| Znajdź i zamień | 🟡 | Znajdź warstwy (<kbd>⌘</kbd><kbd>F</kbd>) wyszukuje warstwy wyświetlanej strony po nazwie; bez wyszukiwania i zamiany tekstu |
| Widok konturów warstw | 🔲 | Widok szkieletowy wszystkich warstw |
| Własne miniatury plików | 🔲 | Zapisane pliki pokazują podgląd pierwszej strony, jak w Figmie bez strony Cover; nie ma wyboru miniatury |
| Ustawienia kroku przesuwania | ✅ | Mały i duży krok w sekcji **Klawisze strzałek** w **Ustawienia → Obszar roboczy**, domyślnie 1 px i 10 px |
| Menu aplikacji | ✅ | Menu Plik, Edycja, Widok, Obiekt, Tekst i Rozmieszczenie |
| Narzędzia AI | 🟡 | Agenci programistyczni pracują na otwartym dokumencie przez wbudowany serwer MCP; zdjęcia stockowe, wektoryzacja obrazów, a także generowanie obrazów, usuwanie i zamiana tła oraz generowanie SVG z Twoimi kluczami usług graficznych; bez wbudowanego czatu i wyszukiwania AI |

## Warstwy i kształty

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Narzędzia kształtów (prostokąt, elipsa, linia, wielokąt, gwiazda) | ✅ | Wszystkie podstawowe kształty; konfigurowalna liczba boków wielokąta i promień wewnętrzny gwiazdy |
| Ramki | ✅ | Przycinanie zawartości, własny układ współrzędnych oraz gotowe rozmiary do tworzenia i zmiany, jak w Figmie |
| Grupy | ✅ | <kbd>⌘</kbd><kbd>G</kbd> grupuje, <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> rozgrupowuje |
| Sekcje | ✅ | Etykiety z tytułem, automatyczne przejmowanie nakładających się obiektów, tekst dopasowany do jasności |
| Narzędzie łuku (łuki, półkola, pierścienie) | ✅ | arcData z kątem początkowym i końcowym oraz promieniem wewnętrznym |
| Maski | ✅ | Użyj jako maski (<kbd>⌥</kbd><kbd>⌘</kbd><kbd>M</kbd>); maski alfa, wektorowe i luminancji w sekcji Maska |
| Typy i hierarchia warstw | ✅ | Zagnieżdżone drzewo warstw z typami warstw Figmy |
| Zaznaczanie warstw | ✅ | Kliknięcie, kliknięcie z Shift, zaznaczanie obszarem |
| Wyrównanie i pozycja | ✅ | Pozycja, obrót i wymiary w panelu właściwości |
| Kopiowanie i wklejanie obiektów | ✅ | Standardowy schowek i binarny format Kiwi Figmy; Kopiuj jako tekst/SVG/PNG/JSX/HTML |
| Proporcjonalne skalowanie warstw | 🟡 | Zmiana rozmiaru z Shift zachowuje proporcje; narzędzie Skalowanie (<kbd>K</kbd>) skaluje obrysy, efekty i tekst |
| Blokowanie i odblokowywanie warstw | ✅ | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> przełącza blokadę; zablokowanych obiektów nie można zaznaczyć ani przesunąć na obszarze roboczym |
| Przełączanie widoczności warstw | ✅ | Ikona oka w panelu warstw i skrót <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> |
| Zmiana nazw warstw | ✅ | Dwukrotne kliknięcie w panelu warstw; <kbd>Enter</kbd>/<kbd>Escape</kbd>/utrata fokusu zatwierdza |
| Na wierzch / na spód | ✅ | Skróty ] i [; także w menu kontekstowym |
| Przenoszenie na stronę | ✅ | Przenoszenie zaznaczonych obiektów między stronami z menu kontekstowego |
| Ograniczenia (responsywna zmiana rozmiaru) | ✅ | Do lewej, do prawej, środek, rozciąganie i skalowanie na każdej osi w sekcji Ograniczenia; stosowane przy zmianie rozmiaru rodzica, także w instancjach |
| Inteligentne zaznaczenie (rozkładanie/wyrównanie) | 🟡 | Wyrównanie, rozkładanie i **Uporządkuj** (<kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>T</kbd>) z panelu i menu Rozmieszczenie; bez uchwytów odstępów |
| Siatki układu (kolumny, wiersze, siatka) | ✅ | Siatki, kolumny i wiersze w ramkach z liczbą, typem, marginesem, odstępem i kolorem; style siatek; wiele ramek naraz |
| Mierzenie odległości między warstwami | ✅ | Przytrzymaj <kbd>⌥</kbd> i najedź kursorem, aby zobaczyć odległości od zaznaczenia |
| Zbiorcza edycja obiektów | ✅ | Panel właściwości dla wielu obiektów: pozycja, rozmiar, wygląd, wypełnienie, obrys i efekty; wspólne wartości są wyświetlane normalnie, różne jako „Mieszane” |
| Wyszukiwanie pasujących obiektów | 🔲 | Wyszukiwanie podobnych warstw |
| Kopiowanie/wklejanie właściwości | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> / <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> przez schowek systemowy, do i z Figmy: wypełnienia, obrysy, efekty, narożniki, style, zmienne, automatyczny układ między ramkami, styl tekstu między warstwami tekstowymi |
| Relacje rodzic–dziecko | ✅ | Pełna hierarchia z parentIndex, zmiana rodzica przez przeciąganie |

## Narzędzia wektorowe

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Sieci wektorowe | ✅ | Model zgodny z Figmą, nie proste ścieżki |
| Pióro | ✅ | Punkty narożne, krzywe Béziera, ścieżki otwarte i zamknięte |
| Ołówek | ✅ | Odręczne pociągnięcia wygładzane do krzywych, <kbd>⇧</kbd> dla linii prostych |
| Edycja warstw wektorowych | 🟡 | Zaznaczanie i przeciąganie punktów, uchwytów, segmentów i obszarów; <kbd>⌘</kbd> wygina; Delete rozcina ścieżki; pióro je przedłuża; bez odbicia lustrzanego i ustawień narożnika dla pojedynczych punktów |
| Operacje logiczne (suma, odejmowanie, część wspólna, wykluczenie) | ✅ | Menu Obiekt (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>U</kbd> / <kbd>S</kbd> / <kbd>I</kbd> / <kbd>E</kbd>) i kontrolka w panelu; wynik pozostaje edytowalną warstwą logiczną |
| Spłaszczanie warstw | ✅ | Spłaszcz (<kbd>⌥</kbd><kbd>⇧</kbd><kbd>F</kbd>) z menu Obiekt i menu obszaru roboczego |
| Zamiana obrysów na ścieżki | ✅ | Kontur obrysu zastępuje każdą warstwę z obrysem jej wypełnieniem i wektorem obrysu, zachowując obrót, krycie i efekty |
| Zamiana tekstu na ścieżki | ✅ | Kontur tekstu zamienia tekst w wektory glifów z konturów czcionki |
| Narzędzie budowania kształtów | 🔲 | Interaktywne operacje logiczne |
| Przesunięcie ścieżki | 🔲 | Ścieżka odsunięta do wewnątrz lub na zewnątrz |
| Upraszczanie ścieżki | 🔲 | Zmniejszanie liczby punktów wektora |

## Tekst i typografia

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Narzędzie tekstu i edycja w miejscu | ✅ | Edycja na obszarze roboczym, kursor/zaznaczenie/wybór słowa, zaznaczanie przeciąganiem, podwójne i potrójne kliknięcie, zakresy stylów (<kbd>⌘</kbd><kbd>B</kbd> / <kbd>I</kbd> / <kbd>U</kbd>, przycisk **S**) |
| Tekst na ścieżce | 🟡 | Import, renderowanie, zaznaczanie, zmiana rozmiaru, edycja i eksport `TEXT_PATH` z Figmy; edycja znaków wymaga, aby kontury czcionki były dostępne lokalnie |
| Renderowanie tekstu (Paragraph API) | ✅ | Układ akapitów Skia: kształtowanie, łamanie wierszy i metryki |
| Ładowanie czcionek (systemowych) | ✅ | Domyślnie Inter, czcionki zainstalowane w systemie i pobrane czcionki internetowe |
| Rodzina i grubość czcionki | ✅ | Wybór czcionki z wyszukiwaniem i próbkami; grubość w panelu właściwości |
| Rozmiar czcionki i wysokość wiersza | ✅ | Edytowalne w sekcji typografii |
| Wyrównanie tekstu | ✅ | Do lewej, środka, prawej i wyjustowanie; w pionie do góry, środka i dołu |
| Style tekstu | 🟡 | Styl na poziomie znaków podczas edycji; stosuje nazwane style tekstu z `.fig`, bibliotek i tokenów projektowych oraz tworzy styl z zaznaczenia; brak interfejsu do edycji stylu |
| Tryby rozmiaru tekstu (auto, stały, dopasowany) | ✅ | Automatyczna szerokość, Automatyczna wysokość i Stały w sekcji Układ |
| Listy punktowane i numerowane | ✅ | Zagnieżdżone listy z odstępami listy i akapitów oraz wysuniętymi znacznikami; <kbd>⇧</kbd><kbd>⌘</kbd><kbd>8</kbd> / <kbd>7</kbd> |
| Odnośniki w tekście | ✅ | Dodawanie, edycja i usuwanie odnośnika WWW lub e-mail dla całego tekstu lub fragmentu z panelu Typografia albo menu obszaru roboczego; zachowywane w `.fig`, schowku i HTML |
| Emoji i inteligentne symbole | ✅ | Kolorowe emoji rysowane systemową czcionką emoji, edytowane jak jeden znak i zachowywane w `.fig` i schowku |
| Funkcje OpenType | 🟡 | Każda funkcja ustawiona w pliku jest renderowana i zachowywana; panel przełącza tylko ligatury, alternatywy kontekstowe i kerning |
| Czcionki zmienne | ✅ | Nazwane odmiany rysowane z ich wartościami osi, a rozmiar optyczny podąża za rozmiarem czcionki, jak w Figmie; sekcja Typografia ustawia dowolną oś, a rozmiar optyczny można ustawić ręcznie |
| Obsługa tekstu CJK | ✅ | Zastępcze czcionki CJK dobierane według języka ładują się przed pierwszym rysowaniem, także chiński tradycyjny i dzielone czcionki internetowe |
| Obsługa tekstu RTL | ✅ | Kierunek tekstu Auto, LTR lub RTL z kształtowaniem arabskim; automatyczny układ płynie od prawej do lewej |
| Czcionki z ikonami | ✅ | Material Symbols rysowane ze zmiennych czcionek Google w dowolnej grubości, wypełnieniu i stopniu; wybór ikon dodaje zestawy Iconify |

## Kolory, gradienty i obrazy

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Próbnik kolorów (HSV) | ✅ | Pole koloru, suwaki odcienia i alfa, hex oraz pola RGB, HSL, HSB i OkHCL |
| Wypełnienia jednolite | ✅ | Kolor hex z kryciem |
| Gradient liniowy | ✅ | Punkty gradientu i uchwyty przekształcenia |
| Gradient radialny | ✅ | Renderowany shaderami Skia |
| Gradient kątowy | ✅ | Obsługa gradientu stożkowego |
| Gradient diamentowy | ✅ | Czteropunktowy gradient diamentowy |
| Wypełnienia obrazem | ✅ | Wypełnienie, Dopasowanie, Przycięcie i Kafelki, ze skalą kafelków i obrotem o 90° |
| Wypełnienia wzorem | 🟡 | Wzory zaimportowane z Figmy są renderowane i zachowywane; nie ma narzędzia do ich tworzenia ani edycji |
| Tryby mieszania | ✅ | Tryby mieszania warstw, wypełnień i efektów, z przepuszczaniem (pass-through) dla grup i ramek |
| Dodawanie obrazów i filmów | 🟡 | Upuść lub wklej PNG, JPEG, GIF, WebP, AVIF i SVG na obszar roboczy; bez filmów |
| Regulacja właściwości obrazu | ✅ | Ekspozycja, kontrast, nasycenie, temperatura, odcień, światła i cienie |
| Przycinanie obrazu | ✅ | **Przytnij obraz** w próbniku wypełnienia obrazem przycina na obszarze roboczym |
| Pipeta | ✅ | <kbd>I</kbd> lub przycisk w próbniku kolorów; pobiera próbkę z wyrenderowanego obszaru roboczego z lupą pikseli pod kursorem, <kbd>Alt</kbd> celuje w obrys |
| Edycja kolorów przy mieszanym zaznaczeniu | ✅ | Kolory zaznaczenia zmienia kolor wszędzie w zaznaczeniu wielu obiektów |
| Modele kolorów (RGB, HSL, HSB, Hex) | ✅ | Pola Hex, RGB, HSL, HSB i OkHCL z ostrzeżeniami o gamucie |

## Efekty i właściwości

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Cień zewnętrzny | ✅ | Przesunięcie, promień rozmycia i kolor |
| Cień wewnętrzny | ✅ | Efekt cienia do wewnątrz |
| Rozmycie warstwy | ✅ | Rozmycie gaussowskie warstwy |
| Rozmycie tła | ✅ | Rozmywa zawartość za warstwą |
| Rozmycie pierwszego planu | ✅ | Rozmycie na pierwszym planie |
| Grubość obrysu | ✅ | Konfigurowalna w panelu właściwości |
| Zakończenie obrysu (okrągłe, kwadratowe, strzałka) | ✅ | `NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL` |
| Łączenie obrysu (ostre, ścięte, okrągłe) | ✅ | Wszystkie trzy typy łączeń |
| Wzory kreskowania | ✅ | Obrys kreska–przerwa |
| Wyrównanie obrysu | ✅ | Wewnątrz/środek/na zewnątrz z renderowaniem opartym na przycinaniu, zgodnym z Figmą |
| Osobna grubość obrysu dla boków | ✅ | Pola góra/prawa/dół/lewa w sekcji **Boki obrysu** |
| Promień narożników | ✅ | Wspólny lub osobny dla każdego narożnika, z przełącznikiem w panelu właściwości; uchwyty na obszarze roboczym dla prostokątów, wielokątów i gwiazd |
| Wygładzanie narożników (jak w iOS) | ✅ | Suwak wygładzania w sekcji Wygląd; wygładzone narożniki są renderowane, kreskowane i zachowywane jak w Figmie |
| Wiele wypełnień/obrysów na warstwie | ✅ | Dowolną liczbę wypełnień i obrysów można dodawać, usuwać, ukrywać i mieszać; obrysy przyjmują gradienty i obrazy |

## Automatyczny układ

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Przepływ poziomy i pionowy | ✅ | Układ Flexbox |
| Włączanie automatycznego układu (<kbd>⇧</kbd><kbd>A</kbd>) | ✅ | Włącza go w ramce lub otacza nim zaznaczenie |
| Odstęp między elementami | ✅ | Konfigurowalny w panelu właściwości |
| Dopełnienie (wspólne i dla boków) | ✅ | Każdy z czterech boków osobno |
| Wyrównanie w osi głównej | ✅ | Początek, środek, koniec, space-between; space-around istnieje tylko w Pairdraw i Figma odczytuje je jako space-between |
| Wyrównanie w osi poprzecznej | ✅ | Początek, środek, koniec, rozciągnięcie |
| Rozmiar elementów (stały, wypełnij, dopasuj) | ✅ | Tryby rozmiaru dla każdego elementu |
| Zawijanie | ✅ | Flex wrap dla układu w wielu wierszach |
| Przepływ siatki | ✅ | Układ siatki ze ścieżkami kolumn i wierszy, odstępami i rozpinaniem |
| Łączone przepływy (zagnieżdżone) | ✅ | Zagnieżdżone ramki z automatycznym układem w różnych kierunkach |
| Zmiana kolejności przez przeciąganie | ✅ | Wizualny wskaźnik miejsca wstawienia |
| Minimalna i maksymalna szerokość i wysokość | ✅ | Wartości min i max w sekcji Układ, z możliwością powiązania ze zmiennymi liczbowymi |

## Komponenty i systemy projektowe

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Tworzenie komponentów | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> tworzy komponent z ramki lub grupy albo otacza zaznaczenie; właściwości komponentu obsługują tekst, widoczność, zamianę instancji i warianty |
| Zestawy komponentów | ✅ | Tworzenie zestawu łączy komponenty; wielowymiarowe, niepełne warianty z kontrolą duplikatów i domyślnym wariantem z lewego górnego rogu |
| Instancje komponentów | ✅ | Przeglądanie w Zasobach, wstawianie, edytowalne właściwości i nadpisania, przełączanie wariantów, synchronizacja na żywo i przegląd aktualizacji |
| Warianty | ✅ | Wielowymiarowe, niepełne kombinacje, tworzenie, przełączanie w instancjach, kontrola duplikatów i wariant zastępczy z lewego górnego rogu |
| Właściwości komponentów | ✅ | Właściwości logiczne, tekstowe, zamiany instancji i slotów; udostępnianie zagnieżdżonych instancji i zmiana kolejności w panelu |
| Przenoszenie nadpisań | ✅ | Zmiany komponentu głównego trafiają do wszystkich instancji; nadpisania są zachowywane |
| Zmienne (kolor, liczba, tekst, wartość logiczna) | ✅ | Wszystkie cztery typy w edytorze zmiennych z aliasami, formułami i wartościami dla trybów; wiązane z kolorami, rozmiarami, odstępami, typografią, widocznością i tekstem |
| Kolekcje i tryby zmiennych | ✅ | Kolekcje z trybami; tryb lub Auto stosuje się do warstw i stron w sekcji Wygląd |
| Style (kolor, tekst, efekt, układ) | 🟡 | Stosowanie, odłączanie i tworzenie stylów wypełnienia, obrysu, tekstu, efektów i siatki; działają też style z `.fig`, bibliotek i tokenów; brak interfejsu do edycji stylu |
| Biblioteki (publikowanie, udostępnianie, aktualizacje) | ✅ | Niezmienne wersje, wybiórcza publikacja, włączanie, przegląd aktualizacji, ponowne łączenie i zapis w `.fig` |
| Przesyłanie zmian do komponentu głównego | ✅ | Stosuje nadpisania instancji do komponentu głównego i usuwa je z instancji |
| Odłączanie instancji | ✅ | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> zamienia instancję z powrotem w ramkę |
| Przejście do komponentu głównego | ✅ | Przechodzi do komponentu źródłowego, także na innej stronie |

## Prototypowanie

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Połączenia prototypu | ✅ | Sekcja Prototyp dodaje interakcje; obszar roboczy rysuje połączenia zaznaczonej warstwy przerywanymi strzałkami; zapisywane jako reakcje prototypu Figmy |
| Wyzwalacze (kliknięcie, najechanie, przeciąganie itd.) | 🟡 | Po kliknięciu, Podczas najechania, Podczas naciskania, Wejście kursora, Wyjście kursora i Po opóźnieniu; bez wyzwalaczy przeciągania i klawiszy |
| Akcje (nawigacja, nakładka, przewijanie itd.) | 🟡 | Przejdź do, Otwórz nakładkę, Zamknij nakładkę, Wstecz, Zmień na, Przewiń do, Ustaw zmienną, Zmień tryb i Warunkowe; bez zamiany nakładki i odnośników |
| Animacje i przejścia | 🟡 | Natychmiast, Przenikanie i Inteligentna animacja, z gotowymi krzywymi, własną krzywą Béziera i własną sprężyną; bez przesunięcia, wypychania i wsuwania |
| Inteligentna animacja | 🟡 | Animuje pozycję, rozmiar, obrót, krycie, promień narożników i jednolite wypełnienia pasujących warstw, a resztę przenika |
| Nakładki | 🟡 | Otwieranie i zamykanie nakładki nad ramką; zawsze dopasowana do okna, bez ustawiania pozycji |
| Przewijanie i przepełnienie | ✅ | Przewijanie przepełnienia działa kółkiem i przeciąganiem; warstwy mogą przewijać się z rodzicem, pozostać nieruchome lub przyklejać się |
| Interaktywne komponenty | ✅ | Zmień na między wariantami, ustawiane raz na komponencie głównym; Podczas najechania i Podczas naciskania przełączają z powrotem |
| Przepływy prototypu | 🔲 | Nazwane punkty startowe |
| Zmienne w prototypach | ✅ | Akcje ustawiania zmiennej, zmiany trybu i warunkowe |
| Animacje z krzywymi i sprężynami | ✅ | Gotowe krzywe, własna krzywa Béziera i własna sprężyna |
| Prezentacja i odtwarzanie prototypów | 🟡 | Podgląd odtwarza prototyp w oknie, z pełnym ekranem oraz poprzednim i następnym ekranem; bez prezentacji dla innych osób |

## Import i eksport

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Import plików .fig | ✅ | Pełny kodek Kiwi: 605 definicji schematu, około 590 pól na `NodeChange` |
| Eksport plików .fig | ✅ | Kodowanie Kiwi + kompresja Zstd + generowanie miniatury; `COMPONENT`/COMPONENT_SET mapowane na `SYMBOL` dla pełnej wymiany |
| Zapisz / Zapisz jako | ✅ | <kbd>⌘</kbd><kbd>S</kbd> / <kbd>⇧</kbd><kbd>⌘</kbd><kbd>S</kbd>; natywne okna dialogowe |
| Schowek Figmy (wklejanie) | ✅ | Dekodowanie binarnych danych Kiwi ze schowka Figmy |
| Schowek Figmy (kopiowanie) | ✅ | Kodowanie binarnych danych Kiwi, które Figma potrafi odczytać |
| Import plików Sketch | 🔲 | Parsowanie plików .sketch |
| Eksport obrazów/SVG/PDF | ✅ | PNG, JPG, WEBP, SVG, PDF z osadzonymi czcionkami, gdy ich pliki można osadzić, oraz HTML |
| Historia wersji | 🔲 | Brak zapisanych wersji |
| Kopiowanie zasobów między narzędziami | ✅ | Schowek Figmy (binarny Kiwi), Kopiuj jako tekst/SVG/PNG/JSX/HTML |

## API wtyczek i skrypty

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Polecenie eval z Figma Plugin API | ✅ | `pairdraw eval` w CLI, na plikach; aplikacja nie uruchamia wtyczek ani skryptów |

## Współpraca i Dev Mode

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Komentarze (przypinanie, wątki, rozwiązywanie) | ✅ | Narzędzie Komentarz (<kbd>C</kbd>) przypina wątki do warstw, z odpowiedziami, rozwiązywaniem i listą z filtrami; zapisywane w `.fig` |
| Edycja wieloosobowa w czasie rzeczywistym | 🔲 | Brak edycji na żywo z innymi |
| Czat przy kursorze | 🔲 | Dymki czatu przy kursorze |
| Gałęzie i scalanie | 🔲 | Gałęzie wersji plików projektowych |
| Dev Mode (inspekcja) | 🟡 | **Kod** w doku narzędzi pokazuje zaznaczenie jako design JSX, HTML, Vue lub React z CSS albo Tailwind; bez trybu inspekcji z wymiarami |
| Code Connect | 🔲 | Łączenie komponentów projektu z kodem |
| Fragmenty kodu | 🟡 | Design JSX, HTML, Vue i React z CSS albo Tailwind i wartościami uwzględniającymi tokeny; bez Swift, Kotlin i Compose |
| Eksport Tailwind CSS v4 | ✅ | Eksport HTML z klasami użytkowymi Tailwind z panelu Kod, CLI lub programowo |
| Figma for VS Code | 🔲 | Integracja wtyczki z edytorem |
| Serwer MCP | ✅ | Wbudowany w aplikację, przez stdio i HTTP; narzędzia do dokumentów, warstw, zmiennych, eksportu, przeglądarki i usług graficznych |
| Narzędzia CLI | ✅ | Polecenia, między innymi info, tree, find, query, node, pages, variables, tokens, fonts, lint, analyze, export, import, convert, diff, tool i shell |

## Figma Draw

| Funkcja | Stan | Uwagi |
| --- | --- | --- |
| Narzędzia ilustracyjne | 🔲 | Specjalistyczne narzędzia rysunkowe Figma Draw |
| Przekształcenia wzorów | 🔲 | Powtarzające się wzory z przekształceniami |
