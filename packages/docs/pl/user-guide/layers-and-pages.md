---
title: Warstwy i strony
description: Praca z warstwami, stronami i panelem właściwości w Pairdraw.
---

# Warstwy i strony

Obszar roboczy wypełnia okno, a nad nim unoszą się elementy interfejsu. Lewy panel ma karty **Warstwy**, **Zasoby**, **Zmienne** i **Agenci**, panel właściwości jest po prawej, a narzędzia znajdują się w doku na dole. Oba panele można zwinąć i przeciągnąć do innej szerokości. Zobacz [Panele boczne](./canvas-navigation#side-panels).

## Panel warstw

Karta **Warstwy** przedstawia hierarchię dokumentu jako drzewo.

### Drzewo

Obiekty są wyświetlane w zwijanym drzewie. Kliknij strzałkę obok ramki, grupy lub komponentu, aby rozwinąć lub zwinąć elementy podrzędne.

### Zmiana kolejności przeciąganiem

Przeciągaj warstwy, aby zmienić ich kolejność. Obiekty wyżej na liście są rysowane na wierzchu.

### Widoczność

Kliknij ikonę oka obok warstwy, aby ukryć ją lub pokazać na obszarze roboczym. Ukryte obiekty pozostają w drzewie. Przycisk kłódki obok blokuje lub odblokowuje warstwę.

### Zmiana nazwy

Kliknij nazwę warstwy dwukrotnie, aby zmienić ją w miejscu. <kbd>Enter</kbd> lub kliknięcie poza polem zatwierdza zmianę, a <kbd>Escape</kbd> ją anuluje.

### Synchronizacja zaznaczenia

Kliknięcie warstwy w panelu zaznacza odpowiadający jej obiekt na obszarze roboczym i odwrotnie. Kliknięcie z <kbd>Shift</kbd> zaznacza zakres.

### Znajdź warstwy {#find-layers}

Naciśnij <kbd>⌘</kbd><kbd>F</kbd> (<kbd>Ctrl</kbd> + <kbd>F</kbd>), wybierz **Edycja → Znajdź warstwy…** albo kliknij przycisk **Szukaj warstw**, aby wyszukać warstwy wyświetlanej strony po nazwie. Wybranie wyniku zaznacza tę warstwę i przewija do niej widok.

## Panel stron

Lista **Strony** na karcie **Warstwy** pokazuje wszystkie strony dokumentu. Można ją zwinąć i przeciągnąć jej krawędź, aby zmienić jej rozmiar.

- **Przełączanie strony** — kliknij stronę, aby pokazać ją na obszarze roboczym.
- **Dodawanie strony** — kliknij przycisk **+**.
- **Usuwanie strony** — kliknij stronę prawym przyciskiem i wybierz **Usuń**; dokument zachowuje co najmniej jedną stronę.
- **Zmiana nazwy strony** — kliknij nazwę strony dwukrotnie albo kliknij ją prawym przyciskiem i wybierz **Zmień nazwę**.
- **Zmiana kolejności stron** — przeciągnij stronę w górę lub w dół.

Strona, której nazwa składa się z myślników, jest rysowana jako linia podziału.

## Dokumenty i odzyskiwanie

Otwieranie, tworzenie i zarządzanie plikami opisuje strona [Ekran główny](/user-guide/home).

Nowy projekt jest zachowywany jako szkic na tym komputerze, dopóki nie ma pliku, więc zamknięcie jego karty o nic nie pyta. Ekran główny wyświetla szkice; otwórz jeden, aby kontynuować, albo wybierz **Usuń szkic**, aby go usunąć.

W **Ustawienia → Pliki i odzyskiwanie** opcja **Zachowuj kopię odzyskiwania niezapisanej pracy** steruje szkicami i kopiami odzyskiwania. Gdy Pairdraw oferuje **Odzyskaj niezapisaną pracę**, możesz przywrócić dokument albo odrzucić jego kopię odzyskiwania.

Otwarty plik zachowuje również kopię zapasową zmian, które nie zostały jeszcze zapisane do niego. Następnym razem, gdy ten plik zostanie otwarty, **Odzyskane zmiany** oferuje **Zapisz**, aby zapisać je do pliku, **Zapisz jako…**, aby zapisać je jako nowy plik, albo **Nie zapisuj**, aby pozostawić plik bez zmian i odrzucić kopię. Zamknięcie okna dialogowego zachowuje kopię na następny raz.

Odzyskiwanie zostaje na tym komputerze; nie zastępuje zapisywania pliku ani kopii zapasowej.

## Panel właściwości

Panel właściwości po prawej pokazuje właściwości zaznaczenia. Kliknij dwukrotnie nazwę u jego góry, aby zmienić nazwę warstwy. Dok na dole przełącza między **Design**, **Prototyp** i **Kod**.

### Karta Design

Pokazuje właściwości zaznaczonych obiektów, pogrupowane w sekcje, takie jak:

- **Rozmiar** i **Place** — wymiary, pozycja i obrót;
- **Układ** — ustawienia [automatycznego układu](./auto-layout);
- **Czcionka** — rodzina, rozmiar, grubość i odstępy (widoczne dla tekstu);
- **Wypełnienie** — kolor jednolity, gradienty, siatka gradientowa, wypełnienia obrazem, powiązania ze zmiennymi;
- **Obrys** — kolor, grubość, zakończenia, łączenia, kreskowanie;
- **Efekty** — cień zewnętrzny i wewnętrzny, rozmycie warstwy, tła i pierwszego planu;
- **Wygląd** — przezroczystość i tryb mieszania;
- **Eksport** — patrz [Eksport](./exporting).

Nieużywane sekcje są ukryte, dopóki nie dodasz ich z menu **…** panelu.

Gdy nic nie jest zaznaczone, panel pokazuje właściwości strony, w tym kolor tła obszaru roboczego.

Kontrolę projektu opisuje strona [Sprawdzanie projektów](/user-guide/checking-designs).

### Karta Kod

Pokazuje zaznaczenie jako kod. Przełączaj między **CSS**, **Tailwind**, **JSX** i **HTML**; **Vue** i **React** są w menu **…**.

## Skróty klawiaturowe

| Działanie | macOS | Windows / Linux |
|---|---|---|
| Znajdź warstwy | <kbd>⌘</kbd><kbd>F</kbd> | <kbd>Ctrl</kbd> + <kbd>F</kbd> |
| Panel warstw | <kbd>⌥</kbd><kbd>1</kbd> | <kbd>Alt</kbd> + <kbd>1</kbd> |
| Panel właściwości | <kbd>⌥</kbd><kbd>2</kbd> | <kbd>Alt</kbd> + <kbd>2</kbd> |

## Wskazówki

- Panel warstw pomaga znaleźć nakładające się obiekty, które trudno kliknąć na obszarze roboczym.
- Dodatkowe działania na zaznaczonych obiektach znajdują się w [menu kontekstowym](./context-menu).
- Skróty kolejności (]/[) oraz przełączniki widoczności i blokady opisuje strona [Zaznaczanie i przekształcanie](./selection-and-manipulation).
