---
title: Edycja tekstu
description: Tworzenie i edytowanie tekstu, formatowanie oraz zarządzanie czcionkami w Pairdraw.
play: text
---

# Edycja tekstu

Pairdraw pozwala tworzyć obiekty tekstowe i edytować sformatowany tekst bezpośrednio na obszarze roboczym.

<PlayCanvas />

## Tworzenie tekstu

Naciśnij <kbd>T</kbd>, aby włączyć narzędzie Tekst, a następnie kliknij obszar roboczy. Pojawi się pusty obiekt tekstowy z migającym kursorem — możesz od razu rozpocząć pisanie.

## Edycja na obszarze roboczym

Kliknij dwukrotnie istniejący obiekt tekstowy, aby przejść do edycji w miejscu. Niebieska ramka oznacza aktywny tryb edycji. Kliknij poza obiektem, aby zastosować zmiany i wyjść.

Tekst jest wyświetlany bezpośrednio na obszarze roboczym; nie pojawia się osobne widoczne pole wprowadzania.

## Przesuwanie kursora

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Jeden znak w lewo lub w prawo | <kbd>←</kbd> / <kbd>→</kbd> | <kbd>←</kbd> / <kbd>→</kbd> |
| Jeden wiersz w górę lub w dół | <kbd>↑</kbd> / <kbd>↓</kbd> | <kbd>↑</kbd> / <kbd>↓</kbd> |
| Jedno słowo | <kbd>⌥</kbd><kbd>←</kbd> / <kbd>⌥</kbd><kbd>→</kbd> | <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>Ctrl</kbd> + <kbd>→</kbd> |
| Początek lub koniec wiersza | <kbd>⌘</kbd><kbd>←</kbd> / <kbd>⌘</kbd><kbd>→</kbd> | <kbd>Home</kbd> / <kbd>End</kbd> |

Przytrzymaj <kbd>Shift</kbd> razem z klawiszem ruchu, aby rozszerzyć zaznaczenie.

## Zaznaczanie tekstu

- Kliknij wewnątrz tekstu, aby ustawić kursor.
- Kliknij i przeciągnij, aby zaznaczyć zakres.
- Kliknij słowo dwukrotnie, aby je zaznaczyć.
- Kliknij tekst trzykrotnie, aby zaznaczyć całą zawartość obiektu.

## Formatowanie

Formatowanie jest stosowane do zaznaczonego zakresu. Jeśli nic nie zaznaczono, przycisk zmienia styl całego obiektu tekstowego.

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Pogrubienie | <kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>B</kbd> |
| Kursywa | <kbd>⌘</kbd><kbd>I</kbd> | <kbd>Ctrl</kbd> + <kbd>I</kbd> |
| Podkreślenie | <kbd>⌘</kbd><kbd>U</kbd> | <kbd>Ctrl</kbd> + <kbd>U</kbd> |

Przekreślenie włącza się przyciskiem **S** w sekcji „Typografia”. Nie ma osobnego skrótu, ponieważ <kbd>⌘</kbd><kbd>S</kbd> służy do zapisywania.

Styl jest przechowywany dla każdego znaku. Tekst wpisywany między fragmentami pogrubionymi i zwykłymi dziedziczy styl poprzedniego fragmentu.

Formatowanie stosują też przyciski **B / I / U / S** w sekcji „Typografia” panelu właściwości.

## Linki

Tekst może zawierać link do strony internetowej lub adresu e-mail, w całym tekście lub w zaznaczonych znakach. Gdy warstwa jest zaznaczona, wybierz **Dodaj link** w sekcji „Typografia” panelu właściwości, w **Tekst → Dodaj link** w pasku menu lub w menu kontekstowym obszaru roboczego. Edytor linków otwiera się pod tekstem: wpisz adres — sama domena lub `nazwa@host` otrzyma swój `https://` lub `mailto:` — i naciśnij <kbd>Enter</kbd>, aby go zastosować, albo <kbd>Escape</kbd>, aby zamknąć bez zmian. Edytor służy też później do edycji linka i jego usuwania.

⌘-klik (Ctrl-klik na Windows i Linux) na link na obszarze roboczym otwiera go, podobnie jak kliknięcie go w podglądzie.

## Operacje edycji

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Usuń poprzednie słowo | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Usuń do początku wiersza | <kbd>⌘</kbd><kbd>⌫</kbd> | — |
| Wytnij | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Kopiuj | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Wklej | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd> |

## Zmiana rozmiaru i skracanie

Ustawienie **Zmiana rozmiaru** w sekcji Układ określa, jak pole tekstowe podąża za swoją zawartością:

- **Automatyczna szerokość** — pole rośnie, aby każdy wiersz mieścił się w jednej linii (automatyczne dopasowanie szerokości i wysokości Figmy).
- **Automatyczna wysokość** — szerokość pozostaje stała, a pole rośnie w górę, gdy tekst zawija się do nowej linii.
- **Stały** — pole zachowuje rozmiar, który mu nadasz.

**Skracanie** w sekcji Typografia przycina tekst wykraczający poza pole: **Wielokropek na końcu** dodaje elipsę, a **Maksymalna liczba wierszy** ogranicza, ile wierszy jest rysowanych przed skróceniem. Skracany tekst zachowuje swoje pole w automatycznym układzie, więc ramka dopasowana do zawartości wymiaruje się do tego pola zamiast kurczyć się do zera.

