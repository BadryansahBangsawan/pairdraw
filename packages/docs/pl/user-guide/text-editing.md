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

Kliknij dwukrotnie istniejący obiekt tekstowy, aby przejść do edycji w miejscu. Możesz też go zaznaczyć i nacisnąć <kbd>Enter</kbd>. Kliknij poza obiektem albo naciśnij <kbd>Escape</kbd>, aby zatwierdzić zmiany i wyjść.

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

Przekreślenie nie ma skrótu klawiaturowego; użyj przycisku **S**.

Formatowanie jest stosowane dla każdego znaku.

Przyciski **B / I / U / S** znajdują się w **Szczegółach tekstu** w panelu właściwości. Jeśli ich nie widać, dodaj **Szczegóły tekstu** z menu **…** panelu.

## Linki

Tekst może zawierać link do strony internetowej lub adresu e-mail, w całym tekście lub w zaznaczonych znakach. Gdy warstwa jest zaznaczona, wybierz **Dodaj link** w **Szczegółach tekstu** w panelu właściwości albo w menu obszaru roboczego. Edytor linków otwiera się pod tekstem: wpisz adres — sama domena lub `nazwa@host` otrzyma swój `https://` lub `mailto:` — i naciśnij <kbd>Enter</kbd>, aby go zastosować, albo <kbd>Escape</kbd>, aby zamknąć bez zmian. Edytor służy też później do edycji linka i jego usuwania.

⌘-klik (Ctrl-klik na Windows i Linux) na link na obszarze roboczym otwiera go.

## Operacje edycji

| Działanie | macOS | Windows / Linux |
|-----------|-------|-----------------|
| Usuń poprzednie słowo | <kbd>⌥</kbd><kbd>⌫</kbd> | <kbd>Ctrl</kbd> + <kbd>Backspace</kbd> |
| Usuń do początku wiersza | <kbd>⌘</kbd><kbd>⌫</kbd> | — |
| Wytnij | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Kopiuj | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Wklej | <kbd>⌘</kbd><kbd>V</kbd> | <kbd>Ctrl</kbd> + <kbd>V</kbd> |

## Zmiana rozmiaru i skracanie

Kontrolka **Zmiana rozmiaru** (**Rośnie**, **Zawijaj**, **Stały**) określa, jak pole tekstowe podąża za swoją zawartością:

- **Automatyczna szerokość** — pole rośnie, aby każdy wiersz mieścił się w jednej linii (automatyczne dopasowanie szerokości i wysokości Figmy).
- **Automatyczna wysokość** — szerokość pozostaje stała, a pole rośnie w dół, gdy tekst się zawija.
- **Stały** — pole zachowuje rozmiar, który mu nadasz.

**Skracanie** w **Szczegółach tekstu** przycina tekst wykraczający poza pole: **Ending** dodaje wielokropek, a **Maksymalna liczba wierszy** ogranicza, ile wierszy jest rysowanych przed skróceniem.

## Wybór czcionki

Otwórz wybór czcionki w sekcji Czcionka panelu właściwości, aby zmienić rodzinę czcionek. Wybór czcionki oferuje:

- **Wyszukiwanie** — zawęża listę podczas pisania.
- **Podgląd czcionki** — nazwa każdej czcionki jest pokazana jej własnym krojem.
- **Filtry** — pokazują czcionki pliku, komputera lub czcionki online.
- **Bieżąca czcionka** — oznaczona znacznikiem.

## Zmienne rodziny czcionek

Rodzina czcionek może pochodzić ze zmiennej tekstowej. W sekcji Czcionka wybierz **Zastosuj zmienną** i wskaż zmienną, której wartością jest nazwa rodziny czcionek. Tekst podąża wtedy za zmienną: przełączenie trybu zmiennej lub zmiana jej wartości zmienia rodzinę, a edytor wczytuje czcionki nowej rodziny.

## Tekst na ścieżce

Zaimportowane z Figmy warstwy tekstu na ścieżce zachowują zakrzywiony układ znaków. To obsługa istniejących, zaimportowanych warstw tekstu na ścieżce, a nie osobne narzędzie do umieszczania tekstu na nowej ścieżce.

## Odmiana czcionki

Odmianę czcionki zmienisz w sekcji Czcionka panelu właściwości. Dostępne odmiany zależą od wybranej rodziny, na przykład Regular, Medium, Bold i Black.

## Czcionki zmienne

Gdy czcionka tekstu jest zmienna, na przykład Inter, **Szczegóły tekstu** wymieniają jej osie (grubość, rozmiar optyczny, szerokość i inne). Wpisz lub przeciągnij wartość, aby ją ustawić. Rozmiar optyczny pokazuje **Auto**, dopóki podąża za rozmiarem czcionki; ustaw wartość albo wybierz **Stały**, aby go zatrzymać.

## Źródła czcionek

- **Czcionka domyślna** — Inter jest dostarczany z aplikacją.
- **Czcionki systemowe** — czcionki zainstalowane na komputerze.
- **Czcionki online** — Google Fonts, Fontsource, Bunny Fonts i Fontshare.

Opcję **Pobieraj brakujące czcionki** włączysz lub wyłączysz, a dostawców wybierzesz w **Ustawienia → Czcionki**, które otwiera koło zębate w sekcji Czcionka.

## Czcionki dokumentu

Upuść plik TTF, OTF, WOFF lub WOFF2 na obszar roboczy, aby dodać jego rodzinę do samego dokumentu: pojawi się w wyborze czcionki i podróżuje w pliku `.fig`. Czcionki niesione przez dokument nie wymagają instalacji ani dostawcy.

## Brakujące czcionki i zamienniki

Jeśli żądana rodzina lub odmiana nie może zostać załadowana, Pairdraw pokazuje ostrzeżenie zamiast po cichu rysować czcionkę zastępczą.

Rozwiń ostrzeżenie, aby zobaczyć wszystkie dotknięte odmiany i ich aktywne zamienniki. **Wybierz warstwy** odnajduje wszystkie obiekty tekstowe, których to dotyczy, **Zamień czcionki** zastępuje odmianę dostępną, a **Ponów wczytywanie czcionek** przydaje się po zmianie dostępu do sieci lub ustawień dostawców.

## Zamiana czcionek

**Zamień czcionki** otwiera się z ostrzeżenia o brakujących czcionkach i ze stopki każdego menu rodziny czcionek. Wymienia każdą rodzinę i odmianę używaną w dokumencie, z brakującymi na początku i liczbą warstw tekstowych rysowanych każdą z nich. Brakujące odmiany są domyślnie zaznaczone i wskazują na Inter Regular; każdy wiersz można odznaczyć albo wskazać inną rodzinę i odmianę.

Zastosowanie zamian zmienia każde miejsce, w którym występuje źródłowa odmiana — własną czcionkę każdej warstwy tekstowej, każdy zakres znaków, który ją nadpisuje, oraz style tekstu — w jednym kroku cofania. Pozostałe czcionki zachowują swoje zakresy znaków.

## Wskazówki

- Formatowanie jest zachowywane podczas otwierania i zapisywania `.fig`.
- Nadpisywanie tekstu w instancjach komponentów opisano na stronie [Komponenty](./components).
