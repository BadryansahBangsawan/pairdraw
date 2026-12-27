---
title: Menu kontekstowe
description: Schowek, kolejność nakładania, grupy, komponenty i inne działania dostępne pod prawym przyciskiem myszy w Pairdraw.
---

# Menu kontekstowe

Kliknij prawym przyciskiem obszar roboczy lub warstwę na liście Warstwy, aby otworzyć menu kontekstowe. Jeśli klikniesz obiekt, Pairdraw najpierw go zaznaczy. Działania wymagające zaznaczenia są niedostępne, gdy nic nie jest zaznaczone.

## Kopiuj/Wklej jako

Podmenu **Kopiuj/Wklej jako** udostępnia inne formaty schowka i sposoby wklejania:

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Kopiuj jako tekst | — | — |
| Kopiuj jako SVG | — | — |
| Kopiuj jako PNG | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Kopiuj jako JSX | — | — |
| Kopiuj jako HTML | — | — |
| Kopiuj ID węzła | — | — |
| Kopiuj XPath | — | — |
| Kopiuj właściwości | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>C</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Wklej właściwości | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>V</kbd> | <kbd>Alt</kbd> + <kbd>Ctrl</kbd> + <kbd>V</kbd> |
| Wklej, aby zastąpić | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>R</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>R</kbd> |
| Wklej jako kod | — | — |
| Wklej jako tekst | — | — |

- **Kopiuj jako PNG** — renderuje w skali 2× i umieszcza obraz w schowku systemowym.

## Schowek

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Kopiuj | <kbd>⌘</kbd><kbd>C</kbd> | <kbd>Ctrl</kbd> + <kbd>C</kbd> |
| Wytnij | <kbd>⌘</kbd><kbd>X</kbd> | <kbd>Ctrl</kbd> + <kbd>X</kbd> |
| Wklej tutaj | — | — |
| Duplikuj | <kbd>⌘</kbd><kbd>D</kbd> | <kbd>Ctrl</kbd> + <kbd>D</kbd> |
| Usuń | ⌫ | <kbd>Backspace</kbd> / Delete |

**Wklej tutaj** wkleja w miejscu wskaźnika, wyśrodkowane na nim.

## Kopiowanie i wklejanie właściwości

Oba polecenia są w podmenu **Kopiuj/Wklej jako**.

- **Kopiuj właściwości** umieszcza zaznaczoną warstwę w schowku systemowym.
- **Wklej właściwości** nadaje wygląd skopiowanej warstwy wszystkim zaznaczonym warstwom.

## Notatka dla agenta

**Notatka dla agenta** (<kbd>C</kbd>) rozpoczyna notatkę o zaznaczeniu. Zobacz [Komentarze](/user-guide/comments).

## Kolejność

Podmenu **Kolejność** przesuwa zaznaczone obiekty w obrębie ich elementu nadrzędnego.

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Przesuń do przodu | <kbd>⌘</kbd><kbd>]</kbd> | <kbd>Ctrl</kbd> + <kbd>]</kbd> |
| Przenieś na wierzch | <kbd>]</kbd> | <kbd>]</kbd> |
| Przesuń do tyłu | <kbd>⌘</kbd><kbd>[</kbd> | <kbd>Ctrl</kbd> + <kbd>[</kbd> |
| Przenieś na spód | <kbd>[</kbd> | <kbd>[</kbd> |

## Grupowanie

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Grupuj | <kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Umieść zaznaczenie w ramce | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>G</kbd> |
| Rozgrupuj | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>G</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>G</kbd> |
| Dodaj auto-layout | <kbd>⇧</kbd><kbd>A</kbd> | <kbd>Shift</kbd> + <kbd>A</kbd> |

- **Rozgrupuj** pojawia się po zaznaczeniu jednej grupy.
- **Dodaj auto-layout** umieszcza zaznaczenie w nowej ramce z [automatycznym układem](./auto-layout).

## Komponenty

Działania dotyczące komponentów są wyświetlane na fioletowo, w kolorze komponentów.

| Działanie | macOS | Windows / Linux | Dostępne dla |
|---|---|---|---|
| Utwórz komponent | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>K</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd> | Zaznaczenia innego niż pojedynczy komponent |
| Połącz jako warianty | — | — | Zaznaczonych komponentów |
| Utwórz instancję | — | — | Pojedynczego komponentu |
| Przejdź do głównego komponentu | — | — | Instancji |
| Wypchnij zmiany do komponentu głównego | — | — | Instancji ze zmianami |
| Zresetuj wszystkie zmiany | — | — | Instancji ze zmianami |
| Odłącz instancję | <kbd>⌥</kbd><kbd>⌘</kbd><kbd>B</kbd> | <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>B</kbd> | Instancji |

Pracę z komponentami szczegółowo opisuje strona [Komponenty](./components).

## Widoczność i blokada

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Ukryj / Pokaż | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>H</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>H</kbd> |
| Zablokuj / Odblokuj | <kbd>⇧</kbd><kbd>⌘</kbd><kbd>L</kbd> | <kbd>Shift</kbd> + <kbd>Ctrl</kbd> + <kbd>L</kbd> |

Etykieta zmienia się zależnie od bieżącego stanu obiektu (np. „Ukryj” dla widocznego obiektu, „Pokaż” dla ukrytego).

## Przenieś na stronę

Podmenu **Przenieś na stronę** zawiera wszystkie strony poza bieżącą. Pojawia się, gdy dokument ma więcej niż jedną stronę. Wybierz stronę, aby przenieść na nią zaznaczone obiekty.

## Więcej pozycji

Pojawiają się, gdy pasują do zaznaczenia:

- **Przytnij obraz** — na warstwie, której obraz można przyciąć;
- **Rozmieść automatycznie** — **Rozsuń**, **Rozsuń i zagęść**, **Upakuj w wiersze** oraz układy przepływu, drzewa, promieniowy i sieciowy;
- **Dodaj link**, **Edytuj link**, **Otwórz link**, **Usuń link** — na tekście;
- **Konwertuj na wektor** — na wypełnieniu obrazem;
- **Obraz AI** — **Usuń tło**, **Zastąp tło**, **Wygeneruj wypełnienie obrazem**;
- **Więcej działań** — **Użyj jako maski**, **Spłaszcz**, **Kontur tekstu**, **Kontur obrysu**, **Odbij poziomo**, **Odbij pionowo**.

Kliknięcie prawym przyciskiem zaznaczonej prowadnicy udostępnia **Usuń prowadnicę**.

## Wskazówki

- Kliknięcie prawym przyciskiem pustego obszaru daje dostęp do **Wklej tutaj** — przydatne, gdy chcesz umieścić zawartość w konkretnym miejscu.
- Działania komponentów pojawiają się tylko wtedy, gdy mają sens (np. „Utwórz instancję” tylko dla komponentów).
- Menu kontekstowe pokazuje klawisze swoich poleceń — to dobry sposób na poznanie skrótów, których jeszcze nie znasz.