## Wybór czcionki

Otwórz wybór czcionki w sekcji „Typografia” panelu właściwości, aby zmienić rodzinę czcionek. Wybór czcionki oferuje:

- **Wyszukiwanie** zawęża listę podczas pisania.
- **Podgląd** pokazuje nazwę każdej czcionki jej własnym krojem.
- **Wirtualne przewijanie** sprawnie obsługuje duże katalogi.
- Po otwarciu lista przewija się do bieżącej rodziny i ją wyróżnia.

## Zmienne rodziny czcionek

Rodzina czcionek może pochodzić ze zmiennej tekstowej. W sekcji „Typografia” wybierz **Zastosuj zmienną do rodziny czcionek** obok rodziny i wskaż zmienną, której wartością jest nazwa rodziny czcionek. Tekst podąża wtedy za zmienną: przełączenie trybu zmiennej lub zmiana jej wartości zmienia rodzinę, a edytor wczytuje czcionki nowej rodziny. Wybranie czcionki w wyborze czcionki odłącza zmienną i ustawia tę czcionkę bezpośrednio.

## Tekst na ścieżce

Zaimportowane z Figmy warstwy tekstu na ścieżce zachowują zakrzywiony układ znaków. Możesz edytować ich tekst i typografię, zmieniać ich rozmiar i je zaznaczać, a także zapisywać lub eksportować wynik z zachowanym układem na ścieżce. To obsługa istniejących, zaimportowanych warstw tekstu na ścieżce, a nie osobne narzędzie do umieszczania dowolnego tekstu na nowej ścieżce.

## Odmiana czcionki

Odmianę czcionki zmienisz w sekcji „Typografia” panelu właściwości. Dostępne odmiany zależą od wybranej rodziny, na przykład Regular, Medium, Bold i Black.

## Czcionki zmienne

Gdy czcionka jest zmienna, na przykład Inter, sekcja Typografia pokazuje jej osie (grubość, rozmiar optyczny, szerokość i inne) z wartością, w jakiej są rysowane. Wpisana lub przeciągnięta wartość ustawia oś; wybór grubości, pochylenia lub rodziny przywraca osie tej odmiany. Rozmiar optyczny pokazuje **Auto**, dopóki podąża za rozmiarem czcionki; wpisana wartość lub **Stały** w jego menu go zatrzymuje, a **Auto** przywraca.

## Źródła czcionek

- **Domyślnie:** Inter jest ładowany automatycznie.
- **Aplikacja komputerowa:** czcionki systemowe i włączone katalogi Google Fonts, Fontsource, Bunny Fonts oraz Fontshare.
- **Przeglądarka:** czcionki systemowe są dostępne w Chrome i Edge po zezwoleniu na dostęp do lokalnych czcionek. Włączeni dostawcy Fontsource, Bunny Fonts i Fontshare mogą wczytywać czcionki online, o ile pozwala na to dostęp do sieci i reguły CORS przeglądarki; Google Fonts jest wyłączone w przeglądarkowej wersji Pairdraw.
- **Pobrane czcionki:** aplikacja na komputer zapisuje pobrane odmiany do ponownego użycia na tym samym komputerze.

Dostęp do czcionek systemowych i dostawców online ustawisz w **Ustawienia › Czcionki**, które otwiera koło zębate obok rodziny czcionek; w aplikacji desktopowej strona zarządza też pobranymi czcionkami i pakietami zastępczymi.

## Czcionki dokumentu

Upuść plik TTF, OTF, WOFF lub WOFF2 na płótno, aby dodać jego rodzinę do samego dokumentu: pojawi się w selektorze czcionek, podróżuje w pliku `.fig` i trafia do eksportów webowych i Storybook. Czcionki niesione przez dokument nie wymagają instalacji ani dostawcy.

## Brakujące czcionki i zamienniki

Jeśli odpowiednia rodzina lub odmiana nie może zostać załadowana, Pairdraw pokazuje ostrzeżenie nad edytorem i nie przedstawia zastępczego wyglądu jako wiernego projektowi.

Rozwiń ostrzeżenie, aby zobaczyć wszystkie brakujące odmiany i ich zamienniki. Przycisk **Wybierz warstwy** odnajduje wszystkie obiekty tekstowe, których to dotyczy. Po zmianie dostępu do sieci, uprawnień do lokalnych czcionek lub ustawień dostawców naciśnij **Ponów ładowanie czcionek**.

Odmiana może zostać utworzona na podstawie innej załadowanej odmiany tej samej rodziny. Jeśli brakuje całej rodziny, Pairdraw używa Inter, o ile jest dostępny.

## Wskazówki

- Lista czcionek jest ładowana podczas uruchamiania, dlatego panel otwiera się bez opóźnienia.
- Obsługiwane jest wprowadzanie przez IME dla języka chińskiego, japońskiego i koreańskiego.
- Formatowanie jest zachowywane podczas otwierania i zapisywania `.fig`.
- Nadpisywanie tekstu w instancjach komponentów opisano na stronie [Komponenty](./components).
